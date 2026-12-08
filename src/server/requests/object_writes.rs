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

#[cfg(test)]
mod tests {
    use super::*;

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
    fn test_delete_objects_request_deserialization() {
        let json = r#"{"bucket_name": "test-bucket", "object_keys": ["a.txt", "b/c.txt"]}"#;
        let request: DeleteObjectsRequest = serde_json::from_str(json).unwrap();
        assert_eq!(request.bucket_name, "test-bucket");
        assert_eq!(request.object_keys.len(), 2);
        assert_eq!(request.object_keys[1], "b/c.txt");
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
}
