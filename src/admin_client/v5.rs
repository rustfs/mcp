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

//! Map MCP tool arguments to V5 resources and actions before signing.
//! Tool names are local identifiers and cannot be signed as HTTP paths.
use super::{AdminClient, MAX_BODY};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::collections::HashSet;
use urlencoding::encode;

mod buckets;
mod cluster;
mod config;
mod iam;
mod kms;
mod maintenance;
mod media;
mod observations;
mod plugins;
mod replication;

const PREFIX: &str = "/rustfs/admin/v5/";

pub(super) fn is_tool(path: &str) -> bool {
    path.starts_with("tool:")
}

struct Tool<'a> {
    method: &'a str,
    route: &'a str,
    query: &'a str,
    body: Value,
    revision: Option<&'a str>,
}

impl Tool<'_> {
    fn param(&self, key: &str) -> Option<String> {
        url::form_urlencoded::parse(self.query.as_bytes())
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.into_owned())
    }
    fn required(&self, key: &str) -> Result<String> {
        self.param(key)
            .filter(|s| !s.is_empty())
            .with_context(|| format!("Missing tool parameter {key}"))
    }
    fn id(&self, key: &str) -> Result<String> {
        segment(&self.required(key)?)
    }
    fn unsupported(&self) -> anyhow::Error {
        anyhow::anyhow!("This tool's input cannot be represented by Admin V5. No write was sent.")
    }
}

fn text<'a>(v: &'a Value, field: &str) -> Result<&'a str> {
    v[field]
        .as_str()
        .filter(|s| !s.is_empty())
        .with_context(|| format!("Missing Admin V5 field {field}"))
}

fn segment(raw: &str) -> Result<String> {
    ensure!(
        !raw.is_empty() && !matches!(raw, "." | "..") && !raw.contains(['/', '\\', '#', '?']),
        "Invalid resource identifier"
    );
    Ok(encode(raw).into_owned())
}

fn child<'a>(v: &'a Value, parent: &str) -> Result<&'a str> {
    let id = text(v, "name")?
        .strip_prefix(parent)
        .and_then(|n| n.strip_prefix('/'))
        .context("Unexpected resource name")?;
    segment(id)?;
    Ok(id)
}

fn push_query(path: &mut String, key: &str, value: &str) {
    path.push(if path.contains('?') { '&' } else { '?' });
    path.push_str(key);
    path.push('=');
    path.push_str(&encode(value));
}

fn query(path: &str, key: &str, value: &str) -> String {
    let encoded = encode(value);
    let mut out = String::with_capacity(path.len() + key.len() + encoded.len() + 2);
    out.push_str(path);
    out.push(if path.contains('?') { '&' } else { '?' });
    out.push_str(key);
    out.push('=');
    out.push_str(&encoded);
    out
}

fn encode_json_body(body: Option<&Value>) -> Result<Vec<u8>> {
    match body {
        None => Ok(Vec::new()),
        Some(Value::Object(map)) if map.is_empty() => Ok(b"{}".to_vec()),
        Some(v) => Ok(serde_json::to_vec(v)?),
    }
}

fn alias(mut v: Value, fields: &[(&str, &str)]) -> Value {
    for &(source, target) in fields {
        if let Some(item) = v.get(source).cloned() {
            v[target] = item;
        }
    }
    v
}

impl AdminClient {
    /// Validate and percent-encode a single Admin API resource path segment.
    pub(crate) fn segment(raw: &str) -> Result<String> {
        segment(raw)
    }

    /// Append a percent-encoded query parameter to a relative Admin API path.
    pub(crate) fn query(path: &str, key: &str, value: &str) -> String {
        query(path, key, value)
    }

    /// Append a percent-encoded query parameter in place without reallocating a new `String`.
    pub(crate) fn push_query(path: &mut String, key: &str, value: &str) {
        push_query(path, key, value);
    }

    /// Issue a direct Admin API request under `/rustfs/admin/v5/{path}`.
    ///
    /// - When `allow_empty` is `false` (all reads and resource-returning writes),
    ///   an empty/null response body is rejected instead of synthesized as `{}`.
    /// - When `allow_empty` is `true` (explicit empty-acknowledgement endpoints
    ///   such as `DELETE /buckets/{bucket}` or `POST /account/mfa:disable`), an
    ///   empty body returns `{}`.
    /// - Pending `Operation` receipts (`done == false`) are returned verbatim so
    ///   callers can inspect `name` and follow up via `admin_get_operation`.
    /// - Completed `Operation` receipts (`done == true`) fail if `metadata.state`
    ///   is not `SUCCEEDED` or if `response.failed`/`response.unconfirmed` is
    ///   non-zero.
    pub(crate) async fn admin_request(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
        allow_empty: bool,
    ) -> Result<Value> {
        let bytes = encode_json_body(body)?;
        let (parts, raw) = self
            .send_signed(
                method,
                &format!("{PREFIX}{path}"),
                "application/json",
                &[],
                bytes,
            )
            .await?;
        let answer = Self::parse_json_answer(&parts, &raw).with_context(|| {
            if method == "GET" {
                "Invalid Admin API response"
            } else {
                "The write outcome is unknown. Inspect the resource before retrying."
            }
        })?;
        if answer.is_null() {
            ensure!(allow_empty, "Missing response from Admin API");
            return Ok(json!({}));
        }
        ensure!(
            answer["error"].is_null() && answer.get("accepted") != Some(&Value::Bool(false)),
            "Admin API operation was not successful"
        );
        if answer["done"] == true {
            ensure!(
                answer["metadata"]["state"]
                    .as_str()
                    .is_none_or(|s| s == "SUCCEEDED"),
                "Admin API operation did not succeed. Inspect its status before retrying."
            );
            for counter in ["failed", "unconfirmed"] {
                if let Some(value) = answer["response"].get(counter) {
                    ensure!(
                        value == 0 || value == "0",
                        "Admin API operation reported {counter} changes. Inspect the result before retrying."
                    );
                }
            }
        }
        Ok(answer)
    }

    /// Read a specific `Operation` receipt (`GET /rustfs/admin/v5/operations/{id}`),
    /// validating its identity and preserving terminal failed receipts (including
    /// `error` details) so callers can inspect why an operation failed.
    pub(crate) async fn admin_get_operation(&self, id: &str) -> Result<Value> {
        let encoded = segment(id)?;
        let expected_name = format!("operations/{id}");
        let (parts, raw) = self
            .send_signed(
                "GET",
                &format!("{PREFIX}operations/{encoded}"),
                "application/json",
                &[],
                Vec::new(),
            )
            .await?;
        let answer = Self::parse_json_answer(&parts, &raw).context("Invalid Admin API response")?;
        ensure!(
            answer["name"] == expected_name && answer["done"].is_boolean(),
            "Unexpected operation receipt"
        );
        Ok(answer)
    }

    /// Direct `GET /rustfs/admin/v5/{path}` (requires a JSON resource body).
    pub(crate) async fn admin_get(&self, path: &str) -> Result<Value> {
        self.admin_request("GET", path, None, false).await
    }

    /// Direct `POST /rustfs/admin/v5/{path}` with a JSON body (requires a JSON response).
    pub(crate) async fn admin_post(&self, path: &str, body: &Value) -> Result<Value> {
        self.admin_request("POST", path, Some(body), false).await
    }

    async fn v5(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
        Ok(self.v5_with_size(method, path, body).await?.0)
    }

    async fn v5_with_size(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<(Value, usize)> {
        let bytes = encode_json_body(body)?;
        let (parts, raw) = self
            .send_signed(
                method,
                &format!("{PREFIX}{path}"),
                "application/json",
                &[],
                bytes,
            )
            .await?;
        let raw_len = raw.len();
        let mut answer = Self::parse_json_answer(&parts, &raw).with_context(|| {
            if method == "GET" {
                "Invalid Admin V5 response"
            } else {
                "The write outcome is unknown. Inspect the resource before retrying."
            }
        })?;
        ensure!(!answer.is_null(), "Missing response from Admin V5");
        if path == "kms:reload" {
            kms::check_reload(&answer)?;
        }
        ensure!(
            answer["error"].is_null() && answer.get("accepted") != Some(&Value::Bool(false)),
            "Admin V5 operation was not successful"
        );
        if method == "GET" && path.starts_with("operations/") {
            ensure!(
                answer["name"] == path && answer["done"].is_boolean(),
                "Unexpected operation receipt"
            );
            return Ok((answer, raw_len));
        }
        if method == "GET" && path.starts_with("kmsKeys") {
            ensure!(answer.get("done").is_none(), "Expected a KMS key resource");
        }
        let restore_id = path.strip_prefix("kmsRestores?requestId=");
        if let Some(id) = restore_id {
            kms::check_restore(id, &answer)?;
        }
        if answer["done"] == false && !path.ends_with("/backfill:start") {
            answer = self.await_operation(answer, restore_id).await?;
        }
        if answer["done"] == true {
            ensure!(
                answer["metadata"]["state"]
                    .as_str()
                    .is_none_or(|s| s == "SUCCEEDED"),
                "Admin V5 operation did not succeed. Inspect its status before retrying."
            );
            for counter in ["failed", "unconfirmed"] {
                if let Some(value) = answer["response"].get(counter) {
                    ensure!(
                        value == 0 || value == "0",
                        "Admin V5 operation reported {counter} changes. Inspect the result before retrying."
                    );
                }
            }
        }
        Ok((answer, raw_len))
    }

    // Only poll the receipt returned by this submission. Never re-submit its write.
    async fn await_operation(&self, mut receipt: Value, restore_id: Option<&str>) -> Result<Value> {
        let id = segment(child(&receipt, "operations")?)?;
        let name = text(&receipt, "name")?.to_owned();
        let target = text(&receipt["metadata"], "target")?.to_owned();
        let url = format!("{PREFIX}operations/{id}");
        let deadline = super::Instant::now() + std::time::Duration::from_secs(10);
        for _ in 0..20 {
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            let Ok(result) = tokio::time::timeout_at(
                deadline,
                self.send_signed("GET", &url, "application/json", &[], vec![]),
            )
            .await
            else {
                break;
            };
            let (parts, bytes) = result.with_context(|| {
                format!("Could not read {name}. Check its status before retrying.")
            })?;
            receipt = Self::parse_json_answer(&parts, &bytes)?;
            ensure!(
                receipt["name"] == name
                    && receipt["metadata"]["target"] == target
                    && receipt["done"].is_boolean(),
                "Mismatched operation receipt for {name}. Inspect it before retrying."
            );
            if target == "kms" && name.starts_with("operations/reload-kms-") {
                kms::check_reload(&receipt)?;
            }
            ensure!(
                receipt["error"].is_null(),
                "Operation {name} failed. Inspect its status before retrying."
            );
            if let Some(id) = restore_id {
                kms::check_restore(id, &receipt)?;
            }
            if receipt["done"] == true {
                ensure!(
                    receipt["metadata"]["state"] == "SUCCEEDED",
                    "Operation {name} did not succeed"
                );
                return Ok(receipt);
            }
        }
        bail!(
            "Admin V5 operation {name} is pending. Check its status before submitting another request."
        )
    }

    // Only a typed resource NOT_FOUND permits a create. A proxy 404, a
    // missing API, or a denied lookup must never be treated as absence.
    async fn lookup(&self, path: &str) -> Result<Option<Value>> {
        let deadline = super::Instant::now() + super::REQUEST_TIMEOUT;
        let (parts, body) = self
            .send_signed_response(
                "GET",
                self.prepare_target(&format!("{PREFIX}{path}"), deadline)
                    .await?,
                "application/json",
                &[],
                Vec::new(),
                deadline,
            )
            .await?;
        let raw = Self::read_body(body, deadline).await?;
        if parts.status == http::StatusCode::NOT_FOUND
            && serde_json::from_slice::<Value>(&raw)
                .is_ok_and(|v| v["error"]["status"] == "NOT_FOUND")
        {
            return Ok(None);
        }
        if !parts.status.is_success() {
            return Err(Self::status_error(&parts, &raw));
        }
        Ok(Some(Self::parse_json_answer(&parts, &raw)?))
    }
    async fn read(&self, path: &str) -> Result<Value> {
        self.v5("GET", path, None).await
    }
    async fn post(&self, path: &str, body: Value) -> Result<Value> {
        self.v5("POST", path, Some(&body)).await
    }
    async fn patch(&self, path: &str, mask: &str, body: Value) -> Result<Value> {
        self.v5("PATCH", &query(path, "updateMask", mask), Some(&body))
            .await
    }
    async fn etag(&self, path: &str) -> Result<String> {
        Ok(text(&self.read(path).await?, "etag")?.to_owned())
    }
    async fn delete(&self, path: &str) -> Result<Value> {
        let etag = self.etag(path).await?;
        self.v5("DELETE", &query(path, "etag", &etag), None).await
    }
    async fn action(&self, path: &str, action: &str, mut body: Value) -> Result<Value> {
        body["etag"] = self.etag(path).await?.into();
        self.post(&format!("{path}:{action}"), body).await
    }
    async fn pages(&self, path: &str, field: &str) -> Result<Vec<Value>> {
        Ok(self.pages_with_size(path, field).await?.0)
    }
    async fn pages_with_size(&self, path: &str, field: &str) -> Result<(Vec<Value>, usize)> {
        let (mut page, size) = self.collection_with_size(path, field).await?;
        let rows = std::mem::take(
            page[field]
                .as_array_mut()
                .context("Missing Admin V5 collection")?,
        );
        Ok((rows, size))
    }
    async fn collection(&self, path: &str, field: &str) -> Result<Value> {
        Ok(self.collection_with_size(path, field).await?.0)
    }
    async fn collection_with_size(&self, path: &str, field: &str) -> Result<(Value, usize)> {
        let mut rows = Vec::new();
        let mut target = path.to_owned();
        let mut seen = HashSet::new();
        let mut remaining = MAX_BODY;
        let mut total_bytes = 0usize;
        let mut snapshot = None;
        loop {
            let (mut page, page_bytes) = self.v5_with_size("GET", &target, None).await?;
            if path == "pools?view=OPERATIONS" {
                let current = text(&page, "snapshotEtag")?;
                ensure!(
                    snapshot.get_or_insert_with(|| current.to_owned()) == current,
                    "Pool inventory changed during pagination. No write was sent."
                );
            }
            remaining = remaining
                .checked_sub(page_bytes)
                .context("Combined Admin V5 pages exceed the response limit")?;
            total_bytes += page_bytes;
            rows.append(
                page[field]
                    .as_array_mut()
                    .context("Missing collection on the Admin V5 page")?,
            );
            let Some(next) = page.get("nextPageToken") else {
                page[field] = Value::Array(rows);
                return Ok((page, total_bytes));
            };
            let token = next
                .as_str()
                .context("Invalid Admin V5 continuation token")?;
            if token.is_empty() {
                page[field] = Value::Array(rows);
                return Ok((page, total_bytes));
            }
            ensure!(
                seen.len() < 1024 && seen.insert(token.to_owned()),
                "Repeated or excessive Admin V5 pagination"
            );
            target = query(path, "pageToken", token);
        }
    }
    pub(super) async fn v5_tool(
        &self,
        method: &str,
        path: &str,
        content_type: &str,
        headers: &[(&str, &str)],
        payload: Vec<u8>,
    ) -> Result<Value> {
        let tail = path.strip_prefix("tool:").context("Unknown admin tool")?;
        let (route, query) = tail.split_once('?').unwrap_or((tail, ""));
        let body = if payload.is_empty() {
            json!({})
        } else if content_type == "application/json" {
            serde_json::from_slice(&payload)?
        } else {
            Value::String(String::from_utf8(payload).context("Expected a text request")?)
        };
        let revision = headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case("if-match"))
            .map(|(_, v)| *v);
        let tool = Tool {
            method,
            route,
            query,
            body,
            revision,
        };
        match route.split('/').next().unwrap_or("") {
            "config"
            | "get-config-kv"
            | "del-config-kv"
            | "help-config-kv"
            | "list-config-history-kv"
            | "clear-config-history-kv"
            | "restore-config-history-kv" => self.config(&tool).await,
            "account"
            | "is-admin"
            | "user"
            | "list-users"
            | "user-info"
            | "add-user"
            | "remove-user"
            | "set-user-status"
            | "set-user-secret-key"
            | "groups"
            | "group"
            | "set-group-status"
            | "update-group-members"
            | "set-user-or-group-policy"
            | "list-canned-policies"
            | "info-canned-policy"
            | "add-canned-policy"
            | "remove-canned-policy"
            | "add-service-account"
            | "list-service-accounts"
            | "delete-service-account"
            | "info-service-account"
            | "update-service-account"
            | "info-access-key"
            | "list-access-keys-bulk"
            | "temporary-account-info"
            | "idp"
            | "idp-config"
            | "oidc"
            | "revoke-tokens" => self.iam(&tool).await,
            "quota"
            | "quota-check"
            | "quota-stats"
            | "quota-migration"
            | "bucket-etag"
            | "bucket-durability"
            | "usage"
            | "integrity"
            | "buckets"
            | "on-demand-migration"
            | "recover-orphaned-bucket"
            | "object-zip-downloads" => self.bucket_tool(&tool).await,
            "site-replication" => self.sites(&tool).await,
            "set-remote-target" | "remove-remote-target" | "list-remote-targets" => {
                self.replication_target(&tool).await
            }
            "kms" => self.kms(&tool).await,
            "plugins" | "extensions" | "plugin-delegations" | "target" | "audit"
            | "module-switches" => self.plugins(&tool).await,
            _ => self.cluster(&tool).await,
        }
    }
}
