// Copyright 2024 RustFS Team
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

use super::*;

impl AdminClient {
    pub(super) async fn pool_change(&self, t: &Tool<'_>) -> Result<Value> {
        let b = &t.body;
        let request_id = uuid::Uuid::new_v4().to_string();
        match t.route {
            "pools/maintenance/enter" => {
                ensure!(
                    b.get("configFilePath").is_none(),
                    "Admin V5 uses the node's configured startup file"
                );
                let window = self.read("poolMaintenance").await?;
                let names = self
                    .pages("pools", "pools")
                    .await?
                    .into_iter()
                    .map(|p| Ok(text(&p, "name")?.to_owned()))
                    .collect::<Result<Vec<_>>>()?;
                self.post("pools:enterMaintenance",json!({
                    "etag":text(&window,"etag")?,"mode":text(b,"mode")?.to_ascii_uppercase(),"pools":names,
                    "reason":b["reason"].as_str().unwrap_or("MCP pool maintenance"),"requestId":request_id
                })).await
            }
            "pools/maintenance/exit" => {
                ensure!(
                    b["apply"] == false
                        && b["force"] != true
                        && b.as_object().is_some_and(|m| m
                            .keys()
                            .all(|k| matches!(k.as_str(), "apply" | "force"))),
                    "V5 exits without applying changes. Pass apply=false or use admin_pools_reload with a reviewed preflight plan."
                );
                let window = self.read("poolMaintenance").await?;
                self.post("pools:exitMaintenance",json!({"maintenanceId":text(&window,"maintenanceId")?,"etag":text(&window,"etag")?,"requestId":request_id})).await
            }
            "pools/config/check" | "pools/preflight" => {
                ensure!(
                    b.as_object()
                        .is_some_and(|m| m.keys().all(|k| k == "pools")),
                    "V5 accepts structured pools or the configured startup file. Omit legacy volumes, mode and file paths."
                );
                let config = if let Some(pools) = b.get("pools") {
                    json!({"source":"INLINE","pools":pools})
                } else {
                    json!({"source":"FILE"})
                };
                if t.route.ends_with("check") {
                    return self
                        .post("pools:checkConfig", json!({"config":config}))
                        .await;
                }
                let snapshot = self.read("pools?view=OPERATIONS").await?;
                let mut body = json!({"config":config,"etag":text(&snapshot,"snapshotEtag")?});
                if let Some(id) = snapshot["maintenance"].get("maintenanceId") {
                    body["maintenanceId"] = id.clone();
                }
                self.post("pools:preflightReload", body).await
            }
            "pools/reload" => {
                ensure!(
                    b.as_object()
                        .is_some_and(|m| m.keys().all(|k| matches!(k.as_str(), "planId" | "etag"))),
                    "V5 reload needs only plan_id and etag from the reviewed preflight"
                );
                self.post("pools:reload",json!({"planId":text(b,"planId")?,"etag":text(b,"etag")?,"requestId":request_id})).await
            }
            _ => Err(t.unsupported()),
        }
    }

    pub(super) async fn tier_change(&self, t: &Tool<'_>) -> Result<Value> {
        let b = &t.body;
        ensure!(
            t.route == "tier" || t.param("force").as_deref() != Some("true"),
            "V5 cannot bypass tier checks"
        );
        if t.route == "tier" {
            let provider = text(b, "type")?;
            let backend = &b[provider];
            let mut source = json!({"provider":provider,"bucket":text(backend,"bucket")?});
            for k in ["endpoint", "prefix", "region"] {
                if let Some(value) = backend.get(k) {
                    source[k] = value.clone();
                }
            }
            if let Some(class) = backend.get("storageClass") {
                source["options"] = json!({"storageClass":class});
            }
            let credentials = if provider == "gcs" {
                json!({"creds":text(backend,"creds")?})
            } else {
                json!({"accessKey":text(backend,"accessKey")?,"secretKey":text(backend,"secretKey")?})
            };
            let mut request = json!({"source":source,"credentials":credentials});
            if let Some(force) = t.param("force") {
                request["force"] = force.parse::<bool>()?.into();
            }
            return self
                .post(&query("tiers", "tierId", text(backend, "name")?), request)
                .await;
        }
        let id = t.route.strip_prefix("tier/").context("Missing tier")?;
        let path = format!("tiers/{id}");
        let name = urlencoding::decode(id)?;
        let clear = id == "clear" && t.method == "POST" && t.param("confirmation").is_some();
        if clear {
            ensure!(
                t.required("confirmation")? == "CLEAR_ALL_TIERS",
                "V5 requires confirmation_token=CLEAR_ALL_TIERS"
            );
        }
        let list = if t.method == "GET" {
            "tiers?view=WITH_STATS"
        } else {
            "tiers"
        };
        let rows = self.pages(list, "tiers").await?;
        if clear {
            let refs = rows
                .iter()
                .map(|row| {
                    let resource = format!("tiers/{}", segment(text(row, "name")?)?);
                    Ok(json!({"name":resource,"etag":text(row,"etag")?}))
                })
                .collect::<Result<Vec<_>>>()?;
            return self.post("tiers:clear",json!({"tiers":refs,"confirm":true,"requestId":uuid::Uuid::new_v4().to_string()})).await;
        }
        let row = rows
            .into_iter()
            .find(|row| row["name"] == name.as_ref())
            .context("Tier not found")?;
        if t.method == "GET" {
            let validation = self.v5("POST", &format!("{path}:verify"), None).await?;
            ensure!(
                validation["valid"] == true,
                "Tier connectivity verification failed"
            );
            return Ok(alias(row, &[("provider", "type")]));
        }
        let etag = text(&row, "etag")?;
        if t.method == "DELETE" {
            return self.v5("DELETE", &query(&path, "etag", etag), None).await;
        }
        let credentials = if let Some(creds) = b.get("creds") {
            json!({"creds":creds})
        } else {
            json!({"accessKey":text(b,"access")?,"secretKey":text(b,"secret")?})
        };
        self.patch(
            &path,
            "credentials",
            json!({"name":path,"etag":etag,"credentials":credentials}),
        )
        .await
    }

    pub(super) async fn reconcile(&self, t: &Tool<'_>, target: &str) -> Result<Value> {
        let b = &t.body;
        let etag = text(b, "etag")?;
        let mut request =
            json!({"etag":etag,"validateOnly":true,"requestId":uuid::Uuid::new_v4().to_string()});
        let (preview, success) = if target == "transitionState" {
            let current = self.read(&format!("transitionState?{}", t.query)).await?;
            ensure!(
                current["etag"] == etag && current["state"] == "READY_TO_MIGRATE",
                "Object selection changed. Inspect it again before reconciliation."
            );
            request["planId"] = text(b, "planId")?.into();
            ("WOULD_MIGRATE", "MIGRATED")
        } else {
            request["observationReceipt"] = text(b, "observationReceipt")?.into();
            match text(b, "action")? {
                "delete_candidate" => ("WOULD_DELETE_CANDIDATE", "CANDIDATE_DELETED"),
                "finalize_missing" => ("WOULD_FINALIZE_JOURNAL", "JOURNAL_FINALIZED"),
                _ => return Err(t.unsupported()),
            }
        };
        let path = format!("{target}:reconcile");
        let check = self.post(&path, request.clone()).await?;
        ensure!(
            check["done"] == true
                && check["metadata"]["state"] == "SUCCEEDED"
                && check["metadata"]["validateOnly"] == true
                && check["response"]["state"] == preview
                && check["response"]["planId"] == request["planId"],
            "Reconciliation preview does not match the requested action. No changes applied."
        );
        request["validateOnly"] = false.into();
        request["requestId"] = uuid::Uuid::new_v4().to_string().into();
        let result = self.post(&path, request).await?;
        ensure!(
            result["done"] == true
                && result["metadata"]["state"] == "SUCCEEDED"
                && result["metadata"]["validateOnly"] == false
                && result["response"]["state"] == success,
            "Reconciliation outcome is unknown. Review the transaction before retrying."
        );
        Ok(result)
    }

    pub(super) async fn recovery(&self, t: &Tool<'_>, id: &str) -> Result<Value> {
        let path = format!("recoveryRecords/{id}");
        if t.method == "GET" {
            return self.read(&path).await;
        }
        let b = &t.body;
        let (action, mut body) = match text(b, "action")? {
            "export" => (
                "export",
                json!({"observationReceipt":text(b,"observation_receipt")?}),
            ),
            "abandon_remote_cleanup" => (
                "abandonRemoteCleanup",
                json!({
                    "mode":text(b,"mode")?.to_ascii_uppercase(),"observationReceipt":text(b,"observation_receipt")?,
                    "exportId":text(b,"export_id")?,"exportSha256":text(b,"export_sha256")?,"reasonCode":text(b,"reason_code")?.to_ascii_uppercase()
                }),
            ),
            "retry_transition_recovery" => (
                "retryTransition",
                json!({"mode":text(b,"mode")?.to_ascii_uppercase(),
                "expectedControlRevision":b["expected_control_revision"].to_string(),"expectedSourceGenerationSha256":text(b,"expected_source_generation_sha256")?}),
            ),
            _ => return Err(t.unsupported()),
        };
        if b["confirm"] == true {
            body["confirm"] = true.into();
        }
        if b["acknowledge_remote_cleanup_abandoned"] == true {
            body["acknowledgeRemoteCleanupAbandoned"] = true.into();
        }
        body["requestId"] = uuid::Uuid::new_v4().to_string().into();
        self.post(&format!("{path}:{action}"), body).await
    }

    pub(super) async fn transition(&self, t: &Tool<'_>) -> Result<Value> {
        ensure!(
            t.param("mode").as_deref() == Some("async")
                || t.param("async").as_deref() == Some("true"),
            "V5 transition jobs require explicit async mode"
        );
        ensure!(
            ["marker", "versionMarker", "continuationToken"]
                .iter()
                .all(|k| t.param(k).is_none()),
            "V5 async jobs do not support markers"
        );
        let mut request = json!({"bucket":t.required("bucket")?,"mode":"ASYNC"});
        for k in ["prefix", "tier"] {
            if let Some(v) = t.param(k) {
                request[k] = v.into();
            }
        }
        if let Some(n) = t.param("maxDurationSeconds") {
            request["maxDurationSeconds"] = n.parse::<u32>()?.into();
        }
        if let Some(n) = t.param("maxObjects") {
            request["maxObjects"] = n.parse::<u32>()?.into();
        }
        if let Some(dry) = t.param("dryRun") {
            request["dryRun"] = dry.parse::<bool>()?.into();
        }
        let mut job = self.post("transitionJobs", request).await?;
        job["job_id"] = child(&job, "transitionJobs")?.into();
        job["state"] = job["progress"]["state"].clone();
        job["mode"] = "ASYNC".into();
        Ok(job)
    }
}
