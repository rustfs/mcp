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
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

fn delegation(mut v: Value) -> Result<Value> {
    v["id"] = child(&v, "pluginDelegations")?.into();
    v["owner_access_key"] = text(&v, "owner")?
        .strip_prefix("users/")
        .context("Invalid delegation owner")?
        .into();
    Ok(v)
}

fn tags(b: &Value) -> Result<(Vec<Value>, Vec<Value>)> {
    let entries = b["key_values"]
        .as_array()
        .context("Missing target fields")?;
    Ok(entries.iter().cloned().partition(|kv| {
        matches!(
            kv["key"].as_str(),
            Some(
                "auth_token"
                    | "password"
                    | "sasl_password"
                    | "client_key"
                    | "secret_key"
                    | "connection_string"
            )
        )
    }))
}

impl AdminClient {
    pub(super) async fn plugins(&self, t: &Tool<'_>) -> Result<Value> {
        let b = &t.body;
        let parts = t.route.split('/').collect::<Vec<_>>();
        match parts.as_slice() {
            ["module-switches"] => {
                let mut v = self.read("moduleSwitches").await?;
                if t.method == "PUT" {
                    let mut switches = Vec::new();
                    for (name, key) in [("AUDIT", "audit_enabled"), ("NOTIFY", "notify_enabled")] {
                        if let Some(enabled) = b[key].as_bool() {
                            switches.push(json!({"module":name,"enabled":enabled}));
                        }
                    }
                    v=self.patch("moduleSwitches","switches",json!({"name":"moduleSwitches","etag":text(&v,"etag")?,"switches":switches})).await?;
                }
                for item in v["switches"]
                    .as_array()
                    .context("Missing module switches")?
                    .clone()
                {
                    let module = text(&item, "module")?.to_ascii_lowercase();
                    v[format!("{module}_enabled")] = item["enabled"].clone();
                    v[format!("{module}_source")] = item["source"].clone();
                    v[format!("persisted_{module}_enabled")] = item["persistedEnabled"].clone();
                }
                Ok(v)
            }
            ["extensions", "catalog"] => self.read("extensions?view=DETAIL").await,
            [collection, "catalog"] => {
                let mut rows = self.pages(collection, collection).await?;
                for row in &mut rows {
                    row["id"] = child(row, collection)?.into();
                }
                Ok(json!({(*collection):rows}))
            }
            [kind, "instances"] => {
                let collection = if *kind == "plugins" {
                    "pluginInstances"
                } else {
                    "extensionInstances"
                };
                let mut path = collection.to_string();
                let mut filtered = false;
                for (k, v) in url::form_urlencoded::parse(t.query.as_bytes()) {
                    match k.as_ref() {
                        "marker" => path = query(&path, "pageToken", &v),
                        "limit" => path = query(&path, "pageSize", &v),
                        _ => {
                            ensure!(!filtered, "V5 accepts one instance filter per query");
                            filtered = true;
                            let (field, value) = match k.as_ref() {
                                "domain" | "source" => (k.as_ref(), v.to_ascii_uppercase()),
                                "status" => ("state", v.to_ascii_uppercase()),
                                "service" => ("service", v.into_owned()),
                                "enabled" if v == "false" => ("state", "DISABLED".into()),
                                _ => return Err(t.unsupported()),
                            };
                            path = query(&path, "filter", &format!("{field}={}", json!(value)));
                        }
                    }
                }
                let mut result = self.read(&path).await?;
                let mut rows = result[collection].take();
                for row in rows.as_array_mut().context("Missing plugin instances")? {
                    row["id"] = child(row, collection)?.into();
                    row["status"] = row["state"].clone();
                    if row["state"] == "DISABLED" {
                        row["enabled"] = false.into();
                    }
                    if let Some(ext) = row["extension"].as_str() {
                        row["extension_id"] = json!(ext.strip_prefix("extensions/").unwrap_or(ext));
                    }
                }
                Ok(
                    json!({"instances":rows,"next_marker":result["nextPageToken"],"truncated":result["nextPageToken"].is_string()}),
                )
            }
            ["plugins", "instances", id] => {
                let path = format!("pluginInstances/{id}");
                if t.method == "DELETE" {
                    return self.delete(&path).await;
                }
                if t.method == "GET" {
                    return self.read(&path).await;
                }
                let (secrets, fields) = tags(b)?;
                let mut body = json!({"keyValues":fields});
                if !secrets.is_empty() {
                    body["secrets"] = json!(secrets);
                }
                if let Some(row) = self.lookup(&path).await? {
                    body["name"] = path.clone().into();
                    body["etag"] = text(&row, "etag")?.into();
                    self.patch(
                        &path,
                        if secrets.is_empty() {
                            "keyValues"
                        } else {
                            "keyValues,secrets"
                        },
                        body,
                    )
                    .await
                } else {
                    let plugin = id
                        .rsplitn(3, ':')
                        .nth(2)
                        .context("Invalid plugin instance ID")?;
                    body["plugin"] = format!("plugins/{plugin}").into();
                    self.post(&query("pluginInstances", "instanceId", id), body)
                        .await
                }
            }
            ["target", "arns"] => {
                let items = self
                    .pages("notificationTargets?view=ARN", "notificationTargets")
                    .await?;
                Ok(json!(
                    items
                        .iter()
                        .map(|v| text(v, "arn"))
                        .collect::<Result<Vec<_>>>()?
                ))
            }
            ["target", "list"] | ["audit", "target", "list"] => {
                let (collection, key, enabled) = if parts[0] == "audit" {
                    ("auditTargets", "audit_endpoints", "audit_enabled")
                } else {
                    (
                        "notificationTargets",
                        "notification_endpoints",
                        "notify_enabled",
                    )
                };
                let base = format!("{collection}?includeModuleState=true");
                let mut page = self.collection(&base, collection).await?;
                for row in page[collection].as_array_mut().context("Missing targets")? {
                    let id = child(row, collection)?
                        .split_once(':')
                        .context("Invalid target name")?
                        .1
                        .to_string();
                    row["account_id"] = id.into();
                    row["service"] = row["kind"].clone();
                    row["status"] = row["state"].clone();
                    row["health_reason"] = row["lastError"]["reason"].clone();
                }
                Ok(json!({(key):page[collection],(enabled):page["moduleEnabled"]}))
            }
            ["target", kind, id, "subscriptions"] => {
                let path = format!("notificationTargets/{kind}:{id}/subscriptions");
                let mut subscriptions = self.pages(&path, "subscriptions").await?;
                for row in &mut subscriptions {
                    row["id"] = child(row, &path)?.into();
                }
                Ok(Value::Array(subscriptions))
            }
            ["target", kind, id, ..] | ["audit", "target", kind, id, ..] => {
                let collection = if parts[0] == "audit" {
                    "auditTargets"
                } else {
                    "notificationTargets"
                };
                let key = format!("{kind}:{id}");
                let path = format!("{collection}/{key}");
                let name = urlencoding::decode(&path)?;
                let list = self.pages(collection, collection).await?;
                let prior = list.iter().find(|r| r["name"] == name.as_ref());
                if parts.last() == Some(&"reset") {
                    let row = prior.context("Target not found")?;
                    return self
                        .v5("DELETE", &query(&path, "etag", text(row, "etag")?), None)
                        .await;
                }
                let (secrets, fields) = tags(b)?;
                let mut settings = json!({});
                for item in fields {
                    let key = text(&item, "key")?;
                    ensure!(settings.get(key).is_none(), "Duplicate target setting");
                    settings[key] = item["value"].clone();
                }
                let mut body = json!({"settings":settings});
                if !secrets.is_empty() {
                    body["credentials"] = json!(secrets);
                }
                if let Some(row) = prior {
                    body["name"] = name.into_owned().into();
                    body["etag"] = text(row, "etag")?.into();
                    self.patch(
                        &path,
                        if secrets.is_empty() {
                            "settings"
                        } else {
                            "settings,credentials"
                        },
                        body,
                    )
                    .await
                } else {
                    body["kind"] = json!(kind);
                    self.post(
                        &query(collection, "targetId", &urlencoding::decode(&key)?),
                        body,
                    )
                    .await
                }
            }
            ["plugin-delegations"] => {
                let expires = OffsetDateTime::from_unix_timestamp(
                    b["expires_at_unix_seconds"]
                        .as_i64()
                        .context("Missing expiration time")?,
                )?
                .format(&Rfc3339)?;
                let mut restrictions = json!({"deployment":b["deployment"],"bucket":b["bucket"],"inputPrefix":b["input_prefix"],"outputPrefix":b["output_prefix"],"expireTime":expires});
                if let Some(dest) = b.get("output_bucket") {
                    restrictions["outputBucket"] = dest.clone();
                }
                delegation(
                    self.post("pluginDelegations", json!({"restrictions":restrictions}))
                        .await?,
                )
            }
            ["plugin-delegations", id] => {
                delegation(self.read(&format!("pluginDelegations/{id}")).await?)
            }
            ["plugin-delegations", id, "revoke"] => {
                let path = format!("pluginDelegations/{id}");
                let prior = self.read(&path).await?;
                self.post(
                    &format!("{path}:revoke"),
                    json!({"revision":text(&prior,"revision")?}),
                )
                .await?;
                Ok(json!({"revoked":true,"id":id}))
            }
            ["plugin-delegations", id, tail @ ..] => {
                let collection = format!("pluginDelegations/{id}/runs");
                let mut answer = match tail {
                    ["submit"] => {
                        let obj = &b["object"];
                        self.post(&query(&collection,"instanceId",text(b,"instance_id")?),json!({"idempotencyKey":b["idempotency_key"],"object":{"bucket":obj["bucket"],"object":obj["key"],"versionId":obj["version_id"]}})).await?
                    }
                    ["runs", "page"] => {
                        ensure!(
                            b.get("cursor").is_none(),
                            "V5 uses page_token. Start again on page one."
                        );
                        let mut target = query(&collection, "pageSize", &b["limit"].to_string());
                        if let Some(token) = b["pageToken"].as_str() {
                            target = query(&target, "pageToken", token);
                        }
                        return self.read(&target).await;
                    }
                    ["runs", "replay"] => {
                        let deadline = OffsetDateTime::from_unix_timestamp_nanos(
                            i128::from(
                                b["deadline_unix_micros"]
                                    .as_i64()
                                    .context("Missing replay deadline")?,
                            ) * 1000,
                        )?
                        .format(&Rfc3339)?;
                        self.post(
                            &format!(
                                "{collection}/{}:replay",
                                segment(text(b, "origin_run_id")?)?
                            ),
                            json!({"idempotencyKey":b["idempotency_key"],"deadline":deadline}),
                        )
                        .await?
                    }
                    ["runs", op] => {
                        let path = format!("{collection}/{}", segment(text(b, "run_id")?)?);
                        match *op {
                            "query" => self.read(&path).await?,
                            "cancel" => self.post(&format!("{path}:cancel"), json!({})).await?,
                            "history" => {
                                return Ok(
                                    json!({"events":self.pages(&format!("{path}/events"),"events").await?}),
                                );
                            }
                            _ => return Err(t.unsupported()),
                        }
                    }
                    _ => return Err(t.unsupported()),
                };
                answer["run_id"] = child(&answer, &collection)?.into();
                Ok(answer)
            }
            _ => Err(t.unsupported()),
        }
    }
}
