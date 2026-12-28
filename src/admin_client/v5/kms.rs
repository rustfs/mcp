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

mod local;

fn request_id(body: &Value) -> Result<String> {
    let Some(raw) = body.get("request_id") else {
        return Ok(uuid::Uuid::new_v4().to_string());
    };
    let raw = raw.as_str().context("Invalid KMS request ID")?;
    validate_request_id(raw)?;
    Ok(raw.to_owned())
}

fn validate_request_id(raw: &str) -> Result<()> {
    let id = uuid::Uuid::parse_str(raw).map_err(|_| anyhow::anyhow!("Invalid KMS request ID"))?;
    ensure!(
        id.get_version_num() == 4
            && id.get_variant() == uuid::Variant::RFC4122
            && id.to_string() == raw,
        "Expected a canonical UUIDv4 request ID"
    );
    Ok(())
}

fn revision(value: &Value) -> Result<&str> {
    let tag = text(value, "etag")?;
    ensure!(
        tag.strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .is_some_and(crate::admin_client::is_lowercase_sha256),
        "Invalid KMS revision"
    );
    Ok(tag)
}

// A partial restore is still a failure. Expose only the two fields needed for
// explicit abort, bound to the submitted operation and its exact resource.
pub(super) fn check_restore(id: &str, receipt: &Value) -> Result<()> {
    let target = format!("kmsRestores/{id}");
    ensure!(
        receipt["name"] == format!("operations/create-kms-restore-{id}")
            && receipt["metadata"]["target"] == target
            && receipt["done"].is_boolean()
            && receipt["success"] != false
            && receipt["accepted"] != false
            && receipt["error"].is_null(),
        "Unexpected KMS restore operation"
    );
    let state = &receipt["metadata"]["state"];
    if receipt["done"] == false {
        ensure!(
            state != "PARTIAL" && state != "SUCCEEDED",
            "Inconsistent KMS restore operation"
        );
        return Ok(());
    }
    let response = &receipt["response"];
    ensure!(response["name"] == target, "Unconfirmed KMS restore");
    let etag = revision(response)?;
    let progress = &response["progress"]["state"];
    if state == "PARTIAL" && progress == "INCOMPLETE" {
        bail!(
            "KMS restore PARTIAL. Review the target directory before calling admin_kms_restore_abort with {}",
            json!({"restore_id":id,"etag":etag})
        );
    }
    ensure!(
        state == "SUCCEEDED" && progress == "COMPLETED",
        "Unconfirmed KMS restore"
    );
    Ok(())
}

pub(super) fn check_reload(receipt: &Value) -> Result<()> {
    if receipt["metadata"]["state"] == "PARTIAL" {
        bail!(
            "KMS reload PARTIAL: some nodes did not confirm the configuration. Inspect each node before retrying."
        );
    }
    Ok(())
}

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

fn is_kms_access_denied(raw: &[u8]) -> bool {
    let Ok(value) = serde_json::from_slice::<Value>(raw) else {
        return false;
    };
    let error = &value["error"];
    let Some(details) = error["details"].as_array() else {
        return false;
    };
    error["code"] == 403
        && error["status"] == "PERMISSION_DENIED"
        && details.len() == 1
        && details[0]["@type"] == "type.googleapis.com/google.rpc.ErrorInfo"
        && details[0]["domain"] == "admin.rustfs.com"
        && details[0]["reason"] == "ACCESS_DENIED"
}

impl AdminClient {
    async fn kms_delete_revision(&self, id: &str, path: &str, action: &str) -> Result<String> {
        use crate::admin_client::{Instant, REQUEST_TIMEOUT, read_capped, timeout_at};
        let deadline = Instant::now() + REQUEST_TIMEOUT;
        let (parts, body) = self
            .send_signed_response(
                "GET",
                self.prepare_target(&format!("{PREFIX}{path}"), deadline)
                    .await?,
                "application/json",
                &[],
                vec![],
                deadline,
            )
            .await?;
        let key = if parts.status == http::StatusCode::FORBIDDEN {
            // Only RustFS's typed denial allows ListKeys + DeleteKey without DescribeKey.
            let denied = || Self::status_error(&parts, &[]);
            let raw = timeout_at(deadline, read_capped(body, 16 * 1024))
                .await
                .map_err(|_| denied())?
                .map_err(|_| denied())?;
            if !is_kms_access_denied(&raw) {
                return Err(denied());
            }
            let mut page = self
                .read(&query("kmsKeys", "deleteRevisionFor", id))
                .await?;
            ensure!(
                page["success"] != false
                    && page.get("nextPageToken").is_none()
                    && page.get("unreadableKeyIds").is_none()
                    && page["kmsKeys"]
                        .as_array()
                        .is_some_and(|rows| rows.len() == 1),
                "Expected exactly one KMS deletion revision"
            );
            page["kmsKeys"][0].take()
        } else {
            if !parts.status.is_success() {
                return Err(Self::status_error(&parts, &[]));
            }
            let raw = Self::read_body(body, deadline).await?;
            serde_json::from_slice(&raw).map_err(|_| anyhow::anyhow!("Invalid KMS key response"))?
        };
        ensure!(
            key["name"] == path
                && key["success"] != false
                && key["error"].is_null()
                && key["accepted"] != false
                && key.get("done").is_none(),
            "Unexpected KMS deletion target"
        );
        let state = text(&key, "state")?;
        let allowed = match action {
            "scheduleDeletion" => matches!(state, "ENABLED" | "DISABLED"),
            "cancelDeletion" | "destroy" => state == "PENDING_DELETION",
            _ => false,
        };
        ensure!(allowed, "Unexpected KMS key state for deletion");
        Ok(revision(&key)?.to_owned())
    }

    pub(super) async fn kms(&self, t: &Tool<'_>) -> Result<Value> {
        let b = &t.body;
        match t.route {
            path if path.starts_with("kms/local/") => self.local_kms(t).await,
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
                self.post(&query("kmsRestores", "requestId", &request_id(b)?), request)
                    .await
            }
            "kms/restore/abort" => {
                let id = text(b, "restore_id")?;
                validate_request_id(id)?;
                let target = format!("kmsRestores/{id}");
                let previous = revision(b)?;
                let response = self
                    .post(
                        &format!("{target}:abort"),
                        json!({
                            "etag":previous,
                            "confirmTargetKeyDir":text(b,"confirm_target_key_dir")?,
                            "requestId":request_id(b)?
                        }),
                    )
                    .await?;
                let canceled = revision(&response)?;
                ensure!(
                    response["name"] == target
                        && response["progress"]["state"] == "CANCELED"
                        && canceled != previous
                        && response["success"] != false
                        && response["aborted"] != false,
                    "Unconfirmed KMS restore abort. Inspect its status before retrying."
                );
                Ok(
                    json!({"name":target,"progress":{"state":"CANCELED"},"etag":canceled,"aborted":true}),
                )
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
            "kms/reload" => {
                let etag = self.etag("kms").await?;
                let id = uuid::Uuid::new_v4().to_string();
                let name = format!("operations/reload-kms-{id}-{}", etag.trim_matches('"'));
                let receipt = self
                    .post("kms:reload", json!({"etag":etag,"requestId":id}))
                    .await?;
                ensure!(
                    receipt["name"] == name
                        && receipt["done"] == true
                        && receipt["metadata"]["target"] == "kms"
                        && receipt["metadata"]["state"] == "SUCCEEDED"
                        && receipt["response"]["name"] == "kms",
                    "Unconfirmed KMS reload. Check each node before retrying."
                );
                Ok(
                    json!({"name":name,"success":true,"state":text(&receipt["response"],"state")?,"message":"KMS reload confirmed"}),
                )
            }
            "kms/clear-cache" => self.post("kms:clearCache", json!({})).await,
            "kms/backup" if t.method == "GET" => self.read("kms/backupStatus").await,
            "kms/backup" => {
                let mut body = json!({});
                if let Some(id) = b.get("backup_id") {
                    body["backupId"] = id.clone();
                }
                self.post(&query("kmsBackups", "requestId", &request_id(b)?), body)
                    .await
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
                            &[("keyId", "key_id"), ("ciphertextBlob", "ciphertext_blob")],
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
                let result = if matches!(action, "scheduleDeletion" | "cancelDeletion" | "destroy")
                {
                    let mut body = body;
                    body["etag"] = self.kms_delete_revision(id, &path, action).await?.into();
                    self.post(&format!("{path}:{action}"), body).await?
                } else {
                    self.action(&path, action, body).await?
                };
                Ok(alias(
                    result,
                    &[("state", "status"), ("deleteTime", "deletion_date")],
                ))
            }
            _ => Err(t.unsupported()),
        }
    }
}
