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

fn number(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_str()?.parse().ok())
}

fn hourly(mut data: Value) -> Result<Value> {
    data["revision"] = text(&data, "etag")?.trim_matches('"').into();
    for rule in data["rules"]
        .as_array_mut()
        .context("Missing hourly rules")?
    {
        let mut filter = json!({});
        for key in [
            "prefix",
            "tags",
            "objectSizeGreaterThan",
            "objectSizeLessThan",
        ] {
            if let Some(v) = rule.get(key) {
                filter[key] = if key.starts_with("objectSize") {
                    json!(number(v))
                } else {
                    v.clone()
                };
            }
        }
        *rule = json!({"id":rule["id"],"hours":rule["expireHours"],"status":if rule["enabled"]==true{"Enabled"}else{"Disabled"},"filter":filter});
    }
    Ok(data)
}

impl AdminClient {
    pub(super) async fn bucket_tool(&self, t: &Tool<'_>) -> Result<Value> {
        let b = &t.body;
        let parts = t.route.split('/').collect::<Vec<_>>();
        let bucket = parts.get(1);
        let parent = format!("buckets/{}", bucket.unwrap_or(&""));
        match parts.as_slice() {
            ["usage", _] => {
                let mut path = format!("{parent}/usage");
                for (old, new) in [("prefix", "prefix"), ("max-entries", "maxEntries")] {
                    if let Some(s) = t.param(old) {
                        path = query(&path, new, &s);
                    }
                }
                let usage = self.read(&path).await?;
                ensure!(
                    usage["entries"].is_array() && usage["truncated"].is_boolean(),
                    "Invalid V5 usage snapshot"
                );
                Ok(usage)
            }
            ["quota", _] => {
                let path = format!("{parent}/quota");
                if t.method == "GET" {
                    let mut r = self.read(&path).await?;
                    r["quota"] = json!(number(&r["limitBytes"]));
                    r["size"] = json!(number(&r["usedBytes"]));
                    r["quota_type"] = r["mode"].clone();
                    return Ok(r);
                }
                let etag = self.etag(&format!("{path}?view=CONFIG")).await?;
                if t.method == "DELETE" {
                    return self
                        .post(&format!("{path}:clear"), json!({"etag":etag}))
                        .await;
                }
                self.patch(
                    &path,
                    "limitBytes",
                    json!({"name":path,"etag":etag,"limitBytes":b["quota"].to_string()}),
                )
                .await
            }
            ["quota-stats", _] => {
                let mut r = self.read(&format!("{parent}/quotaStats")).await?;
                let limit = number(&r["limitBytes"]);
                let used = number(&r["usedBytes"]);
                r["quota_limit"] = json!(limit);
                r["current_usage"] = json!(used);
                if let Some((limit, used)) = limit.zip(used).filter(|(limit, _)| *limit > 0) {
                    r["remaining_quota"] = limit.saturating_sub(used).into();
                    r["usage_percentage"] =
                        if (u128::from(used) * 100).is_multiple_of(u128::from(limit)) {
                            json!(u128::from(used) * 100 / u128::from(limit))
                        } else {
                            json!(used as f64 * 100.0 / limit as f64)
                        };
                }
                Ok(r)
            }
            ["quota-check", _] => {
                self.post(
                    &format!("{parent}/quota:check"),
                    json!({"operationSize":b["operation_size"].to_string()}),
                )
                .await
            }
            ["quota-migration"] => {
                let buckets = self
                    .pages("bucketSummaries", "bucketSummaries")
                    .await?
                    .into_iter()
                    .map(|row| text(&row, "bucket").map(str::to_owned))
                    .collect::<Result<Vec<_>>>()?;
                self.post(
                    "buckets:migrateQuotaProtocol",
                    json!({"buckets":buckets,"targetProtocol":2,"validateOnly":false}),
                )
                .await
            }
            ["recover-orphaned-bucket", _] => {
                self.post(&format!("{parent}:recover"), b.clone()).await
            }
            [route @ ("bucket-durability" | "bucket-etag"), _] => {
                let (resource, field) = if *route == "bucket-etag" {
                    ("etagConfig", "algorithm")
                } else {
                    ("durability", "mode")
                };
                let path = format!("{parent}/{resource}");
                let mut row = match t.method {
                    "GET" => self.read(&path).await?,
                    "DELETE" => self.action(&path, "reset", json!({})).await?,
                    _ => {
                        self.patch(
                            &path,
                            "mode",
                            json!({"name":path,"mode":b[field],"etag":self.etag(&path).await?}),
                        )
                        .await?
                    }
                };
                row[field] = if row["inherited"] == true {
                    Value::Null
                } else {
                    row["mode"].clone()
                };
                Ok(row)
            }
            ["buckets", _, "lifecycle", "hourly"] => {
                let path = format!("{parent}/hourlyLifecycle");
                if t.method == "GET" {
                    return hourly(self.read(&path).await?);
                }
                let revision = t
                    .revision
                    .context("Missing hourly lifecycle precondition")?;
                let mut rules = Vec::new();
                for item in b["rules"]
                    .as_array()
                    .context("Missing hourly lifecycle rules")?
                {
                    let mut rule = item["filter"].clone();
                    rule["id"] = item["id"].clone();
                    rule["enabled"] = json!(item["status"] == "Enabled");
                    rule["expireHours"] = item["hours"].clone();
                    for key in ["objectSizeGreaterThan", "objectSizeLessThan"] {
                        if let Some(val) = rule.get_mut(key) {
                            *val = val.to_string().into();
                        }
                    }
                    rules.push(rule);
                }
                hourly(
                    self.patch(
                        &path,
                        "rules",
                        json!({"name":path,"etag":revision,"rules":rules}),
                    )
                    .await?,
                )
            }
            ["integrity", "readiness"] => self.read("integrityReadiness?view=DETAIL").await,
            ["integrity", _, "inventory"] => {
                let mut path = format!("{parent}/integrityInventory?view=DETAIL");
                for (old, new) in [
                    ("prefix", "prefix"),
                    ("key-marker", "keyMarker"),
                    ("version-marker", "versionMarker"),
                    ("limit", "limit"),
                ] {
                    if let Some(v) = t.param(old) {
                        path = query(&path, new, &v);
                    }
                }
                self.read(&path).await
            }
            ["integrity", _, "jobs"] => {
                self.post(
                    &format!("{parent}/integrityJobs:createFromManifest"),
                    b.clone(),
                )
                .await
            }
            ["integrity", _, "jobs", id, ..] => {
                let path = format!("{parent}/integrityJobs/{id}");
                let detail = format!("{path}?view=DETAIL");
                if t.method != "GET" {
                    let op = text(b, "operation")?;
                    ensure!(
                        matches!(op, "pause" | "resume" | "cancel"),
                        "Invalid job operation"
                    );
                    let etag = self.etag(&detail).await?;
                    self.post(
                        &format!("{path}:{op}"),
                        json!({"etag":etag,"requestId":uuid::Uuid::new_v4().to_string()}),
                    )
                    .await?;
                }
                self.read(&detail).await
            }
            ["on-demand-migration", _] => {
                let path = format!("{parent}/migration");
                match t.method {
                    "GET" => self.read(&path).await,
                    "DELETE" => self.action(&path, "reset", json!({})).await,
                    _ => {
                        let mut normalized = b.clone();
                        if b.get("provider").is_some() {
                            let fields = normalized
                                .as_object_mut()
                                .context("Missing migration configuration")?;
                            ensure!(
                                !fields.contains_key("source"),
                                "Specify either source or top-level migration settings"
                            );
                            let mut options = json!({});
                            let mut credentials = fields.remove("credentials").unwrap_or(json!({}));
                            for (group, mapping) in [
                                (
                                    "tls",
                                    &[
                                        ("skip_verify", "skipTlsVerify"),
                                        ("ca_cert_pem", "caCertPem"),
                                    ][..],
                                ),
                                (
                                    "azure",
                                    &[
                                        ("account", "account"),
                                        ("account_key", "accountKey"),
                                        ("sas_token", "sasToken"),
                                    ][..],
                                ),
                                ("gcs", &[("service_account_json", "serviceAccountJson")][..]),
                            ] {
                                let Some(values) = fields.remove(group) else {
                                    continue;
                                };
                                for (k, v) in values
                                    .as_object()
                                    .context("Invalid migration source settings")?
                                {
                                    let (_, key) = mapping
                                        .iter()
                                        .find(|(name, _)| name == k)
                                        .context("Unsupported migration source setting")?;
                                    let dest = if matches!(
                                        *key,
                                        "account" | "skipTlsVerify" | "caCertPem"
                                    ) {
                                        &mut options
                                    } else {
                                        &mut credentials
                                    };
                                    ensure!(
                                        dest.is_object() && dest.get(*key).is_none(),
                                        "Conflicting migration settings"
                                    );
                                    dest[*key] = v.clone();
                                }
                            }
                            if let Some(items) = credentials.as_object_mut() {
                                for (old, key) in [
                                    ("access_key", "accessKey"),
                                    ("secret_key", "secretKey"),
                                    ("session_token", "sessionToken"),
                                    ("account_key", "accountKey"),
                                    ("sas_token", "sasToken"),
                                    ("service_account_json", "serviceAccountJson"),
                                ] {
                                    if let Some(v) = items.remove(old) {
                                        ensure!(
                                            items.insert(key.into(), v).is_none(),
                                            "Conflicting migration credentials"
                                        );
                                    }
                                }
                            }
                            if credentials != json!({}) || b.get("credentials").is_some() {
                                fields.insert("credentials".into(), credentials);
                            }
                            let mut source = json!({});
                            for (old, new) in [
                                ("provider", "provider"),
                                ("bucket", "bucket"),
                                ("region", "region"),
                                ("endpoint", "endpoint"),
                                ("path_style", "pathStyle"),
                            ] {
                                if let Some(v) = fields.remove(old) {
                                    source[new] = if matches!(old, "provider" | "path_style") {
                                        text(b, old)?.to_ascii_uppercase().into()
                                    } else {
                                        v
                                    };
                                }
                            }
                            if options != json!({}) {
                                source["options"] = options;
                            }
                            normalized["source"] = source;
                        }
                        let b = &normalized;
                        let map = b.as_object().context("Missing migration configuration")?;
                        ensure!(
                            map.keys().all(|k| matches!(
                                k.as_str(),
                                "source" | "policy" | "enabled" | "filter" | "credentials"
                            )),
                            "Migration configuration requires V5 fields"
                        );
                        let mut body = b.clone();
                        body["name"] = path.clone().into();
                        body["etag"] = self.etag(&path).await?.into();
                        let path = if t.param("dry-run").as_deref() == Some("true") {
                            query(&path, "validateOnly", "true")
                        } else {
                            path
                        };
                        self.patch(
                            &path,
                            &map.keys().cloned().collect::<Vec<_>>().join(","),
                            body,
                        )
                        .await
                    }
                }
            }
            ["on-demand-migration", _, "status"] => {
                self.read(&format!("{parent}/migrationStatus?view=MANAGEMENT"))
                    .await
            }
            ["on-demand-migration", _, "backfill"] => {
                let path = format!("{parent}/backfill");
                match t.param("op").as_deref() {
                    None => self.read(&path).await,
                    Some("start") => {
                        let status_path = format!("{parent}/migrationStatus");
                        let status = self.read(&status_path).await?;
                        ensure!(
                            status["name"] == status_path,
                            "Unexpected migration status resource"
                        );
                        let request_id = uuid::Uuid::new_v4().to_string();
                        let mut request = json!({"etag":text(&status,"etag")?,"requestId":request_id,"skipExisting":true,"dryRun":false});
                        for (old, new) in [
                            ("prefix", "prefix"),
                            ("skip_existing", "skipExisting"),
                            ("dry_run", "dryRun"),
                        ] {
                            if let Some(v) = b.get(old) {
                                request[new] = if old == "skip_existing" {
                                    match v.as_str() {
                                        Some("etag_or_size") => false.into(),
                                        Some("always") => true.into(),
                                        _ => return Err(t.unsupported()),
                                    }
                                } else {
                                    v.clone()
                                };
                            }
                        }
                        let op = self.post(&format!("{path}:start"), request).await?;
                        ensure!(
                            op["name"] == format!("operations/start-bucket-backfill-{request_id}")
                                && op["metadata"]["target"] == path
                                && op["metadata"]["runId"]
                                    .as_str()
                                    .is_some_and(super::super::is_uuid_string)
                                && op["done"].is_boolean(),
                            "Backfill outcome is unknown. Inspect its status before retrying."
                        );
                        Ok(op)
                    }
                    Some("cancel") => {
                        ensure!(
                            b.is_null() || b == &json!({}),
                            "Cannot specify options when cancelling a backfill"
                        );
                        let job = self.read(&path).await?;
                        self.post(
                            &format!("{path}:cancel"),
                            json!({"runId":text(&job["job"],"runId")?,"requestId":uuid::Uuid::new_v4().to_string()}),
                        )
                        .await
                    }
                    _ => Err(t.unsupported()),
                }
            }
            ["object-zip-downloads"] => {
                let mut body = json!({"bucket":b["bucket"]});
                for (k, target) in [
                    ("prefix", "basePrefix"),
                    ("prefixes", "prefixes"),
                    ("filename", "fileName"),
                ] {
                    if let Some(v) = b.get(k) {
                        body[target] = v.clone();
                    }
                }
                if let Some(items) = b["objects"].as_array() {
                    body["objects"] = json!(
                        items
                            .iter()
                            .map(|v| json!({"object":v}))
                            .collect::<Vec<_>>()
                    );
                }
                Ok(alias(
                    self.post("objectZipDownloads", body).await?,
                    &[("artifact", "download_url"), ("expireTime", "expires_at")],
                ))
            }
            _ => Err(t.unsupported()),
        }
    }
}
