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

/// Request payload for the admin per-prefix usage read.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminBucketUsageRequest {
    #[schemars(description = "Name of the S3 bucket to inspect")]
    pub bucket_name: String,
    #[serde(default)]
    #[schemars(description = "Optional prefix to scope the usage to, e.g. reports/2026/")]
    pub prefix: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional cap on the per-prefix entries returned (default 1000, max 10000)"
    )]
    pub max_entries: Option<u32>,
}

/// Request payload naming one bucket for an admin read or write.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminBucketRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for setting a bucket quota.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSetBucketQuotaRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(
        description = "Hard quota in bytes, e.g. 1073741824 for 1 GiB; writes past it answer a quota-exceeded error"
    )]
    pub quota: i64,
}

/// Request payload for exporting the bucket metadata archive.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminExportBucketMetadataRequest {
    #[serde(default)]
    #[schemars(
        description = "Bucket to export. Required when --allowed-buckets is configured; otherwise omission exports every bucket"
    )]
    pub bucket_name: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Set true for an inspection-only archive. The manifest lists unreadable configurations and exported configurations use the _diagnostic/ prefix. RustFS refuses to import diagnostic archives"
    )]
    pub diagnostic: Option<bool>,
    #[schemars(
        description = "Local file path to save the ZIP archive to, replacing any existing file at that path"
    )]
    pub file_path: String,
}

/// Request payload for importing the bucket metadata archive.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminImportBucketMetadataRequest {
    #[schemars(
        description = "Local path of an ordinary bucket metadata ZIP export (maximum 100 MiB compressed). Diagnostic exports cannot be restored"
    )]
    pub file_path: String,
}

/// Request payload for recovering an orphaned bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminRecoverOrphanedBucketRequest {
    #[schemars(description = "Name of the orphaned S3 bucket to recover")]
    pub bucket_name: String,
    #[schemars(
        description = "UUID of the bucket incarnation the recovery expects to retire, e.g. 7b2e1c5a-9f3d-4a8b-b6c1-2e9f0a7d8e4c; the recovery is refused unless the metadata still carries that incarnation"
    )]
    pub expected_incarnation_id: String,
}

/// Request payload for setting the ETag algorithm of a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSetBucketEtagRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(
        description = "ETag algorithm for objects written without Content-MD5: md5 (the default) or xxh3"
    )]
    pub algorithm: String,
}

/// Request payload for configuring the on-demand migration source of a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminOnDemandMigrateRequest {
    #[schemars(description = "Name of the S3 bucket to configure")]
    pub bucket_name: String,
    #[schemars(
        description = "On-demand migration configuration as a JSON object the server validates: provider (aws, azure, gcs, gcs_native, ...), endpoint, region, source bucket, path_style, credentials, tls; see the RustFS admin API for the exact schema"
    )]
    pub config: std::collections::BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    #[schemars(
        description = "Set true to validate and probe the configuration without saving it (the server's dry-run mode)"
    )]
    pub dry_run: Option<bool>,
}

/// Request payload for starting or canceling the on-demand backfill job.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminOnDemandBackfillRequest {
    #[schemars(description = "Name of the S3 bucket whose backfill job is controlled")]
    pub bucket_name: String,
    #[schemars(description = "Control to run: start or cancel")]
    pub operation: String,
    #[serde(default)]
    #[schemars(
        description = "Optional prefix to scope the backfill to, e.g. photos/ (an empty string means no prefix; start only)"
    )]
    pub prefix: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "What to do with a listed key that already exists locally: always (default, a current local version means the key is done) or etag_or_size (re-pull when the recorded source ETag or size differs; start only)"
    )]
    pub skip_existing: Option<String>,
    #[serde(default)]
    #[schemars(description = "Set true to walk the plan without pulling anything (start only)")]
    pub dry_run: Option<bool>,
}

/// Request payload for removing the on-demand migration configuration of a
/// bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminDeleteOnDemandMigrationRequest {
    #[schemars(
        description = "Name of the S3 bucket whose on-demand migration configuration is removed"
    )]
    pub bucket_name: String,
    #[schemars(
        description = "Confirmation: repeat bucket_name exactly, so the removal cannot run on the wrong bucket"
    )]
    pub confirm_bucket: String,
}

/// Request payload for the integrity inventory of a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIntegrityInventoryRequest {
    #[schemars(description = "Name of the S3 bucket to inspect")]
    pub bucket_name: String,
    #[serde(default)]
    #[schemars(description = "Optional prefix to scope the inventory to")]
    pub prefix: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional key the listing continues after (pagination marker)")]
    pub key_marker: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional version marker that pairs with key_marker")]
    pub version_marker: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional page size (default 100)")]
    pub limit: Option<i32>,
}

/// Request payload for creating an integrity job.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIntegrityJobCreateRequest {
    #[schemars(description = "Name of the S3 bucket the job reads from")]
    pub bucket_name: String,
    #[schemars(
        description = "Integrity job request as a JSON object: mode (audit or migrate), items (1-64 objects with key, optional version_id, expected_sha256, and for migrate a distinct target_key), bytes_per_second (64 KiB/s to 1 GiB/s), and max_object_bytes"
    )]
    pub job: std::collections::BTreeMap<String, serde_json::Value>,
}

/// Request payload naming one integrity job of a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIntegrityJobStatusRequest {
    #[schemars(description = "Name of the S3 bucket the job belongs to")]
    pub bucket_name: String,
    #[schemars(description = "UUID of the integrity job")]
    pub job_id: String,
}

/// Request payload for pausing, resuming, or canceling an integrity job.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIntegrityJobControlRequest {
    #[schemars(description = "Name of the S3 bucket the job belongs to")]
    pub bucket_name: String,
    #[schemars(description = "UUID of the integrity job")]
    pub job_id: String,
    #[schemars(description = "Control to run: pause, resume, or cancel")]
    pub operation: String,
}

/// Request payload for setting the durability tier override of a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSetBucketDurabilityRequest {
    #[schemars(description = "Name of the S3 bucket to configure")]
    pub bucket_name: String,
    #[schemars(
        description = "Durability override tier: strict, file-sync, relaxed, or none (system buckets cannot carry an override)"
    )]
    pub mode: String,
}

/// Request payload for checking whether a hypothetical operation fits inside a bucket's quota.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminQuotaCheckRequest {
    #[schemars(description = "Name of the S3 bucket to check")]
    pub bucket_name: String,
    #[schemars(
        description = "Operation to simulate: PUT, PUTOBJECT, POST, POSTOBJECT, COPY, COPYOBJECT, DELETE, or DELETEOBJECT"
    )]
    pub operation_type: String,
    #[schemars(description = "Hypothetical operation size in bytes")]
    pub operation_size: u64,
}

/// Request payload reading the gateway key inventory.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminGatewayKeyInventoryRequest {
    #[serde(default)]
    #[schemars(
        description = "Bucket to scan. Required under --allowed-buckets; otherwise omission scans every bucket"
    )]
    pub bucket_name: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Maximum number of findings to list, 1-10000 (default 1000); the counts stay complete when findings are cut"
    )]
    pub max_findings: Option<u32>,
}
