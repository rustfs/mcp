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

/// Request payload for submitting a batch job definition.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminStartBatchJobRequest {
    #[schemars(
        description = "Original batch job definition as raw YAML whose top-level key names the job type: replicate, keyrotate, or expire"
    )]
    pub job_definition: String,
}

/// Request payload naming one batch job by its id.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminBatchJobIdRequest {
    #[schemars(description = "Id of the batch job")]
    pub job_id: String,
}

/// Request payload listing batch jobs.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminListBatchJobsRequest {
    #[serde(default)]
    #[schemars(description = "Filter by job type: replicate, keyrotate, or expire")]
    pub job_type: Option<String>,
}

/// Request payload fetching an encrypted drive-metadata inspect archive.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminInspectArchiveRequest {
    #[schemars(description = "Name of the S3 bucket the object lives in")]
    pub bucket_name: String,
    #[schemars(description = "Key of the object to inspect")]
    pub object_key: String,
    #[schemars(
        description = "PKCS#8 RSA public key in PEM format (2048-8192 bits); the archive is encrypted to it, so only the holder of the private key can read it"
    )]
    pub public_key_pem: String,
    #[schemars(
        description = "Local file path to save the encrypted archive to, e.g. /tmp/rustfs-inspect.rfsa"
    )]
    pub file_path: String,
}

/// Request payload for fetching an object's raw stored bytes for inspection.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminInspectObjectRequest {
    #[schemars(description = "Name of the S3 bucket that holds the object")]
    pub bucket_name: String,
    #[schemars(
        description = "Key of the object to inspect (its stored bytes are fetched, up to 64 MiB)"
    )]
    pub object_key: String,
    #[schemars(
        description = "Local file path to write the raw bytes to (an existing file is atomically replaced)"
    )]
    pub file_path: String,
}

/// Request payload flushing the object data cache.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminFlushObjectDataCacheRequest {
    #[serde(default)]
    #[schemars(
        description = "Bucket to flush. Required under --allowed-buckets; otherwise omission flushes the whole cache"
    )]
    pub bucket_name: Option<String>,
    #[serde(default)]
    #[schemars(description = "Exact non-empty object key to flush; requires bucket_name")]
    pub object: Option<String>,
}

/// The scan depth of an admin heal.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdminHealScanMode {
    /// Verify object metadata and repair missing or stale shards without
    /// reading every byte of every object (the backend's default).
    #[serde(rename = "normal")]
    Normal,
    /// Read and hash every byte of every object, so bit rot is found even
    /// when the metadata looks healthy; much slower.
    #[serde(rename = "deep")]
    Deep,
}

/// Request payload for starting an admin heal. Without a bucket the heal
/// targets the whole cluster, which then needs `recursive` (or a pool/set
/// pair) — the backend refuses a root heal without a scope.
#[derive(Serialize, Deserialize, JsonSchema, Clone)]
pub struct AdminHealRequest {
    #[serde(default)]
    #[schemars(
        description = "Bucket to heal; omit to heal the whole cluster (that requires recursive=true, or both pool and set)"
    )]
    pub bucket_name: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Exact object key with recursive=false, or object prefix with recursive=true; requires bucket_name"
    )]
    pub prefix: Option<String>,
    #[serde(default = "default_true")]
    #[schemars(
        description = "Report what would be repaired without writing anything (default true). Set false to let the scan apply repairs"
    )]
    pub dry_run: bool,
    #[serde(default)]
    #[schemars(
        description = "Scan a nonempty prefix instead of healing one exact object key (default false). Bucket-only heals are already recursive. Cluster heal requires recursive=true unless pool and set select one erasure set"
    )]
    pub recursive: bool,
    #[serde(default)]
    #[schemars(description = "Remove objects that cannot be repaired at all (default false)")]
    pub remove: bool,
    #[serde(default)]
    #[schemars(
        description = "Recreate missing shards instead of only repairing damaged ones (default false)"
    )]
    pub recreate: bool,
    #[serde(default)]
    #[schemars(description = "Scan depth: normal (default) or deep")]
    pub scan_mode: Option<AdminHealScanMode>,
    #[serde(default)]
    #[schemars(
        description = "Adjust parity shards to the current storage class layout while healing (default false)"
    )]
    pub update_parity: bool,
    #[serde(default)]
    #[schemars(
        description = "Start a new scan even when an overlapping heal is already running (default false; the backend may still merge or refuse)"
    )]
    pub force_start: bool,
    #[serde(default)]
    #[schemars(
        description = "Index of one pool to heal (cluster heal without a bucket; must come with set)"
    )]
    pub pool: Option<u32>,
    #[serde(default)]
    #[schemars(
        description = "Index of one erasure set to heal (cluster heal without a bucket; must come with pool)"
    )]
    pub set: Option<u32>,
}

fn default_true() -> bool {
    true
}

/// Request payload paging an MRF admin listing.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminHealMrfRequest {
    #[serde(default)]
    #[schemars(
        description = "Cursor from the previous page's next_cursor; omit for the first page"
    )]
    pub cursor: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Page cap: nodes per page for the cluster summary (max 32), entries per page for the legacy responsibilities (max 256)"
    )]
    pub limit: Option<u32>,
}

/// Request payload inspecting one legacy MRF responsibility on a specific cluster node.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminHealMrfClusterResponsibilityDetailRequest {
    #[schemars(
        description = "Node ID (SHA-256 hex digest of the node's grid host) from admin_heal_mrf_cluster_responsibilities"
    )]
    pub node_id: String,
    #[schemars(description = "Non-nil UUID of the legacy MRF responsibility to inspect")]
    pub id: String,
}

/// Request payload running a lifecycle control action on one legacy MRF responsibility on a specific cluster node.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminHealMrfClusterResponsibilityActionRequest {
    #[schemars(
        description = "Node ID (SHA-256 hex digest of the node's grid host) that owns the responsibility"
    )]
    pub node_id: String,
    #[schemars(
        description = "Lifecycle action: 'refresh' re-probes bucket identity, 'recheck' re-enqueues verification for a known incarnation, or 'acceptUnverifiedRisk' records operator risk acceptance"
    )]
    pub action: String,
    #[schemars(description = "Non-nil UUID of the legacy MRF responsibility")]
    pub responsibility_id: String,
    #[serde(default)]
    #[schemars(
        description = "Non-nil UUID of the expected current bucket incarnation (required for 'recheck' and 'acceptUnverifiedRisk'; optional for 'refresh')"
    )]
    pub expected_bucket_incarnation_id: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Must be true for 'acceptUnverifiedRisk' to acknowledge data has not been verified; forbidden for 'refresh' and 'recheck'"
    )]
    pub acknowledge_unverified_data_risk: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Required boolean for 'acceptUnverifiedRisk' acknowledging an unknown source incarnation; forbidden for 'refresh' and 'recheck'"
    )]
    pub acknowledge_unknown_source_incarnation: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Required boolean for 'acceptUnverifiedRisk' acknowledging a bucket incarnation mismatch; forbidden for 'refresh' and 'recheck'"
    )]
    pub acknowledge_bucket_incarnation_mismatch: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Operator justification required for 'acceptUnverifiedRisk' (non-empty, max 1024 UTF-8 bytes); forbidden for 'refresh' and 'recheck'"
    )]
    pub reason: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Ticket or incident reference required for 'acceptUnverifiedRisk' (non-empty, max 256 UTF-8 bytes); forbidden for 'refresh' and 'recheck'"
    )]
    pub reference: Option<String>,
    #[serde(default)]
    #[schemars(description = "Caller-generated non-nil UUID required for 'acceptUnverifiedRisk'")]
    pub request_id: Option<String>,
}

/// Request payload querying the status of one storage pool.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminPoolStatusRequest {
    #[serde(default)]
    #[schemars(description = "Pool to query: its endpoint name or index; omit for every pool")]
    pub pool: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Interpret pool as a zero-based index instead of an endpoint name (default false)"
    )]
    pub by_id: bool,
}

/// The topology change a pool maintenance or preflight call prepares for.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdminTopologyReloadMode {
    /// Add or replace pools in place.
    #[serde(rename = "expand")]
    Expand,
    /// Retire pools and move their data away.
    #[serde(rename = "decommission")]
    Decommission,
}

/// Request payload for putting the cluster into pool maintenance mode.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminPoolMaintenanceEnterRequest {
    #[schemars(
        description = "Topology change the maintenance window prepares for: expand or decommission"
    )]
    pub mode: AdminTopologyReloadMode,
    #[serde(default)]
    #[schemars(description = "Why maintenance is entered, recorded in the maintenance status")]
    pub reason: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Server-side path of a candidate environment config file to evaluate"
    )]
    pub config_file_path: Option<String>,
}

/// Request payload for leaving pool maintenance mode.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminPoolMaintenanceExitRequest {
    #[serde(default)]
    #[schemars(
        description = "Apply the pending topology on exit (default true); false only releases the window"
    )]
    pub apply: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Exit even when preflight checks still report blockers (default false)"
    )]
    pub force: Option<bool>,
    #[serde(default)]
    #[schemars(description = "Override the topology change recorded on entry")]
    pub mode: Option<AdminTopologyReloadMode>,
    #[serde(default)]
    #[schemars(
        description = "Candidate endpoint/volume list to apply, e.g. [\"http://server{1...4}/disk{1...4}\"]"
    )]
    pub volumes: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(
        description = "Candidate endpoint/volume specification string to apply, e.g. http://server{1...4}/disk{1...4}"
    )]
    pub volumes_spec: Option<String>,
    #[serde(default)]
    #[schemars(description = "Server-side path of a candidate environment config file to apply")]
    pub config_file_path: Option<String>,
}

/// Explicit V5 erasure layout for an inline pool candidate.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AdminPoolSpec {
    pub endpoints: Vec<String>,
    pub stripe_width: u32,
    pub standard_parity: u32,
    pub rrs_parity: u32,
}

/// Request payload for the read-only pool config check and reload preflight
/// reports: what a topology with these volumes would look like, and whether
/// the cluster could apply it right now.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminPoolConfigCheckRequest {
    #[serde(default)]
    pub pools: Option<Vec<AdminPoolSpec>>,
    #[serde(default)]
    #[schemars(description = "Topology change to check against: expand or decommission")]
    pub mode: Option<AdminTopologyReloadMode>,
    #[serde(default)]
    #[schemars(
        description = "Candidate endpoint/volume list to evaluate instead of the running config"
    )]
    pub volumes: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(description = "Candidate endpoint/volume specification string to evaluate")]
    pub volumes_spec: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Server-side path of a candidate environment config file to evaluate"
    )]
    pub config_file_path: Option<String>,
}

/// Request payload for starting pool decommission on one or more storage pools.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminPoolDecommissionStartRequest {
    #[schemars(
        description = "One or more pools to decommission: endpoint layout strings (e.g. [\"http://server{1...4}/disk{1...4}\"]) or zero-based pool indices when by_id is true"
    )]
    pub pools: Vec<String>,
    #[serde(default)]
    #[schemars(
        description = "Interpret entries in pools as zero-based pool indices instead of endpoint strings (default false)"
    )]
    pub by_id: bool,
}

/// Request payload targeting one storage pool for decommission cancel or clear.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminPoolDecommissionTargetRequest {
    #[schemars(
        description = "Pool to act on: its endpoint layout string or zero-based pool index when by_id is true"
    )]
    pub pool: String,
    #[serde(default)]
    #[schemars(
        description = "Interpret pool as a zero-based pool index instead of an endpoint string (default false)"
    )]
    pub by_id: bool,
}

/// Request payload for triggering a live storage pool hot-reload.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminPoolReloadRequest {
    #[serde(default)]
    #[schemars(description = "V5 planId from the reviewed pool preflight")]
    pub plan_id: Option<String>,
    #[serde(default)]
    #[schemars(description = "V5 topology etag from the same preflight")]
    pub etag: Option<String>,
    #[serde(default)]
    #[schemars(description = "Topology change mode: expand or decommission")]
    pub mode: Option<AdminTopologyReloadMode>,
    #[serde(default)]
    #[schemars(
        description = "Candidate endpoint/volume list to apply, e.g. [\"http://server{1...4}/disk{1...4}\"]"
    )]
    pub volumes: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(
        description = "Candidate endpoint/volume specification string to apply, e.g. http://server{1...4}/disk{1...4}"
    )]
    pub volumes_spec: Option<String>,
    #[serde(default)]
    #[schemars(description = "Server-side path of a candidate environment config file to apply")]
    pub config_file_path: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Require an active pool maintenance window before reloading (server default when omitted)"
    )]
    pub require_maintenance: Option<bool>,
}

/// Request payload for resetting the scanner cycle recovery state.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminScannerResetCycleStateRequest {
    #[serde(default)]
    #[schemars(
        description = "Reset mode to execute; only 'full-rescan' is accepted by RustFS (default: 'full-rescan')"
    )]
    pub mode: Option<String>,
}

/// Request payload for resetting the scanner usage state.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminScannerResetUsageStateRequest {
    #[serde(default)]
    #[schemars(
        description = "Reset mode to execute; only 'full-rebuild' is accepted by RustFS (default: 'full-rebuild')"
    )]
    pub mode: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Set true to submit an asynchronous durable recovery intent (returns 202 with an intent_id); requires idempotency_key"
    )]
    pub async_mode: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Idempotency key for async usage state reset; required when async_mode is true and forbidden when async_mode is false or omitted"
    )]
    pub idempotency_key: Option<String>,
}

/// Request payload for checking one scanner usage recovery intent.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminScannerUsageRecoveryIntentRequest {
    #[schemars(
        description = "64-character lowercase hexadecimal SHA-256 intent ID returned by an async scanner usage state reset"
    )]
    pub intent_id: String,
}
