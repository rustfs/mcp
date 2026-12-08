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

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Tag predicate inside an hourly lifecycle rule filter.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminHourlyLifecycleTagInput {
    #[schemars(description = "Object tag key (1-128 characters)")]
    pub key: String,
    #[schemars(description = "Object tag value (up to 256 characters)")]
    pub value: String,
}

/// One hourly lifecycle expiration rule for a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminHourlyLifecycleRuleInput {
    #[schemars(
        description = "Unique rule ID (1-255 characters, no control characters, quotes, or backslashes)"
    )]
    pub id: String,
    #[schemars(description = "Rule status: Enabled or Disabled")]
    pub status: String,
    #[schemars(description = "Expiration age in positive whole hours (1..=2147483647)")]
    pub hours: u32,
    #[serde(default)]
    #[schemars(description = "Optional key prefix filter (up to 1024 bytes)")]
    pub prefix: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional object tag filters (up to 10 tags with unique keys)")]
    pub tags: Option<Vec<AdminHourlyLifecycleTagInput>>,
    #[serde(default)]
    #[schemars(description = "Optional minimum object size in bytes (exclusive)")]
    pub object_size_greater_than: Option<i64>,
    #[serde(default)]
    #[schemars(description = "Optional maximum object size in bytes (exclusive)")]
    pub object_size_less_than: Option<i64>,
}

/// Request payload for replacing the hourly lifecycle rules of a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminPutHourlyLifecycleRequest {
    #[schemars(description = "Name of the S3 bucket to update")]
    pub bucket_name: String,
    #[schemars(
        description = "Current hourly lifecycle revision UUID returned by admin_get_hourly_lifecycle (sent in the signed If-Match header for optimistic concurrency)"
    )]
    pub expected_revision: String,
    #[schemars(
        description = "Complete list of hourly lifecycle rules to store (pass an empty list to clear all hourly rules)"
    )]
    pub rules: Vec<AdminHourlyLifecycleRuleInput>,
}

/// Request payload for triggering a manual ILM transition run on a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIlmTransitionRunRequest {
    #[schemars(description = "Name of the S3 bucket to scan for eligible ILM transition objects")]
    pub bucket_name: String,
    #[serde(default)]
    #[schemars(description = "Optional object key prefix to scope the manual transition run")]
    pub prefix: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional key marker to resume scanning from (cannot be combined with continuation_token)"
    )]
    pub marker: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional version marker paired with marker (cannot be combined with continuation_token)"
    )]
    pub version_marker: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional opaque continuation token from a previous truncated run (cannot be combined with marker or version_marker)"
    )]
    pub continuation_token: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional remote tier name filter")]
    pub tier: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Set true to run as a durable background job (returns 202 with job_id); must not conflict with mode"
    )]
    pub async_mode: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Execution mode: 'enqueue_only' (default synchronous bounded run) or 'async' (durable background job)"
    )]
    pub mode: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Set true to evaluate eligibility without enqueuing or moving objects"
    )]
    pub dry_run: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Maximum objects to scan in this run (1 to 100000; server default 10000)"
    )]
    pub max_objects: Option<u64>,
    #[serde(default)]
    #[schemars(description = "Maximum run duration in seconds (1 to 3600)")]
    pub max_duration_seconds: Option<u64>,
}

/// Request payload naming one durable ILM manual transition job.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIlmTransitionJobRequest {
    #[schemars(
        description = "UUID of the manual ILM transition job, e.g. 7b2e1c5a-9f3d-4a8b-b6c1-2e9f0a7d8e4c"
    )]
    pub job_id: String,
}

/// Request payload for inspecting one ILM transition transaction.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIlmTransitionReconcileStatusRequest {
    #[schemars(
        description = "UUID of the ILM transition transaction, e.g. 7b2e1c5a-9f3d-4a8b-b6c1-2e9f0a7d8e4c"
    )]
    pub transaction_id: String,
}

/// Request payload for applying an operator reconciliation action to an ILM transition transaction.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIlmTransitionReconcileRequest {
    #[schemars(
        description = "UUID of the ILM transition transaction, e.g. 7b2e1c5a-9f3d-4a8b-b6c1-2e9f0a7d8e4c"
    )]
    pub transaction_id: String,
    #[schemars(
        description = "Operator reconciliation action: 'delete_candidate' (requires remote_version_id) or 'finalize_missing' (must omit remote_version_id)"
    )]
    pub action: String,
    #[schemars(
        description = "Must be true to confirm applying the reconciliation action; use admin_ilm_transition_reconcile_status to inspect without changes"
    )]
    pub confirm: bool,
    #[serde(default)]
    #[schemars(
        description = "Exact non-empty remote version ID to delete; required for 'delete_candidate' and forbidden for 'finalize_missing'"
    )]
    pub remote_version_id: Option<String>,
}

/// Request payload for inspecting legacy ILM transition state for one object version.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIlmTransitionStateReconcileStatusRequest {
    #[schemars(description = "Name of the S3 bucket containing the object")]
    pub bucket_name: String,
    #[schemars(description = "Exact object key to inspect")]
    pub object_key: String,
    #[schemars(
        description = "Exact local version ID: a non-nil UUID or the literal 'null' for an unversioned object"
    )]
    pub version_id: String,
}

/// Request payload for applying legacy ILM transition state reconciliation for one object version.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIlmTransitionStateReconcileRequest {
    #[schemars(description = "Name of the S3 bucket containing the object")]
    pub bucket_name: String,
    #[schemars(description = "Exact object key to reconcile")]
    pub object_key: String,
    #[schemars(
        description = "Exact local version ID: a non-nil UUID or the literal 'null' for an unversioned object"
    )]
    pub version_id: String,
    #[schemars(
        description = "Must be true to confirm applying the reconciliation; use admin_ilm_transition_state_reconcile_status to inspect first"
    )]
    pub confirm: bool,
    #[schemars(
        description = "The 'source' JSON object returned by admin_ilm_transition_state_reconcile_status"
    )]
    pub source: std::collections::BTreeMap<String, serde_json::Value>,
    #[schemars(
        description = "The 'original_sets' JSON array returned by admin_ilm_transition_state_reconcile_status"
    )]
    pub original_sets: Vec<serde_json::Value>,
    #[schemars(
        description = "The 'target' JSON object returned by admin_ilm_transition_state_reconcile_status"
    )]
    pub target: std::collections::BTreeMap<String, serde_json::Value>,
    #[schemars(
        description = "The 'reconciliation_digest' string returned by admin_ilm_transition_state_reconcile_status"
    )]
    pub reconciliation_digest: String,
}

/// Request payload for listing ILM recovery control records.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIlmListRecoveryRecordsRequest {
    #[schemars(
        description = "Recovery protocol to list: 'transition_transaction', 'tier_delete_journal', or 'tier_delete_manifest'"
    )]
    pub protocol: String,
    #[serde(default)]
    #[schemars(
        description = "Optional classification filter: 'retrying', 'retained_ambiguous', 'corrupt', 'operator_required', 'abandoned', or 'terminal'"
    )]
    pub classification: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional maximum records to return (1 to 1000; server default 100)")]
    pub limit: Option<usize>,
    #[serde(default)]
    #[schemars(description = "Optional non-empty pagination marker from a previous page")]
    pub marker: Option<String>,
}

/// Request payload for inspecting one ILM recovery control record.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIlmRecoveryRecordRequest {
    #[schemars(
        description = "64-character lowercase hexadecimal SHA-256 control ID of the ILM recovery record"
    )]
    pub control_id: String,
}

/// Request payload for acting on an ILM recovery control record (export, abandon_remote_cleanup, or retry_transition_recovery).
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIlmActionRecoveryRecordRequest {
    #[schemars(
        description = "64-character lowercase hexadecimal SHA-256 control ID of the ILM recovery record"
    )]
    pub control_id: String,
    #[schemars(
        description = "Action to run: 'export', 'abandon_remote_cleanup', or 'retry_transition_recovery'"
    )]
    pub action: String,
    #[serde(default)]
    #[schemars(
        description = "Mode for 'abandon_remote_cleanup' and 'retry_transition_recovery': 'dry_run' or 'execute'"
    )]
    pub mode: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Opaque observation receipt token (required for 'export' and 'abandon_remote_cleanup')"
    )]
    pub observation_receipt: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "64-character lowercase hex SHA-256 export ID (required for 'abandon_remote_cleanup')"
    )]
    pub export_id: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "64-character lowercase hex SHA-256 export content checksum (required for 'abandon_remote_cleanup')"
    )]
    pub export_sha256: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Disposition reason code (required for 'abandon_remote_cleanup', e.g. 'legacy_remote_cleanup_abandoned')"
    )]
    pub reason_code: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Nonzero expected control revision (required for 'retry_transition_recovery')"
    )]
    pub expected_control_revision: Option<u64>,
    #[serde(default)]
    #[schemars(
        description = "64-character lowercase hex SHA-256 expected source generation checksum (required for 'retry_transition_recovery')"
    )]
    pub expected_source_generation_sha256: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Terminal confirmation flag: must be true for mode='execute' and omitted for mode='dry_run'"
    )]
    pub confirm: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Abandonment acknowledgement flag: must be true for 'abandon_remote_cleanup' with mode='execute' and omitted for mode='dry_run'"
    )]
    pub acknowledge_remote_cleanup_abandoned: Option<bool>,
}

/// Request payload for fetching an ILM recovery export by export ID.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIlmRecoveryExportRequest {
    #[schemars(
        description = "64-character lowercase hexadecimal SHA-256 export ID returned when creating a recovery export"
    )]
    pub export_id: String,
}
