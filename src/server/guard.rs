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
//! `--read-only` servers read-only, keeps tool calls inside the buckets
//! `--allowed-buckets` names, and keeps the tools `--denied-tools` names out
//! of the tool list and away from the calls.

use rmcp::model::{CallToolRequestParams, ErrorData, Tool};
use serde_json::Value;

/// The top-level request fields of this crate's tools that name a bucket. A
/// tool call may carry several of them (a copy names a source and a
/// destination), and every one it carries must be allowed. The
/// `vector_bucket_*` fields name vector buckets, which are a namespace of
/// their own: the whole S3 Vectors group is hidden and refused under
/// `--allowed-buckets` before these fields are read.
pub(super) const BUCKET_ARGUMENT_FIELDS: [&str; 9] = [
    "bucket_name",
    "confirm_bucket",
    "source_bucket",
    "destination_bucket",
    "target_bucket",
    "output_bucket",
    "warehouse",
    "vector_bucket_name",
    "vector_bucket_arn",
];

/// Admin tools that only read but whose names carry no read verb prefix.
const NAMED_ADMIN_READ_TOOLS: [&str; 87] = [
    "admin_server_info",
    "admin_storage_info",
    "admin_cluster_usage",
    "admin_runtime_capabilities",
    "admin_bucket_usage",
    "admin_bucket_quota_stats",
    "admin_quota_check",
    "admin_account_info",
    "admin_is_admin",
    "admin_evaluate_account_permissions",
    "admin_kms_status",
    "admin_kms_get_config",
    "admin_kms_service_status",
    "admin_kms_describe_key",
    "admin_kms_key_status",
    "admin_kms_rekey_status",
    "admin_kms_backup_status",
    "admin_tier_stats",
    "admin_tier_deletion_check",
    "admin_replication_metrics",
    "admin_replication_diff",
    "admin_replication_mrf",
    "admin_site_replication_info",
    "admin_site_replication_status",
    "admin_site_replication_metainfo",
    "admin_site_replication_repair_status",
    "admin_site_replication_remove_capabilities",
    "admin_bucket_durability",
    "admin_on_demand_migration_status",
    "admin_on_demand_backfill_status",
    "admin_integrity_readiness",
    "admin_integrity_inventory",
    "admin_integrity_job_status",
    "admin_temporary_account_info",
    "admin_background_heal_status",
    "admin_heal_mrf",
    "admin_heal_mrf_responsibilities",
    "admin_heal_mrf_cluster_responsibilities",
    "admin_heal_mrf_cluster_responsibility_detail",
    "admin_heal_replacement_recovery_status",
    "admin_rebalance_status",
    "admin_pools_list",
    "admin_pools_status",
    "admin_pools_decommission_status",
    "admin_pools_maintenance_status",
    "admin_version_check",
    "admin_top_locks",
    "admin_obd_info",
    "admin_realtime_metrics",
    "admin_trace",
    "admin_scanner_status",
    "admin_scanner_usage_recovery_intent",
    "admin_ilm_expiry_status",
    "admin_ilm_transition_job_status",
    "admin_ilm_transition_reconcile_status",
    "admin_ilm_transition_state_reconcile_status",
    "admin_ilm_list_recovery_records",
    "admin_ilm_get_recovery_record",
    "admin_ilm_get_recovery_export",
    "admin_idp_ldap_list_access_keys",
    "admin_idp_ldap_list_policy_entities",
    "admin_query_plugin_delegation_runs",
    "admin_plugin_delegation_runs_history",
    "admin_plugin_delegation_runs_page",
    "admin_iceberg_get_config",
    "admin_iceberg_get_warehouse",
    "admin_iceberg_list_namespaces",
    "admin_iceberg_get_namespace",
    "admin_iceberg_list_tables",
    "admin_iceberg_get_table",
    "admin_iceberg_list_views",
    "admin_iceberg_get_view",
    "admin_iceberg_list_table_refs",
    "admin_iceberg_get_table_metadata_location",
    "admin_iceberg_get_table_maintenance_config",
    "admin_iceberg_get_table_diagnostics",
    "admin_iceberg_get_table_directory_status",
    "admin_iceberg_export_table_catalog",
    "admin_iceberg_get_external_catalog_bridge",
    "admin_iceberg_get_table_maintenance_job",
    "admin_iceberg_get_table_maintenance_scheduler",
    "admin_inspect_delete_residue",
    "admin_verify_kv_entry_read",
    "admin_search_object_versions",
    "admin_inspect_object_metadata",
    "admin_check_vector_keys",
    "admin_query_vectors_by_key",
];

/// Whether a tool only reads from the storage. The listing, reading, and
/// S3 Select tools do; everything that writes, deletes, restores, or hands
/// out a credential-bearing URL does not.
///
/// `get_object` is included here so `mode: "read"` (the default) works under
/// `--read-only`, while `check_request` blocks `mode: "download"` because it
/// writes to the local filesystem. `get_object_torrent` is not: it always
/// writes a local file and can replace one, so a read-only server refuses
/// the tool outright.
pub(super) fn is_read_only_tool(name: &str) -> bool {
    name.starts_with("list_")
        || (name.starts_with("get_") && name != "get_object_torrent")
        || name.starts_with("head_")
        || name == "select_object_content"
        // The bucket event listener only reads the live event stream the
        // server pushes at it; it writes nothing, and its collection is
        // bounded by the caller's duration and event cap.
        || name == "listen_bucket_notifications"
        // `query_vectors` is the one S3 Vectors read whose name carries no
        // read verb prefix; the other eight reads have list_/get_ names.
        || name == "query_vectors"
        // An admin tool is a read when its name carries a read verb prefix
        // or it is one of the named reads above; every other admin tool
        // changes something. The list works in this direction so a new
        // admin write verb — update, remove, reset, restore, rotate — is
        // hidden under `--read-only` without having to be named here, and
        // a new admin read has to state that it only reads. The remote tier
        // getter is an exception because its connectivity check writes a probe.
        || (name.starts_with("admin_")
            && ((name.starts_with("admin_get_") && name != "admin_get_tier")
                || name.starts_with("admin_list_")
                || name.starts_with("admin_help_")
                || NAMED_ADMIN_READ_TOOLS.contains(&name)))
}

/// Whether a tool talks to the admin API. These tools are hidden and
/// refused until `--enable-admin` is set: they need admin-grade
/// credentials and are not S3 API calls.
pub(super) fn is_admin_tool(name: &str) -> bool {
    name.starts_with("admin_")
}

/// These tools issue, set, or expose credentials that are usable
/// independently of the MCP bucket allowlist.
fn manages_credentials(name: &str) -> bool {
    matches!(
        name,
        "assume_role"
            | "assume_role_with_web_identity"
            | "admin_add_service_account"
            | "admin_idp_ldap_add_service_account"
            | "admin_add_user"
            | "admin_set_user_secret_key"
            | "admin_change_own_password"
            | "admin_reset_user_mfa"
            | "admin_update_service_account"
            | "admin_export_iam"
            | "admin_import_iam"
            | "admin_iceberg_get_table_credentials"
            | "admin_begin_mfa_challenge"
            | "admin_enroll_account_mfa"
            | "admin_activate_account_mfa"
            | "admin_disable_account_mfa"
            | "admin_regenerate_mfa_recovery_codes"
            | "admin_create_service_account"
            | "admin_issue_plugin_attempt"
            | "admin_register_site_admin_endpoint"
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

/// What the server may do, from the `--read-only`, `--allowed-buckets`, and
/// `--denied-tools` options.
#[derive(Debug, Clone, Default)]
pub(crate) struct ToolGuard {
    read_only: bool,
    admin_enabled: bool,
    allowed_buckets: Option<Vec<String>>,
    denied_tools: Vec<String>,
}

impl ToolGuard {
    pub(crate) fn new(
        read_only: bool,
        admin_enabled: bool,
        allowed_buckets: Vec<String>,
        denied_tools: Vec<String>,
    ) -> Self {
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
        let mut denied = Vec::new();
        for entry in denied_tools {
            let trimmed = entry.trim();
            if !trimmed.is_empty() && !denied.iter().any(|existing| existing == trimmed) {
                denied.push(trimmed.to_string());
            }
        }
        Self {
            read_only,
            admin_enabled,
            allowed_buckets,
            denied_tools: denied,
        }
    }

    /// Whether `--denied-tools` names this tool. Names that match no
    /// registered tool simply never come up here, so a misspelled entry is
    /// silently without effect.
    fn is_denied(&self, name: &str) -> bool {
        self.denied_tools.iter().any(|denied| denied == name)
    }

    fn bucket_allowlist_refusal(&self, name: &str) -> Option<&'static str> {
        self.allowed_buckets.as_ref()?;
        // Vector buckets are a namespace of their own, outside the S3
        // bucket allowlist: no vector tool can be scoped to it, so the
        // whole group hides and refuses whenever an allowlist is set.
        if matches!(
            name,
            "create_vector_bucket"
                | "get_vector_bucket"
                | "list_vector_buckets"
                | "delete_vector_bucket"
                | "get_vector_bucket_policy"
                | "put_vector_bucket_policy"
                | "delete_vector_bucket_policy"
                | "create_vector_index"
                | "get_vector_index"
                | "list_vector_indexes"
                | "delete_vector_index"
                | "put_vectors"
                | "get_vectors"
                | "list_vectors"
                | "delete_vectors"
                | "query_vectors"
                | "list_vector_resource_tags"
                | "tag_vector_resource"
                | "untag_vector_resource"
                | "admin_check_vector_keys"
                | "admin_query_vectors_by_key"
        ) {
            Some("vector buckets live outside the S3 bucket allowlist.")
        } else if matches!(
            name,
            "admin_site_replication_resync"
                | "admin_site_replication_repair"
                | "admin_site_replication_add"
                | "admin_site_replication_edit"
                | "admin_site_replication_remove"
                | "admin_site_replication_state_edit"
                | "admin_site_replication_rotate_service_account"
                | "admin_test_site_network"
        ) {
            Some("this whole-site operation cannot be restricted to allowed buckets.")
        } else if name == "admin_download_object_zip" {
            Some("the download token does not expose a bucket for allowlist validation.")
        } else if name == "admin_import_bucket_metadata" {
            Some("the archive can affect buckets outside the allowlist.")
        } else if name == "admin_validate_oidc_config" {
            Some("the outbound OIDC provider check cannot be restricted to allowed buckets.")
        } else if matches!(
            name,
            "admin_cluster_usage"
                | "admin_list_remote_targets"
                | "admin_site_replication_metainfo"
                | "admin_site_replication_status"
                | "admin_list_notification_subscriptions"
                | "admin_top_locks"
                | "admin_tier_deletion_check"
                | "admin_get_kms_key"
                | "admin_ilm_transition_job_status"
                | "admin_ilm_transition_reconcile_status"
                | "admin_ilm_list_recovery_records"
                | "admin_ilm_get_recovery_record"
                | "admin_ilm_get_recovery_export"
                | "admin_kms_rekey_status"
                | "admin_evaluate_account_permissions"
                | "admin_pools_list"
                | "admin_pools_status"
                | "admin_pools_decommission_status"
                | "admin_heal_mrf_responsibilities"
                | "admin_heal_mrf_cluster_responsibilities"
                | "admin_heal_mrf_cluster_responsibility_detail"
                | "admin_get_plugin_delegation"
                | "admin_query_plugin_delegation_runs"
                | "admin_plugin_delegation_runs_history"
                | "admin_plugin_delegation_runs_page"
                | "admin_list_table_buckets"
                | "admin_realtime_metrics"
                | "admin_trace"
                | "admin_get_account_usage"
                | "admin_get_oidc_runtime"
                | "admin_list_operations"
                | "admin_get_operation"
                | "admin_list_operation_results"
                | "admin_get_profiling_status"
                | "admin_get_server_license"
                | "admin_list_log_entries"
                | "admin_list_metric_samples"
                | "admin_get_top_locks"
                | "admin_get_pool"
                | "admin_get_upload"
                | "admin_get_artifact"
                | "admin_get_background_heal"
                | "admin_get_heal_job"
                | "admin_list_node_heal_responsibilities"
                | "admin_list_delete_residues"
                | "admin_get_delete_residue"
                | "admin_get_scanner_config"
                | "admin_get_scanner_progress"
                | "admin_get_config_section"
                | "admin_get_tier_mutation"
                | "admin_get_site_admin_endpoint"
                | "admin_get_site_replication_repair_status"
        ) {
            Some("the site-wide response can include metadata for buckets outside the allowlist.")
        } else if matches!(
            name,
            "admin_add_policy"
                | "admin_delete_policy"
                | "admin_set_user_policy"
                | "admin_delete_user"
                | "admin_set_user_status"
                | "admin_delete_service_account"
                | "admin_remove_group"
                | "admin_update_group_members"
                | "admin_set_group_status"
                | "admin_kms_create_key"
                | "admin_kms_generate_data_key"
                | "admin_kms_delete_key"
                | "admin_kms_cancel_key_deletion"
                | "admin_kms_enable_key"
                | "admin_kms_disable_key"
                | "admin_kms_rotate_key"
                | "admin_kms_tag_key"
                | "admin_kms_untag_key"
                | "admin_kms_update_key_description"
                | "admin_set_module_switches"
                | "admin_set_storage_units"
                | "admin_set_notification_target"
                | "admin_remove_notification_target"
                | "admin_set_audit_target"
                | "admin_remove_audit_target"
                | "admin_add_plugin_instance"
                | "admin_remove_plugin_instance"
                | "admin_add_tier"
                | "admin_remove_tier"
                | "admin_start_batch_job"
                | "admin_cancel_batch_job"
                | "admin_speedtest"
                | "admin_rebalance_start"
                | "admin_rebalance_stop"
                | "admin_pools_decommission_start"
                | "admin_pools_decommission_cancel"
                | "admin_pools_decommission_clear"
                | "admin_pools_reload"
                | "admin_pools_maintenance_enter"
                | "admin_pools_maintenance_exit"
                | "admin_pools_config_check"
                | "admin_pools_preflight"
                | "admin_heal_mrf_cluster_responsibility_action"
                | "admin_set_config"
                | "admin_set_config_kv"
                | "admin_delete_config_kv"
                | "admin_clear_config_history"
                | "admin_restore_config_history"
                | "admin_get_tier"
                | "admin_edit_tier"
                | "admin_tier_cleanup_retry"
                | "admin_tier_clear"
                | "admin_quota_migration"
                | "admin_publish_tls_certificate"
                | "admin_force_unlock"
                | "admin_scanner_reset_cycle_state"
                | "admin_scanner_reset_usage_state"
                | "admin_ilm_transition_job_cancel"
                | "admin_ilm_transition_reconcile"
                | "admin_ilm_action_recovery_record"
                | "admin_kms_configure"
                | "admin_kms_reconfigure"
                | "admin_kms_start"
                | "admin_kms_stop"
                | "admin_kms_reload"
                | "admin_kms_clear_cache"
                | "admin_kms_rekey_start"
                | "admin_kms_rekey_cancel"
                | "admin_kms_backup_create"
                | "admin_kms_restore_dry_run"
                | "admin_kms_restore"
                | "admin_kms_restore_abort"
                | "admin_put_oidc_config"
                | "admin_delete_oidc_config"
                | "admin_put_idp_config"
                | "admin_delete_idp_config"
                | "admin_revoke_tokens"
                | "admin_idp_ldap_policy_action"
                | "admin_attach_builtin_policy"
                | "admin_detach_builtin_policy"
                | "admin_create_plugin_delegation"
                | "admin_revoke_plugin_delegation"
                | "admin_submit_plugin_delegation_job"
                | "admin_cancel_plugin_delegation_run"
                | "admin_replay_plugin_delegation_run"
                | "admin_set_user_access"
                | "admin_batch_delete_users"
                | "admin_batch_modify_group_members"
                | "admin_batch_replace_policy_bindings"
                | "admin_batch_delete_service_accounts"
                | "admin_cancel_operation"
                | "admin_freeze_node"
                | "admin_unfreeze_node"
                | "admin_restart_node"
                | "admin_stop_node"
                | "admin_create_profile"
                | "admin_stop_profile"
                | "admin_import_server_license"
                | "admin_create_diagnostic_report"
                | "admin_delete_upload"
                | "admin_cancel_heal_job"
                | "admin_refresh_heal_responsibility"
                | "admin_recheck_heal_responsibility"
                | "admin_accept_heal_unverified_risk"
                | "admin_discard_delete_residue"
                | "admin_update_scanner_config"
                | "admin_update_config_section"
                | "admin_reset_config_section"
                | "admin_update_configuration"
                | "admin_kms_update_config"
                | "admin_cancel_tier_mutation"
                | "admin_resume_bucket_provisioning"
                | "admin_repair_legacy_replica_metadata"
        ) {
            Some("this operation changes cluster-wide state outside the bucket allowlist.")
        } else if manages_credentials(name) {
            Some(
                "the credentials it issues, sets, or exposes can be used independently of the bucket allowlist.",
            )
        } else {
            None
        }
    }

    pub(super) fn unscoped_bucket_refusal(
        &self,
        name: &str,
        bucket_provided: bool,
    ) -> Option<String> {
        (!bucket_provided
            && self.allowed_buckets.is_some()
            && matches!(
                name,
                "admin_export_bucket_metadata"
                    | "admin_get_gateway_key_inventory"
                    | "admin_flush_object_data_cache"
                    | "admin_heal"
            ))
            .then(|| format!("The 'bucket_name' argument is required for '{name}' while --allowed-buckets is set."))
    }

    /// Whether a registered tool should be advertised to MCP clients. A
    /// denied tool is never advertised, whichever other options are set: the
    /// denial applies on top of the admin gate, the bucket allowlist, and
    /// read-only mode.
    pub(crate) fn is_tool_visible(&self, tool: &Tool) -> bool {
        if self.is_denied(tool.name.as_ref()) {
            return false;
        }
        if is_admin_tool(tool.name.as_ref()) && !self.admin_enabled {
            return false;
        }
        if self.bucket_allowlist_refusal(tool.name.as_ref()).is_some() {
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

    /// Refuse a tool call that names a denied tool, would leave the
    /// read-only tools, manage credentials on an allowlisted server, or name
    /// a bucket outside the allowlist. The error reaches the MCP client as
    /// the tool call's failure, so the model can adjust its next call.
    pub(crate) fn check_request(&self, request: &CallToolRequestParams) -> Result<(), ErrorData> {
        if self.is_denied(&request.name) {
            return Err(ErrorData::invalid_params(
                format!(
                    "The '{}' tool is denied on this server (--denied-tools): it is hidden from \
                     the tool list and every call to it is refused.",
                    request.name
                ),
                None,
            ));
        }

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
                         stored state, writes a local file, or issues access and is disabled. Only the listing and reading tools are \
                         served: list_*, get_*, head_*, select_object_content, query_vectors, and the admin_* \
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
        }

        if let Some(reason) = self.bucket_allowlist_refusal(&request.name) {
            return Err(ErrorData::invalid_params(
                format!(
                    "The '{}' tool is disabled while --allowed-buckets is set: {reason}",
                    request.name
                ),
                None,
            ));
        }

        let bucket_provided = request
            .arguments
            .as_ref()
            .and_then(|arguments| arguments.get("bucket_name"))
            .is_some_and(|bucket| !bucket.is_null());
        if let Some(reason) = self.unscoped_bucket_refusal(&request.name, bucket_provided) {
            return Err(ErrorData::invalid_params(reason, None));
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
        let mut call = json!({
            "name": name,
        });
        // rmcp 3.13 rejects an explicit null for `arguments`; an absent key is `None`.
        if let Some(arguments) = arguments {
            call["arguments"] = Value::Object(arguments);
        }
        serde_json::from_value(call).expect("a tool call of this shape parses")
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
        let guard = ToolGuard::new(true, false, Vec::new(), Vec::new());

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
        let guard = ToolGuard::new(true, true, Vec::new(), Vec::new());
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
                assert!(
                    guard.check_request(&request(name, None)).is_ok(),
                    "read-only tool '{name}' must be allowed under --read-only"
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
        let disabled = ToolGuard::new(false, false, Vec::new(), Vec::new());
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
        let enabled = ToolGuard::new(false, true, Vec::new(), Vec::new());
        for name in &admin_names {
            let tool = router.get(name).unwrap();
            assert!(enabled.is_tool_visible(tool), "{name}");
            assert!(
                enabled.check_request(&request(name, None)).is_ok(),
                "{name}"
            );
        }

        let restricted = ToolGuard::new(false, true, vec!["prod-data".to_string()], Vec::new());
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
    const CHANGING_ADMIN_TOOLS: [&str; 208] = [
        "admin_add_user",
        "admin_delete_user",
        "admin_set_user_policy",
        "admin_add_policy",
        "admin_delete_policy",
        "admin_add_service_account",
        "admin_delete_service_account",
        "admin_set_bucket_quota",
        "admin_delete_bucket_quota",
        "admin_quota_migration",
        "admin_set_user_status",
        "admin_set_user_secret_key",
        "admin_change_own_password",
        "admin_reset_user_mfa",
        "admin_update_service_account",
        "admin_remove_group",
        "admin_update_group_members",
        "admin_set_group_status",
        "admin_import_iam",
        "admin_export_iam",
        "admin_add_tier",
        "admin_get_tier",
        "admin_edit_tier",
        "admin_remove_tier",
        "admin_tier_cleanup_retry",
        "admin_tier_clear",
        "admin_set_remote_target",
        "admin_remove_remote_target",
        "admin_set_notification_target",
        "admin_remove_notification_target",
        "admin_set_audit_target",
        "admin_remove_audit_target",
        "admin_export_bucket_metadata",
        "admin_import_bucket_metadata",
        "admin_recover_orphaned_bucket",
        "admin_set_bucket_durability",
        "admin_delete_bucket_durability",
        "admin_set_bucket_etag",
        "admin_delete_bucket_etag",
        "admin_put_hourly_lifecycle",
        "admin_on_demand_migrate",
        "admin_on_demand_backfill",
        "admin_delete_on_demand_migration",
        "admin_integrity_job_create",
        "admin_integrity_job_control",
        "admin_site_replication_resync",
        "admin_site_replication_repair",
        "admin_site_replication_add",
        "admin_site_replication_edit",
        "admin_site_replication_remove",
        "admin_site_replication_state_edit",
        "admin_site_replication_rotate_service_account",
        "admin_kms_create_key",
        "admin_kms_generate_data_key",
        "admin_kms_delete_key",
        "admin_kms_cancel_key_deletion",
        "admin_kms_enable_key",
        "admin_kms_disable_key",
        "admin_kms_rotate_key",
        "admin_kms_tag_key",
        "admin_kms_untag_key",
        "admin_kms_update_key_description",
        "admin_kms_configure",
        "admin_kms_reconfigure",
        "admin_kms_start",
        "admin_kms_stop",
        "admin_kms_reload",
        "admin_kms_clear_cache",
        "admin_kms_rekey_start",
        "admin_kms_rekey_cancel",
        "admin_kms_backup_create",
        "admin_kms_restore_dry_run",
        "admin_kms_restore",
        "admin_kms_restore_abort",
        "admin_set_config_kv",
        "admin_delete_config_kv",
        "admin_clear_config_history",
        "admin_restore_config_history",
        "admin_set_config",
        "admin_heal",
        "admin_heal_mrf_cluster_responsibility_action",
        "admin_rebalance_start",
        "admin_rebalance_stop",
        "admin_pools_decommission_start",
        "admin_pools_decommission_cancel",
        "admin_pools_decommission_clear",
        "admin_pools_reload",
        "admin_pools_maintenance_enter",
        "admin_pools_maintenance_exit",
        "admin_pools_preflight",
        "admin_pools_config_check",
        "admin_start_batch_job",
        "admin_cancel_batch_job",
        "admin_set_module_switches",
        "admin_set_storage_units",
        "admin_add_plugin_instance",
        "admin_remove_plugin_instance",
        "admin_flush_object_data_cache",
        "admin_inspect_archive",
        "admin_inspect_object",
        "admin_publish_tls_certificate",
        "admin_force_unlock",
        "admin_speedtest",
        "admin_scanner_reset_cycle_state",
        "admin_scanner_reset_usage_state",
        "admin_ilm_transition_run",
        "admin_ilm_transition_job_cancel",
        "admin_ilm_transition_reconcile",
        "admin_ilm_transition_state_reconcile",
        "admin_ilm_action_recovery_record",
        "admin_put_oidc_config",
        "admin_delete_oidc_config",
        "admin_validate_oidc_config",
        "admin_put_idp_config",
        "admin_delete_idp_config",
        "admin_revoke_tokens",
        "admin_idp_ldap_add_service_account",
        "admin_idp_ldap_policy_action",
        "admin_attach_builtin_policy",
        "admin_detach_builtin_policy",
        "admin_create_plugin_delegation",
        "admin_revoke_plugin_delegation",
        "admin_submit_plugin_delegation_job",
        "admin_cancel_plugin_delegation_run",
        "admin_replay_plugin_delegation_run",
        "admin_create_object_zip_download",
        "admin_download_object_zip",
        "admin_iceberg_create_warehouse",
        "admin_iceberg_delete_warehouse",
        "admin_iceberg_create_namespace",
        "admin_iceberg_update_namespace_properties",
        "admin_iceberg_delete_namespace",
        "admin_iceberg_create_table",
        "admin_iceberg_commit_table",
        "admin_iceberg_delete_table",
        "admin_iceberg_rename_table",
        "admin_iceberg_register_table",
        "admin_iceberg_create_view",
        "admin_iceberg_delete_view",
        "admin_iceberg_put_table_ref",
        "admin_iceberg_delete_table_ref",
        "admin_iceberg_put_table_maintenance_config",
        "admin_iceberg_create_catalog_backup",
        "admin_iceberg_export_catalog_backup",
        "admin_iceberg_import_catalog_backup",
        "admin_iceberg_prepare_catalog_backup_object",
        "admin_iceberg_restore_catalog_backup",
        "admin_iceberg_backfill_warehouse_index",
        "admin_iceberg_recover_table_catalog",
        "admin_iceberg_rollback_table_catalog",
        "admin_iceberg_update_table_metadata_location",
        "admin_iceberg_put_external_catalog_bridge",
        "admin_iceberg_sync_external_catalog",
        "admin_iceberg_get_table_credentials",
        "admin_iceberg_run_table_maintenance",
        "admin_begin_mfa_challenge",
        "admin_enroll_account_mfa",
        "admin_activate_account_mfa",
        "admin_disable_account_mfa",
        "admin_regenerate_mfa_recovery_codes",
        "admin_set_user_access",
        "admin_batch_delete_users",
        "admin_batch_modify_group_members",
        "admin_batch_replace_policy_bindings",
        "admin_create_service_account",
        "admin_batch_delete_service_accounts",
        "admin_issue_plugin_attempt",
        "admin_cancel_operation",
        "admin_freeze_node",
        "admin_unfreeze_node",
        "admin_restart_node",
        "admin_stop_node",
        "admin_create_profile",
        "admin_stop_profile",
        "admin_import_server_license",
        "admin_create_diagnostic_report",
        "admin_delete_upload",
        "admin_cancel_heal_job",
        "admin_refresh_heal_responsibility",
        "admin_recheck_heal_responsibility",
        "admin_accept_heal_unverified_risk",
        "admin_discard_delete_residue",
        "admin_update_scanner_config",
        "admin_update_config_section",
        "admin_reset_config_section",
        "admin_update_configuration",
        "admin_kms_update_config",
        "admin_cancel_tier_mutation",
        "admin_register_site_admin_endpoint",
        "admin_test_site_network",
        "admin_provision_bucket",
        "admin_resume_bucket_provisioning",
        "admin_delete_bucket",
        "admin_update_bucket_settings",
        "admin_clear_bucket_setting",
        "admin_save_bucket_lifecycle_rule",
        "admin_remove_bucket_lifecycle_rule",
        "admin_save_bucket_notification_rule",
        "admin_remove_bucket_notification_rule",
        "admin_save_bucket_replication_rule",
        "admin_remove_bucket_replication_rule",
        "admin_create_integrity_job",
        "admin_modify_object_tags",
        "admin_create_object_deletion",
        "admin_create_object_transfer",
        "admin_repair_legacy_replica_metadata",
        "admin_repair_replica_metadata",
        "admin_repair_replica_tags",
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
        assert_eq!(admin_tools.len(), 376);
        assert_eq!(CHANGING_ADMIN_TOOLS.len(), 208);
    }

    /// `--denied-tools` hides and refuses exactly the tools it names, in an
    /// otherwise unrestricted read-write server.
    #[test]
    fn test_denied_tools_hide_and_refuse_exactly_the_named_tools() {
        let router = RustfsMcpServer::tool_router();
        let guard = ToolGuard::new(
            false,
            true,
            Vec::new(),
            vec![
                " delete_object ".to_string(),
                String::new(),
                "admin_delete_user".to_string(),
                "delete_object".to_string(),
            ],
        );

        // With admin on, no read-only mode, and no allowlist, every
        // registered tool is served except the ones the list names. The list
        // is normalized (whitespace, empty entries, duplicates) and the
        // names keep their case.
        for tool in router.list_all() {
            let name = tool.name.as_ref();
            let denied = name == "delete_object" || name == "admin_delete_user";
            assert_eq!(!guard.is_tool_visible(&tool), denied, "{name}");
        }

        for name in ["delete_object", "admin_delete_user"] {
            let error = guard
                .check_request(&request(name, None))
                .unwrap_err()
                .message;
            assert!(
                error.contains(&format!(
                    "The '{name}' tool is denied on this server (--denied-tools)"
                )),
                "{error}"
            );
        }

        // An unregistered or misspelled name is silently without effect:
        // every registered tool keeps working.
        let guard = ToolGuard::new(
            false,
            true,
            Vec::new(),
            vec!["nonexistent_tool".to_string(), "list_bucketss".to_string()],
        );
        for tool in router.list_all() {
            assert!(guard.is_tool_visible(&tool), "{}", tool.name);
        }
        assert!(guard.check_request(&request("list_buckets", None)).is_ok());

        // Case is kept too, so a differently-cased entry names nothing.
        let guard = ToolGuard::new(false, true, Vec::new(), vec!["Delete_Object".to_string()]);
        assert!(guard.is_tool_visible(router.get("delete_object").unwrap()));
        assert!(guard.check_request(&request("delete_object", None)).is_ok());
    }

    /// The denial applies on top of `--read-only`: either one that hits
    /// hides and refuses a tool, and the denial cannot un-hide what
    /// read-only hides.
    #[test]
    fn test_denied_tools_apply_on_top_of_read_only() {
        let router = RustfsMcpServer::tool_router();
        let guard = ToolGuard::new(true, true, Vec::new(), vec!["list_buckets".to_string()]);

        // A read tool the list names is hidden and refused as denied.
        assert!(!guard.is_tool_visible(router.get("list_buckets").unwrap()));
        let error = guard
            .check_request(&request("list_buckets", None))
            .unwrap_err()
            .message;
        assert!(error.contains("--denied-tools"), "{error}");

        // The mutating tools stay hidden and keep the read-only refusal.
        assert!(!guard.is_tool_visible(router.get("delete_object").unwrap()));
        let error = guard
            .check_request(&request("delete_object", None))
            .unwrap_err()
            .message;
        assert!(error.contains("read-only mode"), "{error}");

        // The read tools the list does not name are untouched.
        assert!(guard.is_tool_visible(router.get("list_objects").unwrap()));
        assert!(guard.check_request(&request("list_objects", None)).is_ok());
    }

    /// The denial changes neither the `--enable-admin` gate nor the bucket
    /// allowlist: the admin tools it does not name stay behind their gate,
    /// and the allowlist still applies next to the denial.
    #[test]
    fn test_denied_tools_leave_the_admin_gate_and_the_bucket_allowlist_intact() {
        let router = RustfsMcpServer::tool_router();

        // With the admin tools off, the listed admin tool is refused by the
        // denial, and an unlisted one by its own gate.
        let guard = ToolGuard::new(
            false,
            false,
            Vec::new(),
            vec!["admin_bucket_usage".to_string()],
        );
        let error = guard
            .check_request(&request("admin_bucket_usage", None))
            .unwrap_err()
            .message;
        assert!(error.contains("--denied-tools"), "{error}");
        let error = guard
            .check_request(&request("admin_server_info", None))
            .unwrap_err()
            .message;
        assert!(error.contains("--enable-admin"), "{error}");
        assert!(!guard.is_tool_visible(router.get("admin_server_info").unwrap()));

        // Under the allowlist, the bucket refusal and the credential rule
        // still apply beside the denial.
        let guard = ToolGuard::new(
            false,
            true,
            vec!["prod-data".to_string()],
            vec!["admin_delete_user".to_string()],
        );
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
        assert!(!guard.is_tool_visible(router.get("assume_role").unwrap()));
        let error = guard
            .check_request(&request("assume_role", None))
            .unwrap_err()
            .message;
        assert!(error.contains("--allowed-buckets"), "{error}");
    }

    #[test]
    fn test_bucket_allowlist_requires_scope_for_inventory_and_cache_flush() {
        let unrestricted = ToolGuard::new(false, true, Vec::new(), Vec::new());
        let restricted = ToolGuard::new(false, true, vec!["media".into()], Vec::new());
        for name in [
            "admin_get_gateway_key_inventory",
            "admin_flush_object_data_cache",
        ] {
            assert!(
                unrestricted.check_request(&request(name, None)).is_ok(),
                "{name}"
            );
            let null = serde_json::from_value(json!({"bucket_name":null})).unwrap();
            for args in [None, Some(null)] {
                let error = restricted
                    .check_request(&request(name, args))
                    .unwrap_err()
                    .message;
                assert!(
                    error.contains("bucket_name") && error.contains("--allowed-buckets"),
                    "{error}"
                );
            }
            for bucket in ["", "disallowed"] {
                assert!(
                    restricted
                        .check_request(&request(name, Some(arguments(&[("bucket_name", bucket)]))))
                        .is_err(),
                    "{name}: {bucket}"
                );
            }
            assert!(
                restricted
                    .check_request(&request(name, Some(arguments(&[("bucket_name", "media")]))))
                    .is_ok(),
                "{name}"
            );
        }
    }

    #[test]
    fn test_bucket_metadata_archives_respect_read_only_and_bucket_allowlist() {
        let router = RustfsMcpServer::tool_router();
        let export = router.get("admin_export_bucket_metadata").unwrap();
        let import = router.get("admin_import_bucket_metadata").unwrap();
        let readonly = ToolGuard::new(true, true, Vec::new(), Vec::new());
        assert!(!readonly.is_tool_visible(export));
        let export_args = arguments(&[("file_path", "archive.zip"), ("bucket_name", "prod-data")]);
        let error = readonly
            .check_request(&request(export.name.as_ref(), Some(export_args.clone())))
            .unwrap_err()
            .message;
        assert!(error.contains("--read-only"), "{error}");

        let restricted = ToolGuard::new(false, true, vec!["prod-data".into()], Vec::new());
        assert!(restricted.is_tool_visible(export));
        assert!(!restricted.is_tool_visible(import));
        assert!(
            restricted
                .check_request(&request(export.name.as_ref(), Some(export_args)))
                .is_ok()
        );
        for args in [
            None,
            Some(arguments(&[("file_path", "archive.zip")])),
            Some(
                serde_json::from_value(json!({"file_path":"archive.zip", "bucket_name":null}))
                    .unwrap(),
            ),
        ] {
            let error = restricted
                .check_request(&request(export.name.as_ref(), args))
                .unwrap_err()
                .message;
            assert!(
                error.contains("bucket_name") && error.contains("--allowed-buckets"),
                "{error}"
            );
        }
        let outside = arguments(&[
            ("file_path", "archive.zip"),
            ("bucket_name", "outside-scope"),
        ]);
        let error = restricted
            .check_request(&request(export.name.as_ref(), Some(outside)))
            .unwrap_err()
            .message;
        assert!(error.contains("outside-scope"), "{error}");

        let file = arguments(&[("file_path", "archive.zip")]);
        let error = restricted
            .check_request(&request(import.name.as_ref(), Some(file.clone())))
            .unwrap_err()
            .message;
        assert!(
            error.contains("--allowed-buckets") && error.contains("archive"),
            "{error}"
        );
        let unrestricted = ToolGuard::new(false, true, Vec::new(), Vec::new());
        for tool in [export, import] {
            assert!(unrestricted.is_tool_visible(tool));
            assert!(
                unrestricted
                    .check_request(&request(tool.name.as_ref(), Some(file.clone())))
                    .is_ok()
            );
        }
    }

    #[test]
    fn test_bucket_allowlist_hides_and_refuses_whole_site_recovery() {
        let router = RustfsMcpServer::tool_router();
        let allowed = ToolGuard::new(false, true, vec!["prod-data".into()], Vec::new());
        let unrestricted = ToolGuard::new(false, true, Vec::new(), Vec::new());
        for name in [
            "admin_site_replication_resync",
            "admin_site_replication_repair",
            "admin_site_replication_add",
            "admin_site_replication_edit",
            "admin_site_replication_remove",
            "admin_site_replication_state_edit",
            "admin_site_replication_rotate_service_account",
        ] {
            let tool = router.get(name).unwrap();
            let call = request(name, None);
            assert!(!allowed.is_tool_visible(tool), "{name}");
            let error = allowed.check_request(&call).unwrap_err().message;
            assert!(error.contains("--allowed-buckets"), "{error}");
            assert!(error.contains("whole-site"), "{error}");
            assert!(unrestricted.is_tool_visible(tool), "{name}");
            assert!(unrestricted.check_request(&call).is_ok(), "{name}");
        }
        for name in [
            "admin_site_replication_info",
            "admin_site_replication_repair_status",
            "admin_site_replication_remove_capabilities",
        ] {
            assert!(allowed.is_tool_visible(router.get(name).unwrap()), "{name}");
            assert!(
                allowed.check_request(&request(name, None)).is_ok(),
                "{name}"
            );
        }
    }

    #[test]
    fn test_bucket_allowlist_hides_global_metadata_and_mutations() {
        let router = RustfsMcpServer::tool_router();
        let restricted = ToolGuard::new(false, true, vec!["prod-data".into()], Vec::new());
        let unrestricted = ToolGuard::new(false, true, Vec::new(), Vec::new());
        for name in [
            "admin_site_replication_status",
            "admin_site_replication_metainfo",
            "admin_kms_rekey_status",
            "admin_evaluate_account_permissions",
            "admin_pools_list",
            "admin_pools_status",
            "admin_pools_decommission_status",
            "admin_heal_mrf_cluster_responsibilities",
            "admin_heal_mrf_cluster_responsibility_detail",
            "admin_get_plugin_delegation",
            "admin_query_plugin_delegation_runs",
            "admin_plugin_delegation_runs_history",
            "admin_plugin_delegation_runs_page",
            "admin_rebalance_start",
            "admin_rebalance_stop",
            "admin_pools_decommission_start",
            "admin_pools_decommission_cancel",
            "admin_pools_decommission_clear",
            "admin_pools_reload",
            "admin_pools_maintenance_enter",
            "admin_pools_maintenance_exit",
            "admin_pools_config_check",
            "admin_pools_preflight",
            "admin_heal_mrf_cluster_responsibility_action",
            "admin_set_config",
            "admin_set_config_kv",
            "admin_delete_config_kv",
            "admin_clear_config_history",
            "admin_restore_config_history",
            "admin_scanner_reset_cycle_state",
            "admin_scanner_reset_usage_state",
            "admin_ilm_transition_job_cancel",
            "admin_ilm_transition_reconcile",
            "admin_ilm_action_recovery_record",
            "admin_ilm_transition_job_status",
            "admin_ilm_transition_reconcile_status",
            "admin_ilm_list_recovery_records",
            "admin_ilm_get_recovery_record",
            "admin_ilm_get_recovery_export",
            "admin_kms_configure",
            "admin_kms_reconfigure",
            "admin_kms_start",
            "admin_kms_stop",
            "admin_kms_reload",
            "admin_kms_clear_cache",
            "admin_kms_rekey_start",
            "admin_kms_rekey_cancel",
            "admin_kms_backup_create",
            "admin_kms_restore_dry_run",
            "admin_kms_restore",
            "admin_kms_restore_abort",
            "admin_put_oidc_config",
            "admin_delete_oidc_config",
            "admin_validate_oidc_config",
            "admin_put_idp_config",
            "admin_delete_idp_config",
            "admin_revoke_tokens",
            "admin_idp_ldap_policy_action",
            "admin_attach_builtin_policy",
            "admin_detach_builtin_policy",
        ] {
            let tool = router.get(name).unwrap();
            let call = request(name, None);
            assert!(!restricted.is_tool_visible(tool), "{name}");
            let error = restricted.check_request(&call).unwrap_err();
            assert!(
                error.message.contains("--allowed-buckets"),
                "{name}: {error}"
            );
            assert!(unrestricted.is_tool_visible(tool), "{name}");
            assert!(unrestricted.check_request(&call).is_ok(), "{name}");
        }
    }

    /// Credential issuance, secret changes, and IAM archives are unavailable
    /// under the bucket allowlist.
    #[test]
    fn test_bucket_allowlist_refuses_credential_management_tools() {
        let router = RustfsMcpServer::tool_router();
        let guard = ToolGuard::new(false, true, vec!["prod-data".to_string()], Vec::new());
        for name in [
            "assume_role",
            "assume_role_with_web_identity",
            "admin_add_service_account",
            "admin_idp_ldap_add_service_account",
            "admin_add_user",
            "admin_set_user_secret_key",
            "admin_change_own_password",
            "admin_reset_user_mfa",
            "admin_update_service_account",
            "admin_export_iam",
            "admin_import_iam",
            "admin_iceberg_get_table_credentials",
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
                ToolGuard::new(false, true, Vec::new(), Vec::new())
                    .check_request(&request(name, None))
                    .is_ok()
            );
        }
        // With the admin tools off, the admin one stays behind its own gate.
        assert!(
            !ToolGuard::new(false, false, vec!["prod-data".to_string()], Vec::new())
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
        let guard = ToolGuard::new(false, false, vec!["prod-data".to_string()], Vec::new());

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
            ToolGuard::new(false, false, Vec::new(), Vec::new())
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
            Vec::new(),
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
        let guard = ToolGuard::new(false, false, vec!["  ".to_string()], Vec::new());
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
    fn test_bucket_allowlist_blocks_tier_creation_and_checks_replication_source() {
        let guard = ToolGuard::new(false, true, vec!["prod-data".into()], Vec::new());
        let unrestricted = ToolGuard::new(false, true, Vec::new(), Vec::new());
        let create_tier = request(
            "admin_add_tier",
            Some(arguments(&[("tier_bucket", "external-archive")])),
        );
        assert!(guard.check_request(&create_tier).is_err());
        assert!(unrestricted.check_request(&create_tier).is_ok());
        assert!(
            guard
                .check_request(&request(
                    "admin_set_remote_target",
                    Some(arguments(&[("bucket_name", "outside-scope")])),
                ))
                .is_err()
        );
    }

    #[test]
    fn test_admin_parity_tools_enforce_allowlist_and_read_only() {
        let allowlist = ToolGuard::new(false, true, vec!["prod-data".into()], Vec::new());
        let unrestricted = ToolGuard::new(false, true, Vec::new(), Vec::new());
        let router = RustfsMcpServer::tool_router();

        // Cluster-wide destructive/sensitive tools and cross-bucket reads are hidden & refused under --allowed-buckets.
        for tool_name in [
            "admin_get_tier",
            "admin_edit_tier",
            "admin_tier_cleanup_retry",
            "admin_tier_clear",
            "admin_quota_migration",
            "admin_publish_tls_certificate",
            "admin_force_unlock",
            "admin_list_notification_subscriptions",
            "admin_top_locks",
        ] {
            let tool = router.get(tool_name).expect(tool_name);
            assert!(
                !allowlist.is_tool_visible(tool),
                "{tool_name} must be hidden under --allowed-buckets"
            );
            assert!(
                allowlist.check_request(&request(tool_name, None)).is_err(),
                "{tool_name} must be refused under --allowed-buckets"
            );
            assert!(unrestricted.is_tool_visible(tool), "{tool_name}");
            assert!(
                unrestricted
                    .check_request(&request(tool_name, None))
                    .is_ok(),
                "{tool_name}"
            );
        }

        // Bucket-scoped parity tools allow allowed buckets and refuse disallowed ones.
        for tool_name in [
            "admin_set_bucket_durability",
            "admin_delete_bucket_durability",
            "admin_put_hourly_lifecycle",
            "admin_quota_check",
        ] {
            assert!(
                allowlist
                    .check_request(&request(
                        tool_name,
                        Some(arguments(&[("bucket_name", "prod-data")])),
                    ))
                    .is_ok(),
                "{tool_name} should allow prod-data"
            );
            assert!(
                allowlist
                    .check_request(&request(
                        tool_name,
                        Some(arguments(&[("bucket_name", "other")])),
                    ))
                    .is_err(),
                "{tool_name} should refuse other"
            );
        }

        // Read-only mode permits metadata reads and refuses operations with side effects.
        let ro = ToolGuard::new(true, true, Vec::new(), Vec::new());
        for read_tool in [
            "admin_get_config",
            "admin_tier_deletion_check",
            "admin_quota_check",
            "admin_list_notification_subscriptions",
            "admin_version_check",
            "admin_list_extension_instances",
            "admin_top_locks",
            "admin_obd_info",
        ] {
            assert!(
                ro.check_request(&request(read_tool, None)).is_ok(),
                "{read_tool} must be allowed under --read-only"
            );
        }
        for write_tool in [
            "admin_set_bucket_durability",
            "admin_delete_bucket_durability",
            "admin_put_hourly_lifecycle",
            "admin_get_tier",
            "admin_edit_tier",
            "admin_tier_cleanup_retry",
            "admin_tier_clear",
            "admin_quota_migration",
            "admin_publish_tls_certificate",
            "admin_force_unlock",
            "admin_speedtest",
        ] {
            assert!(
                ro.check_request(&request(write_tool, None)).is_err(),
                "{write_tool} must be refused under --read-only"
            );
        }
    }

    #[test]
    fn test_plugin_delegations_and_object_zip_respect_read_only_and_bucket_allowlist() {
        let router = RustfsMcpServer::tool_router();
        let readonly = ToolGuard::new(true, true, Vec::new(), Vec::new());

        for name in [
            "admin_get_plugin_delegation",
            "admin_query_plugin_delegation_runs",
            "admin_plugin_delegation_runs_history",
            "admin_plugin_delegation_runs_page",
        ] {
            let tool = router.get(name).unwrap();
            assert!(readonly.is_tool_visible(tool), "{name}");
            assert!(
                readonly.check_request(&request(name, None)).is_ok(),
                "{name}"
            );
        }

        for name in [
            "admin_create_plugin_delegation",
            "admin_revoke_plugin_delegation",
            "admin_submit_plugin_delegation_job",
            "admin_cancel_plugin_delegation_run",
            "admin_replay_plugin_delegation_run",
            "admin_create_object_zip_download",
            "admin_download_object_zip",
        ] {
            let tool = router.get(name).unwrap();
            assert!(!readonly.is_tool_visible(tool), "{name}");
            let error = readonly
                .check_request(&request(name, None))
                .unwrap_err()
                .message;
            assert!(error.contains("--read-only"), "{name}: {error}");
        }

        let restricted = ToolGuard::new(false, true, vec!["prod-data".into()], Vec::new());
        for name in [
            "admin_create_plugin_delegation",
            "admin_revoke_plugin_delegation",
            "admin_submit_plugin_delegation_job",
            "admin_cancel_plugin_delegation_run",
            "admin_replay_plugin_delegation_run",
        ] {
            let tool = router.get(name).unwrap();
            assert!(!restricted.is_tool_visible(tool), "{name}");
            let error = restricted
                .check_request(&request(name, None))
                .unwrap_err()
                .message;
            assert!(error.contains("--allowed-buckets"), "{name}: {error}");
        }

        let create_zip = router.get("admin_create_object_zip_download").unwrap();
        let download_zip = router.get("admin_download_object_zip").unwrap();
        assert!(restricted.is_tool_visible(create_zip));
        assert!(!restricted.is_tool_visible(download_zip));
        assert!(
            restricted
                .check_request(&request(
                    "admin_create_object_zip_download",
                    Some(arguments(&[("bucket_name", "prod-data")])),
                ))
                .is_ok()
        );
        let error = restricted
            .check_request(&request(
                "admin_create_object_zip_download",
                Some(arguments(&[("bucket_name", "other")])),
            ))
            .unwrap_err()
            .message;
        assert!(
            error.contains("The bucket 'other' is not allowed"),
            "{error}"
        );
        assert!(
            restricted
                .check_request(&request("admin_download_object_zip", None))
                .unwrap_err()
                .message
                .contains("--allowed-buckets")
        );
    }

    #[test]
    fn test_iceberg_catalog_tools_respect_admin_read_only_and_warehouse_allowlist() {
        let router = RustfsMcpServer::tool_router();
        let iceberg_reads = [
            "admin_iceberg_get_config",
            "admin_iceberg_get_warehouse",
            "admin_iceberg_list_namespaces",
            "admin_iceberg_get_namespace",
            "admin_iceberg_list_tables",
            "admin_iceberg_get_table",
            "admin_iceberg_list_views",
            "admin_iceberg_get_view",
            "admin_iceberg_list_table_refs",
            "admin_iceberg_get_table_metadata_location",
            "admin_iceberg_get_table_maintenance_config",
            "admin_iceberg_get_table_diagnostics",
            "admin_iceberg_get_table_directory_status",
            "admin_iceberg_export_table_catalog",
            "admin_iceberg_get_external_catalog_bridge",
            "admin_iceberg_get_table_maintenance_job",
            "admin_iceberg_get_table_maintenance_scheduler",
        ];
        let iceberg_writes = [
            "admin_iceberg_create_warehouse",
            "admin_iceberg_delete_warehouse",
            "admin_iceberg_create_namespace",
            "admin_iceberg_update_namespace_properties",
            "admin_iceberg_delete_namespace",
            "admin_iceberg_create_table",
            "admin_iceberg_commit_table",
            "admin_iceberg_delete_table",
            "admin_iceberg_rename_table",
            "admin_iceberg_register_table",
            "admin_iceberg_create_view",
            "admin_iceberg_delete_view",
            "admin_iceberg_put_table_ref",
            "admin_iceberg_delete_table_ref",
            "admin_iceberg_put_table_maintenance_config",
            "admin_iceberg_create_catalog_backup",
            "admin_iceberg_export_catalog_backup",
            "admin_iceberg_import_catalog_backup",
            "admin_iceberg_prepare_catalog_backup_object",
            "admin_iceberg_restore_catalog_backup",
            "admin_iceberg_backfill_warehouse_index",
            "admin_iceberg_recover_table_catalog",
            "admin_iceberg_rollback_table_catalog",
            "admin_iceberg_update_table_metadata_location",
            "admin_iceberg_put_external_catalog_bridge",
            "admin_iceberg_sync_external_catalog",
            "admin_iceberg_run_table_maintenance",
        ];

        // Read-only mode keeps all 17 reads and refuses all 27 writes plus
        // the credentials read: it mints table credentials, so it is not a
        // read despite its GET route.
        let readonly = ToolGuard::new(true, true, Vec::new(), Vec::new());
        for name in iceberg_reads {
            assert!(
                readonly.is_tool_visible(router.get(name).unwrap()),
                "{name}"
            );
            assert!(
                readonly.check_request(&request(name, None)).is_ok(),
                "{name}"
            );
        }
        for name in iceberg_writes {
            assert!(
                !readonly.is_tool_visible(router.get(name).unwrap()),
                "{name}"
            );
            assert!(
                readonly.check_request(&request(name, None)).is_err(),
                "{name}"
            );
        }
        let credentials = request("admin_iceberg_get_table_credentials", None);
        assert!(
            !readonly.is_tool_visible(router.get("admin_iceberg_get_table_credentials").unwrap())
        );
        assert!(
            readonly
                .check_request(&credentials)
                .unwrap_err()
                .message
                .contains("--read-only")
        );

        // --allowed-buckets enforces `warehouse` across every Iceberg tool.
        let restricted = ToolGuard::new(false, true, vec!["lakehouse".into()], Vec::new());
        for name in iceberg_reads.into_iter().chain(iceberg_writes) {
            assert!(
                restricted
                    .check_request(&request(
                        name,
                        Some(arguments(&[("warehouse", "lakehouse")]))
                    ))
                    .is_ok(),
                "{name}"
            );
            let err = restricted
                .check_request(&request(name, Some(arguments(&[("warehouse", "other")]))))
                .unwrap_err()
                .message;
            assert!(
                err.contains("The bucket 'other' is not allowed"),
                "{name}: {err}"
            );
        }

        // The credentials read is hidden and refused under --allowed-buckets
        // outright: the credentials it issues can be used independently of
        // the bucket allowlist.
        assert!(
            !restricted.is_tool_visible(router.get("admin_iceberg_get_table_credentials").unwrap())
        );
        let err = restricted.check_request(&credentials).unwrap_err().message;
        assert!(
            err.contains("--allowed-buckets") && err.contains("credentials"),
            "{err}"
        );

        // `admin_iceberg_get_config` without a warehouse is allowed under --allowed-buckets.
        assert!(
            restricted
                .check_request(&request("admin_iceberg_get_config", None))
                .is_ok()
        );
        let null_warehouse = serde_json::from_value(json!({"warehouse": null})).unwrap();
        assert!(
            restricted
                .check_request(&request("admin_iceberg_get_config", Some(null_warehouse)))
                .is_ok()
        );
        let bad_type = serde_json::from_value(json!({"warehouse": 123})).unwrap();
        let err = restricted
            .check_request(&request("admin_iceberg_get_warehouse", Some(bad_type)))
            .unwrap_err()
            .message;
        assert!(
            err.contains(
                "The 'warehouse' argument must be a bucket name (a string), not a number."
            ),
            "{err}"
        );
    }

    /// The S3 Vectors tools: under `--read-only` the nine reads stay served
    /// (query_vectors without a read verb prefix included) and the ten
    /// writes hide; under `--allowed-buckets` the whole group hides and
    /// refuses because vector buckets live outside the S3 bucket namespace.
    #[test]
    fn test_vector_tools_respect_read_only_and_bucket_allowlist() {
        let router = RustfsMcpServer::tool_router();
        let reads = [
            "get_vector_bucket",
            "list_vector_buckets",
            "get_vector_bucket_policy",
            "get_vector_index",
            "list_vector_indexes",
            "get_vectors",
            "list_vectors",
            "query_vectors",
            "list_vector_resource_tags",
        ];
        let writes = [
            "create_vector_bucket",
            "delete_vector_bucket",
            "put_vector_bucket_policy",
            "delete_vector_bucket_policy",
            "create_vector_index",
            "delete_vector_index",
            "put_vectors",
            "delete_vectors",
            "tag_vector_resource",
            "untag_vector_resource",
        ];

        // Without any restriction every tool is served.
        let unrestricted = ToolGuard::new(false, false, Vec::new(), Vec::new());
        for name in reads.iter().chain(writes.iter()) {
            assert!(
                unrestricted.check_request(&request(name, None)).is_ok(),
                "{name}"
            );
            assert!(
                unrestricted.is_tool_visible(router.get(name).unwrap()),
                "{name}"
            );
        }

        // Read-only mode keeps the nine reads (query_vectors named in the
        // guard, since its name carries no read verb prefix) and refuses
        // the ten writes.
        let readonly = ToolGuard::new(true, false, Vec::new(), Vec::new());
        for name in reads {
            assert!(
                readonly.check_request(&request(name, None)).is_ok(),
                "{name} must be allowed under --read-only"
            );
            assert!(
                readonly.is_tool_visible(router.get(name).unwrap()),
                "{name}"
            );
        }
        for name in writes {
            assert!(
                is_read_only_tool(name) == reads.contains(&name),
                "{name} must be classified exactly once"
            );
            let error = readonly
                .check_request(&request(name, None))
                .unwrap_err()
                .message;
            assert!(error.contains("read-only mode"), "{name}: {error}");
            assert!(
                !readonly.is_tool_visible(router.get(name).unwrap()),
                "{name}"
            );
        }

        // An allowlist hides and refuses the whole group before any bucket
        // argument is read: vector buckets live outside it.
        let restricted = ToolGuard::new(false, false, vec!["prod-data".into()], Vec::new());
        for name in reads.iter().chain(writes.iter()) {
            let tool_arguments = match *name {
                "get_vector_bucket"
                | "delete_vector_bucket"
                | "get_vector_bucket_policy"
                | "put_vector_bucket_policy"
                | "delete_vector_bucket_policy"
                | "list_vector_indexes" => Some(arguments(&[("vector_bucket_name", "prod-data")])),
                "get_vectors"
                | "list_vectors"
                | "delete_vectors"
                | "put_vectors"
                | "get_vector_index"
                | "delete_vector_index"
                | "query_vectors" => Some(arguments(&[(
                    "index_arn",
                    "arn:aws:s3vectors:us-east-1:123456789012:index/vec-prod/docs",
                )])),
                _ => None,
            };
            let error = restricted
                .check_request(&request(name, tool_arguments))
                .unwrap_err()
                .message;
            assert!(
                error.contains("--allowed-buckets")
                    && error.contains("vector buckets live outside the S3 bucket allowlist"),
                "{name}: {error}"
            );
            assert!(
                !restricted.is_tool_visible(router.get(name).unwrap()),
                "{name}"
            );
        }
    }

    #[test]
    fn test_bucket_argument_fields_cover_every_tool_schema() {
        const NON_BUCKET_NAME_FIELDS: [&str; 7] = [
            "acknowledge_bucket_incarnation_mismatch",
            "bucket_key_enabled",
            "bucket_region",
            "expected_bucket_incarnation_id",
            // The Iceberg restore confirmation echoes the already-guarded
            // `warehouse`; it names no second bucket.
            "confirm_table_bucket",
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
                // This field names the external destination of a tier, not a local bucket.
                let remote_tier_bucket = tool.name == "admin_add_tier" && field == "tier_bucket";
                // `admin_kms_rekey_start` is unconditionally refused under `--allowed-buckets`
                // before bucket fields are inspected.
                let blocked_rekey_buckets =
                    tool.name == "admin_kms_rekey_start" && field == "buckets";
                if field.contains("bucket")
                    && !NON_BUCKET_NAME_FIELDS.contains(&field.as_str())
                    && !remote_tier_bucket
                    && !blocked_rekey_buckets
                {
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

    #[test]
    fn test_scanner_and_ilm_tools_respect_read_only_and_bucket_allowlist() {
        let router = RustfsMcpServer::tool_router();
        let readonly = ToolGuard::new(true, true, Vec::new(), Vec::new());
        let restricted = ToolGuard::new(false, true, vec!["prod-data".into()], Vec::new());

        for name in [
            "admin_scanner_status",
            "admin_scanner_usage_recovery_intent",
            "admin_ilm_expiry_status",
            "admin_ilm_transition_job_status",
            "admin_ilm_transition_reconcile_status",
            "admin_ilm_transition_state_reconcile_status",
            "admin_ilm_list_recovery_records",
            "admin_ilm_get_recovery_record",
            "admin_ilm_get_recovery_export",
        ] {
            let tool = router.get(name).unwrap();
            assert!(readonly.is_tool_visible(tool), "{name}");
            assert!(
                readonly.check_request(&request(name, None)).is_ok(),
                "{name}"
            );
        }

        for name in [
            "admin_scanner_reset_cycle_state",
            "admin_scanner_reset_usage_state",
            "admin_ilm_transition_run",
            "admin_ilm_transition_job_cancel",
            "admin_ilm_transition_reconcile",
            "admin_ilm_transition_state_reconcile",
            "admin_ilm_action_recovery_record",
        ] {
            let tool = router.get(name).unwrap();
            assert!(!readonly.is_tool_visible(tool), "{name}");
            assert!(
                readonly.check_request(&request(name, None)).is_err(),
                "{name}"
            );
        }

        // Bucket-scoped ILM tools enforce --allowed-buckets on bucket_name.
        for name in [
            "admin_ilm_transition_run",
            "admin_ilm_transition_state_reconcile_status",
            "admin_ilm_transition_state_reconcile",
        ] {
            assert!(
                restricted.is_tool_visible(router.get(name).unwrap()),
                "{name}"
            );
            assert!(
                restricted
                    .check_request(&request(
                        name,
                        Some(arguments(&[("bucket_name", "prod-data")])),
                    ))
                    .is_ok(),
                "{name}"
            );
            let error = restricted
                .check_request(&request(
                    name,
                    Some(arguments(&[("bucket_name", "outside-scope")])),
                ))
                .unwrap_err()
                .message;
            assert!(
                error.contains("The bucket 'outside-scope' is not allowed"),
                "{name}: {error}"
            );
        }
    }

    #[test]
    fn test_bucket_allowlist_blocks_cluster_mutations_cross_bucket_reads_and_unscoped_heal() {
        let router = RustfsMcpServer::tool_router();
        let restricted = ToolGuard::new(false, true, vec!["prod-data".into()], Vec::new());

        for name in [
            "admin_add_policy",
            "admin_delete_policy",
            "admin_set_user_policy",
            "admin_delete_user",
            "admin_set_user_status",
            "admin_delete_service_account",
            "admin_remove_group",
            "admin_update_group_members",
            "admin_set_group_status",
            "admin_kms_create_key",
            "admin_kms_generate_data_key",
            "admin_kms_delete_key",
            "admin_kms_disable_key",
            "admin_kms_rotate_key",
            "admin_set_module_switches",
            "admin_set_storage_units",
            "admin_set_notification_target",
            "admin_remove_notification_target",
            "admin_set_audit_target",
            "admin_remove_audit_target",
            "admin_add_plugin_instance",
            "admin_remove_plugin_instance",
            "admin_add_tier",
            "admin_remove_tier",
            "admin_start_batch_job",
            "admin_cancel_batch_job",
            "admin_speedtest",
            "admin_cluster_usage",
            "admin_list_remote_targets",
            "admin_heal_mrf_responsibilities",
            "admin_tier_deletion_check",
            "admin_get_kms_key",
            "admin_list_table_buckets",
            "admin_realtime_metrics",
            "admin_trace",
        ] {
            let tool = router.get(name).expect(name);
            assert!(
                !restricted.is_tool_visible(tool),
                "{name} must be hidden under --allowed-buckets"
            );
            assert!(
                restricted.check_request(&request(name, None)).is_err(),
                "{name} must be refused under --allowed-buckets"
            );
        }

        // admin_heal requires an explicit allowed bucket_name under --allowed-buckets.
        let err = restricted
            .check_request(&request("admin_heal", None))
            .unwrap_err()
            .message;
        assert!(
            err.contains("bucket_name") && err.contains("--allowed-buckets"),
            "{err}"
        );
        assert!(
            restricted
                .check_request(&request(
                    "admin_heal",
                    Some(arguments(&[("bucket_name", "prod-data")])),
                ))
                .is_ok()
        );
        assert!(
            restricted
                .check_request(&request(
                    "admin_heal",
                    Some(arguments(&[("bucket_name", "other")])),
                ))
                .is_err()
        );
    }
}
