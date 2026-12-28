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

/// One configuration key-value pair of a plugin instance.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminPluginKeyValue {
    #[schemars(description = "Configuration key, e.g. endpoint or enable")]
    pub key: String,
    #[schemars(
        description = "Configuration value; the redacted placeholder ***redacted*** restores the stored secret unchanged"
    )]
    pub value: String,
}

/// Request payload for writing the configuration of one plugin instance.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminAddPluginInstanceRequest {
    #[schemars(
        description = "Id of the plugin instance, shaped plugin-id:domain:name, e.g. builtin:webhook:notify:primary (domain is notify or audit)"
    )]
    pub instance_id: String,
    #[schemars(
        description = "Configuration keys to set on the instance, e.g. [{\"key\":\"endpoint\",\"value\":\"https://example.com/hook\"},{\"key\":\"enable\",\"value\":\"on\"}]; replaces the instance's persisted config keys"
    )]
    pub key_values: Vec<AdminPluginKeyValue>,
}

/// Request payload naming one plugin instance.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminPluginInstanceIdRequest {
    #[schemars(
        description = "Id of the plugin instance, shaped plugin-id:domain:name, e.g. builtin:webhook:notify:primary (domain is notify or audit)"
    )]
    pub instance_id: String,
}

/// Request payload listing plugin instances.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminListPluginInstancesRequest {
    #[serde(default)]
    #[schemars(description = "Filter by domain: notify or audit")]
    pub domain: Option<String>,
    #[serde(default)]
    #[schemars(description = "Filter by service, e.g. webhook, kafka, amqp, redis")]
    pub service: Option<String>,
    #[serde(default)]
    #[schemars(description = "Filter by status: online or offline")]
    pub status: Option<String>,
    #[serde(default)]
    #[schemars(description = "Filter by configuration source: config, env, mixed, or runtime")]
    pub source: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Filter by diagnostic code: module_disabled, instance_disabled, environment_managed, mixed_source, not_loaded_in_runtime, or runtime_offline"
    )]
    pub diagnostic_code: Option<String>,
    #[serde(default)]
    #[schemars(description = "Filter by enabled state: true or false")]
    pub enabled: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Substring to match against instance id, plugin id, subsystem, account, or service"
    )]
    pub q: Option<String>,
    #[serde(default)]
    #[schemars(description = "Maximum number of instances to return")]
    pub limit: Option<u32>,
    #[serde(default)]
    #[schemars(
        description = "Instance id to start listing after (the next_marker of the previous page)"
    )]
    pub marker: Option<String>,
}

/// Request payload for creating a plugin delegation restriction record.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminCreatePluginDelegationRequest {
    #[schemars(
        description = "Deployment identifier the delegation is scoped to (must match RUSTFS_PLUGIN_RUNNER_DEPLOYMENT)"
    )]
    pub deployment: String,
    #[schemars(description = "Name of the S3 input bucket the delegation is scoped to")]
    pub bucket_name: String,
    #[schemars(description = "Non-empty input key prefix within bucket_name (no '*' or '?')")]
    pub input_prefix: String,
    #[schemars(description = "Non-empty output key prefix (no '*' or '?')")]
    pub output_prefix: String,
    #[schemars(
        description = "Expiration timestamp in Unix seconds (must be in the future and at most 24 hours ahead)"
    )]
    pub expires_at_unix_seconds: u64,
    #[serde(default)]
    #[schemars(
        description = "Optional output bucket for v2 cross-bucket delegations (sends version=2 and output_bucket); omit for v1 same-bucket delegations"
    )]
    pub destination_bucket: Option<String>,
}

/// Request payload naming one plugin delegation by ID.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminPluginDelegationIdRequest {
    #[schemars(
        description = "Plugin delegation ID (32-character hex identifier returned by admin_create_plugin_delegation)"
    )]
    pub delegation_id: String,
}

/// Request payload for submitting a plugin job under an active delegation.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSubmitPluginDelegationJobRequest {
    #[schemars(description = "Plugin delegation ID")]
    pub delegation_id: String,
    #[schemars(description = "Plugin instance ID to run the job")]
    pub instance_id: String,
    #[schemars(description = "Caller-chosen idempotency key for deduplicating job submissions")]
    pub idempotency_key: String,
    #[schemars(
        description = "Name of the S3 bucket holding the target object (must match the delegation scope)"
    )]
    pub bucket_name: String,
    #[schemars(
        description = "Object key within bucket_name (must fall under the delegation's input_prefix)"
    )]
    pub object_key: String,
    #[schemars(description = "Explicit object version ID (non-empty, must not be 'null')")]
    pub version_id: String,
}

/// Request payload naming one plugin run under a delegation.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminPluginDelegationRunRequest {
    #[schemars(description = "Plugin delegation ID")]
    pub delegation_id: String,
    #[schemars(description = "UUID of the plugin run")]
    pub run_id: String,
}

/// Pagination cursor for listing plugin delegation runs.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminPluginDelegationRunCursor {
    #[schemars(description = "Creation timestamp in Unix microseconds from next_cursor")]
    pub created_at_unix_micros: i64,
    #[schemars(description = "UUID of the run from next_cursor")]
    pub run_id: String,
}

/// Request payload for paging runs under a plugin delegation.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminPluginDelegationRunsPageRequest {
    #[schemars(description = "Plugin delegation ID")]
    pub delegation_id: String,
    #[serde(default)]
    #[schemars(description = "Optional page size (1-100; defaults to 50)")]
    pub limit: Option<u32>,
    #[serde(default)]
    #[schemars(
        description = "Optional pagination cursor returned as next_cursor by a previous page"
    )]
    pub cursor: Option<AdminPluginDelegationRunCursor>,
    #[serde(default)]
    #[schemars(
        description = "Opaque nextPageToken returned on the previous V5 page. Use instead of the legacy cursor."
    )]
    pub page_token: Option<String>,
}

/// Request payload for replaying a plugin run under an active delegation.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminReplayPluginDelegationRunRequest {
    #[schemars(description = "Plugin delegation ID")]
    pub delegation_id: String,
    #[schemars(description = "UUID of the original run to replay")]
    pub origin_run_id: String,
    #[schemars(description = "Caller-chosen idempotency key for the replay (1-1024 bytes)")]
    pub idempotency_key: String,
    #[schemars(
        description = "Positive deadline timestamp in Unix microseconds for the replayed run"
    )]
    pub deadline_unix_micros: i64,
}
