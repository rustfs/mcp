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

fn count(row: &Value, key: &str) -> Option<u64> {
    row[key].as_str()?.parse().ok()
}

fn resolve_pool<'a>(snapshot: &'a Value, selector: &str, by_id: bool) -> Result<&'a Value> {
    use sha2::{Digest, Sha256};
    let hash = format!(
        "sha256:{}",
        super::super::digest_hex(&Sha256::digest(selector.as_bytes()))
    );
    let mut matches = snapshot["pools"]
        .as_array()
        .context("Missing pool inventory")?
        .iter()
        .filter(|row| {
            if by_id {
                row["poolIndex"]
                    .as_u64()
                    .is_some_and(|n| n.to_string() == selector)
                    || row["name"] == format!("pools/{selector}")
                        && super::super::is_lowercase_sha256(selector)
            } else {
                row["endpointSetHash"] == hash
            }
        });
    let row = matches.next().context("Pool selector not found")?;
    ensure!(
        matches.next().is_none() && super::super::is_lowercase_sha256(child(row, "pools")?),
        "Ambiguous or invalid pool selector"
    );
    Ok(row)
}

impl AdminClient {
    pub(super) async fn cluster(&self, t: &Tool<'_>) -> Result<Value> {
        let b = &t.body;
        let parts = t.route.split('/').collect::<Vec<_>>();
        let plain = match t.route {
            "healthinfo" => "healthReport?view=DETAIL",
            "obdinfo" => "healthReport?scope=NODE",

            "version-check" => "releaseInfo",
            "scanner/status" => "scanner?view=DETAIL",
            "ilm/expiry/status" => "expiryStatus",
            "object-data-cache/stats" => "objectDataCache",
            "background-heal/status" => "healSummary?view=DETAIL",
            "heal/replacement-recovery" => "replacementRecovery",
            "rebalance/status" => "rebalance",
            "pools/maintenance/status" => "poolMaintenance",
            _ => "",
        };
        if !plain.is_empty() {
            return self.read(plain).await;
        }
        match parts.as_slice() {
            ["tls", "certificate-state"] => Ok(alias(
                self.read("tlsCertificate").await?,
                &[("revision", "target_revision"), ("expireTime", "not_after")],
            )),
            ["tls", "certificate"] => {
                ensure!(
                    self.base_url.starts_with("https://"),
                    "TLS publication requires a native HTTPS listener"
                );
                let upload = self
                    .upload(
                        "TLS_CERTIFICATE_PUBLISH",
                        "tlsCertificate",
                        serde_json::to_vec(b)?,
                    )
                    .await?;
                self.post("tlsCertificate:publish",json!({"resourceId":b["resource_id"],"expectedTargetRevision":b["expected_target_revision"],"issuanceId":b["issuance_id"],"upload":upload,"requestId":uuid::Uuid::new_v4().to_string()})).await
            }
            ["info"] => self.read("cluster?view=DETAIL").await,
            ["storageinfo"] => self.read("storage?view=DETAIL").await,
            ["cluster", "snapshot"] => self.read("clusterSnapshot?view=DETAIL").await,
            ["datausageinfo"] => self.read("dataUsage").await,
            ["runtime", "capabilities"] => {
                let mut data = self.read("runtimeCapabilities").await?;
                data["advertised"]=json!(data["features"].as_array().context("Missing runtime features")?.iter().map(|f|json!({"name":f["id"],"status":if f["supported"]==true{"supported"}else{f["reason"].as_str().unwrap_or("unknown")}})).collect::<Vec<_>>());
                Ok(data)
            }
            ["storage-units"] => {
                let mut value = if t.method == "GET" {
                    self.read("storageUnits").await?
                } else {
                    self.patch("storageUnits","mode",json!({"name":"storageUnits","etag":self.etag("storageUnits").await?,"mode":text(b,"mode")?.to_ascii_uppercase()})).await?
                };
                value["mode"] = text(&value, "mode")?.to_ascii_lowercase().into();
                Ok(alias(value, &[("canUpdate", "can_update")]))
            }
            ["tier"] if t.method == "GET" => Ok(json!(self.pages("tiers", "tiers").await?)),
            ["tier-stats"] => {
                let path = if let Some(tier) = t.param("tier") {
                    query("tierStats", "tier", &tier)
                } else {
                    "tierStats".into()
                };
                self.read(&path).await
            }
            ["tier", id, "deletion-check"] => self.read(&format!("tiers/{id}/deletionCheck")).await,
            ["tier", id, "cleanup-retry"] => {
                let row = self.read(&format!("tiers/{id}/latestMutation")).await?;
                let parent = format!("tiers/{id}/mutations");
                self.post(
                    &format!("tiers/{id}:retryCleanup"),
                    json!({"mutationId":child(&row,&parent)?,"etag":text(&row,"etag")?}),
                )
                .await
            }
            ["tier"] | ["tier", _] => self.tier_change(t).await,
            ["pools", "config", "check"]
            | ["pools", "preflight" | "reload"]
            | ["pools", "maintenance", "enter" | "exit"] => self.pool_change(t).await,
            ["ilm", "transition", "run"] => self.transition(t).await,
            ["list-jobs"] => {
                let mut rows = self.pages("batchJobs", "batchJobs").await?;
                if let Some(kind) = t.param("jobType") {
                    rows.retain(|r| {
                        r["kind"]
                            .as_str()
                            .is_some_and(|s| s.eq_ignore_ascii_case(&kind))
                    });
                }
                Ok(json!({"jobs":rows}))
            }
            ["status-job"] => {
                self.read(&format!("batchJobs/{}/status", t.id("jobId")?))
                    .await
            }
            ["describe-job"] => self.read(&format!("batchJobs/{}", t.id("jobId")?)).await,
            ["cancel-job"] => {
                self.action(
                    &format!("batchJobs/{}", t.id("jobId")?),
                    "cancel",
                    json!({}),
                )
                .await
            }
            ["start-job"] => {
                let document: Value =
                    serde_json::from_str(b.as_str().context("Expected a JSON job definition")?)
                        .context("Admin V5 requires a JSON batch job specification")?;
                self.post("batchJobs", document).await
            }
            ["top", "locks"] => {
                let mut rows = self.pages("locks", "locks").await?;
                let total = rows.len();
                if let Some(limit) = t.param("count") {
                    rows.truncate(limit.parse()?);
                }
                Ok(json!({"total":total,"truncated":rows.len()<total,"locks":rows}))
            }
            ["force-unlock"] => {
                let resources = b["resources"].as_array().context("Missing lock resource")?;
                ensure!(resources.len() == 1, "Unlock one resource per V5 request");
                let rows = self.pages("locks", "locks").await?;
                let mut matches = rows.iter().filter(|row| row["target"] == resources[0]);
                let lock = matches.next().context("Resource has no matching lock")?;
                ensure!(
                    matches.next().is_none(),
                    "Resource has multiple matching locks"
                );
                self.post(
                    &format!("locks/{}:forceUnlock", segment(child(lock, "locks")?)?),
                    json!({"etag":text(lock,"etag")?,"reason":"MCP admin_force_unlock"}),
                )
                .await
            }
            ["speedtest", mode @ ("drive" | "net")] => {
                self.post(
                    "speedTests",
                    json!({"kind":mode.to_ascii_uppercase(),"duration":"5s","concurrency":1}),
                )
                .await
            }
            ["gateway-key-inventory"] => {
                let mut path = "gatewayKeyInventory".to_owned();
                for (arg, key) in [("bucket", "bucket"), ("max-findings", "maxFindings")] {
                    if let Some(value) = t.param(arg) {
                        path = query(&path, key, &value);
                    }
                }
                let mut result = self.read(&path).await?;
                for row in result["keys"]
                    .as_array_mut()
                    .context("Missing gateway keys")?
                {
                    let (bucket, key) = text(row, "name")?
                        .strip_prefix("buckets/")
                        .and_then(|s| s.split_once("/objects/"))
                        .context("Invalid gateway key name")?;
                    let (bucket, key) = (
                        urlencoding::decode(bucket)?.into_owned(),
                        urlencoding::decode(key)?.into_owned(),
                    );
                    ensure!(
                        t.param("bucket").is_none_or(|b| b == bucket),
                        "Inventory returned an unexpected bucket"
                    );
                    row["bucket"] = bucket.into();
                    row["key"] = key.into();
                }
                Ok(result)
            }
            ["object-data-cache", "flush"] => {
                let scope = match (t.param("bucket"), t.param("object")) {
                    (None, None) => "ALL".to_owned(),
                    (Some(bucket), None) => format!("buckets/{}", segment(&bucket)?),
                    (Some(bucket), Some(key)) if !key.is_empty() => {
                        format!("buckets/{}/objects/{}", segment(&bucket)?, encode(&key))
                    }
                    _ => return Err(t.unsupported()),
                };
                let mut op = self
                    .post(
                        "objectDataCache:flush",
                        json!({"scope":scope,"requestId":uuid::Uuid::new_v4().to_string()}),
                    )
                    .await?;
                ensure!(
                    op["done"] == true && op["metadata"]["state"] == "SUCCEEDED",
                    "Cache flush was not confirmed"
                );
                op["scope"] = scope.into();
                Ok(op)
            }
            ["heal", "mrf", "cluster"] | ["heal", "mrf", "cluster", "responsibilities"] => {
                let view = if t.route.ends_with("cluster") {
                    "SUMMARY"
                } else {
                    "DETAIL"
                };
                let mut path = query("healResponsibilities", "view", view);
                for key in ["cursor", "limit"] {
                    if let Some(value) = t.param(key) {
                        path = query(&path, key, &value);
                    }
                }
                self.read(&path).await
            }
            ["heal", "mrf", "responsibilities"] => {
                let mut path = "healResponsibilities".to_owned();
                for (old, key) in [("cursor", "pageToken"), ("limit", "pageSize")] {
                    if let Some(value) = t.param(old) {
                        path = query(&path, key, &value);
                    }
                }
                Ok(alias(
                    self.read(&path).await?,
                    &[
                        ("nextPageToken", "nextCursor"),
                        ("healResponsibilities", "responsibilities"),
                    ],
                ))
            }
            ["heal", "mrf", "cluster", "responsibilities", node, id] => {
                self.read(&format!(
                    "nodes/{node}/healResponsibilities/{id}?view=DETAIL"
                ))
                .await
            }
            ["heal", "mrf", "cluster", "responsibilities", "actions"] => {
                let mut req = b["request"].clone();
                let action = text(&req, "action")?.to_owned();
                ensure!(
                    matches!(
                        action.as_str(),
                        "refresh" | "recheck" | "acceptUnverifiedRisk"
                    ),
                    "Unknown heal action"
                );
                let name = format!(
                    "nodes/{}/healResponsibilities/{}",
                    segment(text(b, "nodeId")?)?,
                    segment(text(&req, "responsibilityId")?)?
                );
                let prior = self.read(&name).await?;
                let fields = req.as_object_mut().context("Missing heal action")?;
                fields.remove("action");
                fields.remove("responsibilityId");
                req["expectedRevision"] = text(&prior, "revision")?.into();
                self.post(&format!("{name}:{action}"), req).await
            }
            ["heal", bucket, prefix @ ..] if *bucket != "mrf" => {
                let mut options = b.clone();
                options
                    .as_object_mut()
                    .context("Expected heal options")?
                    .retain(|_, v| !v.is_null());
                let mut body =
                    json!({"options":options,"forceStart":t.param("forceStart").is_some()});
                if !bucket.is_empty() {
                    body["bucket"] = json!(bucket);
                }
                if !prefix.is_empty() {
                    body["prefix"] = urlencoding::decode(&prefix.join("/"))?.into_owned().into();
                }
                self.post("healJobs", body).await
            }
            ["pools", "list"] => {
                let mut pools = self.pages("pools", "pools").await?;
                for pool in &mut pools {
                    pool["id"] = child(pool, "pools")?.into();
                    pool["status"] = pool["state"].clone();
                    if let Some((used, total)) = count(pool, "usedBytes")
                        .zip(count(pool, "totalBytes"))
                        .filter(|(_, total)| *total > 0)
                    {
                        pool["used"] = json!(used as f64 / total as f64);
                    }
                }
                Ok(json!(pools))
            }
            ["pools", "status"] => {
                let snapshot = self.collection("pools", "pools").await?;
                let row =
                    resolve_pool(&snapshot, &t.required("pool")?, t.param("by-id").is_some())?;
                Ok(json!({"pool":row}))
            }
            ["decommission", "status"] => {
                let path = if let Some(pool) = t.param("pool") {
                    let snapshot = self.collection("pools", "pools").await?;
                    let row = resolve_pool(&snapshot, &pool, t.param("by-id").is_some())?;
                    query("decommissions", "pool", text(row, "name")?)
                } else {
                    "decommissions".into()
                };
                Ok(json!({"decommissions":self.pages(&path,"decommissions").await?}))
            }
            ["pools", "decommission"] => {
                let snapshot = self.collection("pools?view=OPERATIONS", "pools").await?;
                let mut pools = Vec::new();
                for selector in t.required("pool")?.split(',') {
                    let row = resolve_pool(&snapshot, selector, t.param("by-id").is_some())?;
                    let name = text(row, "name")?;
                    ensure!(!pools.contains(&name), "Duplicate pool selector");
                    pools.push(name);
                }
                self.post(
                    "decommissions",
                    json!({"pools":pools,"etag":text(&snapshot,"snapshotEtag")?}),
                )
                .await
            }
            ["pools", action @ ("cancel" | "clear")] => {
                let snapshot = self.collection("pools", "pools").await?;
                let row =
                    resolve_pool(&snapshot, &t.required("pool")?, t.param("by-id").is_some())?;
                let pool = text(row, "name")?;
                let rows = self
                    .pages(&query("decommissions", "pool", pool), "decommissions")
                    .await?;
                ensure!(
                    rows.len() == 1 && rows[0]["pools"] == json!([pool]),
                    "Expected a single matching decommission"
                );
                let id = segment(child(&rows[0], "decommissions")?)?;
                self.post(
                    &format!("decommissions/{id}:{action}"),
                    json!({"etag":text(&rows[0],"etag")?}),
                )
                .await
            }
            ["rebalance", "start"] => self.post("cluster:startRebalance", json!({})).await,
            ["rebalance", "stop"] => self.cancel_operation("rebalance").await,
            ["scanner", "cycle-state", "reset"] => {
                self.action("scanner", "resetCycle", json!({"reason":"MCP full rescan"}))
                    .await
            }
            ["scanner", "usage-state", "reset"] => {
                let mut body = json!({"reason":"MCP usage-state reset","validateOnly":false});
                if let Some(key) = b.get("idempotency_key") {
                    let id =
                        uuid::Uuid::parse_str(key.as_str().context("Missing idempotency key")?)
                            .context("Admin V5 requires a UUID idempotency key")?;
                    ensure!(!id.is_nil(), "Nil idempotency key");
                    body["requestId"] = id.to_string().into();
                }
                self.action("scanner", "resetUsage", body).await
            }
            ["scanner", "usage-state", "recovery-intents", id] => {
                self.read(&format!("usageRecoveryIntents/{id}")).await
            }
            ["ilm", "transition", "jobs", id] => {
                let path = format!("transitionJobs/{id}");
                if t.method == "GET" {
                    self.read(&path).await
                } else {
                    self.action(&path, "cancel", json!({})).await
                }
            }
            ["ilm", "transition", "reconcile", id] if t.method == "GET" => {
                self.read(&format!("transitionTransactions/{id}")).await
            }
            ["ilm", "transition", "state", "reconcile"] if t.method == "GET" => {
                self.read(&format!("transitionState?{}", t.query)).await
            }
            ["ilm", "transition", "reconcile", id] if t.method == "POST" => {
                self.reconcile(t, &format!("transitionTransactions/{id}"))
                    .await
            }
            ["ilm", "transition", "state", "reconcile"] if t.method == "POST" => {
                self.reconcile(t, "transitionState").await
            }
            ["ilm", "recovery", "records"] => {
                let protocol = t.required("protocol")?;
                let mut path = query("recoveryRecords", "protocol", &protocol);
                if let Some(state) = t.param("classification") {
                    path = query(
                        &path,
                        "filter",
                        &format!("state=\"{}\"", state.to_ascii_uppercase()),
                    );
                }
                for (arg, key) in [("limit", "pageSize"), ("marker", "pageToken")] {
                    if let Some(value) = t.param(arg) {
                        path = query(&path, key, &value);
                    }
                }
                let page = self.read(&path).await?;
                ensure!(
                    page["recoveryRecords"]
                        .as_array()
                        .is_some_and(|rows| rows.iter().all(|r| r["protocol"] == protocol)),
                    "Unexpected recovery protocol"
                );
                Ok(alias(page, &[("nextPageToken", "nextMarker")]))
            }
            ["ilm", "recovery", "records", id] => self.recovery(t, id).await,
            ["replicationmetrics"] => {
                self.read(&query(
                    &query("replicationMetrics", "bucket", &t.required("bucket")?),
                    "view",
                    "DETAIL",
                ))
                .await
            }
            ["replication", "mrf"] => {
                self.read(&query(
                    &query("replicationFailures", "bucket", &t.required("bucket")?),
                    "view",
                    "DETAIL",
                ))
                .await
            }
            ["replication", "diff"] => {
                let bucket = t.required("bucket")?;
                let prefix = b["prefix"].as_str().context("Missing diff prefix")?;
                let op = self
                    .post(
                        &query(
                            "replicationDiffs",
                            "requestId",
                            &uuid::Uuid::new_v4().to_string(),
                        ),
                        json!({"bucket":bucket,"prefix":prefix}),
                    )
                    .await?;
                let bytes = self.json_artifact(&op["response"], MAX_BODY).await?;
                let report: Value = serde_json::from_slice(&bytes)?;
                ensure!(
                    report["bucket"] == bucket
                        && report["prefix"] == prefix
                        && report["truncated"].is_boolean(),
                    "Replication report does not match the requested selection"
                );
                let scanned = text(&report, "scannedVersions")?.parse::<u64>()?;
                let entries = report["entries"]
                    .as_array()
                    .context("Missing replication report entries")?;
                ensure!(
                    entries.len() as u64 <= scanned,
                    "Invalid scanned version count"
                );
                for entry in entries {
                    ensure!(
                        text(entry, "object")?.starts_with(prefix)
                            && text(entry, "sizeBytes")?.parse::<u64>().is_ok()
                            && entry["replicationStatus"].is_string(),
                        "Invalid replication diff entry"
                    );
                }
                Ok(report)
            }
            _ => Err(t.unsupported()),
        }
    }
    pub(super) async fn cancel_operation(&self, status: &str) -> Result<Value> {
        let row = self.read(status).await?;
        let id = text(&row, "operation")?
            .strip_prefix("operations/")
            .context("Operation is unavailable")?;
        self.post(&format!("operations/{}:cancel", segment(id)?), json!({}))
            .await
    }
}
