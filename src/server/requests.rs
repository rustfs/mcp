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

use crate::s3_client::{GetObjectOptions, PresignMethod};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Request payload for listing objects in a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListObjectsRequest {
    pub bucket_name: String,
    #[serde(default)]
    #[schemars(description = "Optional prefix to filter objects")]
    pub prefix: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional character used to group keys, e.g. '/' for directory-style browsing (returns common prefixes as Directories)"
    )]
    pub delimiter: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional maximum number of keys to return per page (1-1000, default 1000)"
    )]
    pub max_keys: Option<i32>,
    #[serde(default)]
    #[schemars(
        description = "Optional token from a previous truncated response's next_continuation_token to fetch the next page"
    )]
    pub continuation_token: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional key to start listing after (ignored when a continuation token is provided)"
    )]
    pub start_after: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Request URL encoding for keys which cannot appear in XML. Keys and common prefixes are decoded when the response declares URL encoding."
    )]
    pub encoding_type: Option<String>,
    #[serde(default)]
    #[schemars(description = "Ask the listing to name each object's owner (default: false)")]
    pub fetch_owner: bool,
}

/// Request payload for the legacy ListObjects V1 listing of a bucket,
/// whose pages continue on a key marker instead of a continuation token.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListObjectsV1Request {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[serde(default)]
    #[schemars(description = "Optional prefix to filter objects")]
    pub prefix: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional character used to group keys, e.g. '/' for directory-style browsing (returns common prefixes as Directories)"
    )]
    pub delimiter: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional maximum number of keys to return per page (1-1000, default 1000)"
    )]
    pub max_keys: Option<i32>,
    #[serde(default)]
    #[schemars(
        description = "Optional key to start listing after: the marker of the previous page (default: the start of the listing)"
    )]
    pub marker: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional S3 response encoding: url. Names and key pagination markers are decoded when the backend declares URL encoding"
    )]
    pub encoding_type: Option<String>,
}

/// Request payload for listing the accessible buckets.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListBucketsRequest {
    #[serde(default)]
    #[schemars(description = "Optional prefix: only buckets whose names begin with it are listed")]
    pub prefix: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional maximum number of buckets to return per page")]
    pub max_buckets: Option<i32>,
    #[serde(default)]
    #[schemars(
        description = "Optional token from a previous truncated response's next_continuation_token, to fetch the next page"
    )]
    pub continuation_token: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional region: only buckets in it are listed")]
    pub bucket_region: Option<String>,
}

/// Request payload for uploading a file to S3.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct UploadFileRequest {
    #[schemars(description = "Path to the local file to upload")]
    pub local_file_path: String,
    #[schemars(description = "Name of the S3 bucket to upload to")]
    pub bucket_name: String,
    #[schemars(description = "S3 object key (path/filename in the bucket)")]
    pub object_key: String,
    #[serde(default)]
    #[schemars(description = "Optional content type (auto-detected if not specified)")]
    pub content_type: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional storage class (STANDARD, REDUCED_REDUNDANCY, etc.)")]
    pub storage_class: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional cache control header")]
    pub cache_control: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional user metadata key-value pairs stored with the object (x-amz-meta-*)"
    )]
    pub metadata: Option<std::collections::HashMap<String, String>>,
    #[serde(default)]
    #[schemars(
        description = "Optional server-side encryption: AES256, aws:kms, or aws:kms:dsse (exact spelling, case-sensitive); not together with the SSE-C pair"
    )]
    pub server_side_encryption: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional content disposition header (e.g. attachment; filename=x)")]
    pub content_disposition: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional content encoding header (e.g. gzip)")]
    pub content_encoding: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional content language header (e.g. en-US)")]
    pub content_language: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional KMS key ID to encrypt the object with when server_side_encryption is aws:kms or aws:kms:dsse"
    )]
    pub kms_key_id: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional URL-encoded key=value tag set to store on the object, e.g. tier=critical&env=prod (a set that is not made of such pairs is refused)"
    )]
    pub tagging: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional ETag or wildcard; the write only replaces the object if its ETag matches, otherwise it fails with a precondition error"
    )]
    pub if_match: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional ETag or wildcard; `*` only creates the object if none exists yet, which keeps a write from overwriting one"
    )]
    pub if_none_match: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Checksum the object is stored with; the tool computes the value: CRC32, CRC32C, SHA1, SHA256, or CRC64NVME (exact spelling, case-sensitive)"
    )]
    pub checksum_algorithm: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Serve the object with SSE-C: the algorithm is AES256 (exact spelling); sse_customer_key goes with it, and neither goes together with server_side_encryption or kms_key_id (TLS recommended; RustFS answers requests over plain HTTP)"
    )]
    pub sse_customer_algorithm: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "SSE-C customer key: a base64-encoded 32-byte key; the key's MD5 is computed locally"
    )]
    pub sse_customer_key: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Retention mode stored with the version: GOVERNANCE or COMPLIANCE (requires object_lock_retain_until_date and a bucket with Object Lock enabled)"
    )]
    pub object_lock_mode: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "ISO 8601 or HTTP-date moment until which the version stays retained (requires object_lock_mode; the storage requires it to lie in the future)"
    )]
    pub object_lock_retain_until_date: Option<String>,
    #[serde(default)]
    #[schemars(description = "Legal hold stored with the version: ON or OFF")]
    pub object_lock_legal_hold_status: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Serves a redirect from the object when it is requested through the bucket's website endpoint (e.g. /another-key)"
    )]
    pub website_redirect_location: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Expires header served with the object: an ISO 8601 timestamp or an HTTP date (e.g. Sat, 05 Jan 2030 00:00:00 GMT); an unparseable value is refused"
    )]
    pub expires: Option<String>,
}

/// Request payload for uploading inline content to S3.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct UploadContentRequest {
    #[schemars(
        description = "Text content to store as the object body (creates or replaces the object)"
    )]
    pub content: String,
    #[schemars(description = "Name of the S3 bucket to upload to")]
    pub bucket_name: String,
    #[schemars(description = "S3 object key (path/filename in the bucket)")]
    pub object_key: String,
    #[serde(default)]
    #[schemars(
        description = "Optional content type (detected from the object key extension, falling back to text/plain)"
    )]
    pub content_type: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional storage class (STANDARD, REDUCED_REDUNDANCY, etc.)")]
    pub storage_class: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional cache control header")]
    pub cache_control: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional user metadata key-value pairs stored with the object (x-amz-meta-*)"
    )]
    pub metadata: Option<std::collections::HashMap<String, String>>,
    #[serde(default)]
    #[schemars(
        description = "Optional server-side encryption: AES256, aws:kms, or aws:kms:dsse (exact spelling, case-sensitive); not together with the SSE-C pair"
    )]
    pub server_side_encryption: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional content disposition header (e.g. attachment; filename=x)")]
    pub content_disposition: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional content encoding header (e.g. gzip)")]
    pub content_encoding: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional content language header (e.g. en-US)")]
    pub content_language: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional KMS key ID to encrypt the object with when server_side_encryption is aws:kms or aws:kms:dsse"
    )]
    pub kms_key_id: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional URL-encoded key=value tag set to store on the object, e.g. tier=critical&env=prod (a set that is not made of such pairs is refused)"
    )]
    pub tagging: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional ETag or wildcard; the write only replaces the object if its ETag matches, otherwise it fails with a precondition error"
    )]
    pub if_match: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional ETag or wildcard; `*` only creates the object if none exists yet, which keeps a write from overwriting one"
    )]
    pub if_none_match: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Checksum the object is stored with; the tool computes the value: CRC32, CRC32C, SHA1, SHA256, or CRC64NVME (exact spelling, case-sensitive)"
    )]
    pub checksum_algorithm: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Serve the object with SSE-C: the algorithm is AES256 (exact spelling); sse_customer_key goes with it, and neither goes together with server_side_encryption or kms_key_id (TLS recommended; RustFS answers requests over plain HTTP)"
    )]
    pub sse_customer_algorithm: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "SSE-C customer key: a base64-encoded 32-byte key; the key's MD5 is computed locally"
    )]
    pub sse_customer_key: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Retention mode stored with the version: GOVERNANCE or COMPLIANCE (requires object_lock_retain_until_date and a bucket with Object Lock enabled)"
    )]
    pub object_lock_mode: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "ISO 8601 or HTTP-date moment until which the version stays retained (requires object_lock_mode; the storage requires it to lie in the future)"
    )]
    pub object_lock_retain_until_date: Option<String>,
    #[serde(default)]
    #[schemars(description = "Legal hold stored with the version: ON or OFF")]
    pub object_lock_legal_hold_status: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Serves a redirect from the object when it is requested through the bucket's website endpoint (e.g. /another-key)"
    )]
    pub website_redirect_location: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Expires header served with the object: an ISO 8601 timestamp or an HTTP date (e.g. Sat, 05 Jan 2030 00:00:00 GMT); an unparseable value is refused"
    )]
    pub expires: Option<String>,
}

/// Request payload for creating a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CreateBucketRequest {
    #[schemars(description = "Name of the S3 bucket to create")]
    pub bucket_name: String,
    #[serde(default)]
    #[schemars(
        description = "Optional: create the bucket with Object Lock enabled, which also turns on versioning. Object Lock can only be enabled when the bucket is created and cannot be turned off afterwards (default: false)"
    )]
    pub object_lock_enabled: Option<bool>,
}

/// Request payload for checking that a bucket exists.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct HeadBucketRequest {
    #[schemars(description = "Name of the S3 bucket to check")]
    pub bucket_name: String,
}

/// Request payload for reading a bucket's region.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketLocationRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for reading a bucket policy.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketPolicyRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for replacing a bucket policy.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutBucketPolicyRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(
        description = "The complete bucket policy as a JSON resource policy document (Version + Statement array). Replaces the current policy"
    )]
    pub policy: std::collections::BTreeMap<String, serde_json::Value>,
}

/// Request payload for removing a bucket policy.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteBucketPolicyRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for reading whether a bucket's policy grants public access.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketPolicyStatusRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for reading a bucket's public access block configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetPublicAccessBlockRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for setting the public access block configuration of a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutPublicAccessBlockRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[serde(default)]
    #[schemars(
        description = "Reject new ACLs that grant public access and object/bucket puts that carry a public ACL (default false)"
    )]
    pub block_public_acls: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Ignore public ACLs on existing objects and buckets while authorizing requests (default false)"
    )]
    pub ignore_public_acls: Option<bool>,
    #[serde(default)]
    #[schemars(description = "Reject bucket policies that grant public access (default false)")]
    pub block_public_policy: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Restrict access to the bucket to authorized users and service principals only, whatever the bucket policy allows (default false)"
    )]
    pub restrict_public_buckets: Option<bool>,
}

/// Request payload for removing a bucket's public access block configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeletePublicAccessBlockRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for reading a bucket's ownership controls.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketOwnershipControlsRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for setting who owns the objects uploaded to a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutBucketOwnershipControlsRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(
        description = "Who owns the objects uploaded to the bucket: \"BucketOwnerPreferred\" (the bucket owner unless the upload carries an ACL saying otherwise), \"ObjectWriter\" (the uploading account), or \"BucketOwnerEnforced\" (the bucket owner always, with ACLs disabled - the default of new AWS S3 buckets)"
    )]
    pub object_ownership: crate::s3_client::BucketObjectOwnership,
}

/// Request payload for removing a bucket's ownership controls.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteBucketOwnershipControlsRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for reading a bucket's request payment configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketRequestPaymentRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for setting who pays for the requests to a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutBucketRequestPaymentRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(
        description = "Who pays for the requests to the bucket: \"BucketOwner\" (the default) or \"Requester\". Only AWS S3 enforces requester pays, where callers must then authenticate and cover the request and data-transfer costs and anonymous access is disabled; RustFS stores the setting without enforcing it"
    )]
    pub payer: crate::s3_client::BucketPayer,
}

/// Request payload for reading a bucket's transfer acceleration configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketAccelerateConfigurationRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for setting the transfer acceleration status of a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutBucketAccelerateConfigurationRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(
        description = "Acceleration status to set: \"Enabled\" lets requests use the bucket's acceleration endpoints (on AWS S3, billed accelerated data-transfer charges on top of storage), \"Suspended\" stops using them while keeping the endpoints reserved"
    )]
    pub status: crate::s3_client::BucketAccelerateStatus,
}

/// Request payload for deleting a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteBucketRequest {
    #[schemars(description = "Name of the S3 bucket to delete")]
    pub bucket_name: String,
}

/// Request payload for reading a bucket's versioning configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketVersioningRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for enabling or suspending bucket versioning.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutBucketVersioningRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(
        description = "Versioning state to set: 'enabled' keeps every version of every object, 'suspended' stops creating new versions while keeping the existing ones"
    )]
    pub status: crate::s3_client::BucketVersioningStatus,
}

/// Request payload for listing object versions.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListObjectVersionsRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[serde(default)]
    #[schemars(description = "Optional prefix to filter keys")]
    pub prefix: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional character used to group keys, e.g. '/' for directory-style browsing (returns common prefixes as Directories)"
    )]
    pub delimiter: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional maximum number of entries (versions + delete markers) to return per page (1-1000, default 1000)"
    )]
    pub max_keys: Option<i32>,
    #[serde(default)]
    #[schemars(
        description = "Optional key marker from a previous truncated response's next_key_marker to fetch the next page"
    )]
    pub key_marker: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional version ID marker from a previous truncated response's next_version_id_marker (used together with key_marker)"
    )]
    pub version_id_marker: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional S3 response encoding: url. Names and key pagination markers are decoded when the backend declares URL encoding"
    )]
    pub encoding_type: Option<String>,
}

/// Request payload for permanently deleting specific object versions.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteObjectVersionsRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[serde(default)]
    #[schemars(
        description = "Delete GOVERNANCE-retained versions even before their retention expires; needs the bypass permission and does not touch COMPLIANCE retention (default false)"
    )]
    pub bypass_governance_retention: Option<bool>,
    #[schemars(
        description = "Object versions to delete permanently (key + version ID pairs from list_object_versions; delete markers count as versions; up to 1000 per request)"
    )]
    pub versions: Vec<crate::s3_client::ObjectVersion>,
}

/// Request payload for reading a bucket's Object Lock configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketLockConfigurationRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for setting the default retention of an Object Lock bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutBucketLockConfigurationRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[serde(default)]
    #[schemars(
        description = "Retention mode applied to every new object version: 'GOVERNANCE' (users with the s3:BypassGovernanceRetention permission can shorten it) or 'COMPLIANCE' (cannot be shortened or removed until it expires); omit it together with days and years to remove the default retention"
    )]
    pub mode: Option<crate::s3_client::ObjectLockRetentionMode>,
    #[serde(default)]
    #[schemars(
        description = "Retention period in days (at least 1); set exactly one of days and years"
    )]
    pub days: Option<i32>,
    #[serde(default)]
    #[schemars(
        description = "Retention period in years (at least 1); set exactly one of days and years"
    )]
    pub years: Option<i32>,
}

/// Request payload for reading an object version's retention.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetObjectRetentionRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(description = "S3 object key (path/filename in the bucket)")]
    pub object_key: String,
    #[serde(default)]
    #[schemars(
        description = "Optional version ID to read the retention of a specific version (default: the current version)"
    )]
    pub version_id: Option<String>,
}

/// Request payload for setting an object version's retention.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutObjectRetentionRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(description = "S3 object key (path/filename in the bucket)")]
    pub object_key: String,
    #[schemars(
        description = "Retention mode: 'GOVERNANCE' (users with the s3:BypassGovernanceRetention permission can shorten it) or 'COMPLIANCE' (cannot be shortened or removed until it expires)"
    )]
    pub mode: crate::s3_client::ObjectLockRetentionMode,
    #[schemars(
        description = "Moment until which the object version stays retained, as an ISO 8601 UTC timestamp, e.g. \"2030-01-01T00:00:00Z\"; must lie in the future"
    )]
    pub retain_until: String,
    #[serde(default)]
    #[schemars(
        description = "Optional: allow shortening an existing GOVERNANCE retention; requires the s3:BypassGovernanceRetention permission (default: false)"
    )]
    pub bypass_governance_retention: bool,
    #[serde(default)]
    #[schemars(
        description = "Optional version ID to set the retention of a specific version (default: the current version)"
    )]
    pub version_id: Option<String>,
}

/// Request payload for reading an object version's legal hold.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetObjectLegalHoldRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(description = "S3 object key (path/filename in the bucket)")]
    pub object_key: String,
    #[serde(default)]
    #[schemars(
        description = "Optional version ID to read the legal hold of a specific version (default: the current version)"
    )]
    pub version_id: Option<String>,
}

/// Request payload for setting an object version's legal hold.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutObjectLegalHoldRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(description = "S3 object key (path/filename in the bucket)")]
    pub object_key: String,
    #[schemars(
        description = "Legal hold status to set: 'ON' stops the version from being deleted or overwritten until the hold is removed, 'OFF' removes the hold"
    )]
    pub status: crate::s3_client::ObjectLockLegalHoldStatus,
    #[serde(default)]
    #[schemars(
        description = "Optional version ID to set the legal hold of a specific version (default: the current version)"
    )]
    pub version_id: Option<String>,
}

/// Request payload for reading/downloading an object.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetObjectRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(description = "S3 object key (path/filename in the bucket)")]
    pub object_key: String,
    #[serde(default)]
    #[schemars(description = "Optional version ID for versioned objects")]
    pub version_id: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional part number (1-10000) to read one part of a multipart object instead of the whole object (both modes); mutually exclusive with range; anything outside 1-10000 fails locally"
    )]
    pub part_number: Option<i32>,
    #[serde(default)]
    #[schemars(
        description = "Optional byte range to read - one range per request: 'bytes=0-1023', 'bytes=1024-' (to the end), or 'bytes=-1024' (the last 1024 bytes); partial read, supported in both modes; mutually exclusive with part_number"
    )]
    pub range: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional ETag or wildcard; the read succeeds only if the object's ETag matches, otherwise it fails with a precondition error"
    )]
    pub if_match: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional ETag or wildcard; the read succeeds only if the object's ETag differs, otherwise it fails with a not-modified error"
    )]
    pub if_none_match: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional timestamp - ISO 8601 (2030-01-05T00:00:00Z) or the HTTP date the listings report as Last Modified (Sat, 05 Jan 2030 00:00:00 GMT); the read succeeds only if the object was modified after this time, otherwise it fails with a not-modified error"
    )]
    pub if_modified_since: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional timestamp in the same two spellings; the read succeeds only if the object was not modified after this time, otherwise it fails with a precondition error"
    )]
    pub if_unmodified_since: Option<String>,
    #[serde(default = "default_operation_mode")]
    #[schemars(
        description = "Operation mode: read (return content) or download (save to local file)"
    )]
    pub mode: GetObjectMode,
    #[serde(default)]
    #[schemars(description = "Local file path for download mode (required when mode is download)")]
    pub local_path: Option<String>,
    #[serde(default = "default_max_content_size")]
    #[schemars(
        description = "Maximum content size to read into memory in bytes for read mode (default: 1MB, at most 100MB); a larger object fails instead of flooding the caller - download mode takes objects of any size"
    )]
    pub max_content_size: usize,
    #[serde(default)]
    #[schemars(
        description = "Override the GET response Content-Type without modifying the object"
    )]
    pub response_content_type: Option<String>,
    #[serde(default)]
    #[schemars(description = "Override the GET response Content-Language")]
    pub response_content_language: Option<String>,
    #[serde(default)]
    #[schemars(description = "Override the GET response Expires header (ISO 8601 or HTTP date)")]
    pub response_expires: Option<String>,
    #[serde(default)]
    #[schemars(description = "Override the GET response Cache-Control")]
    pub response_cache_control: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Override the GET response Content-Disposition, e.g. attachment; filename=x"
    )]
    pub response_content_disposition: Option<String>,
    #[serde(default)]
    #[schemars(description = "Override the GET response Content-Encoding")]
    pub response_content_encoding: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Ask the storage backend to return the object checksum for the SDK to verify when supported (both modes)"
    )]
    pub checksum_mode: bool,
    #[serde(default)]
    #[schemars(
        description = "Read an SSE-C-encrypted object: the algorithm is AES256 (exact spelling) and goes together with sse_customer_key (both modes)"
    )]
    pub sse_customer_algorithm: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "SSE-C customer key: the base64-encoded 32-byte key the object was written with; the key's MD5 is computed locally and a bad key fails before the request (both modes)"
    )]
    pub sse_customer_key: Option<String>,
}

impl GetObjectRequest {
    pub(super) fn take_s3_options(&mut self) -> GetObjectOptions {
        GetObjectOptions {
            version_id: self.version_id.take(),
            part_number: self.part_number,
            // Both modes display the requested range in their result.
            range: self.range.clone(),
            if_modified_since: self.if_modified_since.take(),
            if_unmodified_since: self.if_unmodified_since.take(),
            if_match: self.if_match.take(),
            if_none_match: self.if_none_match.take(),
            max_content_size: Some(self.max_content_size),
            response_content_type: self.response_content_type.take(),
            response_content_language: self.response_content_language.take(),
            response_expires: self.response_expires.take(),
            response_cache_control: self.response_cache_control.take(),
            response_content_disposition: self.response_content_disposition.take(),
            response_content_encoding: self.response_content_encoding.take(),
            checksum_mode: self.checksum_mode,
            sse_customer_algorithm: self.sse_customer_algorithm.take(),
            sse_customer_key: self.sse_customer_key.take(),
            sse_customer_key_md5: None,
        }
    }
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub enum GetObjectMode {
    /// Read object content directly and return it in response text.
    #[serde(rename = "read")]
    Read,
    /// Download object content to a local file path.
    #[serde(rename = "download")]
    Download,
}

fn default_operation_mode() -> GetObjectMode {
    GetObjectMode::Read
}
fn default_max_content_size() -> usize {
    1024 * 1024
}

/// Request payload for fetching the torrent file of an object.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetObjectTorrentRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(description = "S3 object key (path/filename in the bucket)")]
    pub object_key: String,
    #[serde(default)]
    #[schemars(
        description = "Optional version ID to fetch the torrent of a specific version (default: the current version)"
    )]
    pub version_id: Option<String>,
    #[schemars(description = "Local file path the torrent file is written to")]
    pub local_path: String,
}

/// Request payload for reading a bucket's logging configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketLoggingRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for enabling server access logging of a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutBucketLoggingRequest {
    #[schemars(description = "Name of the S3 bucket whose requests are recorded")]
    pub bucket_name: String,
    #[schemars(
        description = "Bucket the access logs are written to, e.g. 'my-logs'; it should exist and allow the logging service to write to it"
    )]
    pub target_bucket: String,
    #[serde(default)]
    #[schemars(
        description = "Optional prefix of the keys the logs are stored under, e.g. 'logs/' (default: the root of the target bucket)"
    )]
    pub target_prefix: Option<String>,
}

/// Request payload for disabling server access logging of a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteBucketLoggingRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for reading a bucket's default encryption configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketEncryptionRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for setting the default encryption of a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutBucketEncryptionRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(
        description = "Server-side encryption algorithm for new objects: 'AES256' (SSE-S3), 'aws:kms' (SSE-KMS), or 'aws:kms:dsse' (dual-layer server-side encryption with KMS); exact spelling, case-sensitive"
    )]
    pub sse_algorithm: String,
    #[serde(default)]
    #[schemars(
        description = "Optional KMS key ID, ARN, or alias; only used with the 'aws:kms' and 'aws:kms:dsse' algorithms"
    )]
    pub kms_key_id: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional Bucket Key setting, which reduces KMS request costs; only supported with the 'aws:kms' algorithm (S3 does not apply Bucket Keys to 'AES256' or 'aws:kms:dsse')"
    )]
    pub bucket_key_enabled: Option<bool>,
}

/// Request payload for removing the default encryption of a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteBucketEncryptionRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for deleting a single object.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteObjectRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(description = "S3 object key (path/filename in the bucket)")]
    pub object_key: String,
    #[serde(default)]
    #[schemars(description = "Optional version ID for versioned objects")]
    pub version_id: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Delete a GOVERNANCE-retained version even before its retention expires; needs the bypass permission and does not touch COMPLIANCE retention (default false)"
    )]
    pub bypass_governance_retention: Option<bool>,
}

/// Request payload for reading a bucket's access control policy.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketAclRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for applying a canned ACL to a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutBucketAclRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(
        description = "Canned ACL to apply: 'private' (only the owner has access), 'public-read' (everyone may read), 'public-read-write' (everyone may read and write), or 'authenticated-read' (any authenticated account may read)"
    )]
    pub acl: crate::s3_client::CannedAcl,
}

/// Request payload for reading an object version's access control policy.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetObjectAclRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(description = "S3 object key (path/filename in the bucket)")]
    pub object_key: String,
    #[serde(default)]
    #[schemars(
        description = "Optional version ID to read the ACL of a specific version (default: the current version)"
    )]
    pub version_id: Option<String>,
}

/// Request payload for applying a canned ACL to an object version.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutObjectAclRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(description = "S3 object key (path/filename in the bucket)")]
    pub object_key: String,
    #[schemars(
        description = "Canned ACL to apply: 'private' (only the owner has access), 'public-read' (everyone may read), 'public-read-write' (everyone may read and write), 'authenticated-read' (any authenticated account may read), 'bucket-owner-read' (the bucket owner may read), or 'bucket-owner-full-control' (the bucket owner gets full control)"
    )]
    pub acl: crate::s3_client::CannedAcl,
    #[serde(default)]
    #[schemars(
        description = "Optional version ID to set the ACL of a specific version (default: the current version)"
    )]
    pub version_id: Option<String>,
}

/// Request payload for batch-deleting objects.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteObjectsRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(description = "Object keys to delete permanently (up to 1000 keys per request)")]
    pub object_keys: Vec<String>,
    #[serde(default)]
    #[schemars(
        description = "Delete GOVERNANCE-retained versions even before their retention expires; needs the bypass permission and does not touch COMPLIANCE retention (default false)"
    )]
    pub bypass_governance_retention: Option<bool>,
}

/// Request payload for reading a bucket's notification configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketNotificationRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for replacing a bucket's notification configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutBucketNotificationRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(
        description = "The complete notification configuration; it replaces the current one. Each rule names a destination (lambda, queue, or topic), the ARN to deliver to, at least one S3 event, and an optional key prefix/suffix filter"
    )]
    pub rules: Vec<crate::s3_client::NotificationRule>,
}

/// Request payload for removing a bucket's notification configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteBucketNotificationRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for server-side object copy.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CopyObjectRequest {
    #[schemars(description = "Name of the source S3 bucket")]
    pub source_bucket: String,
    #[schemars(description = "Source S3 object key")]
    pub source_key: String,
    #[schemars(description = "Name of the destination S3 bucket")]
    pub destination_bucket: String,
    #[schemars(description = "Destination S3 object key")]
    pub destination_key: String,
    #[serde(default)]
    #[schemars(
        description = "Optional destination checksum algorithm: CRC32, CRC32C, CRC64NVME, MD5, SHA1, SHA256, SHA512, XXHASH3, XXHASH64, or XXHASH128. Omit it to inherit the source checksum when available"
    )]
    pub checksum_algorithm: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional content type override (applied with REPLACE metadata directive)"
    )]
    pub content_type: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional storage class override (STANDARD, REDUCED_REDUNDANCY, etc.)"
    )]
    pub storage_class: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional cache control header override")]
    pub cache_control: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional version ID of the source object; copies that specific version instead of the latest one (find version IDs with list_object_versions)"
    )]
    pub source_version_id: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional user metadata key-value pairs to store on the copy instead of the source's metadata (x-amz-*, applied with REPLACE metadata directive)"
    )]
    pub metadata: Option<std::collections::HashMap<String, String>>,
    #[serde(default)]
    #[schemars(
        description = "Optional content disposition header override (e.g. attachment; filename=x)"
    )]
    pub content_disposition: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional content encoding header override (e.g. gzip)")]
    pub content_encoding: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional content language header override (e.g. en-US)")]
    pub content_language: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Copy only if the source object's ETag matches; the copy fails with a precondition error otherwise"
    )]
    pub copy_source_if_match: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Copy only if the source object's ETag differs; the copy fails with a precondition error otherwise"
    )]
    pub copy_source_if_none_match: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Copy only if the source object was modified after this date - ISO 8601 (2030-01-05T00:00:00Z) or the HTTP date the listings report as Last Modified (Sat, 05 Jan 2030 00:00:00 GMT); the copy fails with a precondition error otherwise, and an unparseable value is refused"
    )]
    pub copy_source_if_modified_since: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Copy only if the source object was not modified after this date - ISO 8601 (2030-01-05T00:00:00Z) or the HTTP date the listings report as Last Modified (Sat, 05 Jan 2030 00:00:00 GMT); the copy fails with a precondition error otherwise, and an unparseable value is refused"
    )]
    pub copy_source_if_unmodified_since: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Server-side encryption of the copy: AES256, aws:kms, or aws:kms:dsse (exact spelling, case-sensitive)"
    )]
    pub server_side_encryption: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "KMS key ID to encrypt the copy with (requires server_side_encryption of aws:kms or aws:kms:dsse)"
    )]
    pub kms_key_id: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "URL-encoded key=value tag set to store on the copy, e.g. tier=critical&env=prod (a set that is not made of such pairs is refused); requires tagging_directive of REPLACE"
    )]
    pub tagging: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Whether the copy keeps the source tags (COPY) or replaces them (REPLACE); tagging requires REPLACE"
    )]
    pub tagging_directive: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Store the copy with SSE-C: the algorithm is AES256 (exact spelling) and goes together with sse_customer_key; neither goes together with server_side_encryption or kms_key_id"
    )]
    pub sse_customer_algorithm: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "The base64-encoded 32-byte customer key the copy is stored with, together with sse_customer_algorithm; the key's MD5 is computed locally and a malformed key fails before the request"
    )]
    pub sse_customer_key: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Read an SSE-C-encrypted source object: the algorithm is AES256 (exact spelling) and goes together with copy_source_sse_customer_key; a source written with a customer key answers 400 without the pair"
    )]
    pub copy_source_sse_customer_algorithm: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "The base64-encoded 32-byte key the source object was written with, together with copy_source_sse_customer_algorithm; the key's MD5 is computed locally and a malformed key fails before the request"
    )]
    pub copy_source_sse_customer_key: Option<String>,
}

/// Request payload for reading a bucket's website configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketWebsiteRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for replacing a bucket's website configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutBucketWebsiteRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[serde(default)]
    #[schemars(
        description = "Suffix of the key served when a request ends with '/', e.g. 'index.html'; required unless redirect_all_requests_to is set"
    )]
    pub index_document_suffix: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional key of the document served for errors, e.g. 'errors/404.html'"
    )]
    pub error_document_key: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional host that every request is redirected to instead of serving documents, as {\"host_name\": \"www.example.com\", \"protocol\": \"HTTPS\"}; cannot be combined with the other settings"
    )]
    pub redirect_all_requests_to: Option<crate::s3_client::RedirectAllRequestsTo>,
    #[serde(default)]
    #[schemars(
        description = "Optional rules that redirect requests whose key starts with a given prefix, each as {\"key_prefix_equals\": \"docs/\", \"replace_key_prefix_with\": \"documents/\"}"
    )]
    pub routing_rules: Vec<crate::s3_client::RoutingRule>,
}

/// Request payload for deleting a bucket's website configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteBucketWebsiteRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for reading a bucket's lifecycle configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketLifecycleRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for replacing a bucket's lifecycle configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutBucketLifecycleRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(
        description = "The complete lifecycle configuration (1-1000 rules); it replaces the current configuration. Every rule needs a status and at least one action"
    )]
    pub rules: Vec<crate::s3_client::LifecycleRule>,
}

/// Request payload for removing a bucket's lifecycle configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteBucketLifecycleRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for reading a bucket's replication configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketReplicationRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for replacing a bucket's replication configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutBucketReplicationRequest {
    #[schemars(description = "Name of the S3 bucket to replicate from")]
    pub bucket_name: String,
    #[schemars(
        description = "Who copies, as an ARN: an IAM role on AWS S3, e.g. \"arn:aws:iam::123456789012:role/replicator\"; on MinIO and RustFS the ARN of a replication target configured on the server, e.g. \"arn:rustfs:replication::<deployment-id>:<bucket>\""
    )]
    pub role: String,
    #[schemars(
        description = "The complete replication configuration (1-1000 rules); it replaces the current configuration. Every rule needs a status and a destination bucket that differs from this bucket, and the bucket needs versioning enabled. Buckets whose current configuration holds settings this tool does not model are refused (get_bucket_replication lists them)"
    )]
    pub rules: Vec<crate::s3_client::ReplicationRule>,
}

/// Request payload for removing a bucket's replication configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteBucketReplicationRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for reading the attributes of an object version.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetObjectAttributesRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(description = "S3 object key (path/filename in the bucket)")]
    pub object_key: String,
    #[serde(default)]
    #[schemars(
        description = "Optional version ID to read the attributes of a specific version (default: the current version)"
    )]
    pub version_id: Option<String>,
    #[serde(default)]
    #[schemars(description = "For an SSE-C object, use AES256 together with sse_customer_key")]
    pub sse_customer_algorithm: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Base64-encoded 32-byte SSE-C key, used with sse_customer_algorithm; its MD5 is computed locally"
    )]
    pub sse_customer_key: Option<String>,
}

/// Request payload for retrieving object metadata.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct HeadObjectRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(description = "S3 object key (path/filename in the bucket)")]
    pub object_key: String,
    #[serde(default)]
    #[schemars(description = "Optional version ID for versioned objects")]
    pub version_id: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional part number (1-10000) to read the metadata of one part of a multipart object; the answer reports the part and the total parts count when the storage backend provides them"
    )]
    pub part_number: Option<i32>,
    #[serde(default)]
    #[schemars(
        description = "Ask the storage backend to report the checksums the version was stored with (default false); the answer lists the Base64 checksum values and how part-level checksums combine when the backend provides them"
    )]
    pub checksum_mode: bool,
    #[serde(default)]
    #[schemars(
        description = "Optional ETag; the read succeeds only if the object's ETag matches (412 PreconditionFailed otherwise)"
    )]
    pub if_match: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional ETag or *; the read succeeds only if the object's ETag differs (304 Not Modified on a match)"
    )]
    pub if_none_match: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional timestamp - ISO 8601 (2030-01-05T00:00:00Z) or the HTTP date the listings report as Last Modified (Sat, 05 Jan 2030 00:00:00 GMT); the read succeeds only if the object was modified after this time (304 otherwise)"
    )]
    pub if_modified_since: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional timestamp in the same two spellings; the read succeeds only if the object was not modified after this time (412 otherwise)"
    )]
    pub if_unmodified_since: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Read the metadata of an SSE-C-encrypted object: the algorithm is AES256 (exact spelling) and goes together with sse_customer_key; without the pair such an object answers 400, not its metadata"
    )]
    pub sse_customer_algorithm: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "The base64-encoded 32-byte key an SSE-C-encrypted object was written with, together with sse_customer_algorithm; the key's MD5 is computed locally and a malformed key fails before the request"
    )]
    pub sse_customer_key: Option<String>,
}

/// Request payload for restoring an archived object version.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RestoreObjectRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(description = "S3 object key (path/filename in the bucket)")]
    pub object_key: String,
    #[serde(default)]
    #[schemars(description = "Optional version ID of the archived version to restore")]
    pub version_id: Option<String>,
    #[schemars(
        description = "How many days the retrieved copy stays readable (at least 1), after which only the archive remains"
    )]
    pub days: i32,
    #[serde(default)]
    #[schemars(
        description = "Optional retrieval tier: \"Expedited\" (minutes on AWS S3, archives up to 250 MB, most expensive), \"Standard\" (hours, the default), or \"Bulk\" (half a day or more, cheapest)"
    )]
    pub tier: Option<crate::s3_client::RestoreTier>,
}

/// Request payload for running a SQL query against an object.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SelectObjectContentRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(description = "S3 object key (path/filename in the bucket)")]
    pub object_key: String,
    #[schemars(
        description = "SQL expression to run against the object, e.g. \"SELECT * FROM S3Object s WHERE s._1 > 100\" (CSV columns are s._1, s._2, ... with a header row: the names of the columns)"
    )]
    pub expression: String,
    #[schemars(description = "Format the object is stored in: \"csv\", \"json\", or \"parquet\"")]
    pub input_format: crate::s3_client::SelectInputFormat,
    #[serde(default)]
    #[schemars(
        description = "Compression the object is stored with: \"none\" (the default), \"gzip\", or \"bzip2\"; Parquet objects are never compressed, so anything but none is refused for them"
    )]
    pub input_compression: Option<crate::s3_client::SelectCompression>,
    #[serde(default)]
    #[schemars(
        description = "CSV objects only (refused for the other formats): character separating the fields of a row (default \",\")"
    )]
    pub csv_field_delimiter: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "CSV objects only (refused for the other formats): how the first row is laid out: \"use\" names the columns (the default), \"none\" means no header row, \"ignore\" skips it"
    )]
    pub csv_file_header_info: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "JSON objects only (refused for the other formats): \"lines\" (one JSON value per line, the default) or \"document\" (one JSON document)"
    )]
    pub json_type: Option<crate::s3_client::SelectJsonType>,
    #[serde(default)]
    #[schemars(
        description = "Format the results are rendered in: \"csv\" or \"json\" (default: what the object is stored in, CSV for Parquet)"
    )]
    pub output_format: Option<crate::s3_client::SelectOutputFormat>,
    #[serde(default)]
    #[schemars(
        description = "Uncompressed CSV objects only: first byte of the range the query scans"
    )]
    pub scan_range_start: Option<i64>,
    #[serde(default)]
    #[schemars(
        description = "Uncompressed CSV objects only: last byte of the range the query scans (after scan_range_start)"
    )]
    pub scan_range_end: Option<i64>,
    #[serde(default)]
    #[schemars(
        description = "Cap on the records the tool keeps, in bytes (1024-5242880, default 1048576). A query returning more is cut off and reported as truncated"
    )]
    pub max_output_bytes: Option<i64>,
    #[serde(default)]
    #[schemars(description = "For an SSE-C object, use AES256 together with sse_customer_key")]
    pub sse_customer_algorithm: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Base64-encoded 32-byte SSE-C key, used with sse_customer_algorithm; its MD5 is computed locally"
    )]
    pub sse_customer_key: Option<String>,
}

/// Request payload for reading an object's tags.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetObjectTaggingRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(description = "S3 object key (path/filename in the bucket)")]
    pub object_key: String,
    #[serde(default)]
    #[schemars(
        description = "Optional version ID to read the tags of a specific version (default: the current version)"
    )]
    pub version_id: Option<String>,
}

/// Request payload for replacing an object's tags.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutObjectTaggingRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(description = "S3 object key (path/filename in the bucket)")]
    pub object_key: String,
    #[schemars(
        description = "Tags to attach (key-value pairs, at most 10; keys up to 128 and values up to 256 characters). Replaces every existing tag of the object"
    )]
    pub tags: std::collections::HashMap<String, String>,
    #[serde(default)]
    #[schemars(
        description = "Optional version ID to tag a specific version (default: the current version)"
    )]
    pub version_id: Option<String>,
}

/// Request payload for removing an object's tags.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteObjectTaggingRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(description = "S3 object key (path/filename in the bucket)")]
    pub object_key: String,
    #[serde(default)]
    #[schemars(
        description = "Optional version ID to untag a specific version (default: the current version)"
    )]
    pub version_id: Option<String>,
}

/// Request payload for reading a bucket's tags.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketTaggingRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for replacing a bucket's tags.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutBucketTaggingRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(
        description = "Tags to attach (key-value pairs, at most 50; keys up to 128 and values up to 256 characters). Replaces every existing tag of the bucket"
    )]
    pub tags: std::collections::HashMap<String, String>,
}

/// Request payload for removing a bucket's tags.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteBucketTaggingRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for generating a presigned URL.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PresignUrlRequest {
    #[serde(default)]
    #[schemars(description = "Optional version ID to sign a download of a specific version")]
    pub version_id: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional content type: for put, the URL only accepts uploads that send exactly this Content-Type header"
    )]
    pub content_type: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional Content-Type the download answers with, without changing the stored object"
    )]
    pub response_content_type: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional Content-Disposition the download answers with, e.g. attachment; filename=report.pdf, so a browser saves it under another name"
    )]
    pub response_content_disposition: Option<String>,
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(description = "S3 object key (path/filename in the bucket)")]
    pub object_key: String,
    #[serde(default = "default_presign_method")]
    #[schemars(description = "Operation the URL grants: get (download) or put (upload)")]
    pub method: PresignMethod,
    #[serde(default = "default_presign_expiry")]
    #[schemars(
        description = "URL validity in seconds, clamped to 1-604800 (7 days maximum; default 3600)"
    )]
    pub expires_in_secs: u64,
}

fn default_presign_method() -> PresignMethod {
    PresignMethod::Get
}
fn default_presign_expiry() -> u64 {
    3600
}

/// Request payload for generating a presigned POST policy.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PresignedPostRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[serde(default)]
    #[schemars(
        description = "Exact destination key the upload lands at; give key or key_prefix, not both"
    )]
    pub key: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Destination prefix: the upload may land at any key under it (the form's key field becomes prefix${filename}); give key or key_prefix, not both"
    )]
    pub key_prefix: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional content type the upload must send: the policy binds the form to exactly this Content-Type"
    )]
    pub content_type: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional smallest upload size in bytes the policy accepts, given together with content_length_max"
    )]
    pub content_length_min: Option<i64>,
    #[serde(default)]
    #[schemars(
        description = "Optional largest upload size in bytes the policy accepts, given together with content_length_min"
    )]
    pub content_length_max: Option<i64>,
    #[serde(default = "default_presign_expiry")]
    #[schemars(
        description = "Policy validity in seconds, clamped to 1-604800 (7 days maximum; default 3600)"
    )]
    pub expires_in_secs: u64,
}

/// Request payload for reading a bucket's CORS configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketCorsRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for replacing a bucket's CORS configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutBucketCorsRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(
        description = "Complete CORS configuration that replaces the current one: the rules deciding which origins, HTTP methods, and headers browsers may use (send every rule that should apply, at least one; use delete_bucket_cors to remove the configuration)"
    )]
    pub rules: Vec<crate::s3_client::CorsRule>,
}

/// Request payload for deleting a bucket's CORS configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteBucketCorsRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Extend multipart tool inputs while keeping their existing Rust request types.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct MultipartSseRequest<R> {
    #[serde(flatten)]
    pub(crate) request: R,
    #[serde(default)]
    #[schemars(
        description = "AES256 for the SSE-C destination. Use with sse_customer_key and match the pair supplied at initiation on later requests."
    )]
    pub(crate) sse_customer_algorithm: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Base64-encoded 32-byte destination customer key. The MD5 is computed locally. For a copy, provide a separate copy_source key for an SSE-C source."
    )]
    pub(crate) sse_customer_key: Option<String>,
}

impl<R> From<R> for MultipartSseRequest<R> {
    fn from(request: R) -> Self {
        Self {
            request,
            sse_customer_algorithm: None,
            sse_customer_key: None,
        }
    }
}

/// Tool-only options are flattened so legacy public request structs keep
/// their existing fields and callers can still construct them by literal.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct MultipartToolRequest<R, E> {
    #[serde(flatten)]
    pub(crate) multipart: MultipartSseRequest<R>,
    #[serde(flatten)]
    pub(crate) extra: E,
}

impl<R, E: Default> From<R> for MultipartToolRequest<R, E> {
    fn from(request: R) -> Self {
        Self {
            multipart: request.into(),
            extra: E::default(),
        }
    }
}

#[derive(Default, Deserialize, JsonSchema)]
pub(crate) struct MultipartInitChecksumInput {
    #[schemars(
        description = "Checksum type (FULL_OBJECT or COMPOSITE) used with the explicit checksum_algorithm. FULL_OBJECT supports CRC32, CRC32C and CRC64NVME; CRC64NVME does not support COMPOSITE."
    )]
    pub(crate) checksum_type: Option<String>,
}

#[derive(Default, Deserialize, JsonSchema)]
pub(crate) struct MultipartCompleteOptionsInput {
    #[schemars(
        description = "Expected checksum of the entire assembled object, with algorithm (CRC32, CRC32C or CRC64NVME) and standard Base64 value. Use only for an upload initiated with FULL_OBJECT and the same algorithm. Not a per-part checksum."
    )]
    pub(crate) expected_checksum: Option<crate::s3_client::Checksum>,
    #[schemars(
        description = "Complete only if the destination's current ETag matches this value. Use the ETag as returned by S3. Do not combine with if_none_match."
    )]
    pub(crate) if_match: Option<String>,
    #[schemars(
        description = "Use only \"*\" to complete only when the destination has no current object. Do not combine with if_match."
    )]
    pub(crate) if_none_match: Option<String>,
}

#[derive(Default, Deserialize, JsonSchema)]
pub(crate) struct MultipartCopySourceInput {
    #[schemars(description = "Copy only if the selected source object's ETag matches this value.")]
    pub(crate) copy_source_if_match: Option<String>,
    #[schemars(
        description = "Copy only if the selected source object's ETag differs from this value."
    )]
    pub(crate) copy_source_if_none_match: Option<String>,
    #[schemars(
        description = "Copy only if the selected source object was modified after this date (ISO 8601 or HTTP-date)."
    )]
    pub(crate) copy_source_if_modified_since: Option<String>,
    #[schemars(
        description = "Copy only if the selected source object was not modified after this date (ISO 8601 or HTTP-date)."
    )]
    pub(crate) copy_source_if_unmodified_since: Option<String>,
}

/// Request payload for initiating a multipart upload.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct InitiateMultipartUploadRequest {
    #[schemars(description = "Name of the S3 bucket to upload to")]
    pub bucket_name: String,
    #[schemars(description = "S3 object key (destination path)")]
    pub object_key: String,
    #[serde(default)]
    #[schemars(description = "Optional content type of the final object")]
    pub content_type: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional storage class (STANDARD, REDUCED_REDUNDANCY, etc.)")]
    pub storage_class: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional cache control header")]
    pub cache_control: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional user metadata key-value pairs stored with the final object (x-amz-meta-*)"
    )]
    pub metadata: Option<std::collections::HashMap<String, String>>,
    #[serde(default)]
    #[schemars(
        description = "Optional server-side encryption applied to every part and the final object: AES256, aws:kms, or aws:kms:dsse (exact spelling, case-sensitive)"
    )]
    pub server_side_encryption: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional KMS key ID to encrypt with when server_side_encryption is aws:kms or aws:kms:dsse"
    )]
    pub kms_key_id: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional URL-encoded key=value tag set to store on the object once it is assembled, e.g. tier=critical&env=prod (a set that is not made of such pairs is refused)"
    )]
    pub tagging: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional content disposition header of the final object (e.g. attachment; filename=x)"
    )]
    pub content_disposition: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional content encoding header of the final object (e.g. gzip)")]
    pub content_encoding: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional content language header of the final object (e.g. en-US)")]
    pub content_language: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional checksum algorithm the object is stored with (the storage computes each part's): CRC32, CRC32C, SHA1, SHA256, or CRC64NVME (exact spelling, case-sensitive)"
    )]
    pub checksum_algorithm: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional retention mode stored with the version: GOVERNANCE or COMPLIANCE (requires object_lock_retain_until_date and a bucket with Object Lock enabled)"
    )]
    pub object_lock_mode: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional ISO 8601 or HTTP-date moment until which the version stays retained (requires object_lock_mode; the storage requires it to lie in the future)"
    )]
    pub object_lock_retain_until_date: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional legal hold stored with the version: ON or OFF")]
    pub object_lock_legal_hold_status: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional redirect served from the object when it is requested through the bucket's website endpoint (e.g. /another-key)"
    )]
    pub website_redirect_location: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional Expires header served with the object: an ISO 8601 timestamp or an HTTP date (e.g. Sat, 05 Jan 2030 00:00:00 GMT)"
    )]
    pub expires: Option<String>,
}

/// A part recorded for multipart upload completion.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CompletedPartInput {
    #[schemars(description = "Part number (1-10000)")]
    pub part_number: i32,
    #[schemars(description = "ETag returned by upload_part for this part")]
    pub etag: String,
}

/// MCP input for a completed part with an optional backend checksum.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CompletedPartWithChecksum {
    #[serde(flatten)]
    pub part: CompletedPartInput,
    #[serde(default)]
    #[schemars(
        description = "Algorithm and Base64 checksum value returned for this part by upload_part or upload_part_copy. Include this for every part in a composite-checksum upload"
    )]
    pub checksum: Option<crate::s3_client::Checksum>,
}

/// Request payload for uploading one multipart part from a local file.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct UploadPartRequest {
    #[schemars(
        description = "Path to the local file to upload as this part (the whole file is sent as one part)"
    )]
    pub local_file_path: String,
    #[schemars(description = "Name of the S3 bucket to upload to")]
    pub bucket_name: String,
    #[schemars(description = "S3 object key of the final object")]
    pub object_key: String,
    #[schemars(description = "Upload ID returned by initiate_multipart_upload")]
    pub upload_id: String,
    #[schemars(description = "Part number (1-10000)")]
    pub part_number: i32,
    #[serde(default)]
    #[schemars(
        description = "Optional checksum algorithm of this part - the tool computes the value: CRC32, CRC32C, SHA1, SHA256, or CRC64NVME. Set it to the algorithm the multipart upload was created with: such an upload only accepts parts carrying a checksum of that algorithm"
    )]
    pub checksum_algorithm: Option<String>,
}

/// Request payload for completing a multipart upload.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CompleteMultipartUploadRequest<P = CompletedPartInput> {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(description = "S3 object key of the final object")]
    pub object_key: String,
    #[schemars(description = "Upload ID returned by initiate_multipart_upload")]
    pub upload_id: String,
    #[schemars(
        description = "Parts to assemble, in any order (sorted by part number automatically)"
    )]
    pub parts: Vec<P>,
}

/// Request payload for aborting a multipart upload.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AbortMultipartUploadRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(description = "S3 object key of the final object")]
    pub object_key: String,
    #[schemars(description = "Upload ID returned by initiate_multipart_upload")]
    pub upload_id: String,
}

/// Request payload for listing uploaded parts of a multipart upload.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListPartsRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(description = "S3 object key of the final object")]
    pub object_key: String,
    #[schemars(description = "Upload ID returned by initiate_multipart_upload")]
    pub upload_id: String,
}

/// Request payload for listing the in-progress multipart uploads of a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListMultipartUploadsRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[serde(default)]
    #[schemars(description = "Optional prefix to filter the keys of in-progress uploads")]
    pub prefix: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional character used to group keys, e.g. '/' for directory-style browsing (returns common prefixes as Directories)"
    )]
    pub delimiter: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional maximum number of uploads to return per page (1-1000, default 1000)"
    )]
    pub max_uploads: Option<i32>,
    #[serde(default)]
    #[schemars(
        description = "Optional key marker from a previous truncated response's next_key_marker to fetch the next page"
    )]
    pub key_marker: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional upload ID marker from a previous truncated response's next_upload_id_marker (used together with key_marker)"
    )]
    pub upload_id_marker: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional S3 response encoding: url. Names and the next key marker are decoded when the backend declares URL encoding; upload IDs are unchanged"
    )]
    pub encoding_type: Option<String>,
}

/// Request payload for uploading one multipart part by copying an existing object.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct UploadPartCopyRequest {
    #[schemars(description = "Name of the S3 bucket of the multipart upload")]
    pub bucket_name: String,
    #[schemars(description = "S3 object key of the final object")]
    pub object_key: String,
    #[schemars(description = "Upload ID returned by initiate_multipart_upload")]
    pub upload_id: String,
    #[schemars(description = "Part number (1-10000)")]
    pub part_number: i32,
    #[schemars(description = "Name of the bucket holding the source object")]
    pub source_bucket: String,
    #[schemars(description = "Source S3 object key")]
    pub source_key: String,
    #[serde(default)]
    #[schemars(
        description = "Optional version ID of the source object; copies that specific version instead of the latest one"
    )]
    pub source_version_id: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional byte range of the source object copied as this part, as \"<start>-<end>\" (zero-based, inclusive byte offsets), e.g. \"0-5242879\" for the first 5 MB (5,242,880 bytes); when omitted the whole source object becomes the part"
    )]
    pub range: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Read an SSE-C-encrypted source object: the algorithm is AES256 (exact spelling) and goes together with copy_source_sse_customer_key; a source written with a customer key answers 400 without the pair"
    )]
    pub copy_source_sse_customer_algorithm: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "The base64-encoded 32-byte key the source object was written with, together with copy_source_sse_customer_algorithm; the key's MD5 is computed locally and a malformed key fails before the request"
    )]
    pub copy_source_sse_customer_key: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_object_request_defaults() {
        let request = GetObjectRequest {
            bucket_name: "test-bucket".to_string(),
            object_key: "test-key".to_string(),
            version_id: None,
            part_number: None,
            range: None,
            if_match: None,
            if_none_match: None,
            if_modified_since: None,
            if_unmodified_since: None,
            mode: default_operation_mode(),
            local_path: None,
            max_content_size: default_max_content_size(),
            response_content_type: None,
            response_content_language: None,
            response_expires: None,
            response_cache_control: None,
            response_content_disposition: None,
            response_content_encoding: None,
            checksum_mode: false,
            sse_customer_algorithm: None,
            sse_customer_key: None,
        };

        assert_eq!(request.bucket_name, "test-bucket");
        assert_eq!(request.object_key, "test-key");
        assert!(request.version_id.is_none());
        assert!(request.range.is_none());
        assert!(request.if_modified_since.is_none());
        assert!(request.if_unmodified_since.is_none());
        assert_eq!(request.mode, GetObjectMode::Read);
        assert!(request.local_path.is_none());
        assert_eq!(request.max_content_size, 1024 * 1024);
    }

    #[test]
    fn test_get_object_request_serialization() {
        let request = GetObjectRequest {
            bucket_name: "test-bucket".to_string(),
            object_key: "test-key".to_string(),
            version_id: Some("version123".to_string()),
            part_number: Some(2),
            range: Some("bytes=0-1023".to_string()),
            if_match: None,
            if_none_match: None,
            if_modified_since: Some("2026-11-24T00:00:00Z".to_string()),
            if_unmodified_since: None,
            mode: GetObjectMode::Download,
            local_path: Some("/path/to/file".to_string()),
            max_content_size: 2048,
            response_content_type: None,
            response_content_language: None,
            response_expires: None,
            response_cache_control: None,
            response_content_disposition: None,
            response_content_encoding: None,
            checksum_mode: false,
            sse_customer_algorithm: None,
            sse_customer_key: None,
        };

        let json = serde_json::to_string(&request).unwrap();
        let deserialized: GetObjectRequest = serde_json::from_str(&json).unwrap();

        assert_eq!(request.bucket_name, deserialized.bucket_name);
        assert_eq!(request.object_key, deserialized.object_key);
        assert_eq!(request.version_id, deserialized.version_id);
        assert_eq!(request.part_number, deserialized.part_number);
        assert_eq!(request.range, deserialized.range);
        assert_eq!(request.if_modified_since, deserialized.if_modified_since);
        assert_eq!(request.mode, deserialized.mode);
        assert_eq!(request.local_path, deserialized.local_path);
        assert_eq!(request.max_content_size, deserialized.max_content_size);
    }

    #[test]
    fn test_get_object_request_serde_with_defaults() {
        let json = r#"{
            "bucket_name": "test-bucket",
            "object_key": "test-key"
        }"#;

        let request: GetObjectRequest = serde_json::from_str(json).unwrap();
        assert_eq!(request.bucket_name, "test-bucket");
        assert_eq!(request.object_key, "test-key");
        assert!(request.version_id.is_none());
        assert!(request.part_number.is_none());
        assert!(request.range.is_none());
        assert!(request.if_modified_since.is_none());
        assert!(request.if_unmodified_since.is_none());
        assert_eq!(request.mode, GetObjectMode::Read);
        assert!(request.local_path.is_none());
        assert_eq!(request.max_content_size, 1024 * 1024);
    }

    #[test]
    fn test_default_functions() {
        assert_eq!(default_operation_mode(), GetObjectMode::Read);
        assert_eq!(default_max_content_size(), 1024 * 1024);
    }

    #[test]
    fn test_list_objects_v1_request_deserialization() {
        let full: ListObjectsV1Request = serde_json::from_str(
            r#"{
            "bucket_name": "legacy",
            "prefix": "reports/",
            "delimiter": "/",
            "max_keys": 10,
            "marker": "reports/entry-9",
            "encoding_type": "url"
        }"#,
        )
        .unwrap();
        assert_eq!(full.bucket_name, "legacy");
        assert_eq!(full.prefix.as_deref(), Some("reports/"));
        assert_eq!(full.delimiter.as_deref(), Some("/"));
        assert_eq!(full.max_keys, Some(10));
        assert_eq!(full.marker.as_deref(), Some("reports/entry-9"));
        assert_eq!(full.encoding_type.as_deref(), Some("url"));

        let minimal: ListObjectsV1Request =
            serde_json::from_str(r#"{"bucket_name": "legacy"}"#).unwrap();
        assert!(minimal.prefix.is_none());
        assert!(minimal.delimiter.is_none());
        assert!(minimal.max_keys.is_none());
        assert!(minimal.marker.is_none());
        assert!(minimal.encoding_type.is_none());
    }

    #[test]
    fn test_get_object_torrent_request_deserialization() {
        let request: GetObjectTorrentRequest = serde_json::from_str(
            r#"{
            "bucket_name": "b",
            "object_key": "docs/release.iso",
            "version_id": "v1",
            "local_path": "/tmp/release.iso.torrent"
        }"#,
        )
        .unwrap();
        assert_eq!(request.bucket_name, "b");
        assert_eq!(request.object_key, "docs/release.iso");
        assert_eq!(request.version_id.as_deref(), Some("v1"));
        assert_eq!(request.local_path, "/tmp/release.iso.torrent");

        let minimal: GetObjectTorrentRequest = serde_json::from_str(
            r#"{"bucket_name": "b", "object_key": "k", "local_path": "/tmp/k.torrent"}"#,
        )
        .unwrap();
        assert!(minimal.version_id.is_none());
    }

    #[test]
    fn test_head_object_request_checksum_mode_defaults_to_false() {
        let minimal: HeadObjectRequest =
            serde_json::from_str(r#"{"bucket_name": "b", "object_key": "k"}"#).unwrap();
        assert!(!minimal.checksum_mode);
        assert!(minimal.part_number.is_none());

        let with_checksums: HeadObjectRequest = serde_json::from_str(
            r#"{"bucket_name": "b", "object_key": "k", "checksum_mode": true}"#,
        )
        .unwrap();
        assert!(with_checksums.checksum_mode);
    }

    #[test]
    fn test_get_object_mode_serialization() {
        let read_mode = GetObjectMode::Read;
        let download_mode = GetObjectMode::Download;

        let read_json = serde_json::to_string(&read_mode).unwrap();
        let download_json = serde_json::to_string(&download_mode).unwrap();

        assert_eq!(read_json, r#""read""#);
        assert_eq!(download_json, r#""download""#);

        let read_mode_deser: GetObjectMode = serde_json::from_str(r#""read""#).unwrap();
        let download_mode_deser: GetObjectMode = serde_json::from_str(r#""download""#).unwrap();

        assert_eq!(read_mode_deser, GetObjectMode::Read);
        assert_eq!(download_mode_deser, GetObjectMode::Download);
    }

    #[test]
    fn test_bucket_encryption_request_deserialization() {
        let get: GetBucketEncryptionRequest =
            serde_json::from_str(r#"{"bucket_name": "test-bucket"}"#).unwrap();
        assert_eq!(get.bucket_name, "test-bucket");

        let minimal: PutBucketEncryptionRequest =
            serde_json::from_str(r#"{"bucket_name": "test-bucket", "sse_algorithm": "AES256"}"#)
                .unwrap();
        assert_eq!(minimal.bucket_name, "test-bucket");
        assert_eq!(minimal.sse_algorithm, "AES256");
        assert!(minimal.kms_key_id.is_none());
        assert!(minimal.bucket_key_enabled.is_none());

        let full: PutBucketEncryptionRequest = serde_json::from_str(
            r#"{
            "bucket_name": "test-bucket",
            "sse_algorithm": "aws:kms",
            "kms_key_id": "arn:aws:kms:us-east-1:111122223333:key/abc",
            "bucket_key_enabled": true
        }"#,
        )
        .unwrap();
        assert_eq!(full.sse_algorithm, "aws:kms");
        assert_eq!(
            full.kms_key_id,
            Some("arn:aws:kms:us-east-1:111122223333:key/abc".to_string())
        );
        assert_eq!(full.bucket_key_enabled, Some(true));

        let delete: DeleteBucketEncryptionRequest =
            serde_json::from_str(r#"{"bucket_name": "test-bucket"}"#).unwrap();
        assert_eq!(delete.bucket_name, "test-bucket");
    }

    #[test]
    fn test_put_bucket_encryption_request_requires_algorithm() {
        // An explicit false is kept apart from an unset Bucket Key.
        let disabled: PutBucketEncryptionRequest = serde_json::from_str(
            r#"{"bucket_name": "test-bucket", "sse_algorithm": "AES256", "bucket_key_enabled": false}"#,
        )
        .unwrap();
        assert_eq!(disabled.bucket_key_enabled, Some(false));

        assert!(
            serde_json::from_str::<PutBucketEncryptionRequest>(r#"{"bucket_name": "test-bucket"}"#)
                .is_err()
        );
    }

    #[test]
    fn test_bucket_creation() {
        let request: CreateBucketRequest =
            serde_json::from_str(r#"{"bucket_name": "test-bucket"}"#).unwrap();
        assert_eq!(request.bucket_name, "test-bucket");
        // Object Lock stays off unless it is asked for.
        assert_eq!(request.object_lock_enabled, None);

        let request: CreateBucketRequest =
            serde_json::from_str(r#"{"bucket_name": "test-bucket", "object_lock_enabled": true}"#)
                .unwrap();
        assert_eq!(request.object_lock_enabled, Some(true));
    }

    #[test]
    fn test_bucket_deletion() {
        let request = DeleteBucketRequest {
            bucket_name: "test-bucket".to_string(),
        };
        assert_eq!(request.bucket_name, "test-bucket");
    }

    #[test]
    fn test_bucket_policy_request_deserialization() {
        let request: PutBucketPolicyRequest = serde_json::from_str(
            r#"{
            "bucket_name": "public-bucket",
            "policy": {
                "Version": "2012-10-17",
                "Statement": [
                    {
                        "Sid": "PublicRead",
                        "Effect": "Allow",
                        "Principal": "*",
                        "Action": ["s3:GetObject"],
                        "Resource": ["arn:aws:s3:::public-bucket/*"]
                    }
                ]
            }
        }"#,
        )
        .unwrap();
        assert_eq!(request.bucket_name, "public-bucket");
        let serialized = serde_json::to_string(&request.policy).unwrap();
        assert!(serialized.contains(r#""Effect":"Allow""#));
        assert!(serialized.contains(r#""Principal":"*""#));
        assert!(serialized.contains(r#""Action":["s3:GetObject"]"#));

        // A policy that is not a JSON object is rejected by the schema.
        assert!(
            serde_json::from_str::<PutBucketPolicyRequest>(
                r#"{"bucket_name": "b", "policy": "not an object"}"#
            )
            .is_err()
        );
        assert!(serde_json::from_str::<PutBucketPolicyRequest>(r#"{"bucket_name": "b"}"#).is_err());
    }

    #[test]
    fn test_bucket_inspection_request_deserialization() {
        let head: HeadBucketRequest = serde_json::from_str(r#"{"bucket_name": "b"}"#).unwrap();
        let location: GetBucketLocationRequest =
            serde_json::from_str(r#"{"bucket_name": "b"}"#).unwrap();
        let get: GetBucketPolicyRequest = serde_json::from_str(r#"{"bucket_name": "b"}"#).unwrap();
        let delete: DeleteBucketPolicyRequest =
            serde_json::from_str(r#"{"bucket_name": "b"}"#).unwrap();

        for bucket_name in [
            head.bucket_name,
            location.bucket_name,
            get.bucket_name,
            delete.bucket_name,
        ] {
            assert_eq!(bucket_name, "b");
        }
    }

    #[test]
    fn test_list_objects_request_deserialization() {
        let json = r#"{"bucket_name": "test-bucket"}"#;
        let request: ListObjectsRequest = serde_json::from_str(json).unwrap();
        assert_eq!(request.bucket_name, "test-bucket");
        assert!(request.prefix.is_none());
        assert!(request.delimiter.is_none());
        assert!(request.max_keys.is_none());
        assert!(request.continuation_token.is_none());
        assert!(request.start_after.is_none());

        let full: ListObjectsRequest = serde_json::from_str(
            r#"{
            "bucket_name": "test-bucket",
            "prefix": "docs/",
            "delimiter": "/",
            "max_keys": 50,
            "continuation_token": "tok==",
            "start_after": "docs/a.txt"
        }"#,
        )
        .unwrap();
        assert_eq!(full.prefix, Some("docs/".to_string()));
        assert_eq!(full.delimiter, Some("/".to_string()));
        assert_eq!(full.max_keys, Some(50));
        assert_eq!(full.continuation_token, Some("tok==".to_string()));
        assert_eq!(full.start_after, Some("docs/a.txt".to_string()));
    }

    #[test]
    fn test_delete_object_request_deserialization() {
        let json = r#"{"bucket_name": "test-bucket", "object_key": "a/b.txt"}"#;
        let request: DeleteObjectRequest = serde_json::from_str(json).unwrap();
        assert_eq!(request.bucket_name, "test-bucket");
        assert_eq!(request.object_key, "a/b.txt");
        assert!(request.version_id.is_none());

        let with_version: DeleteObjectRequest = serde_json::from_str(
            r#"{"bucket_name": "test-bucket", "object_key": "a/b.txt", "version_id": "v1"}"#,
        )
        .unwrap();
        assert_eq!(with_version.version_id, Some("v1".to_string()));
    }

    #[test]
    fn test_object_lock_request_deserialization() {
        let lock_config: PutBucketLockConfigurationRequest =
            serde_json::from_str(r#"{"bucket_name": "b", "mode": "COMPLIANCE", "years": 7}"#)
                .unwrap();
        assert_eq!(lock_config.bucket_name, "b");
        assert_eq!(
            lock_config.mode,
            Some(crate::s3_client::ObjectLockRetentionMode::Compliance)
        );
        assert_eq!(lock_config.days, None);
        assert_eq!(lock_config.years, Some(7));

        // Leaving the three fields out asks to remove the default retention.
        let removal: PutBucketLockConfigurationRequest =
            serde_json::from_str(r#"{"bucket_name": "b"}"#).unwrap();
        assert_eq!(removal.mode, None);
        assert_eq!(removal.days, None);
        assert_eq!(removal.years, None);

        let retention: PutObjectRetentionRequest = serde_json::from_str(
            r#"{
            "bucket_name": "b",
            "object_key": "k",
            "mode": "GOVERNANCE",
            "retain_until": "2030-01-01T00:00:00Z",
            "version_id": "v1"
        }"#,
        )
        .unwrap();
        assert_eq!(retention.object_key, "k");
        assert_eq!(
            retention.mode,
            crate::s3_client::ObjectLockRetentionMode::Governance
        );
        assert_eq!(retention.retain_until, "2030-01-01T00:00:00Z");
        assert_eq!(retention.version_id.as_deref(), Some("v1"));
        assert!(!retention.bypass_governance_retention);

        let hold: PutObjectLegalHoldRequest =
            serde_json::from_str(r#"{"bucket_name": "b", "object_key": "k", "status": "ON"}"#)
                .unwrap();
        assert_eq!(hold.status, crate::s3_client::ObjectLockLegalHoldStatus::On);
        assert!(hold.version_id.is_none());

        let read: GetObjectRetentionRequest =
            serde_json::from_str(r#"{"bucket_name": "b", "object_key": "k"}"#).unwrap();
        assert!(read.version_id.is_none());
    }

    #[test]
    fn test_object_lock_requests_reject_unknown_enum_values() {
        // S3 compares the mode and status exactly, so they must not be
        // silently coerced before reaching the storage backend.
        let error = serde_json::from_str::<PutBucketLockConfigurationRequest>(
            r#"{"bucket_name": "b", "mode": "governance", "days": 1}"#,
        )
        .err()
        .expect("a lower-case mode must be rejected");
        assert!(error.to_string().contains("unknown variant"), "{error}");

        let error = serde_json::from_str::<PutObjectLegalHoldRequest>(
            r#"{"bucket_name": "b", "object_key": "k", "status": "on"}"#,
        )
        .err()
        .expect("a lower-case status must be rejected");
        assert!(error.to_string().contains("unknown variant"), "{error}");
    }
    #[test]
    fn test_delete_objects_request_deserialization() {
        let json = r#"{"bucket_name": "test-bucket", "object_keys": ["a.txt", "b/c.txt"]}"#;
        let request: DeleteObjectsRequest = serde_json::from_str(json).unwrap();
        assert_eq!(request.bucket_name, "test-bucket");
        assert_eq!(request.object_keys.len(), 2);
        assert_eq!(request.object_keys[1], "b/c.txt");
    }

    #[test]
    fn test_bucket_notification_request_deserialization() {
        let put: PutBucketNotificationRequest = serde_json::from_str(
            r#"{
            "bucket_name": "b",
            "rules": [
                {
                    "destination": "queue",
                    "arn": "arn:rustfs:sqs::primary:webhook",
                    "events": ["s3:ObjectCreated:*"],
                    "prefix": "images/",
                    "suffix": ".jpg",
                    "id": "image-uploads"
                },
                {
                    "destination": "topic",
                    "arn": "arn:aws:sns:us-east-1:111122223333:my-topic",
                    "events": ["s3:ObjectRemoved:Delete"]
                }
            ]
        }"#,
        )
        .unwrap();
        assert_eq!(put.bucket_name, "b");
        assert_eq!(put.rules.len(), 2);
        assert_eq!(
            put.rules[0].destination,
            crate::s3_client::NotificationDestination::Queue
        );
        assert_eq!(put.rules[0].prefix.as_deref(), Some("images/"));
        assert_eq!(put.rules[0].id.as_deref(), Some("image-uploads"));
        // The optional fields default to None.
        assert_eq!(
            put.rules[1].destination,
            crate::s3_client::NotificationDestination::Topic
        );
        assert_eq!(
            put.rules[1].events,
            vec!["s3:ObjectRemoved:Delete".to_string()]
        );
        assert!(put.rules[1].prefix.is_none());
        assert!(put.rules[1].suffix.is_none());
        assert!(put.rules[1].id.is_none());

        let get: GetBucketNotificationRequest =
            serde_json::from_str(r#"{"bucket_name": "b"}"#).unwrap();
        assert_eq!(get.bucket_name, "b");
        let delete: DeleteBucketNotificationRequest =
            serde_json::from_str(r#"{"bucket_name": "b"}"#).unwrap();
        assert_eq!(delete.bucket_name, "b");
    }
    #[test]
    fn test_bucket_lifecycle_request_deserialization() {
        let put: PutBucketLifecycleRequest = serde_json::from_str(
            r#"{
            "bucket_name": "logs",
            "rules": [
                {
                    "id": "expire-logs",
                    "status": "enabled",
                    "prefix": "logs/",
                    "expiration": {"days": 30},
                    "abort_incomplete_multipart_upload_after_days": 7
                }
            ]
        }"#,
        )
        .unwrap();
        assert_eq!(put.bucket_name, "logs");
        assert_eq!(put.rules.len(), 1);
        assert_eq!(put.rules[0].id.as_deref(), Some("expire-logs"));
        assert_eq!(
            put.rules[0]
                .expiration
                .as_ref()
                .and_then(|expiration| expiration.days),
            Some(30)
        );
        assert_eq!(put.rules[0].transitions.len(), 0);

        // An unknown status is rejected.
        assert!(
            serde_json::from_str::<PutBucketLifecycleRequest>(
                r#"{"bucket_name": "b", "rules": [{"status": "on", "expiration": {"days": 30}}]}"#
            )
            .is_err()
        );

        let get: GetBucketLifecycleRequest =
            serde_json::from_str(r#"{"bucket_name": "logs"}"#).unwrap();
        let delete: DeleteBucketLifecycleRequest =
            serde_json::from_str(r#"{"bucket_name": "logs"}"#).unwrap();
        assert_eq!(get.bucket_name, "logs");
        assert_eq!(delete.bucket_name, "logs");
    }

    #[test]
    fn test_acl_request_deserialization() {
        let bucket: PutBucketAclRequest =
            serde_json::from_str(r#"{"bucket_name": "b", "acl": "public-read"}"#).unwrap();
        assert_eq!(bucket.bucket_name, "b");
        assert_eq!(bucket.acl, crate::s3_client::CannedAcl::PublicRead);

        let object: PutObjectAclRequest = serde_json::from_str(
            r#"{"bucket_name": "b", "object_key": "k", "acl": "bucket-owner-read", "version_id": "v1"}"#,
        )
        .unwrap();
        assert_eq!(object.object_key, "k");
        assert_eq!(object.acl, crate::s3_client::CannedAcl::BucketOwnerRead);
        assert_eq!(object.version_id.as_deref(), Some("v1"));

        let get: GetObjectAclRequest =
            serde_json::from_str(r#"{"bucket_name": "b", "object_key": "k"}"#).unwrap();
        assert!(get.version_id.is_none());

        // A canned ACL outside the six S3 defines is rejected up front.
        let error = serde_json::from_str::<PutBucketAclRequest>(
            r#"{"bucket_name": "b", "acl": "everyone"}"#,
        )
        .err()
        .expect("an unknown canned ACL must be rejected");
        assert!(error.to_string().contains("unknown variant"), "{error}");
    }
    #[test]
    fn test_copy_object_request_deserialization() {
        let json = r#"{
            "source_bucket": "src-bucket",
            "source_key": "docs/report.pdf",
            "destination_bucket": "dst-bucket",
            "destination_key": "archive/report-2026.pdf"
        }"#;
        let request: CopyObjectRequest = serde_json::from_str(json).unwrap();
        assert_eq!(request.source_bucket, "src-bucket");
        assert_eq!(request.destination_key, "archive/report-2026.pdf");
        assert!(request.content_type.is_none());
        assert!(request.storage_class.is_none());
        assert!(request.cache_control.is_none());
        assert!(request.source_version_id.is_none());
        assert!(request.checksum_algorithm.is_none());

        let with_overrides: CopyObjectRequest = serde_json::from_str(
            r#"{
            "source_bucket": "src-bucket",
            "source_key": "a.txt",
            "destination_bucket": "dst-bucket",
            "destination_key": "b.txt",
            "content_type": "text/plain",
            "storage_class": "REDUCED_REDUNDANCY",
            "cache_control": "max-age=3600",
            "checksum_algorithm": "XXHASH3"
        }"#,
        )
        .unwrap();
        assert_eq!(with_overrides.content_type, Some("text/plain".to_string()));
        assert_eq!(
            with_overrides.checksum_algorithm.as_deref(),
            Some("XXHASH3")
        );
        assert_eq!(
            with_overrides.storage_class,
            Some("REDUCED_REDUNDANCY".to_string())
        );

        let from_version: CopyObjectRequest = serde_json::from_str(
            r#"{
            "source_bucket": "src-bucket",
            "source_key": "a.txt",
            "destination_bucket": "dst-bucket",
            "destination_key": "b.txt",
            "source_version_id": "v1"
        }"#,
        )
        .unwrap();
        assert_eq!(from_version.source_version_id, Some("v1".to_string()));
    }

    #[test]
    fn test_versioning_request_deserialization() {
        let get: GetBucketVersioningRequest =
            serde_json::from_str(r#"{"bucket_name": "b"}"#).unwrap();
        assert_eq!(get.bucket_name, "b");

        let put: PutBucketVersioningRequest =
            serde_json::from_str(r#"{"bucket_name": "b", "status": "suspended"}"#).unwrap();
        assert_eq!(
            put.status,
            crate::s3_client::BucketVersioningStatus::Suspended
        );
        assert!(
            serde_json::from_str::<PutBucketVersioningRequest>(
                r#"{"bucket_name": "b", "status": "on"}"#
            )
            .is_err()
        );

        let minimal: ListObjectVersionsRequest =
            serde_json::from_str(r#"{"bucket_name": "b"}"#).unwrap();
        assert!(minimal.prefix.is_none());
        assert!(minimal.delimiter.is_none());
        assert!(minimal.max_keys.is_none());
        assert!(minimal.key_marker.is_none());
        assert!(minimal.version_id_marker.is_none());
        assert!(minimal.encoding_type.is_none());

        let paged: ListObjectVersionsRequest = serde_json::from_str(
            r#"{
            "bucket_name": "b",
            "prefix": "logs/",
            "delimiter": "/",
            "max_keys": 20,
            "key_marker": "logs/a.log",
            "version_id_marker": "v3",
            "encoding_type": "url"
        }"#,
        )
        .unwrap();
        assert_eq!(paged.prefix, Some("logs/".to_string()));
        assert_eq!(paged.delimiter, Some("/".to_string()));
        assert_eq!(paged.max_keys, Some(20));
        assert_eq!(paged.key_marker, Some("logs/a.log".to_string()));
        assert_eq!(paged.version_id_marker, Some("v3".to_string()));
        assert_eq!(paged.encoding_type.as_deref(), Some("url"));

        let delete: DeleteObjectVersionsRequest = serde_json::from_str(
            r#"{
            "bucket_name": "b",
            "versions": [
                {"key": "a.txt", "version_id": "v2"},
                {"key": "a.txt", "version_id": "v1"}
            ]
        }"#,
        )
        .unwrap();
        assert_eq!(delete.versions.len(), 2);
        assert_eq!(delete.versions[0].key, "a.txt");
        assert_eq!(delete.versions[1].version_id, "v1");
    }

    #[test]
    fn test_object_attributes_request_deserialization() {
        let minimal: GetObjectAttributesRequest =
            serde_json::from_str(r#"{"bucket_name": "b", "object_key": "k"}"#).unwrap();
        assert_eq!(minimal.object_key, "k");
        assert!(minimal.version_id.is_none());

        let versioned: GetObjectAttributesRequest =
            serde_json::from_str(r#"{"bucket_name": "b", "object_key": "k", "version_id": "v1"}"#)
                .unwrap();
        assert_eq!(versioned.version_id.as_deref(), Some("v1"));
    }
    #[test]
    fn test_head_object_request_deserialization() {
        let json = r#"{"bucket_name": "test-bucket", "object_key": "video.mp4"}"#;
        let request: HeadObjectRequest = serde_json::from_str(json).unwrap();
        assert_eq!(request.object_key, "video.mp4");
        assert!(request.version_id.is_none());
    }

    #[test]
    fn test_bucket_logging_request_deserialization() {
        let put: PutBucketLoggingRequest = serde_json::from_str(
            r#"{"bucket_name": "b", "target_bucket": "my-logs", "target_prefix": "logs/"}"#,
        )
        .unwrap();
        assert_eq!(put.bucket_name, "b");
        assert_eq!(put.target_bucket, "my-logs");
        assert_eq!(put.target_prefix.as_deref(), Some("logs/"));

        let put: PutBucketLoggingRequest =
            serde_json::from_str(r#"{"bucket_name": "b", "target_bucket": "my-logs"}"#).unwrap();
        assert!(put.target_prefix.is_none());

        let get: GetBucketLoggingRequest = serde_json::from_str(r#"{"bucket_name": "b"}"#).unwrap();
        assert_eq!(get.bucket_name, "b");
        let delete: DeleteBucketLoggingRequest =
            serde_json::from_str(r#"{"bucket_name": "b"}"#).unwrap();
        assert_eq!(delete.bucket_name, "b");
    }
    #[test]
    fn test_object_tagging_request_deserialization() {
        let get: GetObjectTaggingRequest = serde_json::from_str(
            r#"{"bucket_name": "b", "object_key": "a.txt", "version_id": "v1"}"#,
        )
        .unwrap();
        assert_eq!(get.object_key, "a.txt");
        assert_eq!(get.version_id, Some("v1".to_string()));

        let put: PutObjectTaggingRequest = serde_json::from_str(
            r#"{
            "bucket_name": "b",
            "object_key": "a.txt",
            "tags": {"team": "storage", "reviewed": ""}
        }"#,
        )
        .unwrap();
        assert_eq!(put.tags.get("team"), Some(&"storage".to_string()));
        assert_eq!(put.tags.get("reviewed"), Some(&String::new()));
        assert!(put.version_id.is_none());

        let delete: DeleteObjectTaggingRequest =
            serde_json::from_str(r#"{"bucket_name": "b", "object_key": "a.txt"}"#).unwrap();
        assert!(delete.version_id.is_none());

        // Tags are mandatory on a put request.
        assert!(
            serde_json::from_str::<PutObjectTaggingRequest>(
                r#"{"bucket_name": "b", "object_key": "a.txt"}"#
            )
            .is_err()
        );
    }

    #[test]
    fn test_bucket_tagging_request_deserialization() {
        let get: GetBucketTaggingRequest = serde_json::from_str(r#"{"bucket_name": "b"}"#).unwrap();
        assert_eq!(get.bucket_name, "b");

        let put: PutBucketTaggingRequest =
            serde_json::from_str(r#"{"bucket_name": "b", "tags": {"cost-center": "42"}}"#).unwrap();
        assert_eq!(put.tags.get("cost-center"), Some(&"42".to_string()));

        let delete: DeleteBucketTaggingRequest =
            serde_json::from_str(r#"{"bucket_name": "b"}"#).unwrap();
        assert_eq!(delete.bucket_name, "b");
    }

    #[test]
    fn test_bucket_website_request_deserialization() {
        let put: PutBucketWebsiteRequest = serde_json::from_str(
            r#"{
            "bucket_name": "b",
            "index_document_suffix": "index.html",
            "error_document_key": "errors/404.html",
            "routing_rules": [
                {"key_prefix_equals": "docs/", "replace_key_prefix_with": "documents/"}
            ]
        }"#,
        )
        .unwrap();
        assert_eq!(put.bucket_name, "b");
        assert_eq!(put.index_document_suffix.as_deref(), Some("index.html"));
        assert_eq!(put.routing_rules.len(), 1);
        assert!(
            put.redirect_all_requests_to.is_none(),
            "documents and a redirect cannot be asked for together"
        );

        let redirect: PutBucketWebsiteRequest = serde_json::from_str(
            r#"{"bucket_name": "b", "redirect_all_requests_to": {"host_name": "www.example.com", "protocol": "HTTPS"}}"#,
        )
        .unwrap();
        let redirect = redirect.redirect_all_requests_to.unwrap();
        assert_eq!(redirect.host_name, "www.example.com");
        assert_eq!(
            redirect.protocol,
            Some(crate::s3_client::WebsiteProtocol::Https)
        );

        let get: GetBucketWebsiteRequest = serde_json::from_str(r#"{"bucket_name": "b"}"#).unwrap();
        assert_eq!(get.bucket_name, "b");
        let delete: DeleteBucketWebsiteRequest =
            serde_json::from_str(r#"{"bucket_name": "b"}"#).unwrap();
        assert_eq!(delete.bucket_name, "b");
    }
    #[test]
    fn test_presign_url_request_deserialization() {
        let json = r#"{"bucket_name": "test-bucket", "object_key": "a/b.txt"}"#;
        let request: PresignUrlRequest = serde_json::from_str(json).unwrap();
        assert_eq!(request.bucket_name, "test-bucket");
        assert_eq!(request.method, PresignMethod::Get);
        assert_eq!(request.expires_in_secs, 3600);

        let full: PresignUrlRequest = serde_json::from_str(
            r#"{
            "bucket_name": "test-bucket",
            "object_key": "a/b.txt",
            "method": "put",
            "expires_in_secs": 86400
        }"#,
        )
        .unwrap();
        assert_eq!(full.method, PresignMethod::Put);
        assert_eq!(full.expires_in_secs, 86400);
    }

    #[test]
    fn test_presign_post_request_deserialization() {
        let json = r#"{"bucket_name": "test-bucket", "key": "a/b.txt"}"#;
        let request: PresignedPostRequest = serde_json::from_str(json).unwrap();
        assert_eq!(request.bucket_name, "test-bucket");
        assert_eq!(request.key.as_deref(), Some("a/b.txt"));
        assert!(request.key_prefix.is_none());
        assert_eq!(request.expires_in_secs, 3600);

        let full: PresignedPostRequest = serde_json::from_str(
            r#"{
            "bucket_name": "test-bucket",
            "key_prefix": "uploads/",
            "content_type": "application/pdf",
            "content_length_min": 1,
            "content_length_max": 1048576,
            "expires_in_secs": 86400
        }"#,
        )
        .unwrap();
        assert_eq!(full.key_prefix.as_deref(), Some("uploads/"));
        assert_eq!(full.content_type.as_deref(), Some("application/pdf"));
        assert_eq!(full.content_length_min, Some(1));
        assert_eq!(full.content_length_max, Some(1_048_576));
        assert_eq!(full.expires_in_secs, 86_400);
    }

    #[test]
    fn test_presign_method_serialization() {
        let get_json = serde_json::to_string(&PresignMethod::Get).unwrap();
        let put_json = serde_json::to_string(&PresignMethod::Put).unwrap();

        assert_eq!(get_json, r#""get""#);
        assert_eq!(put_json, r#""put""#);

        let get: PresignMethod = serde_json::from_str(r#""get""#).unwrap();
        let put: PresignMethod = serde_json::from_str(r#""put""#).unwrap();

        assert_eq!(get, PresignMethod::Get);
        assert_eq!(put, PresignMethod::Put);
    }

    #[test]
    fn test_bucket_cors_put_request_deserialization() {
        let full: PutBucketCorsRequest = serde_json::from_str(
            r#"{
            "bucket_name": "test-bucket",
            "rules": [
                {
                    "id": "app-uploads",
                    "allowed_methods": ["GET", "PUT", "POST"],
                    "allowed_origins": ["https://app.example.com"],
                    "allowed_headers": ["Content-Type", "X-Amz-Date"],
                    "expose_headers": ["ETag"],
                    "max_age_seconds": 3000
                },
                {
                    "id": null,
                    "allowed_methods": ["GET"],
                    "allowed_origins": ["*"],
                    "allowed_headers": [],
                    "expose_headers": [],
                    "max_age_seconds": null
                }
            ]
        }"#,
        )
        .unwrap();
        assert_eq!(full.bucket_name, "test-bucket");
        assert_eq!(full.rules.len(), 2);

        let first = &full.rules[0];
        assert_eq!(first.id.as_deref(), Some("app-uploads"));
        assert_eq!(
            first.allowed_methods,
            vec!["GET".to_string(), "PUT".to_string(), "POST".to_string()]
        );
        assert_eq!(
            first.allowed_origins,
            vec!["https://app.example.com".to_string()]
        );
        assert_eq!(
            first.allowed_headers,
            vec!["Content-Type".to_string(), "X-Amz-Date".to_string()]
        );
        assert_eq!(first.expose_headers, vec!["ETag".to_string()]);
        assert_eq!(first.max_age_seconds, Some(3000));

        let second = &full.rules[1];
        assert_eq!(second.id, None);
        assert_eq!(second.allowed_methods, vec!["GET".to_string()]);
        assert_eq!(second.allowed_origins, vec!["*".to_string()]);
        assert!(second.allowed_headers.is_empty());
        assert!(second.expose_headers.is_empty());
        assert_eq!(second.max_age_seconds, None);

        // allowed_headers and expose_headers are optional and default to empty.
        let minimal: PutBucketCorsRequest = serde_json::from_str(
            r#"{
            "bucket_name": "test-bucket",
            "rules": [
                {"allowed_methods": ["GET", "HEAD"], "allowed_origins": ["https://app.example.com"]}
            ]
        }"#,
        )
        .unwrap();
        assert_eq!(minimal.rules.len(), 1);
        assert_eq!(minimal.rules[0].id, None);
        assert_eq!(
            minimal.rules[0].allowed_methods,
            vec!["GET".to_string(), "HEAD".to_string()]
        );
        assert!(minimal.rules[0].allowed_headers.is_empty());
        assert!(minimal.rules[0].expose_headers.is_empty());
        assert_eq!(minimal.rules[0].max_age_seconds, None);

        // allowed_methods and allowed_origins are mandatory for every rule.
        assert!(
            serde_json::from_str::<PutBucketCorsRequest>(
                r#"{"bucket_name": "test-bucket", "rules": [{"allowed_origins": ["*"]}]}"#
            )
            .is_err()
        );
        assert!(
            serde_json::from_str::<PutBucketCorsRequest>(
                r#"{"bucket_name": "test-bucket", "rules": [{"allowed_methods": ["GET"]}]}"#
            )
            .is_err()
        );
    }

    #[test]
    fn test_bucket_cors_get_delete_request_deserialization() {
        let get: GetBucketCorsRequest =
            serde_json::from_str(r#"{"bucket_name": "test-bucket"}"#).unwrap();
        assert_eq!(get.bucket_name, "test-bucket");

        let delete: DeleteBucketCorsRequest =
            serde_json::from_str(r#"{"bucket_name": "test-bucket"}"#).unwrap();
        assert_eq!(delete.bucket_name, "test-bucket");
    }

    #[test]
    fn test_multipart_request_deserialization() {
        let init: InitiateMultipartUploadRequest =
            serde_json::from_str(r#"{"bucket_name": "b", "object_key": "k"}"#).unwrap();
        assert!(init.content_type.is_none());
        assert!(init.metadata.is_none());

        let part: UploadPartRequest = serde_json::from_str(
            r#"{
            "local_file_path": "/tmp/part-1",
            "bucket_name": "b",
            "object_key": "k",
            "upload_id": "abc",
            "part_number": 1
        }"#,
        )
        .unwrap();
        assert_eq!(part.part_number, 1);
        assert_eq!(part.upload_id, "abc");

        let complete: CompleteMultipartUploadRequest = serde_json::from_str(
            r#"{
            "bucket_name": "b",
            "object_key": "k",
            "upload_id": "abc",
            "parts": [
                {"part_number": 2, "etag": "\"e2\""},
                {"part_number": 1, "etag": "\"e1\""}
            ]
        }"#,
        )
        .unwrap();
        assert_eq!(complete.parts.len(), 2);
        assert_eq!(complete.parts[1].part_number, 1);

        let abort: AbortMultipartUploadRequest =
            serde_json::from_str(r#"{"bucket_name": "b", "object_key": "k", "upload_id": "abc"}"#)
                .unwrap();
        assert_eq!(abort.upload_id, "abc");

        let list: ListPartsRequest =
            serde_json::from_str(r#"{"bucket_name": "b", "object_key": "k", "upload_id": "abc"}"#)
                .unwrap();
        assert_eq!(list.object_key, "k");
    }

    #[test]
    fn test_list_multipart_uploads_request_deserialization() {
        let minimal: ListMultipartUploadsRequest =
            serde_json::from_str(r#"{"bucket_name": "b"}"#).unwrap();
        assert_eq!(minimal.bucket_name, "b");
        assert!(minimal.prefix.is_none());
        assert!(minimal.delimiter.is_none());
        assert!(minimal.max_uploads.is_none());
        assert!(minimal.key_marker.is_none());
        assert!(minimal.upload_id_marker.is_none());
        assert!(minimal.encoding_type.is_none());

        let full: ListMultipartUploadsRequest = serde_json::from_str(
            r#"{
            "bucket_name": "b",
            "prefix": "videos/",
            "delimiter": "/",
            "max_uploads": 20,
            "key_marker": "videos/b.mp4",
            "upload_id_marker": "upl-2",
            "encoding_type": "url"
        }"#,
        )
        .unwrap();
        assert_eq!(full.bucket_name, "b");
        assert_eq!(full.prefix, Some("videos/".to_string()));
        assert_eq!(full.delimiter, Some("/".to_string()));
        assert_eq!(full.max_uploads, Some(20));
        assert_eq!(full.key_marker, Some("videos/b.mp4".to_string()));
        assert_eq!(full.upload_id_marker, Some("upl-2".to_string()));
        assert_eq!(full.encoding_type.as_deref(), Some("url"));
    }

    #[test]
    fn test_upload_part_copy_request_deserialization() {
        let full: UploadPartCopyRequest = serde_json::from_str(
            r#"{
            "bucket_name": "b",
            "object_key": "assembled.bin",
            "upload_id": "abc",
            "part_number": 1,
            "source_bucket": "src",
            "source_key": "source.bin",
            "source_version_id": "v1",
            "range": "0-6291455"
        }"#,
        )
        .unwrap();
        assert_eq!(full.bucket_name, "b");
        assert_eq!(full.object_key, "assembled.bin");
        assert_eq!(full.upload_id, "abc");
        assert_eq!(full.part_number, 1);
        assert_eq!(full.source_bucket, "src");
        assert_eq!(full.source_key, "source.bin");
        assert_eq!(full.source_version_id, Some("v1".to_string()));
        assert_eq!(full.range, Some("0-6291455".to_string()));

        let minimal: UploadPartCopyRequest = serde_json::from_str(
            r#"{
            "bucket_name": "b",
            "object_key": "assembled.bin",
            "upload_id": "abc",
            "part_number": 2,
            "source_bucket": "src",
            "source_key": "source.bin"
        }"#,
        )
        .unwrap();
        assert_eq!(minimal.part_number, 2);
        assert!(minimal.source_version_id.is_none());
        assert!(minimal.range.is_none());
    }

    #[test]
    fn test_upload_file_request_metadata_deserialization() {
        let json = r#"{
            "local_file_path": "/tmp/file.bin",
            "bucket_name": "b",
            "object_key": "k",
            "metadata": {"owner": "rustfs"},
            "server_side_encryption": "AES256",
            "content_disposition": "attachment",
            "content_encoding": "gzip",
            "content_language": "en-US"
        }"#;
        let request: UploadFileRequest = serde_json::from_str(json).unwrap();
        assert_eq!(
            request.metadata.as_ref().unwrap().get("owner"),
            Some(&"rustfs".to_string())
        );
        assert_eq!(request.server_side_encryption, Some("AES256".to_string()));
        assert_eq!(request.content_encoding, Some("gzip".to_string()));
    }

    #[test]
    fn test_upload_content_request_deserialization() {
        let json = r#"{
            "content": "{\"total\": 3}\n",
            "bucket_name": "test-bucket",
            "object_key": "reports/today.json",
            "content_type": "application/json",
            "metadata": {"source": "agent"}
        }"#;
        let request: UploadContentRequest = serde_json::from_str(json).unwrap();
        assert_eq!(request.content, "{\"total\": 3}\n");
        assert_eq!(request.bucket_name, "test-bucket");
        assert_eq!(request.object_key, "reports/today.json");
        assert_eq!(request.content_type, Some("application/json".to_string()));
        assert_eq!(
            request.metadata.as_ref().and_then(|m| m.get("source")),
            Some(&"agent".to_string())
        );
        assert!(request.storage_class.is_none());
        assert!(request.cache_control.is_none());
        assert!(request.server_side_encryption.is_none());

        let minimal: UploadContentRequest =
            serde_json::from_str(r#"{"content": "hi", "bucket_name": "b", "object_key": "k"}"#)
                .unwrap();
        assert_eq!(minimal.content, "hi");
        assert!(minimal.content_type.is_none());
        assert!(minimal.metadata.is_none());
    }

    #[test]
    fn test_assume_role_with_web_identity_request_deserialization() {
        let json = r#"{
            "web_identity_token": "eyJhbGciOiJSUzI1NiJ9.payload",
            "duration_seconds": 1800,
            "role_arn": "arn:aws:iam::123456789012:role/probe",
            "role_session_name": "web-session",
            "policy": {"Version": "2012-10-17", "Statement": {"Effect": "Allow", "Action": "s3:ListBucket", "Resource": "*"}}
        }"#;
        let request: AssumeRoleWithWebIdentityRequest = serde_json::from_str(json).unwrap();
        assert_eq!(request.web_identity_token, "eyJhbGciOiJSUzI1NiJ9.payload");
        assert_eq!(request.duration_seconds, 1800);
        assert_eq!(
            request.role_arn.as_deref(),
            Some("arn:aws:iam::123456789012:role/probe")
        );
        assert_eq!(request.role_session_name.as_deref(), Some("web-session"));
        assert!(request.policy.is_some());

        // Only the token is required: the AWS shape fields and the policy
        // are optional, and the duration defaults to an hour.
        let minimal: AssumeRoleWithWebIdentityRequest =
            serde_json::from_str(r#"{"web_identity_token": "the-token"}"#).unwrap();
        assert_eq!(minimal.web_identity_token, "the-token");
        assert_eq!(minimal.duration_seconds, 3600);
        assert!(minimal.role_arn.is_none());
        assert!(minimal.role_session_name.is_none());
        assert!(minimal.policy.is_none());

        // The token is the authentication: without it the request does not
        // parse.
        assert!(serde_json::from_str::<AssumeRoleWithWebIdentityRequest>(r#"{}"#).is_err());
    }
}

/// Request payload for minting temporary STS credentials.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AssumeRoleRequest {
    #[serde(default = "default_sts_duration")]
    #[schemars(
        description = "Validity of the credentials in seconds, 900-43200 (default: 3600); a value outside this window is refused"
    )]
    pub duration_seconds: i32,
    #[serde(default)]
    #[schemars(
        description = "Role ARN to assume, e.g. arn:aws:iam::123456789012:role/probe (required by the AWS STS shape; RustFS derives the role from the calling user and ignores it)"
    )]
    pub role_arn: Option<String>,
    #[serde(default)]
    #[schemars(description = "Session name to attach to the credentials (default: rustfs-mcp)")]
    pub role_session_name: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Inline session policy as a JSON object that narrows the credentials below the caller's own permissions: Version \"2012-10-17\" (the only one RustFS takes) and a Statement array - a single statement object is accepted and sent as an array - of at most 2048 characters as sent; a policy without a statement, with an empty Version, or with an unknown top-level key is refused"
    )]
    pub policy: Option<std::collections::BTreeMap<String, serde_json::Value>>,
}

fn default_sts_duration() -> i32 {
    3600
}

fn default_true() -> bool {
    true
}

/// Request payload for minting temporary STS credentials from a web
/// identity token.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AssumeRoleWithWebIdentityRequest {
    #[schemars(
        description = "OIDC web identity token (a JWT) whose identity the credentials carry; RustFS verifies it against its configured OIDC provider"
    )]
    pub web_identity_token: String,
    #[serde(default = "default_sts_duration")]
    #[schemars(
        description = "Validity of the credentials in seconds, 900-43200 (default: 3600); a value outside this window is refused"
    )]
    pub duration_seconds: i32,
    #[serde(default)]
    #[schemars(
        description = "Role ARN to assume, e.g. arn:aws:iam::123456789012:role/probe (sent for the AWS STS shape; RustFS derives the identity from the token)"
    )]
    pub role_arn: Option<String>,
    #[serde(default)]
    #[schemars(description = "Session name to attach to the credentials (default: rustfs-mcp)")]
    pub role_session_name: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Inline session policy as a JSON object that narrows the credentials below the identity's own permissions: Version \"2012-10-17\" (the only one RustFS takes) and a Statement array - a single statement object is accepted and sent as an array - of at most 2048 characters as sent; a policy without a statement, with an empty Version, or with an unknown top-level key is refused"
    )]
    pub policy: Option<std::collections::BTreeMap<String, serde_json::Value>>,
}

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

/// Request payload naming one IAM identity by its access key.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminAccessKeyRequest {
    #[schemars(description = "Access key of the IAM user or service account")]
    pub access_key: String,
}

/// Request payload for creating or updating an IAM user.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminAddUserRequest {
    #[schemars(description = "Access key (name) of the IAM user to create or update")]
    pub user_name: String,
    #[schemars(
        description = "Secret key for the user (at least 8 characters); shown in this call only"
    )]
    pub secret_key: String,
    #[serde(default)]
    #[schemars(description = "User status: enabled (default) or disabled")]
    pub status: Option<String>,
}

/// Request payload for attaching a canned policy to a user or group.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSetUserPolicyRequest {
    #[schemars(description = "Name of the canned policy to attach")]
    pub policy_name: String,
    #[schemars(description = "Name of the user or group the policy is attached to")]
    pub user_or_group: String,
    #[serde(default)]
    #[schemars(description = "Set true when user_or_group names a group (default: false)")]
    pub is_group: bool,
}

/// Request payload naming one IAM group.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminGroupRequest {
    #[schemars(description = "Name of the IAM group")]
    pub group: String,
}

/// Request payload naming one canned policy.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminPolicyNameRequest {
    #[schemars(description = "Name of the canned policy")]
    pub name: String,
}

/// Request payload for storing a canned policy document.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminAddPolicyRequest {
    #[schemars(description = "Name of the canned policy to create or replace")]
    pub name: String,
    #[schemars(
        description = "The policy document as a JSON object (Version + Statement), e.g. {\"Version\":\"2012-10-17\",\"Statement\":[...]}"
    )]
    pub policy: std::collections::BTreeMap<String, serde_json::Value>,
}

/// Request payload for creating a service account.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminAddServiceAccountRequest {
    #[serde(default)]
    #[schemars(
        description = "User the service account is created for (default: the calling admin)"
    )]
    pub target_user: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional display name of the service account")]
    pub name: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional description of the service account")]
    pub description: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional inline session policy as a JSON object that narrows the account below the target user's permissions"
    )]
    pub policy: Option<std::collections::BTreeMap<String, serde_json::Value>>,
}

/// Request payload listing service accounts.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminListServiceAccountsRequest {
    #[serde(default)]
    #[schemars(description = "User whose service accounts are listed (default: all)")]
    pub user: Option<String>,
}

/// Request payload for enabling or disabling an IAM user.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSetUserStatusRequest {
    #[schemars(description = "Access key of the IAM user whose status is set")]
    pub access_key: String,
    #[schemars(description = "New status: enabled or disabled")]
    pub status: String,
}

/// Request payload for replacing an IAM user's secret key.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSetUserSecretKeyRequest {
    #[schemars(description = "Access key of the IAM user whose secret key is replaced")]
    pub access_key: String,
    #[schemars(description = "New secret key (at least 8 characters); shown in this call only")]
    pub secret_key: String,
}

/// Request payload for updating a service account.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminUpdateServiceAccountRequest {
    #[schemars(description = "Access key of the service account to update")]
    pub access_key: String,
    #[serde(default)]
    #[schemars(description = "New secret key (at least 8 characters); shown in this call only")]
    pub new_secret_key: Option<String>,
    #[serde(default)]
    #[schemars(description = "New status: enabled or disabled")]
    pub new_status: Option<String>,
    #[serde(default)]
    #[schemars(description = "New display name of the service account")]
    pub new_name: Option<String>,
    #[serde(default)]
    #[schemars(description = "New description of the service account")]
    pub new_description: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "New inline session policy as a JSON object (Version + Statement) that replaces the previous one"
    )]
    pub new_policy: Option<std::collections::BTreeMap<String, serde_json::Value>>,
}

/// Request payload for the bulk access key listing.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminListAccessKeysBulkRequest {
    #[serde(default)]
    #[schemars(
        description = "Users whose access keys are listed (default: the calling identity only)"
    )]
    pub users: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(description = "List the access keys of every user; cannot be combined with users")]
    pub all: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Which keys to include: all (default), users-only (IAM users), sts-only (temporary credentials), or svcacc-only (service accounts)"
    )]
    pub list_type: Option<String>,
}

/// Request payload for adding or removing IAM group members.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminUpdateGroupMembersRequest {
    #[schemars(description = "Name of the IAM group (it is created by the first member add)")]
    pub group: String,
    #[schemars(description = "Users to add to, or remove from, the group")]
    pub members: Vec<String>,
    #[serde(default)]
    #[schemars(
        description = "Set true to remove the members from the group (default: false, add them)"
    )]
    pub remove: bool,
}

/// Request payload for enabling or disabling an IAM group.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSetGroupStatusRequest {
    #[schemars(description = "Name of the IAM group")]
    pub group: String,
    #[schemars(description = "New group status: enabled or disabled")]
    pub status: String,
}

/// Request payload naming the local file an IAM export archive is saved to.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminExportIamRequest {
    #[schemars(description = "Local path the iam-assets.zip archive is written to")]
    pub file_path: String,
}

/// Request payload naming the local IAM archive to import.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminImportIamRequest {
    #[schemars(
        description = "Local path of the iam-assets.zip archive to import (as admin_export_iam saves it)"
    )]
    pub file_path: String,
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

/// Request payload for setting the module switches.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSetModuleSwitchesRequest {
    #[schemars(description = "Whether the event notification module is enabled")]
    pub notify_enabled: bool,
    #[schemars(description = "Whether the audit module is enabled")]
    pub audit_enabled: bool,
}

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
    #[schemars(description = "Optional object prefix under the bucket to scope the heal to")]
    pub prefix: Option<String>,
    #[serde(default = "default_true")]
    #[schemars(
        description = "Report what would be repaired without writing anything (default true). Set false to let the scan apply repairs"
    )]
    pub dry_run: bool,
    #[serde(default)]
    #[schemars(
        description = "Descend into nested prefixes instead of healing the top level only; required (in effect) for a bucket heal without a prefix and for a cluster heal"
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

/// Request payload for the read-only pool config check and reload preflight
/// reports: what a topology with these volumes would look like, and whether
/// the cluster could apply it right now.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminPoolConfigCheckRequest {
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

/// Request payload naming one server config subsystem (with an optional
/// target) for a read.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminGetConfigKvRequest {
    #[schemars(
        description = "Subsystem to read, optionally with a named target: \"notify_webhook\" or \"notify_webhook:primary\" (the default target when no :target is given); admin_help_config_kv lists the subsystems"
    )]
    pub key: String,
}

/// Request payload for setting server config entries of one subsystem.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSetConfigKvRequest {
    #[schemars(
        description = "Subsystem to change, e.g. notify_webhook or scanner; unknown subsystems or keys are refused"
    )]
    pub subsystem: String,
    #[serde(default)]
    #[schemars(
        description = "Named target of a multi-target subsystem, e.g. primary to change notify_webhook:primary (default: the subsystem's default target)"
    )]
    pub target: Option<String>,
    #[schemars(
        description = "Entries to set as key/value pairs, e.g. {\"enable\": \"on\", \"endpoint\": \"http://host:8080/rustfs\"}; values are sent as quoted strings, existing entries with the same key are replaced"
    )]
    pub settings: std::collections::BTreeMap<String, String>,
}

/// Request payload for deleting server config entries.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminDeleteConfigKvRequest {
    #[schemars(description = "Subsystem to change, e.g. notify_webhook")]
    pub subsystem: String,
    #[serde(default)]
    #[schemars(
        description = "Named target of a multi-target subsystem (default: the subsystem's default target)"
    )]
    pub target: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Keys to delete from the target; omit or send an empty list to delete the whole target, every entry it has included"
    )]
    pub keys: Option<Vec<String>>,
}

/// Request payload for the config help read.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminHelpConfigKvRequest {
    #[serde(default)]
    #[schemars(
        description = "Subsystem to describe, e.g. notify_webhook (default: list the subsystems this server takes)"
    )]
    pub sub_system: Option<String>,
    #[serde(default)]
    #[schemars(description = "Single key of the subsystem to describe (needs sub_system)")]
    pub key: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Set true to name the RUSTFS_... environment variables the entries map to instead of the config keys"
    )]
    pub env: bool,
}

/// Request payload for listing the server config history.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminListConfigHistoryRequest {
    #[serde(default = "default_config_history_count")]
    #[schemars(description = "How many of the most recent entries to return (default: 10)")]
    pub count: u32,
}

fn default_config_history_count() -> u32 {
    10
}

/// Request payload naming one server config history entry.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminConfigHistoryIdRequest {
    #[schemars(
        description = "RestoreID of the history entry, from admin_list_config_history; admin_clear_config_history also takes \"all\" for every entry"
    )]
    pub restore_id: String,
}

/// Request payload for importing a full server configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSetConfigRequest {
    #[schemars(
        description = "The complete server configuration as config lines, one subsystem per line, e.g. \"notify_webhook enable=off\\nscanner speed=default\"; every subsystem the text does not name is reset to its defaults"
    )]
    pub config: String,
}

/// Request payload naming one KMS key by its ID or ARN.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminKmsKeyIdRequest {
    #[schemars(
        description = "ID or ARN of the KMS key, e.g. as admin_list_kms_keys or admin_kms_create_key reported it"
    )]
    pub key_id: String,
}

/// Request payload for reading one KMS key's metadata.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminKmsGetKeyRequest {
    #[schemars(description = "ID or ARN of the KMS key")]
    pub key_id: String,
    #[serde(default)]
    #[schemars(
        description = "Also collect the configuration that still points at the key (bucket default encryption settings, service default key) so the blast radius of a deletion can be read off (default: false)"
    )]
    pub include_impact: Option<bool>,
}

/// Request payload for listing KMS keys.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminKmsListKeysRequest {
    #[serde(default)]
    #[schemars(
        description = "Optional page size; the backend applies its own default and cap when omitted"
    )]
    pub limit: Option<u32>,
    #[serde(default)]
    #[schemars(
        description = "Optional marker to resume a listing from the next_marker of a truncated page"
    )]
    pub marker: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional status filter: Active, Disabled, PendingDeletion, or Deleted"
    )]
    pub status: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional usage filter: EncryptDecrypt or SignVerify")]
    pub usage: Option<String>,
}

/// Request payload for creating a KMS key.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminKmsCreateKeyRequest {
    #[serde(default)]
    #[schemars(
        description = "Optional name for the key, stored as its reserved `name` tag; a random ID is generated when omitted"
    )]
    pub name: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "What the key may be used for: EncryptDecrypt (default) or SignVerify"
    )]
    pub key_usage: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional description of the key")]
    pub description: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional tags as a JSON object of key/value pairs; a `name` entry must agree with `name`"
    )]
    pub tags: Option<std::collections::BTreeMap<String, String>>,
}

/// Request payload for deriving a data encryption key from a KMS key.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminKmsGenerateDataKeyRequest {
    #[schemars(description = "ID or ARN of the KMS key to derive the data key from")]
    pub key_id: String,
    #[schemars(
        description = "Data key specification: Aes256 (32 bytes), Aes128 (16 bytes), or ChaCha20 (32 bytes)"
    )]
    pub key_spec: String,
    #[serde(default)]
    #[schemars(
        description = "Optional encryption context as a JSON object of key/value pairs, cryptographically bound to the ciphertext"
    )]
    pub encryption_context: Option<std::collections::BTreeMap<String, String>>,
}

/// Request payload for deleting (scheduling the deletion of) a KMS key.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminKmsDeleteKeyRequest {
    #[schemars(description = "ID or ARN of the KMS key to delete")]
    pub key_id: String,
    #[serde(default)]
    #[schemars(
        description = "Optional waiting window in days before the key material is destroyed (the backend applies its default when omitted)"
    )]
    pub pending_window_in_days: Option<u32>,
    #[serde(default)]
    #[schemars(
        description = "Permanently destroy a key already pending deletion. Requires RUSTFS_KMS_ALLOW_IMMEDIATE_DELETION=true on the server, no remaining configuration references, and confirm_key_id matching key_id exactly"
    )]
    pub force_immediate: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Echo of key_id, required when force_immediate is true; the backend refuses an immediate deletion whose echo does not match"
    )]
    pub confirm_key_id: Option<String>,
}

/// Request payload for replacing a KMS key's description.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminKmsUpdateKeyDescriptionRequest {
    #[schemars(description = "ID or ARN of the KMS key")]
    pub key_id: String,
    #[schemars(description = "New description; an empty string clears the stored one")]
    pub description: String,
}

/// Request payload for adding or overwriting KMS key tags.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminKmsTagKeyRequest {
    #[schemars(description = "ID or ARN of the KMS key")]
    pub key_id: String,
    #[schemars(
        description = "Tags to add or overwrite as a JSON object of key/value pairs; tags outside it are left untouched, and the reserved `name` tag cannot be rewritten"
    )]
    pub tags: std::collections::BTreeMap<String, String>,
}

/// Request payload for removing KMS key tags.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminKmsUntagKeyRequest {
    #[schemars(description = "ID or ARN of the KMS key")]
    pub key_id: String,
    #[schemars(
        description = "Tag keys to remove; keys that are not set are ignored, and the reserved `name` tag cannot be removed"
    )]
    pub tag_keys: Vec<String>,
}

/// Request payload for configuring or reconfiguring the KMS service backend.
#[derive(Serialize, Deserialize, JsonSchema, Clone)]
pub struct AdminKmsConfigureRequest {
    #[schemars(
        description = "KMS backend type: Local, VaultKV2 (aliases: vault, vault-kv2), VaultTransit (alias: vault-transit), or AWS (aliases: aws, aws-kms). Static KMS must be configured via server environment variables rather than this endpoint"
    )]
    pub backend_type: String,
    #[serde(default)]
    #[schemars(description = "Directory to store key files (required for Local backend)")]
    pub key_dir: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional master key for encrypting stored Local KMS keys; never echoed back"
    )]
    pub master_key: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional octal file permissions for Local KMS key files, e.g. 384 for 0o600"
    )]
    pub file_permissions: Option<u32>,
    #[serde(default)]
    #[schemars(
        description = "Vault server URL, e.g. https://vault.example.com:8200 (required for VaultKV2 and VaultTransit)"
    )]
    pub address: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Vault authentication method: token (default for Vault), approle, kubernetes, or token-file"
    )]
    pub auth_method_type: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Vault token when auth_method_type is token; leave empty on reconfigure to reuse existing stored Vault credentials"
    )]
    pub vault_token: Option<String>,
    #[serde(default)]
    #[schemars(description = "Vault AppRole role_id (required when auth_method_type is approle)")]
    pub vault_role_id: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Inline Vault AppRole secret_id (when auth_method_type is approle and vault_secret_id_file is unset); never echoed back"
    )]
    pub vault_secret_id: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Server-local file path holding the Vault AppRole secret_id (optional for approle; takes precedence over vault_secret_id)"
    )]
    pub vault_secret_id_file: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Vault auth engine mount path for approle (default: approle) or kubernetes (default: kubernetes)"
    )]
    pub vault_auth_mount: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Vault Kubernetes role name (required when auth_method_type is kubernetes)"
    )]
    pub vault_kubernetes_role: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Server-local path to the projected Kubernetes ServiceAccount JWT (optional for kubernetes)"
    )]
    pub vault_kubernetes_jwt_path: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Server-local path to the Vault agent token file (required when auth_method_type is token-file)"
    )]
    pub vault_token_file_path: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Seconds between Vault token-file re-reads (optional for token-file; default 30)"
    )]
    pub vault_token_poll_interval_secs: Option<u64>,
    #[serde(default)]
    #[schemars(
        description = "Fail-closed token refresh safety window in seconds (optional for approle, kubernetes, or token-file)"
    )]
    pub vault_refresh_safety_window_secs: Option<u64>,
    #[serde(default)]
    #[schemars(description = "Optional Vault Enterprise namespace")]
    pub namespace: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Vault Transit engine mount path (default: transit; optional legacy field on VaultKV2)"
    )]
    pub mount_path: Option<String>,
    #[serde(default)]
    #[schemars(description = "Vault KV v2 engine mount path (VaultKV2 only; default: secret)")]
    pub kv_mount: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Path prefix for keys inside the Vault KV v2 store (VaultKV2 only; default: rustfs/kms/keys)"
    )]
    pub key_path_prefix: Option<String>,
    #[serde(default)]
    #[schemars(description = "Skip TLS certificate verification for Vault (development only)")]
    pub skip_tls_verify: Option<bool>,
    #[serde(default)]
    #[schemars(description = "Server-local path to a PEM CA bundle for Vault TLS")]
    pub ca_cert_path: Option<String>,
    #[serde(default)]
    #[schemars(description = "Server-local path to a PEM client certificate for Vault mTLS")]
    pub client_cert_path: Option<String>,
    #[serde(default)]
    #[schemars(description = "Server-local path to a PEM client private key for Vault mTLS")]
    pub client_key_path: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "AWS region hosting the KMS keys, e.g. us-east-1 (required for AWS backend)"
    )]
    pub region: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional AWS KMS endpoint URL override for local emulators or private endpoints (AWS backend only)"
    )]
    pub endpoint_url: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional default master key ID or ARN for automatic encryption")]
    pub default_key_id: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional KMS backend operation timeout in seconds (default: 30)")]
    pub timeout_seconds: Option<u64>,
    #[serde(default)]
    #[schemars(description = "Optional number of backend retry attempts (default: 3)")]
    pub retry_attempts: Option<u32>,
    #[serde(default)]
    #[schemars(description = "Whether to enable KMS metadata caching (default: true)")]
    pub enable_cache: Option<bool>,
    #[serde(default)]
    #[schemars(description = "Optional maximum number of keys to keep in cache")]
    pub max_cached_keys: Option<usize>,
    #[serde(default)]
    #[schemars(description = "Optional cache entry TTL in seconds")]
    pub cache_ttl_seconds: Option<u64>,
    #[serde(default)]
    #[schemars(
        description = "Allow development-only insecure defaults such as plaintext Local KMS or HTTP Vault (default: false)"
    )]
    pub allow_insecure_dev_defaults: Option<bool>,
}

impl std::fmt::Debug for AdminKmsConfigureRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdminKmsConfigureRequest")
            .field("backend_type", &self.backend_type)
            .field("key_dir", &self.key_dir)
            .field(
                "master_key",
                &self.master_key.as_ref().map(|_| "[REDACTED]"),
            )
            .field("file_permissions", &self.file_permissions)
            .field("address", &self.address)
            .field("auth_method_type", &self.auth_method_type)
            .field(
                "vault_token",
                &self.vault_token.as_ref().map(|_| "[REDACTED]"),
            )
            .field("vault_role_id", &self.vault_role_id)
            .field(
                "vault_secret_id",
                &self.vault_secret_id.as_ref().map(|_| "[REDACTED]"),
            )
            .field("vault_secret_id_file", &self.vault_secret_id_file)
            .field("vault_auth_mount", &self.vault_auth_mount)
            .field("vault_kubernetes_role", &self.vault_kubernetes_role)
            .field("vault_kubernetes_jwt_path", &self.vault_kubernetes_jwt_path)
            .field("vault_token_file_path", &self.vault_token_file_path)
            .field(
                "vault_token_poll_interval_secs",
                &self.vault_token_poll_interval_secs,
            )
            .field(
                "vault_refresh_safety_window_secs",
                &self.vault_refresh_safety_window_secs,
            )
            .field("namespace", &self.namespace)
            .field("mount_path", &self.mount_path)
            .field("kv_mount", &self.kv_mount)
            .field("key_path_prefix", &self.key_path_prefix)
            .field("skip_tls_verify", &self.skip_tls_verify)
            .field("ca_cert_path", &self.ca_cert_path)
            .field("client_cert_path", &self.client_cert_path)
            .field("client_key_path", &self.client_key_path)
            .field("region", &self.region)
            .field("endpoint_url", &self.endpoint_url)
            .field("default_key_id", &self.default_key_id)
            .field("timeout_seconds", &self.timeout_seconds)
            .field("retry_attempts", &self.retry_attempts)
            .field("enable_cache", &self.enable_cache)
            .field("max_cached_keys", &self.max_cached_keys)
            .field("cache_ttl_seconds", &self.cache_ttl_seconds)
            .field(
                "allow_insecure_dev_defaults",
                &self.allow_insecure_dev_defaults,
            )
            .finish()
    }
}

/// Request payload for starting or restarting the KMS service.
#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct AdminKmsStartRequest {
    #[serde(default)]
    #[schemars(
        description = "Force restart the KMS service if it is already running (default: false)"
    )]
    pub force: Option<bool>,
}

/// Request payload for starting a bulk DEK rekey sweep.
#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct AdminKmsRekeyStartRequest {
    #[serde(default)]
    #[schemars(
        description = "Optional list of bucket names to sweep; sweeps every bucket when omitted or empty"
    )]
    pub buckets: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(description = "Optional object key prefix to restrict the rekey sweep to")]
    pub prefix: Option<String>,
}

/// Request payload for creating a sealed server-side KMS backup bundle.
#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct AdminKmsBackupCreateRequest {
    #[serde(default)]
    #[schemars(
        description = "Optional bundle name under the server's RUSTFS_KMS_BACKUP_DIR (single path component of [A-Za-z0-9._-], not starting with '.'); generated automatically when omitted"
    )]
    pub backup_id: Option<String>,
}

/// Request payload for running a zero-write KMS restore dry-run.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct AdminKmsRestoreDryRunRequest {
    #[schemars(
        description = "Bundle name under the server's RUSTFS_KMS_BACKUP_DIR to preflight (single name component, no path separators)"
    )]
    pub bundle: String,
    #[serde(default)]
    #[schemars(
        description = "Optional highest snapshot generation the target has already observed; a bundle older than this is reported as a generation regression"
    )]
    pub observed_generation: Option<u64>,
}

/// Request payload for executing a KMS restore from a sealed server-side bundle.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct AdminKmsRestoreRequest {
    #[schemars(
        description = "Bundle name under the server's RUSTFS_KMS_BACKUP_DIR to restore (single name component, no path separators)"
    )]
    pub bundle: String,
    #[serde(default)]
    #[schemars(
        description = "Optional highest snapshot generation the target has already observed"
    )]
    pub observed_generation: Option<u64>,
    #[schemars(
        description = "First confirmation: the exact backup_id reported by admin_kms_restore_dry_run for this bundle"
    )]
    pub confirm_backup_id: String,
    #[schemars(
        description = "Second confirmation: explicit conflict policy, either \"fail\" (refuses writes) or \"restore-into-empty-target\" (writes only into an empty target key directory)"
    )]
    pub confirm_conflict_policy: String,
}

/// Request payload for aborting an interrupted KMS restore.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct AdminKmsRestoreAbortRequest {
    #[schemars(
        description = "Confirmation: the exact target_key_dir reported by admin_kms_backup_status whose interrupted restore is being rolled back"
    )]
    pub confirm_target_key_dir: String,
}

/// Request payload for adding a remote storage tier (an ILM transition destination).
#[derive(Serialize, Deserialize, JsonSchema, Clone)]
pub struct AdminAddTierRequest {
    #[schemars(
        description = "Remote tier type: minio, s3, r2, wasabi, rustfs, aliyun, tencent, huaweicloud, azure, or gcs"
    )]
    pub tier_type: String,
    #[schemars(description = "Tier name; the server requires an UPPERCASE name, e.g. WARM-MINIO")]
    pub name: String,
    #[schemars(
        description = "Endpoint of the remote storage service, e.g. https://s3.amazonaws.com"
    )]
    pub endpoint: String,
    #[schemars(
        description = "Bucket on the remote storage service that receives the transitioned objects"
    )]
    pub tier_bucket: String,
    #[serde(default)]
    #[schemars(
        description = "Access key of the remote storage credentials; required for every type except gcs"
    )]
    pub access_key: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Secret key of the remote storage credentials; required for every type except gcs and never echoed back"
    )]
    pub secret_key: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional prefix under which the transitioned objects are stored on the remote service"
    )]
    pub prefix: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Region of the remote storage service. Required for Wasabi tiers; optional for other providers"
    )]
    pub region: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional storage class on the remote service (s3, rustfs, and gcs tiers). Leave unset for Azure"
    )]
    pub storage_class: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "gcs tiers only: the service-account credentials JSON, used instead of the access/secret key pair; never echoed back"
    )]
    pub gcs_creds: Option<String>,
    #[serde(default)]
    #[schemars(description = "Azure service-principal tenant ID is unsupported. Leave unset")]
    pub azure_tenant_id: Option<String>,
    #[serde(default)]
    #[schemars(description = "Azure service-principal client ID is unsupported. Leave unset")]
    pub azure_client_id: Option<String>,
    #[serde(default)]
    #[schemars(description = "Azure service-principal client secret is unsupported. Leave unset")]
    pub azure_client_secret: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Skip the server-side reference checks, e.g. add a tier whose remote backend is not empty (default false)"
    )]
    pub force: Option<bool>,
}

/// Request payload for removing a remote storage tier.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminRemoveTierRequest {
    #[schemars(description = "Name of the tier to remove, e.g. WARM-MINIO")]
    pub tier_name: String,
    #[serde(default)]
    #[schemars(
        description = "Skip the server-side reference checks, e.g. remove a tier still named by a lifecycle rule (default false)"
    )]
    pub force: Option<bool>,
}

/// Request payload for reading the tier statistics.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminTierStatsRequest {
    #[serde(default)]
    #[schemars(description = "Optional tier name to scope the answer to, e.g. WARM-MINIO")]
    pub tier: Option<String>,
}

/// Request payload for pointing a bucket's replication at a remote target.
#[derive(Serialize, Deserialize, JsonSchema, Clone)]
pub struct AdminSetRemoteTargetRequest {
    #[schemars(description = "Name of the local source bucket that replicates into the target")]
    pub bucket_name: String,
    #[serde(default)]
    #[schemars(
        description = "Remote endpoint, e.g. https://peer.example.com:9000. Required on creation and when replacing the connection"
    )]
    pub endpoint: String,
    #[serde(default)]
    #[schemars(
        description = "Remote destination bucket. Required on creation and when replacing the connection"
    )]
    pub target_bucket: String,
    #[schemars(
        description = "What the target serves: replication (bucket replication destination, default) or ilm (lifecycle transition destination)"
    )]
    pub target_type: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Remote access key. Required on creation and when replacing the connection"
    )]
    pub access_key: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Remote secret key. Required on creation and when replacing the connection; never echoed back"
    )]
    pub secret_key: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional session token of the remote credentials")]
    pub session_token: Option<String>,
    #[serde(default)]
    #[schemars(description = "ARN of the target to update; required when update is true")]
    pub arn: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Update the target named by arn. Omit all connection fields for a sync, proxy, bandwidth, or path-only update. Changing the connection requires its endpoint, target bucket, access key and secret key (default false)"
    )]
    pub update: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Connect over HTTPS. When omitted, defaults to true for an https:// endpoint and false otherwise"
    )]
    pub secure: Option<bool>,
    #[serde(default)]
    #[schemars(description = "Optional proxy path style of the remote endpoint: auto, on, or off")]
    pub path: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional region of the remote deployment (creation only)")]
    pub region: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional replication bandwidth limit in bytes per second")]
    pub bandwidth_limit: Option<i64>,
    #[serde(default)]
    #[schemars(
        description = "Synchronous replication: answer the write only after the remote copy exists (default false)"
    )]
    pub replication_sync: Option<bool>,
    #[serde(default)]
    #[schemars(description = "Optional storage class used for the remote writes (creation only)")]
    pub storage_class: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Skip the remote TLS certificate verification (HTTPS targets only, default false)"
    )]
    pub skip_tls_verify: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Optional PEM bundle of a private CA to trust for the remote TLS connection (HTTPS targets only)"
    )]
    pub ca_cert_pem: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Do not proxy GET/HEAD reads for missing objects from this target (default false)"
    )]
    pub disable_proxy: Option<bool>,
}

/// Request payload for removing a bucket's remote replication target.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminRemoveRemoteTargetRequest {
    #[schemars(description = "Name of the local source bucket the target belongs to")]
    pub bucket_name: String,
    #[schemars(
        description = "ARN of the remote target to remove, as admin_set_remote_target or admin_list_remote_targets reported it"
    )]
    pub arn: String,
}

/// Request payload for a replication diff.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminReplicationDiffRequest {
    #[schemars(description = "Name of the replicated bucket")]
    pub bucket_name: String,
    #[serde(default)]
    #[schemars(description = "Optional prefix to narrow the scan to, e.g. reports/2026/")]
    pub prefix: Option<String>,
}

/// Request payload naming a notification or audit target instance.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminTargetNameRequest {
    #[schemars(
        description = "Target type: notify_webhook, notify_amqp, notify_kafka, notify_mqtt, notify_mysql, notify_nats, notify_postgres, notify_redis, or notify_pulsar (audit targets use the audit_ prefix: audit_webhook, audit_kafka, audit_mqtt, audit_amqp, audit_nats, audit_pulsar)"
    )]
    pub target_type: String,
    #[schemars(description = "Name of the target instance, e.g. primary-hook")]
    pub target_name: String,
}

/// Request payload for configuring a notification or audit target instance.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSetTargetRequest {
    #[schemars(
        description = "Target type: notify_webhook, notify_amqp, notify_kafka, notify_mqtt, notify_mysql, notify_nats, notify_postgres, notify_redis, or notify_pulsar (audit targets use the audit_ prefix: audit_webhook, audit_kafka, audit_mqtt, audit_amqp, audit_nats, audit_pulsar)"
    )]
    pub target_type: String,
    #[schemars(
        description = "Name of the target instance to create or replace, e.g. primary-hook"
    )]
    pub target_name: String,
    #[schemars(
        description = "Configuration of the target as key/value pairs, e.g. {\"endpoint\": \"http://127.0.0.1:3000/hook\", \"auth_token\": \"...\"}; the server enables the target and validates the keys. Values are sent to the server once and are not echoed back"
    )]
    pub key_values: std::collections::BTreeMap<String, String>,
}

/// Request payload naming one site-replication repair operation.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSiteReplicationRepairStatusRequest {
    #[schemars(
        description = "Operation ID (a UUID) of the repair to look up, as supplied to execute"
    )]
    pub operation_id: String,
}

/// Request payload for one site-replication resync operation against a peer.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSiteReplicationResyncRequest {
    #[schemars(
        description = "Deployment ID of the peer site to resynchronize against (see admin_site_replication_info); resyncing to this site itself is refused"
    )]
    pub deployment_id: String,
    #[schemars(
        description = "Resync operation: 'start' resynchronizes every bucket of this site to the peer, 'cancel' stops an active resync, 'status' reports the current resync"
    )]
    pub operation: String,
    #[serde(default)]
    #[schemars(
        description = "Opaque nextContinuationToken from the previous resync status page (status only)"
    )]
    pub continuation_token: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Maximum bucket outcomes per status page (1–1000; server default: 100)"
    )]
    pub limit: Option<u16>,
}

/// Request payload for the site-replication repair workflow.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminSiteReplicationRepairRequest {
    #[schemars(
        description = "'dry-run' plans the repair and reports a preflight token without changing anything, or 'execute' repairs the metadata after a dry-run"
    )]
    pub mode: String,
    #[serde(default)]
    #[schemars(
        description = "Preflight token from the dry-run answer (required for 'execute'; not accepted by 'dry-run')"
    )]
    pub preflight_token: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Caller-generated UUID required for execute. Keep it for admin_site_replication_repair_status if the response is lost; omit for dry-run"
    )]
    pub operation_id: Option<String>,
}

/// One site entry in a site-replication add request.
#[derive(Serialize, Deserialize, JsonSchema, Clone)]
pub struct AdminSiteReplicationPeerSite {
    #[serde(default)]
    #[schemars(description = "Human-readable site name, e.g. 'site-a'")]
    pub name: String,
    #[schemars(
        description = "Site endpoint URL, e.g. 'https://site-b.example.com:9000' (sent as 'endpoints' on the wire)"
    )]
    pub endpoint: String,
    #[serde(default)]
    #[schemars(
        description = "Admin access key for this peer site (required for remote sites; omit for the local site)"
    )]
    pub access_key: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Admin secret key for this peer site (required for remote sites; omit for the local site)"
    )]
    pub secret_key: Option<String>,
    #[serde(default)]
    #[schemars(description = "Skip TLS certificate verification when connecting to this peer")]
    pub skip_tls_verify: bool,
    #[serde(default)]
    #[schemars(
        description = "Custom CA certificate PEM bundle used to verify this peer's TLS certificate"
    )]
    pub ca_cert_pem: Option<String>,
}

impl std::fmt::Debug for AdminSiteReplicationPeerSite {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdminSiteReplicationPeerSite")
            .field("name", &self.name)
            .field("endpoint", &self.endpoint)
            .field(
                "access_key",
                &self.access_key.as_ref().map(|_| "[redacted]"),
            )
            .field(
                "secret_key",
                &self.secret_key.as_ref().map(|_| "[redacted]"),
            )
            .field("skip_tls_verify", &self.skip_tls_verify)
            .field(
                "has_custom_ca",
                &self
                    .ca_cert_pem
                    .as_deref()
                    .is_some_and(|pem| !pem.trim().is_empty()),
            )
            .finish()
    }
}

/// Request payload for adding sites to site replication.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSiteReplicationAddRequest {
    #[schemars(
        description = "Peer sites to configure for site replication (at least one remote site with credentials; the server injects the local site if omitted)"
    )]
    pub sites: Vec<AdminSiteReplicationPeerSite>,
    #[serde(default)]
    #[schemars(
        description = "Enable ILM expiry rule replication across the added sites (default false)"
    )]
    pub replicate_ilm_expiry: bool,
}

impl std::fmt::Debug for AdminSiteReplicationAddRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdminSiteReplicationAddRequest")
            .field("sites", &self.sites)
            .field("replicate_ilm_expiry", &self.replicate_ilm_expiry)
            .finish()
    }
}

/// Request payload for editing an existing site-replication peer configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSiteReplicationEditRequest {
    #[serde(default)]
    #[schemars(
        description = "Deployment ID of the existing peer. Required when changing its endpoint"
    )]
    pub deployment_id: Option<String>,
    #[serde(default)]
    #[schemars(description = "Updated site name (omitting preserves the stored name)")]
    pub name: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Current site endpoint if deployment_id is omitted. With deployment_id, this may be the new endpoint"
    )]
    pub endpoint: Option<String>,
    #[serde(default)]
    #[schemars(description = "Sync state override for this peer: 'enable' or 'disable'")]
    pub sync: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Default per-bucket replication bandwidth limit in bytes/sec (0 disables throttling)"
    )]
    pub default_bandwidth_limit: Option<u64>,
    #[serde(default)]
    #[schemars(description = "Object naming mode for this peer")]
    pub object_naming_mode: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Override TLS verification skip for this peer (omit to preserve current setting)"
    )]
    pub skip_tls_verify: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Override custom CA certificate PEM bundle for this peer (omit to preserve current setting)"
    )]
    pub ca_cert_pem: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Cluster-wide ILM expiry replication toggle: true enables, false disables, omit leaves unchanged"
    )]
    pub ilm_expiry_replication: Option<bool>,
}

impl std::fmt::Debug for AdminSiteReplicationEditRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdminSiteReplicationEditRequest")
            .field("deployment_id", &self.deployment_id)
            .field("name", &self.name)
            .field("endpoint", &self.endpoint)
            .field("sync", &self.sync)
            .field("default_bandwidth_limit", &self.default_bandwidth_limit)
            .field("object_naming_mode", &self.object_naming_mode)
            .field("skip_tls_verify", &self.skip_tls_verify)
            .field(
                "ca_cert_pem",
                &self.ca_cert_pem.as_ref().map(|_| "[redacted]"),
            )
            .field("ilm_expiry_replication", &self.ilm_expiry_replication)
            .finish()
    }
}

/// Request payload for removing sites from site replication (legacy v1 or durable v2).
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminSiteReplicationRemoveRequest {
    #[serde(default)]
    #[schemars(
        description = "Removal protocol mode: omit for legacy remove (/remove), or set 'dry-run' / 'execute' for durable two-phase removal (/remove-v2)"
    )]
    pub mode: Option<String>,
    #[serde(default)]
    #[schemars(description = "Site names to remove from replication")]
    pub sites: Vec<String>,
    #[serde(default)]
    #[schemars(description = "Remove all sites from site replication (default false)")]
    pub all: bool,
    #[serde(default)]
    #[schemars(
        description = "Sites to mark as decommissioned during durable remove-v2 (only valid when mode is set)"
    )]
    pub decommissioned_sites: Vec<String>,
    #[serde(default)]
    #[schemars(
        description = "Operation ID from the dry-run answer (required for mode 'execute'; only valid for remove-v2)"
    )]
    pub operation_id: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Preflight token from the dry-run answer (required for mode 'execute'; not accepted by 'dry-run')"
    )]
    pub preflight_token: Option<String>,
}

/// Request payload for checking durable site-replication removal v2 capabilities.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSiteReplicationRemoveCapabilitiesRequest {
    #[serde(default)]
    #[schemars(
        description = "Set true to query only the receiving node instead of probing every node in the local site (default false)"
    )]
    pub local: bool,
}

/// One peer entry in a direct site-replication state edit request.
#[derive(Serialize, Deserialize, JsonSchema, Clone)]
pub struct AdminSiteReplicationStatePeer {
    #[serde(default)]
    #[schemars(
        description = "Site endpoint URL. Required for a new deployment. Omit to use the current endpoint for an existing deployment"
    )]
    pub endpoint: String,
    #[serde(default)]
    #[schemars(description = "Human-readable site name for a new deployment entry")]
    pub name: String,
    #[serde(default)]
    #[schemars(description = "Deployment ID (defaults to the map key when omitted)")]
    pub deployment_id: String,
    #[serde(default)]
    #[schemars(description = "Sync state for a new deployment entry: enable or disable")]
    pub sync: Option<String>,
    #[schemars(description = "Required ILM expiry replication setting for this deployment")]
    pub replicate_ilm_expiry: bool,
    #[serde(default)]
    #[schemars(description = "Object naming mode for a new deployment entry")]
    pub object_naming_mode: Option<String>,
    #[serde(default)]
    #[schemars(description = "Skip TLS verification for a new deployment entry")]
    pub skip_tls_verify: bool,
    #[serde(default)]
    #[schemars(description = "Custom CA certificate PEM bundle for a new deployment entry")]
    pub ca_cert_pem: Option<String>,
}

impl std::fmt::Debug for AdminSiteReplicationStatePeer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdminSiteReplicationStatePeer")
            .field("endpoint", &self.endpoint)
            .field("name", &self.name)
            .field("deployment_id", &self.deployment_id)
            .field("sync", &self.sync)
            .field("replicate_ilm_expiry", &self.replicate_ilm_expiry)
            .field("object_naming_mode", &self.object_naming_mode)
            .field("skip_tls_verify", &self.skip_tls_verify)
            .field(
                "ca_cert_pem",
                &self.ca_cert_pem.as_ref().map(|_| "[redacted]"),
            )
            .finish()
    }
}

/// Request payload for directly editing the site-replication state map.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSiteReplicationStateEditRequest {
    #[schemars(
        description = "Map of deployment IDs to explicit ILM expiry settings. Existing peers update only that flag; use admin_site_replication_edit for other settings"
    )]
    pub peers: std::collections::BTreeMap<String, AdminSiteReplicationStatePeer>,
    #[schemars(
        description = "RFC3339 timestamp newer than the site's current updatedAt (e.g. '2026-07-22T01:00:00Z'); older or missing timestamps are ignored by the server"
    )]
    pub updated_at: String,
}

impl std::fmt::Debug for AdminSiteReplicationStateEditRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdminSiteReplicationStateEditRequest")
            .field("peers", &self.peers)
            .field("updated_at", &self.updated_at)
            .finish()
    }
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

/// Copy source facts for an `s3:PutObject` permission check.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AdminPermissionCopySource {
    #[schemars(description = "Source bucket name for a planned copy operation")]
    pub bucket: String,
    #[schemars(description = "Source object key for a planned copy operation")]
    pub object: String,
    #[serde(default)]
    #[schemars(description = "Optional source object version ID")]
    pub version_id: Option<String>,
}

/// One permission check evaluated by `admin_evaluate_account_permissions`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AdminPermissionCheck {
    #[schemars(
        description = "Unique non-empty caller-chosen identifier for this check (1 to 128 characters)"
    )]
    pub id: String,
    #[schemars(
        description = "Concrete S3, Admin, or KMS action to evaluate (e.g., s3:GetObject, s3:PutObject, admin:ServerInfo, kms:ListKeys); wildcards are not allowed"
    )]
    pub action: String,
    #[serde(default)]
    #[schemars(description = "Target bucket name, when applicable")]
    pub bucket: Option<String>,
    #[serde(default)]
    #[schemars(description = "Target object key (or table/namespace target), when applicable")]
    pub object: Option<String>,
    #[serde(default)]
    #[schemars(description = "Target object version ID (only for version-specific S3 actions)")]
    pub version_id: Option<String>,
    #[serde(default)]
    #[schemars(description = "Target KMS key ID (only for KMS actions)")]
    pub key_id: Option<String>,
    #[serde(default)]
    #[schemars(description = "List prefix for s3:ListBucket or s3:ListBucketVersions")]
    pub prefix: Option<String>,
    #[serde(default)]
    #[schemars(description = "Planned RFC 3339 retention date for s3:PutObjectRetention")]
    pub retain_until_date: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Planned retention mode for s3:PutObjectRetention: GOVERNANCE or COMPLIANCE"
    )]
    pub retention_mode: Option<String>,
    #[serde(default)]
    #[schemars(description = "Planned legal hold status for s3:PutObjectLegalHold: ON or OFF")]
    pub legal_hold_status: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Planned object tags for s3:PutObject, s3:PutObjectTagging, or s3:PutObjectVersionTagging (at most 10 tags)"
    )]
    pub request_tags: Option<std::collections::BTreeMap<String, String>>,
    #[serde(default)]
    #[schemars(description = "Planned S3 authentication type: REST-HEADER or REST-QUERY-STRING")]
    pub auth_type: Option<String>,
    #[serde(
        default,
        deserialize_with = "deserialize_permission_fact",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(
        description = "Planned copy source for s3:PutObject. Omit when unknown or pass null to state it will be absent"
    )]
    pub copy_source: Option<Option<AdminPermissionCopySource>>,
    #[serde(
        default,
        deserialize_with = "deserialize_permission_fact",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(
        description = "Planned If-Match header for supported S3 object actions. Omit when unknown or pass null to state it will be absent"
    )]
    pub if_match: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "deserialize_permission_fact",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(
        description = "Planned If-None-Match header for supported S3 object actions. Omit when unknown or pass null to state it will be absent"
    )]
    pub if_none_match: Option<Option<String>>,
    #[serde(default)]
    #[schemars(
        description = "Planned S3 operation shape for s3:PutObject: PutObject, CopyObject, CreateMultipartUpload, UploadPart, UploadPartCopy, or CompleteMultipartUpload"
    )]
    pub operation: Option<String>,
}

// Preserve explicitly absent request facts for the advisory permission evaluator.
fn deserialize_permission_fact<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

/// Request payload for evaluating effective permissions of the calling account.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AdminEvaluateAccountPermissionsRequest {
    #[schemars(
        description = "List of 1 to 128 permission checks with unique IDs to evaluate for the authenticated caller"
    )]
    pub checks: Vec<AdminPermissionCheck>,
}

/// Request payload for rotating the calling account's own secret key (password).
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminChangeOwnPasswordRequest {
    #[schemars(
        description = "Current secret key (password) of the authenticated account as proof of possession"
    )]
    pub current_secret_key: String,
    #[schemars(
        description = "New secret key (at least 8 characters and different from the current secret key); shown in this call only"
    )]
    pub new_secret_key: String,
}

impl std::fmt::Debug for AdminChangeOwnPasswordRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdminChangeOwnPasswordRequest")
            .field("current_secret_key", &"[redacted]")
            .field("new_secret_key", &"[redacted]")
            .finish()
    }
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

/// Request payload naming one remote storage tier.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminTierNameRequest {
    #[schemars(description = "Name of the remote tier (e.g. COLD-S3)")]
    pub tier_name: String,
}

/// Request payload for rotating/updating credentials of an existing remote tier.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminEditTierRequest {
    #[schemars(description = "Name of the existing remote tier to update (e.g. COLD-S3)")]
    pub tier_name: String,
    #[serde(default)]
    #[schemars(
        description = "New access key (S3-compatible, Wasabi, MinIO, RustFS, Aliyun, Tencent, Huawei Cloud, R2, or Azure account name)"
    )]
    pub access_key: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "New secret key (or Azure account key). Sent once and never echoed back"
    )]
    pub secret_key: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Base64-encoded GCS service account JSON credentials (sent once and never echoed back)"
    )]
    pub creds_json_base64: Option<String>,
}

/// Request payload for clearing all remote storage tiers.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminTierClearRequest {
    #[schemars(
        description = "Server confirmation token required by POST /rustfs/admin/v3/tier/clear (sent as the 'rand' query parameter)"
    )]
    pub confirmation_token: String,
    #[serde(default)]
    #[schemars(
        description = "Set true to force-clear tiers even when referenced by lifecycle rules"
    )]
    pub force: Option<bool>,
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

/// Request payload for publishing a TLS server certificate and private key.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminPublishTlsCertificateRequest {
    #[schemars(
        description = "Expected target_revision from admin_list_tls_certificates for optimistic concurrency"
    )]
    pub expected_target_revision: String,
    #[schemars(description = "Non-nil UUID identifying this certificate issuance")]
    pub issuance_id: String,
    #[schemars(description = "PEM-encoded leaf certificate (and optional chain)")]
    pub certificate_pem: String,
    #[schemars(
        description = "PEM-encoded private key matching the leaf certificate (sent once and never echoed back)"
    )]
    pub private_key_pem: String,
    #[serde(default)]
    #[schemars(
        description = "Publication schema version (defaults to 'rustfs.tls-publish/v1alpha1')"
    )]
    pub schema_version: Option<String>,
    #[serde(default)]
    #[schemars(description = "Target resource ID (defaults to 'server-default')")]
    pub resource_id: Option<String>,
}

/// Request payload for enumerating the longest-held namespace locks.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminTopLocksRequest {
    #[serde(default)]
    #[schemars(description = "Maximum number of held locks to return, 1-10000 (default 1000)")]
    pub count: Option<u32>,
}

/// Request payload for force-releasing namespace locks.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminForceUnlockRequest {
    #[schemars(
        description = "Non-empty list of lock resources to force-release, each as 'bucket/object' or a bucket-only name"
    )]
    pub resources: Vec<String>,
}

/// Request payload for running an admin speedtest.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSpeedtestRequest {
    #[serde(default)]
    #[schemars(
        description = "Optional speedtest mode: object (default), drive (live per-drive throughput), net (inter-node network probe), or site"
    )]
    pub mode: Option<String>,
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

/// Request payload for creating or updating an OIDC provider configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminPutOidcConfigRequest {
    #[schemars(
        description = "Identifier of the OIDC provider (ASCII letters, digits, underscores, or hyphens, e.g. 'default' or 'okta')"
    )]
    pub provider_id: String,
    #[schemars(
        description = "OpenID Connect discovery URL (absolute https:// URL, or http:// for loopback), e.g. https://idp.example.com/.well-known/openid-configuration"
    )]
    pub config_url: String,
    #[schemars(description = "OAuth2 / OIDC client ID registered with the identity provider")]
    pub client_id: String,
    #[serde(default)]
    #[schemars(
        description = "Optional OAuth2 / OIDC client secret; when omitted on an update, the server preserves any previously persisted secret"
    )]
    pub client_secret: Option<String>,
    #[serde(default)]
    #[schemars(description = "Whether the provider is enabled (server default: true)")]
    pub enabled: Option<bool>,
    #[serde(default)]
    #[schemars(description = "Display name shown on the login page")]
    pub display_name: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional expected OIDC issuer URL override")]
    pub issuer: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "OAuth2 scopes to request (must include 'openid'; server default: ['openid', 'profile', 'email'])"
    )]
    pub scopes: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(description = "Additional accepted JWT audience values")]
    pub other_audiences: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(
        description = "Explicit callback redirect URI (required when redirect_uri_dynamic is false)"
    )]
    pub redirect_uri: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Whether to derive the callback redirect URI dynamically from incoming request headers (server default: true)"
    )]
    pub redirect_uri_dynamic: Option<bool>,
    #[serde(default)]
    #[schemars(description = "JWT claim carrying policy names (server default: 'policy')")]
    pub claim_name: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional prefix prepended to claim-derived policy names")]
    pub claim_prefix: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Comma-separated IAM policies. A non-empty value overrides both policy-claim and group-derived policies"
    )]
    pub role_policy: Option<String>,
    #[serde(default)]
    #[schemars(description = "JWT claim carrying group memberships (server default: 'groups')")]
    pub groups_claim: Option<String>,
    #[serde(default)]
    #[schemars(description = "JWT claim carrying roles (server default: 'roles')")]
    pub roles_claim: Option<String>,
    #[serde(default)]
    #[schemars(description = "JWT claim carrying user email (server default: 'email')")]
    pub email_claim: Option<String>,
    #[serde(default)]
    #[schemars(description = "JWT claim carrying username (server default: 'preferred_username')")]
    pub username_claim: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Hide this provider from the public login UI (server default: false)"
    )]
    pub hide_from_ui: Option<bool>,
}

/// Request payload naming one OIDC provider ID.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminOidcProviderIdRequest {
    #[schemars(
        description = "Identifier of the OIDC provider (ASCII letters, digits, underscores, or hyphens, e.g. 'default' or 'okta')"
    )]
    pub provider_id: String,
}

/// Request payload for validating a candidate OIDC provider configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminValidateOidcConfigRequest {
    #[serde(default)]
    #[schemars(
        description = "Optional OIDC provider ID to validate under (ASCII letters, digits, underscores, or hyphens; server default: 'default')"
    )]
    pub provider_id: Option<String>,
    #[schemars(
        description = "OpenID Connect discovery URL (absolute https:// URL, or http:// for loopback)"
    )]
    pub config_url: String,
    #[schemars(description = "OAuth2 / OIDC client ID registered with the identity provider")]
    pub client_id: String,
    #[serde(default)]
    #[schemars(description = "Optional OAuth2 / OIDC client secret")]
    pub client_secret: Option<String>,
    #[serde(default)]
    #[schemars(description = "Whether the provider is enabled (server default: true)")]
    pub enabled: Option<bool>,
    #[serde(default)]
    #[schemars(description = "Display name shown on the login page")]
    pub display_name: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional expected OIDC issuer URL override")]
    pub issuer: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "OAuth2 scopes to request (must include 'openid'; server default: ['openid', 'profile', 'email'])"
    )]
    pub scopes: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(description = "Additional accepted JWT audience values")]
    pub other_audiences: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(
        description = "Explicit callback redirect URI (required when redirect_uri_dynamic is false)"
    )]
    pub redirect_uri: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Whether to derive the callback redirect URI dynamically (server default: true)"
    )]
    pub redirect_uri_dynamic: Option<bool>,
    #[serde(default)]
    #[schemars(description = "JWT claim carrying policy names (server default: 'policy')")]
    pub claim_name: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional prefix prepended to claim-derived policy names")]
    pub claim_prefix: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Comma-separated IAM policies. A non-empty value overrides both policy-claim and group-derived policies"
    )]
    pub role_policy: Option<String>,
    #[serde(default)]
    #[schemars(description = "JWT claim carrying group memberships (server default: 'groups')")]
    pub groups_claim: Option<String>,
    #[serde(default)]
    #[schemars(description = "JWT claim carrying roles (server default: 'roles')")]
    pub roles_claim: Option<String>,
    #[serde(default)]
    #[schemars(description = "JWT claim carrying user email (server default: 'email')")]
    pub email_claim: Option<String>,
    #[serde(default)]
    #[schemars(description = "JWT claim carrying username (server default: 'preferred_username')")]
    pub username_claim: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Hide this provider from the public login UI (server default: false)"
    )]
    pub hide_from_ui: Option<bool>,
}

/// Request payload listing external IDP configurations of one type.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIdpTypeRequest {
    #[schemars(description = "Identity provider type: 'openid' or 'ldap'")]
    pub idp_type: String,
}

/// Request payload naming one external IDP configuration by type and instance name.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIdpConfigNameRequest {
    #[schemars(description = "Identity provider type: 'openid' or 'ldap'")]
    pub idp_type: String,
    #[schemars(description = "Provider configuration name (e.g. 'default', '_', or 'okta')")]
    pub name: String,
}

/// Request payload for creating or updating a generic external IDP configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminPutIdpConfigRequest {
    #[schemars(description = "Identity provider type: 'openid' or 'ldap'")]
    pub idp_type: String,
    #[schemars(description = "Provider configuration name (e.g. 'default', '_', or 'okta')")]
    pub name: String,
    #[serde(default)]
    #[schemars(description = "Optional JSON configuration payload to send with the PUT request")]
    pub config: Option<std::collections::BTreeMap<String, serde_json::Value>>,
}

/// Request payload for revoking STS / temporary credentials for a user under a provider.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminRevokeTokensRequest {
    #[schemars(
        description = "Identity provider of the tokens to revoke: 'builtin', 'ldap', or 'openid'"
    )]
    pub user_provider: String,
    #[serde(default)]
    #[schemars(
        description = "Target parent user whose STS tokens are revoked (default: the calling identity; revoking another user's tokens requires admin ListUsers permission)"
    )]
    pub user: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional MinIO-compatible tokenRevokeType filter (note: RustFS does not persist tokenRevokeType claims, so a non-empty value revokes nothing unless full_revoke is true)"
    )]
    pub token_revoke_type: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Set true to revoke all matching STS credentials for the user under the provider even when token_revoke_type is set"
    )]
    pub full_revoke: Option<bool>,
}

/// Request payload for creating a service account under an LDAP user DN.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIdpLdapAddServiceAccountRequest {
    #[serde(default)]
    #[schemars(
        description = "LDAP user DN the service account is created for, e.g. uid=alice,ou=people,dc=example,dc=com (default: the calling admin)"
    )]
    pub target_user: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional display name of the service account")]
    pub name: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional description of the service account")]
    pub description: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional inline session policy as a JSON object that narrows the account below the parent user's permissions"
    )]
    pub policy: Option<std::collections::BTreeMap<String, serde_json::Value>>,
}

/// Request payload for listing LDAP service-account and STS access keys for one user DN.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIdpLdapListAccessKeysRequest {
    #[serde(default)]
    #[schemars(
        description = "LDAP user DN whose access keys are listed, e.g. uid=alice,ou=people,dc=example,dc=com (default: the calling identity)"
    )]
    pub user_dn: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Which keys to include: 'all' (default), 'sts-only', 'svcacc-only', or 'users-only'"
    )]
    pub list_type: Option<String>,
}

/// Request payload for listing LDAP / builtin policy entity mappings.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIdpLdapListPolicyEntitiesRequest {
    #[serde(default)]
    #[schemars(description = "Optional user names or LDAP DNs to query policy mappings for")]
    pub users: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(
        description = "Optional group names or LDAP group DNs to query policy mappings for"
    )]
    pub groups: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(description = "Optional policy names to filter the returned policy mappings by")]
    pub policies: Option<Vec<String>>,
}

/// Request payload for attaching or detaching policies on an LDAP user or group.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIdpLdapPolicyActionRequest {
    #[schemars(description = "Policy operation to perform: 'attach' or 'detach'")]
    pub operation: String,
    #[schemars(description = "Non-empty list of canned policy names to attach or detach")]
    pub policies: Vec<String>,
    #[serde(default)]
    #[schemars(description = "Target LDAP user DN (give either 'user' or 'group', not both)")]
    pub user: Option<String>,
    #[serde(default)]
    #[schemars(description = "Target LDAP group DN (give either 'user' or 'group', not both)")]
    pub group: Option<String>,
}

/// Request payload for attaching or detaching builtin canned policies on a user or group.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminBuiltinPolicyAssociationRequest {
    #[schemars(description = "Non-empty list of canned policy names to attach or detach")]
    pub policies: Vec<String>,
    #[serde(default)]
    #[schemars(
        description = "Target IAM user access key (give either 'user' or 'group', not both)"
    )]
    pub user: Option<String>,
    #[serde(default)]
    #[schemars(description = "Target IAM group name (give either 'user' or 'group', not both)")]
    pub group: Option<String>,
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

/// Request payload for creating a tokenized multi-object ZIP download job.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminCreateObjectZipDownloadRequest {
    #[schemars(description = "Name of the S3 bucket to package objects from")]
    pub bucket_name: String,
    #[serde(default)]
    #[schemars(
        description = "Optional base prefix stripped from ZIP entry names; also listed when both objects and prefixes are empty"
    )]
    pub prefix: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional list of explicit object keys in bucket_name to include")]
    pub objects: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(
        description = "Optional list of key prefixes in bucket_name to recursively include"
    )]
    pub prefixes: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(
        description = "Optional filename for the ZIP Content-Disposition header (defaults to download.zip)"
    )]
    pub filename: Option<String>,
}

/// Request payload for downloading a tokenized multi-object ZIP archive to a local file.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminDownloadObjectZipRequest {
    #[schemars(
        description = "Download ID from the download_url returned by admin_create_object_zip_download (the segment before .zip)"
    )]
    pub download_id: String,
    #[schemars(
        description = "Encrypted download token from the token query parameter of download_url"
    )]
    pub token: String,
    #[schemars(
        description = "Local path where the ZIP archive will be written atomically (replaces an existing file)"
    )]
    pub file_path: String,
}

/// Request payload for reading the Iceberg REST Catalog configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergGetConfigRequest {
    #[serde(default)]
    #[schemars(
        description = "Optional warehouse (table bucket) name to include as the catalog prefix in defaults"
    )]
    pub warehouse: Option<String>,
}

/// Request payload naming one Iceberg warehouse (table bucket).
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergWarehouseRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
}

/// Request payload for disabling or cleaning up an Iceberg warehouse (table bucket).
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergDeleteWarehouseRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[serde(default)]
    #[schemars(
        description = "Set true to also remove empty table-catalog metadata objects before disabling the warehouse (default: false)"
    )]
    pub cleanup: Option<bool>,
}

/// Request payload for listing Iceberg namespaces in a warehouse.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergListNamespacesRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[serde(default)]
    #[schemars(
        description = "Optional parent namespace to list direct children under (dot-separated or unit-separator-delimited, e.g. 'analytics' or 'analytics.daily')"
    )]
    pub parent: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Continuation token from a previous list response. Pass an empty string for the first page with the default page size"
    )]
    pub page_token: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional page size (positive integer, max 1000)")]
    pub page_size: Option<usize>,
}

/// Request payload for creating an Iceberg namespace.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergCreateNamespaceRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Non-empty list of namespace levels, e.g. ['analytics'] or ['analytics', 'daily']"
    )]
    pub namespace: Vec<String>,
    #[serde(default)]
    #[schemars(description = "Optional key-value properties to store on the namespace")]
    pub properties: Option<std::collections::BTreeMap<String, String>>,
}

/// Request payload naming one Iceberg namespace.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergNamespaceRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f', e.g. 'analytics.daily')"
    )]
    pub namespace: String,
}

/// Request payload for updating or removing Iceberg namespace properties.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergUpdateNamespacePropertiesRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[serde(default)]
    #[schemars(description = "Optional property keys to remove from the namespace")]
    pub removals: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(description = "Optional key-value properties to insert or overwrite")]
    pub updates: Option<std::collections::BTreeMap<String, String>>,
}

/// Request payload for listing Iceberg tables in a namespace.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergListTablesRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[serde(default)]
    #[schemars(
        description = "Continuation token from a previous list response. Pass an empty string for the first page with the default page size"
    )]
    pub page_token: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional page size (positive integer, max 1000)")]
    pub page_size: Option<usize>,
}

/// Request payload for creating an Iceberg table.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergCreateTableRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the table to create")]
    pub name: String,
    #[schemars(description = "Iceberg table schema as a JSON object")]
    pub schema: serde_json::Value,
    #[serde(default)]
    #[schemars(description = "Optional custom s3:// table location inside the warehouse")]
    pub location: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional Iceberg partition-spec JSON object")]
    pub partition_spec: Option<serde_json::Value>,
    #[serde(default)]
    #[schemars(description = "Optional Iceberg write-order (sort order) JSON object")]
    pub write_order: Option<serde_json::Value>,
    #[serde(default)]
    #[schemars(
        description = "Set true to stage table creation without publishing to the catalog (default: false)"
    )]
    pub stage_create: Option<bool>,
    #[serde(default)]
    #[schemars(description = "Optional key-value table properties")]
    pub properties: Option<std::collections::BTreeMap<String, String>>,
}

/// Request payload for loading an Iceberg table's metadata.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergGetTableRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the table")]
    pub table: String,
    #[serde(default)]
    #[schemars(
        description = "Optional snapshot filter: 'all' (default, return all snapshots) or 'refs' (only snapshots referenced by refs or current-snapshot-id)"
    )]
    pub snapshots: Option<String>,
}

/// Request payload for committing updates to an Iceberg table.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergCommitTableRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the table")]
    pub table: String,
    #[serde(default)]
    #[schemars(
        description = "Iceberg REST commit requirements (array of requirement objects); sent as [] if omitted on standard commits"
    )]
    pub requirements: Option<Vec<serde_json::Value>>,
    #[serde(default)]
    #[schemars(
        description = "Iceberg REST commit updates (array of update objects); sent as [] if omitted on standard commits"
    )]
    pub updates: Option<Vec<serde_json::Value>>,
    #[serde(default)]
    #[schemars(description = "Optional caller-supplied commit identifier")]
    pub commit_id: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional idempotency key for retrying a commit safely")]
    pub idempotency_key: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional commit operation label")]
    pub operation: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional expected version token for optimistic concurrency")]
    pub expected_version_token: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional expected current metadata-location")]
    pub expected_metadata_location: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional new metadata-location for a legacy pointer commit (mutually exclusive with non-empty requirements/updates)"
    )]
    pub new_metadata_location: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional writer identifier recorded with the commit")]
    pub writer: Option<String>,
}

/// Request payload for deleting an Iceberg table.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergDeleteTableRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the table to drop")]
    pub table: String,
    #[serde(default)]
    #[schemars(
        description = "Optional purgeRequested flag (RustFS currently rejects purgeRequested=true with 406)"
    )]
    pub purge_requested: Option<bool>,
}

/// Request payload for renaming an Iceberg table within a warehouse.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergRenameTableRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(description = "Source namespace levels, e.g. ['analytics']")]
    pub source_namespace: Vec<String>,
    #[schemars(description = "Current name of the table")]
    pub source_table: String,
    #[schemars(description = "Destination namespace levels, e.g. ['archive']")]
    pub destination_namespace: Vec<String>,
    #[schemars(description = "New name of the table")]
    pub destination_table: String,
}

/// Request payload for registering an existing Iceberg table metadata file.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergRegisterTableRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the table to register")]
    pub name: String,
    #[schemars(description = "s3:// URI of the existing Iceberg metadata JSON file")]
    pub metadata_location: String,
    #[serde(default)]
    #[schemars(
        description = "Optional overwrite flag. The RustFS registration endpoint supports false or omission"
    )]
    pub overwrite: Option<bool>,
}

/// Request payload for listing Iceberg views in a namespace.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergListViewsRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[serde(default)]
    #[schemars(
        description = "Continuation token from a previous list response. Pass an empty string for the first page with the default page size"
    )]
    pub page_token: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional page size (positive integer, max 1000)")]
    pub page_size: Option<usize>,
}

/// Request payload for creating an Iceberg view.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergCreateViewRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the view to create")]
    pub name: String,
    #[schemars(description = "Iceberg view schema as a JSON object")]
    pub schema: serde_json::Value,
    #[schemars(description = "Initial Iceberg view-version JSON object")]
    pub view_version: serde_json::Value,
    #[serde(default)]
    #[schemars(description = "Optional custom s3:// view location inside the warehouse")]
    pub location: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional key-value view properties")]
    pub properties: Option<std::collections::BTreeMap<String, String>>,
}

/// Request payload naming one Iceberg view.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergViewRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the view")]
    pub view: String,
}

/// Request payload naming one Iceberg table.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergTableRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the table")]
    pub table: String,
}

// A missing field uses the default. Any supplied value must be an integer.
fn deserialize_iceberg_expected_snapshot_id<'de, D>(
    deserializer: D,
) -> Result<Option<i64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    i64::deserialize(deserializer).map(Some)
}

/// Request payload for creating or updating an Iceberg table branch or tag ref.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergPutTableRefRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the table")]
    pub table: String,
    #[schemars(description = "Name of the branch or tag reference")]
    pub ref_name: String,
    #[schemars(description = "Target Iceberg snapshot ID for the reference")]
    pub snapshot_id: i64,
    #[schemars(description = "Reference type: 'branch' or 'tag'")]
    pub ref_type: String,
    #[serde(
        default,
        deserialize_with = "deserialize_iceberg_expected_snapshot_id",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(
        with = "i64",
        description = "Expected current snapshot ID for compare-and-swap. Omit to skip the snapshot ID condition. To require an absent reference, use admin_iceberg_commit_table with an assert-ref-snapshot-id requirement and a null snapshot-id."
    )]
    pub expected_snapshot_id: Option<i64>,
    #[serde(default)]
    #[schemars(description = "Optional minimum number of snapshots to keep on a branch")]
    pub min_snapshots_to_keep: Option<i64>,
    #[serde(default)]
    #[schemars(description = "Optional maximum snapshot age in milliseconds on a branch")]
    pub max_snapshot_age_ms: Option<i64>,
    #[serde(default)]
    #[schemars(description = "Optional maximum reference age in milliseconds")]
    pub max_ref_age_ms: Option<i64>,
    #[serde(default)]
    #[schemars(description = "Optional caller-supplied commit identifier")]
    pub commit_id: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional idempotency key")]
    pub idempotency_key: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional writer identifier")]
    pub writer: Option<String>,
}

/// Request payload for deleting an Iceberg table branch or tag ref.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergDeleteTableRefRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the table")]
    pub table: String,
    #[schemars(description = "Name of the branch or tag reference to delete")]
    pub ref_name: String,
    #[serde(
        default,
        deserialize_with = "deserialize_iceberg_expected_snapshot_id",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(
        with = "i64",
        description = "Expected current snapshot ID for compare-and-swap. Omit to skip the snapshot ID condition."
    )]
    pub expected_snapshot_id: Option<i64>,
    #[serde(default)]
    #[schemars(description = "Optional force flag (default: false)")]
    pub force: Option<bool>,
    #[serde(default)]
    #[schemars(description = "Optional caller-supplied commit identifier")]
    pub commit_id: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional idempotency key")]
    pub idempotency_key: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional writer identifier")]
    pub writer: Option<String>,
}

/// Request payload for updating an Iceberg table's maintenance configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergPutTableMaintenanceConfigRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the table")]
    pub table: String,
    #[schemars(
        description = "TableMaintenanceConfig JSON object validated by RustFS (e.g. snapshot_expiration, compaction, metadata_cleanup settings)"
    )]
    pub config: std::collections::BTreeMap<String, serde_json::Value>,
}
