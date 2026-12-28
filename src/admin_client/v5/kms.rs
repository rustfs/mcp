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

fn usage(raw: &str) -> Result<&'static str> {
    match raw {
        "EncryptDecrypt" => Ok("ENCRYPT_DECRYPT"),
        "SignVerify" => Ok("SIGN_VERIFY"),
        _ => bail!("Invalid KMS key usage"),
    }
}

fn tags(v: &Value) -> Result<Vec<Value>> {
    Ok(v.as_object()
        .context("Missing KMS tags")?
        .iter()
        .map(|(k, v)| json!({"key":k,"value":v}))
        .collect())
}

fn key_view(mut v: Value) -> Result<Value> {
    let id = urlencoding::decode(child(&v, "kmsKeys")?)?.into_owned();
    v["key_id"] = id.into();
    Ok(alias(
        v,
        &[
            ("state", "status"),
            ("keyUsage", "usage"),
            ("deleteTime", "deletion_date"),
        ],
    ))
}

impl AdminClient {
    pub(super) async fn kms(&self, t: &Tool<'_>) -> Result<Value> {
        let b = &t.body;
        match t.route {
            "kms/restore/dry-run" | "kms/restore" => {
                let id = text(b, "bundle")?;
                let uuid = id
                    .strip_prefix("kms-restore-")
                    .context("V5 bundle must be the sealed kms-restore-UUID upload ID")?;
                ensure!(
                    super::super::is_uuid_string(uuid),
                    "Invalid KMS restore upload ID"
                );
                let mut request = json!({"upload":format!("uploads/{id}")});
                if let Some(generation) = b["observed_generation"].as_u64() {
                    request["observedGeneration"] = generation.to_string().into();
                }
                if t.route.ends_with("dry-run") {
                    return self.post("kmsRestores:validate", request).await;
                }
                ensure!(
                    b["confirm_conflict_policy"] == "restore-into-empty-target"
                        && request["observedGeneration"].is_string(),
                    "V5 requires observed_generation and explicit restore-into-empty-target confirmation"
                );
                request["planId"] = text(b, "plan_id")?.into();
                request["confirmBackupId"] = text(b, "confirm_backup_id")?.into();
                request["confirmConflictPolicy"] = "RESTORE_INTO_EMPTY_TARGET".into();
                self.post(
                    &query(
                        "kmsRestores",
                        "requestId",
                        &uuid::Uuid::new_v4().to_string(),
                    ),
                    request,
                )
                .await
            }
            "kms/restore/abort" => {
                let id = segment(text(b, "restore_id")?)?;
                self.post(&format!("kmsRestores/{id}:abort"),json!({"etag":text(b,"etag")?,"confirmTargetKeyDir":text(b,"confirm_target_key_dir")?,"requestId":uuid::Uuid::new_v4().to_string()})).await
            }
            "kms/status" => self.read("kms/status").await,
            "kms/config" => self.read("kms/config").await,
            "kms/service-status" => self.read("kms").await,
            "kms/start" if b["force"] == true => {
                self.action(
                    "kms",
                    "start",
                    json!({"force":true,"requestId":uuid::Uuid::new_v4().to_string()}),
                )
                .await
            }
            "kms/start" => self.post("kms:start", json!({})).await,
            "kms/configure" | "kms/reconfigure" => {
                let etag = self.etag("kms/config?view=REVISION_ONLY").await?;
                self.post(&format!("kms:{}",&t.route[4..]),json!({"configuration":b,"etag":etag,"requestId":uuid::Uuid::new_v4().to_string()})).await
            }
            "kms/stop" => self.action("kms", "stop", json!({})).await,
            "kms/reload" => self.action("kms", "reload", json!({})).await,
            "kms/clear-cache" => self.post("kms:clearCache", json!({})).await,
            "kms/backup" if t.method == "GET" => self.read("kms/backupStatus").await,
            "kms/backup" => {
                let mut body = json!({});
                if let Some(id) = b.get("backup_id") {
                    body["backupId"] = id.clone();
                }
                self.post("kmsBackups", body).await
            }
            "kms/keys/rekey/status" => self.read("kms/rekeyStatus?view=FULL").await,
            "kms/keys/rekey/cancel" => self.cancel_operation("kms/rekeyStatus").await,
            "kms/keys/rekey" => {
                let buckets = b.get("buckets").cloned().unwrap_or_else(|| json!([]));
                let mut body = json!({"buckets":buckets,"allBuckets":b.get("buckets").is_none()});
                if let Some(prefix) = b.get("prefix") {
                    body["prefix"] = prefix.clone();
                }
                self.post("kms:rekey", body).await
            }
            "kms/keys" => {
                let mut filters = vec![];
                if let Some(status) = t.param("status") {
                    let state = match status.as_str() {
                        "Active" => "ENABLED",
                        "Disabled" => "DISABLED",
                        "PendingDeletion" => "PENDING_DELETION",
                        "Deleted" => "DELETED",
                        _ => bail!("Invalid KMS state"),
                    };
                    filters.push(format!("state={state:?}"));
                }
                if let Some(u) = t.param("usage") {
                    filters.push(format!("keyUsage={:?}", usage(&u)?));
                }
                let mut path = "kmsKeys".to_owned();
                if !filters.is_empty() {
                    path = query(&path, "filter", &filters.join(" AND "));
                }
                for (k, to) in [("limit", "pageSize"), ("marker", "pageToken")] {
                    if let Some(value) = t.param(k) {
                        path = query(&path, to, &value);
                    }
                }
                let mut page = self.read(&path).await?;
                let rows = page["kmsKeys"].take();
                let keys = rows
                    .as_array()
                    .context("Missing KMS keys")?
                    .iter()
                    .cloned()
                    .map(key_view)
                    .collect::<Result<Vec<_>>>()?;
                page["keys"] = json!(keys);
                page["truncated"] = json!(page["nextPageToken"].is_string());
                Ok(alias(
                    page,
                    &[
                        ("nextPageToken", "next_marker"),
                        ("unreadableKeyIds", "unreadable_key_ids"),
                    ],
                ))
            }
            "kms/create-key" => {
                let mut body =
                    json!({"keyUsage":usage(text(b,"key_usage")?)?,"tags":tags(&b["tags"])?});
                if !b["description"].is_null() {
                    body["description"] = b["description"].clone();
                }
                key_view(
                    self.post(&format!("kmsKeys?requestId={}", uuid::Uuid::new_v4()), body)
                        .await?,
                )
            }
            _ if t.method == "GET"
                && (t.route.starts_with("kms/keys/")
                    || matches!(t.route, "kms/describe-key" | "kms/key/status")) =>
            {
                let id = match t.route.strip_prefix("kms/keys/") {
                    Some(id) => id.to_owned(),
                    None => encode(&t.required("keyId")?).into_owned(),
                };
                let mut path = format!("kmsKeys/{id}");
                if t.param("impact").is_some() {
                    path.push_str("?includeImpact=true");
                }
                let mut data = key_view(self.read(&path).await?)?;
                data["key_metadata"] = data.clone();
                Ok(data)
            }
            _ if b.get("key_id").is_some() => {
                let id = text(b, "key_id")?;
                let path = format!("kmsKeys/{}", encode(id));
                let (action, body) = match t.route {
                    "kms/generate-data-key" => {
                        let spec = match text(b, "key_spec")? {
                            "Aes256" => "AES_256",
                            "Aes128" => "AES_128",
                            "ChaCha20" => "CHACHA20",
                            _ => bail!("Invalid key specification"),
                        };
                        let mut body = json!({"keySpec":spec});
                        if !b["encryption_context"].is_null() {
                            body["encryptionContext"] = b["encryption_context"].clone();
                        }
                        return Ok(alias(
                            self.post(&format!("{path}:generateDataKey"), body).await?,
                            &[
                                ("keyId", "key_id"),
                                ("plaintextKey", "plaintext"),
                                ("ciphertextBlob", "ciphertext_blob"),
                            ],
                        ));
                    }
                    "kms/keys/update-description" => {
                        let current = self.read(&path).await?;
                        return self.patch(&path,"description",json!({"name":text(&current,"name")?,"etag":text(&current,"etag")?,"description":b["description"]})).await;
                    }
                    "kms/keys/delete" if b["force_immediate"] == true => {
                        ensure!(b["confirm_key_id"] == id, "Key confirmation mismatch");
                        ("destroy", json!({"confirmKeyId":id}))
                    }
                    "kms/keys/delete" => (
                        "scheduleDeletion",
                        json!({"pendingWindowInDays":b["pending_window_in_days"].as_u64().unwrap_or(30)}),
                    ),
                    "kms/keys/cancel-deletion" => ("cancelDeletion", json!({})),
                    "kms/keys/enable" => ("enable", json!({})),
                    "kms/keys/disable" => ("disable", json!({})),
                    "kms/keys/rotate" => ("rotate", json!({})),
                    "kms/keys/tag" => ("addTags", json!({"tags":tags(&b["tags"])?})),
                    "kms/keys/untag" => ("removeTags", json!({"tagKeys":b["tag_keys"]})),
                    _ => return Err(t.unsupported()),
                };
                Ok(alias(
                    self.action(&path, action, body).await?,
                    &[("state", "status"), ("deleteTime", "deletion_date")],
                ))
            }
            _ => Err(t.unsupported()),
        }
    }
}
