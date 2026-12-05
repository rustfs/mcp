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

//! The guard every tool call passes through before the tool runs: it keeps
//! `--read-only` servers read-only and keeps tool calls inside the buckets
//! `--allowed-buckets` names.

use rmcp::model::{CallToolRequestParams, ErrorData, Tool};
use serde_json::Value;

/// The top-level request fields of this crate's tools that name a bucket. A
/// tool call may carry several of them (a copy names a source and a
/// destination), and every one it carries must be allowed.
pub(super) const BUCKET_ARGUMENT_FIELDS: [&str; 4] = [
    "bucket_name",
    "source_bucket",
    "destination_bucket",
    "target_bucket",
];

/// Admin tools that only read but whose names carry no read verb prefix:
/// the observability tools, the quota stats, and the temporary account info.
const NAMED_ADMIN_READ_TOOLS: [&str; 8] = [
    "admin_server_info",
    "admin_storage_info",
    "admin_cluster_usage",
    "admin_runtime_capabilities",
    "admin_bucket_usage",
    "admin_bucket_quota_stats",
    "admin_account_info",
    "admin_temporary_account_info",
];

/// Whether a tool only reads from the storage. The listing, reading, and
/// S3 Select tools do; everything that writes, deletes, restores, or hands
/// out a credential-bearing URL does not.
///
/// `get_object` is included here so `mode: "read"` (the default) works under
/// `--read-only`, while `check_request` blocks `mode: "download"` because it
/// writes to the local filesystem.
pub(super) fn is_read_only_tool(name: &str) -> bool {
    name.starts_with("list_")
        || name.starts_with("get_")
        || name.starts_with("head_")
        || name == "select_object_content"
        // An admin tool is a read when its name carries a read verb prefix
        // or it is one of the named reads above; every other admin tool
        // changes something. The list works in this direction so a new
        // admin write verb — update, remove, reset, restore, rotate — is
        // hidden under `--read-only` without having to be named here, and
        // a new admin read has to state that it only reads.
        || (name.starts_with("admin_")
            && (name.starts_with("admin_get_")
                || name.starts_with("admin_list_")
                || name.starts_with("admin_help_")
                || name.starts_with("admin_export_")
                || NAMED_ADMIN_READ_TOOLS.contains(&name)))
}

/// Whether a tool talks to the admin API. These tools are hidden and
/// refused until `--enable-admin` is set: they need admin-grade
/// credentials and are not S3 API calls.
pub(super) fn is_admin_tool(name: &str) -> bool {
    name.starts_with("admin_")
}

/// These tools issue credentials or set a user's or service account's
/// secret independently of the MCP bucket allowlist.
fn manages_credentials(name: &str) -> bool {
    matches!(
        name,
        "assume_role"
            | "admin_add_service_account"
            | "admin_add_user"
            | "admin_set_user_secret_key"
            | "admin_update_service_account"
    )
}

/// Name the JSON kind of a value that is not the string a bucket name
/// has to be.
fn kind_of(value: &Value) -> &'static str {
    match value {
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        _ => "null",
    }
}

/// What the server may do, from the `--read-only` and
/// `--allowed-buckets` options.
#[derive(Debug, Clone, Default)]
pub(crate) struct ToolGuard {
    read_only: bool,
    admin_enabled: bool,
    allowed_buckets: Option<Vec<String>>,
}

impl ToolGuard {
    pub(crate) fn new(read_only: bool, admin_enabled: bool, allowed_buckets: Vec<String>) -> Self {
        let mut normalized = Vec::new();
        for entry in allowed_buckets {
            let trimmed = entry.trim();
            if !trimmed.is_empty() && !normalized.iter().any(|existing| existing == trimmed) {
                normalized.push(trimmed.to_string());
            }
        }
        let allowed_buckets = if normalized.is_empty() {
            None
        } else {
            Some(normalized)
        };
        Self {
            read_only,
            admin_enabled,
            allowed_buckets,
        }
    }

    /// Whether a registered tool should be advertised to MCP clients.
    pub(crate) fn is_tool_visible(&self, tool: &Tool) -> bool {
        if is_admin_tool(tool.name.as_ref()) && !self.admin_enabled {
            return false;
        }
        if self.allowed_buckets.is_some() && manages_credentials(tool.name.as_ref()) {
            return false;
        }
        !self.read_only || is_read_only_tool(tool.name.as_ref())
    }

    /// Whether a bucket name is permitted under `--allowed-buckets`.
    pub(crate) fn is_bucket_allowed(&self, bucket: &str) -> bool {
        match &self.allowed_buckets {
            None => true,
            Some(allowed) => allowed.iter().any(|name| name == bucket),
        }
    }

    /// The configured bucket allowlist, if any.
    pub(crate) fn allowed_buckets(&self) -> Option<&[String]> {
        self.allowed_buckets.as_deref()
    }

    /// Refuse a tool call that would leave the read-only tools, manage
    /// credentials on an allowlisted server, or name a bucket outside the
    /// allowlist. The error reaches the MCP client as the tool call's
    /// failure, so the model can adjust its next call.
    pub(crate) fn check_request(&self, request: &CallToolRequestParams) -> Result<(), ErrorData> {
        if is_admin_tool(&request.name) && !self.admin_enabled {
            return Err(ErrorData::invalid_params(
                "The admin API tools are disabled on this server: start it with \
                 --enable-admin (they need admin-grade credentials) to serve them.",
                None,
            ));
        }

        if self.read_only {
            if !is_read_only_tool(&request.name) {
                return Err(ErrorData::invalid_params(
                    format!(
                        "The server runs in read-only mode (--read-only): the '{}' tool changes \
                         the storage and is disabled. Only the listing and reading tools are \
                         served: list_*, get_*, head_*, select_object_content, and the admin_* \
                         reads when --enable-admin is set.",
                        request.name
                    ),
                    None,
                ));
            }

            if request.name == "get_object"
                && let Some(mode) = request.arguments.as_ref().and_then(|args| args.get("mode"))
                && mode.as_str() != Some("read")
            {
                return Err(ErrorData::invalid_params(
                    "The server runs in read-only mode (--read-only): 'get_object' in 'download' \
                     mode writes to the local filesystem and is disabled. Omit 'mode' or set \
                     'mode' to 'read' to read object content in memory.",
                    None,
                ));
            }

            // admin_export_iam is a read of the IAM state, but it writes the
            // export archive to a local path and the archive carries every
            // user's secret key: like `get_object` in download mode, it is
            // blocked under --read-only even though the tool reads.
            if request.name == "admin_export_iam" {
                return Err(ErrorData::invalid_params(
                    "The server runs in read-only mode (--read-only): 'admin_export_iam' \
                     writes the IAM export archive to the local filesystem, and the archive \
                     carries every user's secret key, so it is disabled.",
                    None,
                ));
            }
        }

        if self.allowed_buckets.is_some() && manages_credentials(&request.name) {
            return Err(ErrorData::invalid_params(
                format!(
                    "The '{}' tool is disabled while --allowed-buckets is set: the credentials it \
                     issues or sets would be usable independently of the bucket allowlist.",
                    request.name
                ),
                None,
            ));
        }

        if let (Some(allowed), Some(arguments)) =
            (&self.allowed_buckets, request.arguments.as_ref())
        {
            for field in BUCKET_ARGUMENT_FIELDS {
                let Some(bucket) = arguments.get(field) else {
                    continue;
                };
                // A bucket name is a string. Anything but a string (or a
                // null, which the tools read as an omitted argument) is
                // refused here rather than left to the tool: the guard only
                // lets a call through whose buckets it has read.
                let Value::String(bucket) = bucket else {
                    if bucket.is_null() {
                        continue;
                    }
                    return Err(ErrorData::invalid_params(
                        format!(
                            "The '{field}' argument must be a bucket name (a string), not {}.",
                            kind_of(bucket)
                        ),
                        None,
                    ));
                };
                self.ensure_bucket_allowed(allowed, bucket)?;
            }

            // `put_bucket_replication` also names destination buckets inside
            // `rules[].destination.bucket` (either a bucket name or an S3 ARN).
            if request.name == "put_bucket_replication"
                && let Some(Value::Array(rules)) = arguments.get("rules")
            {
                for rule in rules {
                    let Some(destination) = rule.get("destination") else {
                        continue;
                    };
                    let Some(destination_bucket) = destination.get("bucket") else {
                        continue;
                    };
                    let destination_bucket = match destination_bucket {
                        Value::String(bucket) => bucket,
                        Value::Null => continue,
                        other => {
                            return Err(ErrorData::invalid_params(
                                format!(
                                    "The 'rules[].destination.bucket' argument must be a bucket \
                                     name or an S3 bucket ARN (a string), not {}.",
                                    kind_of(other)
                                ),
                                None,
                            ));
                        }
                    };
                    let bucket_name = destination_bucket
                        .strip_prefix("arn:aws:s3:::")
                        .unwrap_or(destination_bucket);
                    if !allowed
                        .iter()
                        .any(|name| name == bucket_name || name == destination_bucket)
                    {
                        return Err(Self::disallowed_bucket_error(allowed, destination_bucket));
                    }
                }
            }
        }

        Ok(())
    }

    fn ensure_bucket_allowed(&self, allowed: &[String], bucket: &str) -> Result<(), ErrorData> {
        if !allowed.iter().any(|name| name == bucket) {
            return Err(Self::disallowed_bucket_error(allowed, bucket));
        }
        Ok(())
    }

    fn disallowed_bucket_error(allowed: &[String], bucket: &str) -> ErrorData {
        ErrorData::invalid_params(
            format!(
                "The bucket '{bucket}' is not allowed on this server \
                 (--allowed-buckets): only {} may be touched.",
                allowed.join(", ")
            ),
            None,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::RustfsMcpServer;
    use serde_json::json;

    fn request(
        name: &str,
        arguments: Option<serde_json::Map<String, Value>>,
    ) -> CallToolRequestParams {
        // The struct is non-exhaustive, so the tests build it from JSON.
        serde_json::from_value(json!({
            "name": name,
            "arguments": arguments,
        }))
        .expect("a tool call of this shape parses")
    }

    fn arguments(fields: &[(&str, &str)]) -> serde_json::Map<String, Value> {
        let mut map = serde_json::Map::new();
        for (field, bucket) in fields {
            map.insert((*field).to_string(), json!(bucket));
        }
        map
    }

    #[test]
    fn test_read_only_guard_keeps_the_listing_and_reading_tools() {
        let guard = ToolGuard::new(true, false, Vec::new());

        for tool in [
            "list_buckets",
            "list_objects",
            "get_object",
            "head_object",
            "get_bucket_policy",
            "select_object_content",
        ] {
            assert!(guard.check_request(&request(tool, None)).is_ok(), "{tool}");
        }

        // get_object is allowed in read mode, but download writes locally and is blocked.
        assert!(
            guard
                .check_request(&request("get_object", Some(arguments(&[("mode", "read")]))))
                .is_ok()
        );
        let download_err = guard
            .check_request(&request(
                "get_object",
                Some(arguments(&[("mode", "download")])),
            ))
            .unwrap_err()
            .message;
        assert!(download_err.contains("download"), "{download_err}");
        assert!(download_err.contains("read-only mode"), "{download_err}");

        // admin_export_iam reads the IAM state but writes it to a local file,
        // so a read-only server refuses it like get_object in download mode.
        // The admin gate runs first, so this guard serves the admin tools.
        let admin_read_only = ToolGuard::new(true, true, Vec::new());
        let export_err = admin_read_only
            .check_request(&request("admin_export_iam", None))
            .unwrap_err()
            .message;
        assert!(export_err.contains("admin_export_iam"), "{export_err}");
        assert!(export_err.contains("read-only mode"), "{export_err}");

        for tool in [
            "upload_file",
            "delete_object",
            "put_bucket_tagging",
            "presigned_url",
            "create_bucket",
            "restore_object",
        ] {
            let error = guard
                .check_request(&request(tool, None))
                .unwrap_err()
                .message;
            assert!(error.contains("read-only mode"), "{tool}: {error}");
            assert!(error.contains(&format!("'{tool}'")), "{tool}: {error}");
        }
    }

    #[test]
    fn test_read_only_guard_matches_registered_tool_annotations() {
        let guard = ToolGuard::new(true, true, Vec::new());
        let router = RustfsMcpServer::tool_router();

        for tool in router.list_all() {
            let is_annotated_read_only = tool
                .annotations
                .as_ref()
                .and_then(|a| a.read_only_hint)
                .unwrap_or(false);
            let name = tool.name.as_ref();

            // The admin tools are a separate gate: a dedicated test below
            // covers the disabled case, so this one runs with admin on and
            // checks the tools against their own annotations.
            if is_annotated_read_only {
                assert!(
                    guard.is_tool_visible(&tool),
                    "read-only tool '{name}' must remain visible under --read-only"
                );
                // admin_export_iam stays visible but its call is refused: it
                // writes the archive to the local filesystem (see above).
                let refused_on_call = name == "admin_export_iam";
                assert_eq!(
                    guard.check_request(&request(name, None)).is_ok(),
                    !refused_on_call,
                    "read-only tool '{name}' must be allowed under --read-only unless it \
                     writes locally"
                );
            } else if name == "get_object" {
                assert!(guard.is_tool_visible(&tool));
                assert!(guard.check_request(&request(name, None)).is_ok());
            } else {
                assert!(
                    !guard.is_tool_visible(&tool),
                    "mutating tool '{name}' must be hidden under --read-only"
                );
                assert!(
                    guard.check_request(&request(name, None)).is_err(),
                    "mutating tool '{name}' must be refused under --read-only"
                );
            }
        }
    }

    #[test]
    fn test_admin_tools_are_gated_by_enable_admin() {
        let router = RustfsMcpServer::tool_router();
        let admin_names: Vec<String> = router
            .list_all()
            .iter()
            .map(|tool| tool.name.to_string())
            .filter(|name| is_admin_tool(name))
            .collect();
        assert!(
            !admin_names.is_empty(),
            "the admin tools are registered: {admin_names:?}"
        );

        // Disabled (the default): not advertised, refused on call.
        let disabled = ToolGuard::new(false, false, Vec::new());
        for name in &admin_names {
            let tool = router.get(name).unwrap();
            assert!(
                !disabled.is_tool_visible(tool),
                "admin tool '{name}' must be hidden while --enable-admin is off"
            );
            let error = disabled
                .check_request(&request(name, None))
                .unwrap_err()
                .message;
            assert!(error.contains("--enable-admin"), "{name}: {error}");
        }

        // Enabled: the read-only admin tools are served, and the bucket
        // allowlist still applies to the ones naming a bucket.
        let enabled = ToolGuard::new(false, true, Vec::new());
        for name in &admin_names {
            let tool = router.get(name).unwrap();
            assert!(enabled.is_tool_visible(tool), "{name}");
            assert!(
                enabled.check_request(&request(name, None)).is_ok(),
                "{name}"
            );
        }

        let restricted = ToolGuard::new(false, true, vec!["prod-data".to_string()]);
        let error = restricted
            .check_request(&request(
                "admin_bucket_usage",
                Some(arguments(&[("bucket_name", "other")])),
            ))
            .unwrap_err()
            .message;
        assert!(
            error.contains("The bucket 'other' is not allowed"),
            "{error}"
        );
    }

    /// The admin tools that change something. Every other tool under the
    /// `admin_` prefix counts as a read for `--read-only`, so a tool that
    /// changes something has to be named here — or start with `add_`,
    /// `delete_`, or `set_`, which the guard reads as a change too.
    const CHANGING_ADMIN_TOOLS: [&str; 16] = [
        "admin_add_user",
        "admin_delete_user",
        "admin_set_user_policy",
        "admin_add_policy",
        "admin_delete_policy",
        "admin_add_service_account",
        "admin_delete_service_account",
        "admin_set_bucket_quota",
        "admin_delete_bucket_quota",
        "admin_set_user_status",
        "admin_set_user_secret_key",
        "admin_update_service_account",
        "admin_remove_group",
        "admin_update_group_members",
        "admin_set_group_status",
        "admin_import_iam",
    ];

    /// Every admin tool is either a read or a change, and the guard, the
    /// tool's own annotation, and the list above agree on which. A tool
    /// added without landing in that list fails here until it is classified.
    #[test]
    fn test_admin_tools_split_into_reads_and_changes() {
        let router = RustfsMcpServer::tool_router();
        let admin_tools: Vec<Tool> = router
            .list_all()
            .into_iter()
            .filter(|tool| is_admin_tool(tool.name.as_ref()))
            .collect();

        for tool in &admin_tools {
            let name = tool.name.as_ref();
            let annotated_read_only = tool
                .annotations
                .as_ref()
                .and_then(|a| a.read_only_hint)
                .unwrap_or(false);
            let listed_as_change = CHANGING_ADMIN_TOOLS.contains(&name);
            assert_eq!(
                is_read_only_tool(name),
                !listed_as_change,
                "admin tool '{name}': the guard and CHANGING_ADMIN_TOOLS disagree"
            );
            assert_eq!(
                is_read_only_tool(name),
                annotated_read_only,
                "admin tool '{name}': the guard and its own annotation disagree"
            );
        }

        let registered: Vec<&str> = admin_tools.iter().map(|tool| tool.name.as_ref()).collect();
        for name in CHANGING_ADMIN_TOOLS {
            assert!(
                registered.contains(&name),
                "CHANGING_ADMIN_TOOLS names '{name}', which is not registered"
            );
        }
        // Reads and changes together: the admin surface of this release.
        assert_eq!(admin_tools.len(), 40);
        assert_eq!(CHANGING_ADMIN_TOOLS.len(), 16);
    }

    /// Credential issuance and user secret changes are unavailable under
    /// the bucket allowlist.
    #[test]
    fn test_bucket_allowlist_refuses_credential_management_tools() {
        let router = RustfsMcpServer::tool_router();
        let guard = ToolGuard::new(false, true, vec!["prod-data".to_string()]);
        for name in [
            "assume_role",
            "admin_add_service_account",
            "admin_add_user",
            "admin_set_user_secret_key",
            "admin_update_service_account",
        ] {
            let error = guard
                .check_request(&request(name, None))
                .unwrap_err()
                .message;
            assert!(
                error.contains(&format!(
                    "The '{name}' tool is disabled while --allowed-buckets"
                )),
                "{error}"
            );
            assert!(!guard.is_tool_visible(router.get(name).unwrap()), "{name}");

            // With no allowlist configured the tool is served as before.
            assert!(
                ToolGuard::new(false, true, Vec::new())
                    .check_request(&request(name, None))
                    .is_ok()
            );
        }
        // With the admin tools off, the admin one stays behind its own gate.
        assert!(
            !ToolGuard::new(false, false, vec!["prod-data".to_string()])
                .is_tool_visible(router.get("admin_add_service_account").unwrap())
        );

        // The refusal names the tool before the bucket fields are read.
        let error = guard
            .check_request(&request(
                "assume_role",
                Some(arguments(&[("bucket_name", "other")])),
            ))
            .unwrap_err()
            .message;
        assert!(error.contains("credentials"), "{error}");
    }

    /// A bucket argument that is not a string is refused rather than
    /// skipped: the guard lets a call through only whose buckets it read.
    #[test]
    fn test_bucket_allowlist_refuses_bucket_arguments_that_are_not_strings() {
        let guard = ToolGuard::new(false, false, vec!["prod-data".to_string()]);

        for (value, kind) in [
            (json!(["prod-data", "other"]), "an array"),
            (json!({"name": "other"}), "an object"),
            (json!(42), "a number"),
            (json!(true), "a boolean"),
        ] {
            let mut call = serde_json::Map::new();
            call.insert("bucket_name".to_string(), value);
            let error = guard
                .check_request(&request("delete_bucket", Some(call)))
                .unwrap_err()
                .message;
            assert!(
                error.contains(&format!(
                    "The 'bucket_name' argument must be a bucket name (a string), not {kind}."
                )),
                "{error}"
            );
        }

        // A null is an omitted argument: the tool reports the missing field.
        let mut call = serde_json::Map::new();
        call.insert("bucket_name".to_string(), Value::Null);
        call.insert("source_bucket".to_string(), json!("prod-data"));
        assert!(
            guard
                .check_request(&request("copy_object", Some(call)))
                .is_ok()
        );

        // The nested replication destination is held to the same rule.
        let replication: serde_json::Map<String, Value> = serde_json::from_value(json!({
            "bucket_name": "prod-data",
            "role": "arn:aws:iam::123456789012:role/repl",
            "rules": [
                {
                    "status": "enabled",
                    "destination": { "bucket": ["arn:aws:s3:::dr-assets"] }
                }
            ]
        }))
        .unwrap();
        let error = guard
            .check_request(&request("put_bucket_replication", Some(replication)))
            .unwrap_err()
            .message;
        assert!(
            error.contains(
                "The 'rules[].destination.bucket' argument must be a bucket name or an S3 \
                 bucket ARN (a string), not an array."
            ),
            "{error}"
        );

        // Without an allowlist the guard does not read bucket arguments.
        let mut call = serde_json::Map::new();
        call.insert("bucket_name".to_string(), json!([1]));
        assert!(
            ToolGuard::new(false, false, Vec::new())
                .check_request(&request("delete_bucket", Some(call)))
                .is_ok()
        );
    }

    #[test]
    fn test_bucket_allowlist_checks_every_bucket_argument() {
        let guard = ToolGuard::new(
            false,
            false,
            vec![
                " prod-data ".to_string(),
                "".to_string(),
                "dr-assets".to_string(),
                "prod-data".to_string(),
            ],
        );

        // A call naming an allowed bucket goes through.
        assert!(
            guard
                .check_request(&request(
                    "put_bucket_tagging",
                    Some(arguments(&[("bucket_name", "prod-data")]))
                ))
                .is_ok()
        );

        // A copy naming two buckets is refused unless both are allowed.
        let error = guard
            .check_request(&request(
                "copy_object",
                Some(arguments(&[
                    ("source_bucket", "prod-data"),
                    ("destination_bucket", "other"),
                ])),
            ))
            .unwrap_err()
            .message;
        assert!(
            error.contains("The bucket 'other' is not allowed"),
            "{error}"
        );
        assert!(error.contains("prod-data, dr-assets"), "{error}");

        assert!(
            guard
                .check_request(&request(
                    "copy_object",
                    Some(arguments(&[
                        ("source_bucket", "prod-data"),
                        ("destination_bucket", "dr-assets")
                    ],))
                ))
                .is_ok()
        );

        // Nested replication destination buckets (both plain name and S3 ARN) are checked too.
        let replication_allowed: serde_json::Map<String, Value> = serde_json::from_value(json!({
            "bucket_name": "prod-data",
            "role": "arn:aws:iam::123456789012:role/repl",
            "rules": [
                {
                    "status": "enabled",
                    "destination": { "bucket": "arn:aws:s3:::dr-assets" }
                }
            ]
        }))
        .unwrap();
        assert!(
            guard
                .check_request(&request(
                    "put_bucket_replication",
                    Some(replication_allowed)
                ))
                .is_ok()
        );

        let replication_denied: serde_json::Map<String, Value> = serde_json::from_value(json!({
            "bucket_name": "prod-data",
            "role": "arn:aws:iam::123456789012:role/repl",
            "rules": [
                {
                    "status": "enabled",
                    "destination": { "bucket": "arn:aws:s3:::rogue-bucket" }
                }
            ]
        }))
        .unwrap();
        let repl_err = guard
            .check_request(&request("put_bucket_replication", Some(replication_denied)))
            .unwrap_err()
            .message;
        assert!(
            repl_err.contains("The bucket 'arn:aws:s3:::rogue-bucket' is not allowed"),
            "{repl_err}"
        );

        // A call without bucket arguments is not the guard's business.
        assert!(guard.check_request(&request("list_buckets", None)).is_ok());

        // An empty or whitespace-only allowlist allows everything.
        let guard = ToolGuard::new(false, false, vec!["  ".to_string()]);
        assert!(guard.allowed_buckets().is_none());
        assert!(
            guard
                .check_request(&request(
                    "delete_bucket",
                    Some(arguments(&[("bucket_name", "anything")]))
                ))
                .is_ok()
        );
    }

    #[test]
    fn test_bucket_argument_fields_cover_every_tool_schema() {
        const NON_BUCKET_NAME_FIELDS: [&str; 4] = [
            "bucket_key_enabled",
            "bucket_region",
            "max_buckets",
            "restrict_public_buckets",
        ];

        let router = RustfsMcpServer::tool_router();
        for tool in router.list_all() {
            let Some(properties) = tool
                .input_schema
                .get("properties")
                .and_then(Value::as_object)
            else {
                continue;
            };
            for field in properties.keys() {
                if field.contains("bucket") && !NON_BUCKET_NAME_FIELDS.contains(&field.as_str()) {
                    assert!(
                        BUCKET_ARGUMENT_FIELDS.contains(&field.as_str()),
                        "tool '{}' defines bucket field '{}' missing from BUCKET_ARGUMENT_FIELDS",
                        tool.name,
                        field
                    );
                }
            }
        }
    }
}
