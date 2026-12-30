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
use serde::Deserialize;
use serde_json::Value;

// ---------------------------------------------------------------------------
// Account MFA, Usage & OIDC Runtime
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminGetAccountUsageRequest {
    #[schemars(description = "Optional view selector (e.g. 'SUMMARY' or 'DETAIL').")]
    pub view: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminEnrollAccountMfaRequest {
    #[schemars(
        description = "Current secret key. Required together with `code` only when replacing an active MFA factor; omit both for initial enrollment."
    )]
    pub current_secret_key: Option<String>,
    #[schemars(
        description = "Active MFA TOTP or recovery code. Required together with `current_secret_key` only when replacing an active MFA factor."
    )]
    pub code: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminMfaCodeRequest {
    #[schemars(description = "One-time TOTP verification code or recovery code.")]
    pub code: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminDisableAccountMfaRequest {
    #[schemars(description = "Caller's current secret key.")]
    pub current_secret_key: String,
    #[schemars(description = "Active MFA TOTP or recovery code.")]
    pub code: String,
}

// ---------------------------------------------------------------------------
// Batch IAM, User Access, Service Account & Plugin Attempt
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminSetUserAccessRequest {
    #[schemars(description = "Target user access key / ID.")]
    pub user: String,
    #[schemars(description = "Conditional ETag from the latest user inspection.")]
    pub etag: String,
    #[schemars(
        description = "Optional full replacement list of policy resource names (e.g. ['policies/readwrite'])."
    )]
    pub policies: Option<Vec<String>>,
    #[schemars(
        description = "Optional list of group resource names to add (e.g. ['groups/devs'])."
    )]
    pub add_groups: Option<Vec<String>>,
    #[schemars(description = "Optional list of group resource names to remove.")]
    pub remove_groups: Option<Vec<String>>,
    #[schemars(description = "Optional UUIDv4 request ID for idempotency.")]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminBatchIamRequest {
    #[schemars(
        description = "Request items array matching the Admin V5 batch schema (each item includes resource name/principal and etag)."
    )]
    pub requests: Vec<Value>,
    #[schemars(
        description = "Optional UUIDv4 request ID for idempotency. Generated when omitted."
    )]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminCreateServiceAccountRequest {
    #[schemars(description = "Parent user resource name (e.g. 'users/alice').")]
    pub parent: String,
    #[schemars(description = "Secret key for the new service account.")]
    pub secret_key: String,
    #[schemars(description = "Optional explicit access key for the service account.")]
    pub access_key: Option<String>,
    #[schemars(description = "Optional inline IAM policy document JSON object.")]
    pub policy: Option<Value>,
    #[schemars(description = "Optional RFC3339 expiration timestamp.")]
    pub expire_time: Option<String>,
    #[schemars(description = "Optional display name.")]
    pub display_name: Option<String>,
    #[schemars(description = "Optional description.")]
    pub description: Option<String>,
    #[schemars(description = "Optional UUIDv4 request ID for idempotency.")]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminIssuePluginAttemptRequest {
    #[schemars(description = "Plugin delegation ID.")]
    pub delegation_id: String,
    #[schemars(description = "Tenant identifier.")]
    pub tenant: String,
    #[schemars(description = "Plugin run ID.")]
    pub run_id: String,
    #[schemars(description = "Attempt ID.")]
    pub attempt_id: String,
    #[schemars(description = "Delegation revision.")]
    pub revision: String,
    #[schemars(description = "Deployment identifier.")]
    pub deployment: String,
    #[schemars(description = "Input object descriptor JSON (bucket, object, optional versionId).")]
    pub input: Value,
    #[schemars(description = "Output bucket name.")]
    pub output_bucket: String,
    #[schemars(description = "Output key prefix.")]
    pub output_prefix: String,
    #[schemars(description = "Attempt credential TTL duration string (e.g. '300s').")]
    pub ttl: String,
}

// ---------------------------------------------------------------------------
// Operations, Node Control, Profiling, License, Diagnostics & Logs/Metrics
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminListOperationsRequest {
    #[schemars(description = "Optional resource target filter.")]
    pub target: Option<String>,
    #[schemars(description = "Optional V5 filter expression.")]
    pub filter: Option<String>,
    #[schemars(description = "Optional maximum number of operations per page.")]
    pub page_size: Option<u32>,
    #[schemars(description = "Optional pagination token from a previous page.")]
    pub page_token: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminOperationIdRequest {
    #[schemars(description = "Operation ID (with or without the 'operations/' prefix).")]
    pub operation_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminListOperationResultsRequest {
    #[schemars(description = "Operation ID (with or without the 'operations/' prefix).")]
    pub operation_id: String,
    #[schemars(description = "Optional filter expression.")]
    pub filter: Option<String>,
    #[schemars(description = "Optional maximum number of results per page.")]
    pub page_size: Option<u32>,
    #[schemars(description = "Optional pagination token.")]
    pub page_token: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminNodeControlRequest {
    #[schemars(description = "Target node identifier (without the 'nodes/' prefix).")]
    pub node: String,
    #[schemars(description = "Conditional ETag of the node or cluster revision.")]
    pub etag: String,
    #[schemars(description = "Human-readable audit reason for this node action.")]
    pub reason: String,
    #[schemars(description = "Optional UUIDv4 request ID for idempotency.")]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminCreateProfileRequest {
    #[schemars(description = "Profile kind (e.g. 'THREADS').")]
    pub kind: String,
    #[schemars(description = "Profiling duration string (e.g. '30s').")]
    pub duration: String,
    #[schemars(description = "Optional UUIDv4 request ID for idempotency.")]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminStopProfileRequest {
    #[schemars(description = "Profile ID (without the 'profiles/' prefix).")]
    pub profile_id: String,
    #[schemars(description = "Conditional ETag from the profile resource.")]
    pub etag: String,
    #[schemars(description = "Optional UUIDv4 request ID for idempotency.")]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminImportServerLicenseRequest {
    #[schemars(description = "Signed license payload string to import.")]
    pub license: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminCreateDiagnosticReportRequest {
    #[schemars(description = "Diagnostic sections to collect.")]
    pub sections: Vec<String>,
    #[schemars(description = "Optional collection duration string (e.g. '10s').")]
    pub duration: Option<String>,
    #[schemars(description = "Optional UUIDv4 request ID for idempotency.")]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminObservationQueryRequest {
    #[schemars(description = "Optional RFC3339 inclusive start timestamp.")]
    pub start_time: Option<String>,
    #[schemars(description = "Optional RFC3339 exclusive end timestamp.")]
    pub end_time: Option<String>,
    #[schemars(description = "Optional V5 filter expression.")]
    pub filter: Option<String>,
    #[schemars(description = "Optional maximum entries per page.")]
    pub page_size: Option<u32>,
    #[schemars(description = "Optional pagination token.")]
    pub page_token: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminGetTopLocksRequest {
    #[schemars(description = "Optional maximum number of top locks to return.")]
    pub count: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminGetPoolRequest {
    #[schemars(
        description = "Pool identifier (64-char hex pool ID, without the 'pools/' prefix)."
    )]
    pub pool_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminUploadIdRequest {
    #[schemars(description = "Upload identifier (without the 'uploads/' prefix).")]
    pub upload_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminDeleteUploadRequest {
    #[schemars(description = "Upload identifier (without the 'uploads/' prefix).")]
    pub upload_id: String,
    #[schemars(description = "Conditional ETag from the upload resource.")]
    pub etag: String,
    #[schemars(description = "Optional UUIDv4 request ID for idempotency.")]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminArtifactIdRequest {
    #[schemars(description = "Artifact identifier (without the 'artifacts/' prefix).")]
    pub artifact_id: String,
}

// ---------------------------------------------------------------------------
// Heal Jobs, Responsibilities, Delete Residues & Scanner Config/Progress
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminGetHealJobRequest {
    #[schemars(description = "Heal job ID (without the 'healJobs/' prefix).")]
    pub job_id: String,
    #[schemars(description = "Optional maximum findings per page.")]
    pub page_size: Option<u32>,
    #[schemars(description = "Optional pagination token.")]
    pub page_token: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminCancelHealJobRequest {
    #[schemars(description = "Heal job ID (without the 'healJobs/' prefix).")]
    pub job_id: String,
    #[schemars(description = "Conditional ETag from the heal job.")]
    pub etag: String,
    #[schemars(description = "Optional UUIDv4 request ID for idempotency.")]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminListNodeHealResponsibilitiesRequest {
    #[schemars(description = "Node identifier (without the 'nodes/' prefix).")]
    pub node: String,
    #[schemars(description = "Optional filter expression.")]
    pub filter: Option<String>,
    #[schemars(description = "Optional maximum entries per page.")]
    pub page_size: Option<u32>,
    #[schemars(description = "Optional pagination token.")]
    pub page_token: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminHealResponsibilityActionV5Request {
    #[schemars(
        description = "Heal responsibility ID (without the 'healResponsibilities/' prefix)."
    )]
    pub responsibility_id: String,
    #[schemars(description = "Expected revision token from the latest inspection.")]
    pub expected_revision: String,
    #[schemars(description = "Expected bucket incarnation UUID.")]
    pub expected_bucket_incarnation_id: String,
    #[schemars(description = "Optional UUIDv4 request ID for idempotency.")]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminAcceptHealUnverifiedRiskRequest {
    #[schemars(
        description = "Heal responsibility ID (without the 'healResponsibilities/' prefix)."
    )]
    pub responsibility_id: String,
    #[schemars(description = "Expected revision token from the latest inspection.")]
    pub expected_revision: String,
    #[schemars(description = "Expected bucket incarnation UUID.")]
    pub expected_bucket_incarnation_id: String,
    #[schemars(description = "Explicit acknowledgment of unverified data risk (must be true).")]
    pub acknowledge_unverified_data_risk: bool,
    #[schemars(description = "Optional acknowledgment of unknown source incarnation.")]
    pub acknowledge_unknown_source_incarnation: Option<bool>,
    #[schemars(description = "Optional acknowledgment of bucket incarnation mismatch.")]
    pub acknowledge_bucket_incarnation_mismatch: Option<bool>,
    #[schemars(description = "Human-readable audit reason.")]
    pub reason: String,
    #[schemars(description = "Ticket or incident reference.")]
    pub reference: String,
    #[schemars(description = "Optional UUIDv4 request ID for idempotency.")]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminInspectDeleteResidueRequest {
    #[schemars(description = "Bucket name.")]
    pub bucket_name: String,
    #[schemars(description = "Object key.")]
    pub object: String,
    #[schemars(description = "Zero-based pool index.")]
    pub pool: u32,
    #[schemars(description = "Zero-based erasure set index.")]
    pub set: u32,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminListDeleteResiduesRequest {
    #[schemars(description = "Optional bucket name filter.")]
    pub bucket_name: Option<String>,
    #[schemars(description = "Optional filter expression.")]
    pub filter: Option<String>,
    #[schemars(description = "Optional view selector.")]
    pub view: Option<String>,
    #[schemars(description = "Optional maximum items per page (V5 pageSize).")]
    pub page_size: Option<u32>,
    #[schemars(description = "Optional pagination token (V5 pageToken).")]
    pub page_token: Option<String>,
    #[schemars(description = "Optional inventory cursor.")]
    pub cursor: Option<String>,
    #[schemars(description = "Optional inventory limit.")]
    pub limit: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminGetDeleteResidueRequest {
    #[schemars(description = "Delete residue ID (without the 'deleteResidues/' prefix).")]
    pub residue_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminDiscardDeleteResidueRequest {
    #[schemars(description = "Delete residue ID (without the 'deleteResidues/' prefix).")]
    pub residue_id: String,
    #[schemars(description = "Expected fingerprint from the delete residue inspection.")]
    pub expected_fingerprint: String,
    #[schemars(description = "Optional view selector for the response.")]
    pub view: Option<String>,
    #[schemars(description = "Optional UUIDv4 request ID for idempotency.")]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminUpdateScannerConfigRequest {
    #[schemars(
        description = "Optional scanner speed preset ('fastest', 'fast', 'default', 'slow', 'slowest')."
    )]
    pub speed: Option<String>,
    #[schemars(description = "Optional max concurrent erasure set scans.")]
    pub max_concurrent_set_scans: Option<u64>,
    #[schemars(description = "Optional max concurrent disk scans.")]
    pub max_concurrent_disk_scans: Option<u64>,
    #[schemars(description = "Optional walkers per disk.")]
    pub walkers_per_disk: Option<u64>,
    #[schemars(
        description = "Optional disk I/O budget in IOPS (stringified integer or 'unlimited')."
    )]
    pub disk_io_budget_iops: Option<String>,
    #[schemars(
        description = "Optional disk I/O budget in bytes/sec (stringified integer or 'unlimited')."
    )]
    pub disk_io_budget_bytes_per_sec: Option<String>,
}

// ---------------------------------------------------------------------------
// Config Sections, KMS Config Patch, Tier Mutations & Site Replication Extensions
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminGetConfigSectionRequest {
    #[schemars(
        description = "Configuration section identifier (without the 'configSections/' prefix, e.g. 'scanner' or 'api:default')."
    )]
    pub section: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminUpdateConfigSectionRequest {
    #[schemars(
        description = "Configuration section identifier (without the 'configSections/' prefix)."
    )]
    pub section: String,
    #[schemars(description = "Conditional ETag from GET configSections/{section}.")]
    pub etag: String,
    #[schemars(description = "Comma-separated updateMask (e.g. 'values' or 'values,secrets').")]
    pub update_mask: String,
    #[schemars(description = "Optional non-secret key/value map.")]
    pub values: Option<Value>,
    #[schemars(description = "Optional secret key/value map.")]
    pub secrets: Option<Value>,
    #[schemars(description = "Optional UUIDv4 request ID for idempotency.")]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminResetConfigSectionRequest {
    #[schemars(
        description = "Configuration section identifier (without the 'configSections/' prefix)."
    )]
    pub section: String,
    #[schemars(description = "Conditional ETag from GET configSections/{section}.")]
    pub etag: String,
    #[schemars(description = "Keys to reset to defaults.")]
    pub keys: Vec<String>,
    #[schemars(description = "Optional UUIDv4 request ID for idempotency.")]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminUpdateConfigurationRequest {
    #[schemars(description = "Conditional ETag from GET configuration.")]
    pub etag: String,
    #[schemars(description = "Comma-separated updateMask (e.g. 'sections').")]
    pub update_mask: String,
    #[schemars(description = "Array of SectionInput objects to apply.")]
    pub sections: Vec<Value>,
    #[schemars(description = "Optional UUIDv4 request ID for idempotency.")]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminKmsUpdateConfigRequest {
    #[schemars(description = "Conditional ETag from GET kms/config.")]
    pub etag: String,
    #[schemars(description = "New default KMS key ID.")]
    pub default_key: String,
    #[schemars(description = "Optional updateMask (defaults to 'defaultKey').")]
    pub update_mask: Option<String>,
    #[schemars(description = "Optional UUIDv4 request ID for idempotency.")]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminGetTierMutationRequest {
    #[schemars(description = "Tier name / ID.")]
    pub tier: String,
    #[schemars(description = "Mutation ID.")]
    pub mutation_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminCancelTierMutationRequest {
    #[schemars(description = "Tier name / ID.")]
    pub tier: String,
    #[schemars(description = "Mutation ID.")]
    pub mutation_id: String,
    #[schemars(description = "Conditional ETag from the tier mutation.")]
    pub etag: String,
    #[schemars(description = "Optional UUIDv4 request ID for idempotency.")]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminGetSiteAdminEndpointRequest {
    #[schemars(description = "Target site deployment UUID.")]
    pub deployment_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminRegisterSiteAdminEndpointRequest {
    #[schemars(description = "Site S3 data endpoint URL.")]
    pub data_endpoint: String,
    #[schemars(description = "Site admin listener endpoint URL.")]
    pub admin_endpoint: String,
    #[schemars(description = "Optional PEM CA certificate bundle for the data endpoint.")]
    pub data_ca_cert_pem: Option<String>,
    #[schemars(description = "Optional PEM CA certificate bundle for the admin endpoint.")]
    pub admin_ca_cert_pem: Option<String>,
    #[schemars(description = "Admin access key for verifying registration.")]
    pub access_key: String,
    #[schemars(description = "Admin secret key for verifying registration.")]
    pub secret_key: String,
    #[schemars(description = "Expected deployment UUID of the target site.")]
    pub expected_deployment_id: String,
    #[schemars(description = "Expected revision integer for optimistic concurrency.")]
    pub expected_revision: u64,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminGetSiteRepairStatusV5Request {
    #[schemars(
        description = "Optional site resource name filter (e.g. 'replicationSites/<uuid>')."
    )]
    pub site: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminTestSiteNetworkRequest {
    #[schemars(
        description = "List of replication site resource names to test (e.g. ['replicationSites/<uuid>'])."
    )]
    pub sites: Vec<String>,
    #[schemars(description = "Test duration string (e.g. '5s').")]
    pub duration: String,
    #[schemars(description = "Optional UUIDv4 request ID for idempotency.")]
    pub request_id: Option<String>,
}

// ---------------------------------------------------------------------------
// Bucket Provisioning, Settings, Rules, KV, Integrity, Objects, Legacy Repair & Vectors
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminProvisionBucketRequest {
    #[schemars(description = "Bucket name to provision.")]
    pub bucket_name: String,
    #[schemars(description = "Whether to enable bucket versioning.")]
    pub versioning: bool,
    #[schemars(description = "Whether to enable Object Lock.")]
    pub object_lock: bool,
    #[schemars(description = "Optional default Object Lock retention JSON ({mode, days|years}).")]
    pub retention: Option<Value>,
    #[schemars(description = "Optional initial quota JSON ({limitBytes, reservationProtocol?}).")]
    pub quota: Option<Value>,
    #[schemars(
        description = "Optional UUIDv4 request ID for idempotency. Generated when omitted."
    )]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminResumeBucketProvisioningRequest {
    #[schemars(description = "Bucket setup ID (without the 'bucketSetups/' prefix).")]
    pub setup_id: String,
    #[schemars(description = "Conditional ETag from the setup resource.")]
    pub etag: String,
    #[schemars(
        description = "Optional UUIDv4 request ID for idempotency. Generated when omitted."
    )]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminDeleteBucketV5Request {
    #[schemars(description = "Bucket name to delete.")]
    pub bucket_name: String,
    #[schemars(description = "Conditional ETag from the bucket resource.")]
    pub etag: String,
    #[schemars(description = "Optional UUIDv4 request ID for idempotency.")]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminGetBucketSettingsRequest {
    #[schemars(description = "Bucket name.")]
    pub bucket_name: String,
    #[schemars(description = "Optional view selector (e.g. 'NAVIGATION' or 'FULL').")]
    pub view: Option<String>,
    #[schemars(description = "Optional comma-separated list of sections to include.")]
    pub sections: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminUpdateBucketSettingsRequest {
    #[schemars(description = "Bucket name.")]
    pub bucket_name: String,
    #[schemars(
        description = "Update mask naming the setting section (e.g. 'tags', 'cors', 'encryption', 'policy', 'objectLock', 'versioning')."
    )]
    pub update_mask: String,
    #[schemars(
        description = "V5 UpdateBucket*SettingsRequest JSON payload (including name/etag and the targeted section field)."
    )]
    pub body: Value,
    #[schemars(description = "Optional UUIDv4 request ID for idempotency.")]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminClearBucketSettingRequest {
    #[schemars(description = "Bucket name.")]
    pub bucket_name: String,
    #[schemars(
        description = "V5 ClearBucket*SettingRequest JSON payload (including section and etag)."
    )]
    pub body: Value,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminBucketNameV5Request {
    #[schemars(description = "Bucket name.")]
    pub bucket_name: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminSaveBucketLifecycleRuleRequest {
    #[schemars(description = "Bucket name.")]
    pub bucket_name: String,
    #[schemars(description = "Rule kind: 'STANDARD' or 'HOURLY'.")]
    pub kind: String,
    #[schemars(description = "Intent: 'CREATE' or 'UPDATE'.")]
    pub intent: String,
    #[schemars(description = "Optional existing rule ID when intent is 'UPDATE'.")]
    pub rule_id: Option<String>,
    #[schemars(description = "Conditional ETag from GET buckets/{bucket}/lifecycle.")]
    pub etag: String,
    #[schemars(
        description = "Rule definition JSON matching StandardLifecycleRule or HourlyLifecycleRule."
    )]
    pub rule: Value,
    #[schemars(description = "Optional UUIDv4 request ID for idempotency.")]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminRemoveBucketLifecycleRuleRequest {
    #[schemars(description = "Bucket name.")]
    pub bucket_name: String,
    #[schemars(description = "Rule kind: 'STANDARD' or 'HOURLY'.")]
    pub kind: String,
    #[schemars(description = "Rule ID to remove.")]
    pub rule_id: String,
    #[schemars(description = "Conditional ETag from GET buckets/{bucket}/lifecycle.")]
    pub etag: String,
    #[schemars(description = "Optional UUIDv4 request ID for idempotency.")]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminSaveBucketNotificationRuleRequest {
    #[schemars(description = "Bucket name.")]
    pub bucket_name: String,
    #[schemars(description = "Intent: 'CREATE' or 'UPDATE'.")]
    pub intent: String,
    #[schemars(description = "Optional existing rule ID when intent is 'UPDATE'.")]
    pub rule_id: Option<String>,
    #[schemars(description = "Conditional ETag from GET buckets/{bucket}/notifications.")]
    pub etag: String,
    #[schemars(description = "NotificationRule JSON object.")]
    pub rule: Value,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminRemoveBucketNotificationRuleRequest {
    #[schemars(description = "Bucket name.")]
    pub bucket_name: String,
    #[schemars(description = "Rule ID to remove.")]
    pub rule_id: String,
    #[schemars(description = "Conditional ETag from GET buckets/{bucket}/notifications.")]
    pub etag: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminSaveBucketReplicationRuleRequest {
    #[schemars(description = "Bucket name.")]
    pub bucket_name: String,
    #[schemars(description = "Intent: 'CREATE' or 'UPDATE'.")]
    pub intent: String,
    #[schemars(description = "Optional existing rule ID when intent is 'UPDATE'.")]
    pub rule_id: Option<String>,
    #[schemars(description = "Conditional ETag from GET buckets/{bucket}/replication.")]
    pub etag: String,
    #[schemars(description = "SaveReplicationRule JSON object.")]
    pub rule: Value,
    #[schemars(description = "SaveReplicationDestination JSON object.")]
    pub destination: Value,
    #[schemars(
        description = "Optional UUIDv4 request ID for idempotency. Generated when omitted."
    )]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminRemoveBucketReplicationRuleRequest {
    #[schemars(description = "Bucket name.")]
    pub bucket_name: String,
    #[schemars(description = "Rule ID to remove.")]
    pub rule_id: String,
    #[schemars(description = "Conditional ETag from GET buckets/{bucket}/replication.")]
    pub etag: String,
    #[schemars(description = "Optional UUIDv4 request ID for idempotency.")]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminCreateIntegrityJobRequest {
    #[schemars(description = "Bucket name.")]
    pub bucket_name: String,
    #[schemars(description = "Integrity job mode (e.g. 'AUDIT' or 'MIGRATE').")]
    pub mode: String,
    #[schemars(description = "Optional object key prefix.")]
    pub prefix: Option<String>,
    #[schemars(description = "Optional specific object version ID.")]
    pub version_id: Option<String>,
    #[schemars(description = "Optional UUIDv4 request ID for idempotency.")]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminGetKvOverviewRequest {
    #[schemars(description = "Bucket name.")]
    pub bucket_name: String,
    #[schemars(description = "Whether to include a sample of KV entries.")]
    pub include_sample: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminVerifyKvEntryReadRequest {
    #[schemars(description = "Bucket name.")]
    pub bucket_name: String,
    #[schemars(description = "Literal KV entry key to verify.")]
    pub key: String,
    #[schemars(description = "Binding ETag from GET buckets/{bucket}/kvOverview.")]
    pub binding_etag: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminListObjectEntriesRequest {
    #[schemars(description = "Bucket name.")]
    pub bucket_name: String,
    #[schemars(description = "Optional key prefix.")]
    pub prefix: Option<String>,
    #[schemars(description = "Optional hierarchy delimiter (e.g. '/').")]
    pub delimiter: Option<String>,
    #[schemars(description = "Optional deleted view mode.")]
    pub deleted_view: Option<String>,
    #[schemars(description = "Optional search filter.")]
    pub search: Option<String>,
    #[schemars(description = "Optional maximum entries per page.")]
    pub page_size: Option<u32>,
    #[schemars(description = "Optional pagination token.")]
    pub page_token: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminSearchObjectVersionsRequest {
    #[schemars(description = "Bucket name.")]
    pub bucket_name: String,
    #[schemars(description = "Literal object key.")]
    pub object: String,
    #[schemars(description = "Optional maximum versions per page.")]
    pub page_size: Option<u32>,
    #[schemars(description = "Optional pagination token.")]
    pub page_token: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminInspectObjectMetadataRequest {
    #[schemars(description = "Bucket name.")]
    pub bucket_name: String,
    #[schemars(description = "Literal object key.")]
    pub object: String,
    #[schemars(description = "Optional object version ID.")]
    pub version_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminModifyObjectTagsRequest {
    #[schemars(description = "Bucket name.")]
    pub bucket_name: String,
    #[schemars(description = "Literal object key.")]
    pub object: String,
    #[schemars(description = "Optional object version ID.")]
    pub version_id: Option<String>,
    #[schemars(description = "Conditional ETag from objects:inspect.")]
    pub etag: String,
    #[schemars(description = "Optional list of tag objects ({key, value}) to upsert.")]
    pub upsert: Option<Vec<Value>>,
    #[schemars(description = "Optional list of tag keys to remove.")]
    pub remove: Option<Vec<String>>,
    #[schemars(description = "Optional UUIDv4 request ID for idempotency.")]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminCreateObjectDeletionRequest {
    #[schemars(description = "Bucket name.")]
    pub bucket_name: String,
    #[schemars(
        description = "V5 CreateObjectDeletionRequest JSON body (scope EXACT|PREFIX|SELECTION, confirm: true, etc.)."
    )]
    pub body: Value,
    #[schemars(
        description = "Optional UUIDv4 request ID for idempotency. Generated when omitted."
    )]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminCreateObjectTransferRequest {
    #[schemars(description = "Source bucket name.")]
    pub source_bucket: String,
    #[schemars(description = "Literal source object key.")]
    pub source_object: String,
    #[schemars(description = "Optional source object version ID.")]
    pub source_version_id: Option<String>,
    #[schemars(description = "Destination bucket name.")]
    pub destination_bucket: String,
    #[schemars(description = "Literal destination object key.")]
    pub destination_object: String,
    #[schemars(description = "Transfer mode: 'COPY' or 'MOVE'.")]
    pub mode: String,
    #[schemars(description = "Optional expected source content ETag precondition.")]
    pub expected_source_content_etag: Option<String>,
    #[schemars(
        description = "Optional UUIDv4 request ID for idempotency. Generated when omitted."
    )]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminGetLegacyReplicaMetadataRequest {
    #[schemars(description = "Bucket name.")]
    pub bucket_name: String,
    #[schemars(description = "Optional key prefix.")]
    pub prefix: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminRepairLegacyReplicaMetadataRequest {
    #[schemars(description = "Plan ID returned by admin_get_legacy_replica_metadata.")]
    pub plan_id: String,
    #[schemars(description = "ETag returned by admin_get_legacy_replica_metadata.")]
    pub etag: String,
    #[schemars(description = "When true, validates the plan without mutating metadata.")]
    pub validate_only: bool,
    #[schemars(description = "Optional UUIDv4 request ID for idempotency.")]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminRepairReplicaMetadataRequest {
    #[schemars(description = "Bucket name.")]
    pub bucket_name: String,
    #[schemars(description = "Literal object key.")]
    pub object: String,
    #[schemars(description = "Exact object version ID.")]
    pub version_id: String,
    #[schemars(description = "Expected digest for optimistic verification.")]
    pub expected_digest: String,
    #[schemars(description = "ReplicaRepairEvidence JSON object.")]
    pub metadata: Value,
    #[schemars(description = "Human-readable audit reason.")]
    pub reason: String,
    #[schemars(description = "Optional UUIDv4 request ID for idempotency.")]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminRepairReplicaTagsRequest {
    #[schemars(description = "Bucket name.")]
    pub bucket_name: String,
    #[schemars(description = "Literal object key.")]
    pub object: String,
    #[schemars(description = "Exact object version ID.")]
    pub version_id: String,
    #[schemars(description = "Expected digest for optimistic verification.")]
    pub expected_digest: String,
    #[schemars(description = "Replacement tags array ([{key, value}]).")]
    pub tags: Vec<Value>,
    #[schemars(description = "Optional UUIDv4 request ID for idempotency.")]
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminCheckVectorKeysRequest {
    #[schemars(description = "Vector bucket name.")]
    pub vector_bucket_name: String,
    #[schemars(description = "Vector index name.")]
    pub index_name: String,
    #[schemars(description = "Vector keys to check for existence.")]
    pub keys: Vec<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdminQueryVectorsByKeyRequest {
    #[schemars(description = "Vector bucket name.")]
    pub vector_bucket_name: String,
    #[schemars(description = "Vector index name.")]
    pub index_name: String,
    #[schemars(description = "Reference vector key to query neighbors for.")]
    pub key: String,
    #[schemars(description = "Number of nearest neighbors to return (topK).")]
    pub top_k: u32,
    #[schemars(description = "Optional metadata filter JSON object.")]
    pub filter: Option<Value>,
    #[schemars(description = "Optional hybrid text clause JSON ({metadataKey, text}).")]
    pub text: Option<Value>,
    #[schemars(description = "Whether to include vector metadata in matches.")]
    pub return_metadata: Option<bool>,
    #[schemars(description = "Optional maximum results per page.")]
    pub page_size: Option<u32>,
    #[schemars(description = "Optional pagination token.")]
    pub page_token: Option<String>,
}
