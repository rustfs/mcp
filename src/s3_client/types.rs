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

use aws_sdk_s3::operation::put_object::PutObjectOutput;
use serde::{Deserialize, Serialize};

use super::object_attributes::{Checksum, checksums_from_fields};

/// Optional listing metadata for one row. Kept on an internal sidecar so
/// libraries can still construct and serialize the existing public row types.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ListedChecksum {
    algorithms: Vec<String>,
    checksum_type: Option<String>,
}

impl ListedChecksum {
    pub(crate) fn from_sdk<'a>(
        algorithms: impl IntoIterator<Item = &'a aws_sdk_s3::types::ChecksumAlgorithm>,
        checksum_type: Option<&aws_sdk_s3::types::ChecksumType>,
    ) -> Self {
        Self {
            algorithms: algorithms
                .into_iter()
                .map(|algorithm| algorithm.as_str())
                .filter(|algorithm| !algorithm.is_empty())
                .map(str::to_owned)
                .collect(),
            checksum_type: checksum_type
                .map(|kind| kind.as_str())
                .filter(|kind| !kind.is_empty())
                .map(str::to_owned),
        }
    }

    pub(crate) fn append_to(&self, text: &mut String) {
        if !self.algorithms.is_empty() {
            text.push_str(&format!(
                "   - Checksum Algorithms: {}\n",
                self.algorithms.join(", ")
            ));
        }
        if let Some(kind) = &self.checksum_type {
            text.push_str(&format!("   - Checksum Type: {kind}\n"));
        }
    }
}

/// Basic S3 bucket information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BucketInfo {
    pub name: String,
    pub creation_date: Option<String>,
}

/// Basic S3 object metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectInfo {
    pub key: String,
    pub size: Option<i64>,
    pub last_modified: Option<String>,
    pub etag: Option<String>,
    pub storage_class: Option<String>,
    /// The object's owner, named when the listing was asked to fetch
    /// owners (`fetch_owner`); `DisplayName (ID)` or the bare ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
}

/// Options for `list_objects_v2`.
#[derive(Debug, Clone, Default)]
pub struct ListObjectsOptions {
    pub prefix: Option<String>,
    pub delimiter: Option<String>,
    pub max_keys: Option<i32>,
    pub continuation_token: Option<String>,
    pub start_after: Option<String>,
    /// Request URL-encoded keys, so keys with spaces or non-ASCII
    /// characters travel as plain ASCII (`encoding-type=url`).
    pub encoding_type: Option<String>,
    /// Ask the listing to name each object's owner.
    pub fetch_owner: bool,
}

/// Result payload for `list_objects_v2`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListObjectsResult {
    pub objects: Vec<ObjectInfo>,
    pub common_prefixes: Vec<String>,
    pub is_truncated: bool,
    pub next_continuation_token: Option<String>,
    pub max_keys: Option<i32>,
    pub key_count: i32,
}

/// Options for `list_objects_v1`, the legacy listing whose pages continue
/// on a key `marker` instead of an opaque token.
#[derive(Debug, Clone, Default)]
pub struct ListObjectsV1Options {
    pub prefix: Option<String>,
    pub delimiter: Option<String>,
    pub max_keys: Option<i32>,
    pub marker: Option<String>,
    pub encoding_type: Option<String>,
}

/// Result payload for `list_objects_v1`. A truncated page continues from
/// `next_marker`; when the backend sends none (it only does with a
/// `delimiter`), the last returned key or prefix names the next marker.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListObjectsV1Result {
    pub objects: Vec<ObjectInfo>,
    pub common_prefixes: Vec<String>,
    pub is_truncated: bool,
    pub next_marker: Option<String>,
    pub max_keys: Option<i32>,
}

/// Options for uploading a local file to S3.
#[derive(Clone, Default)]
pub struct UploadFileOptions {
    pub content_type: Option<String>,
    pub metadata: Option<std::collections::HashMap<String, String>>,
    pub storage_class: Option<String>,
    pub server_side_encryption: Option<String>,
    /// KMS key to encrypt the object with when the encryption is
    /// aws:kms or aws:kms:dsse.
    pub ssekms_key_id: Option<String>,
    /// URL-encoded tag set to store on the object, e.g. `tier=critical`.
    pub tagging: Option<String>,
    pub cache_control: Option<String>,
    pub content_disposition: Option<String>,
    pub content_encoding: Option<String>,
    pub content_language: Option<String>,
    /// Overwrite the object only if its ETag matches this one (or this
    /// wildcard); the write answers PreconditionFailed otherwise.
    pub if_match: Option<String>,
    /// Write the object only if no object is there yet with `*`, or its
    /// ETag differs from this one; the write answers PreconditionFailed
    /// otherwise.
    pub if_none_match: Option<String>,
    /// Checksum the object is stored with; the SDK computes the value
    /// (CRC32, CRC32C, SHA1, SHA256, CRC64NVME).
    pub checksum_algorithm: Option<String>,
    /// Serve the object with SSE-C (customer-provided keys): the algorithm
    /// is always `AES256`, and the key is a base64-encoded 32-byte key
    /// whose MD5 is computed locally. All-or-nothing with `sse_customer_key`.
    pub sse_customer_algorithm: Option<String>,
    pub sse_customer_key: Option<String>,
    /// The MD5 of the SSE-C key, computed by the validation step.
    pub sse_customer_key_md5: Option<String>,
    /// Retention mode the version is stored under (`GOVERNANCE` or
    /// `COMPLIANCE`); requires the bucket to have Object Lock enabled, and
    /// pairs with `object_lock_retain_until_date`.
    pub object_lock_mode: Option<String>,
    /// ISO 8601 moment until which the version stays retained.
    pub object_lock_retain_until_date: Option<String>,
    /// Legal hold stored with the version (`ON` or `OFF`).
    pub object_lock_legal_hold_status: Option<String>,
    /// Serves a redirect from the object when it is requested through the
    /// bucket's website endpoint.
    pub website_redirect_location: Option<String>,
    /// `Expires` header served with the object (ISO 8601 or HTTP date).
    pub expires: Option<String>,
}

impl std::fmt::Debug for UploadFileOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UploadFileOptions")
            .field("content_type", &self.content_type)
            .field("metadata", &self.metadata)
            .field("storage_class", &self.storage_class)
            .field("server_side_encryption", &self.server_side_encryption)
            .field("ssekms_key_id", &self.ssekms_key_id)
            .field("tagging", &self.tagging)
            .field("cache_control", &self.cache_control)
            .field("content_disposition", &self.content_disposition)
            .field("content_encoding", &self.content_encoding)
            .field("content_language", &self.content_language)
            .field("if_match", &self.if_match)
            .field("if_none_match", &self.if_none_match)
            .field("checksum_algorithm", &self.checksum_algorithm)
            .field("sse_customer_algorithm", &self.sse_customer_algorithm)
            .field(
                "sse_customer_key",
                &self.sse_customer_key.as_ref().map(|_| "[redacted]"),
            )
            .field(
                "sse_customer_key_md5",
                &self.sse_customer_key_md5.as_ref().map(|_| "[redacted]"),
            )
            .field("object_lock_mode", &self.object_lock_mode)
            .field(
                "object_lock_retain_until_date",
                &self.object_lock_retain_until_date,
            )
            .field(
                "object_lock_legal_hold_status",
                &self.object_lock_legal_hold_status,
            )
            .field("website_redirect_location", &self.website_redirect_location)
            .field("expires", &self.expires)
            .finish()
    }
}

/// Options for reading/downloading an object from S3.
#[derive(Clone, Default)]
pub struct GetObjectOptions {
    pub version_id: Option<String>,
    /// Read one part of a multipart object (1-10000) instead of the whole
    /// object; mutually exclusive with `range`, which the backend refuses
    /// on a part read.
    pub part_number: Option<i32>,
    /// Byte range of the whole object; mutually exclusive with
    /// `part_number`.
    pub range: Option<String>,
    pub if_modified_since: Option<String>,
    pub if_unmodified_since: Option<String>,
    /// Read the object only if its ETag matches this one; the read
    /// answers PreconditionFailed otherwise.
    pub if_match: Option<String>,
    /// Read the object only if its ETag differs from this one; the read
    /// answers NotModified otherwise.
    pub if_none_match: Option<String>,
    pub max_content_size: Option<usize>,
    /// Override the `Content-Type` the read answers with, without
    /// modifying the object.
    pub response_content_type: Option<String>,
    pub response_content_language: Option<String>,
    pub response_expires: Option<String>,
    pub response_cache_control: Option<String>,
    pub response_content_disposition: Option<String>,
    pub response_content_encoding: Option<String>,
    /// Ask the storage backend to report the checksum the object was
    /// stored with (`x-amz-checksum-mode: ENABLED`).
    pub checksum_mode: bool,
    /// Read an SSE-C-encrypted object: the algorithm is `AES256` and the
    /// key is the base64-encoded 32-byte key it was written with (the
    /// key's MD5 is computed locally). All-or-nothing with the key.
    pub sse_customer_algorithm: Option<String>,
    pub sse_customer_key: Option<String>,
    /// The MD5 of the SSE-C key, computed before the request.
    pub sse_customer_key_md5: Option<String>,
    /// RustFS Object Lambda: read the object through a webhook target
    /// (`lambdaArn` query member, appended before signing because the SDK
    /// does not model it). Mutually exclusive with `part_number`.
    pub lambda_arn: Option<String>,
}

impl std::fmt::Debug for GetObjectOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetObjectOptions")
            .field("version_id", &self.version_id)
            .field("part_number", &self.part_number)
            .field("range", &self.range)
            .field("if_modified_since", &self.if_modified_since)
            .field("if_unmodified_since", &self.if_unmodified_since)
            .field("if_match", &self.if_match)
            .field("if_none_match", &self.if_none_match)
            .field("max_content_size", &self.max_content_size)
            .field("response_content_type", &self.response_content_type)
            .field("response_content_language", &self.response_content_language)
            .field("response_expires", &self.response_expires)
            .field("response_cache_control", &self.response_cache_control)
            .field(
                "response_content_disposition",
                &self.response_content_disposition,
            )
            .field("response_content_encoding", &self.response_content_encoding)
            .field("checksum_mode", &self.checksum_mode)
            .field("sse_customer_algorithm", &self.sse_customer_algorithm)
            .field(
                "sse_customer_key",
                &self.sse_customer_key.as_ref().map(|_| "[redacted]"),
            )
            .field(
                "sse_customer_key_md5",
                &self.sse_customer_key_md5.as_ref().map(|_| "[redacted]"),
            )
            .finish()
    }
}

/// File type classification used by get-object operations.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DetectedFileType {
    Text,
    NonText(String), // mime type for non-text files
}

/// Result payload for object retrieval.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetObjectResult {
    pub bucket: String,
    pub key: String,
    pub content_type: String,
    pub content_length: u64,
    pub last_modified: Option<String>,
    pub etag: Option<String>,
    pub version_id: Option<String>,
    pub detected_type: DetectedFileType,
    pub content: Option<Vec<u8>>,     // Raw content bytes
    pub text_content: Option<String>, // UTF-8 decoded content for text files
}

/// Result payload for a single-object upload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadResult {
    pub bucket: String,
    pub key: String,
    pub etag: String,
    pub location: String,
    pub version_id: Option<String>,
    pub file_size: u64,
    pub content_type: String,
    pub upload_id: Option<String>,
    /// Digests returned by PutObject, independent of the ETag.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checksums: Vec<Checksum>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checksum_type: Option<String>,
}

impl UploadResult {
    pub(super) fn from_put_object(
        bucket: &str,
        key: &str,
        file_size: u64,
        content_type: String,
        response: &PutObjectOutput,
    ) -> Self {
        Self {
            bucket: bucket.to_string(),
            key: key.to_string(),
            etag: response.e_tag().unwrap_or("unknown").to_string(),
            location: format!("s3://{bucket}/{key}"),
            version_id: response.version_id().map(str::to_string),
            file_size,
            content_type,
            upload_id: None,
            checksums: checksums_from_fields([
                ("CRC32", response.checksum_crc32()),
                ("CRC32C", response.checksum_crc32_c()),
                ("CRC64NVME", response.checksum_crc64_nvme()),
                ("SHA1", response.checksum_sha1()),
                ("SHA256", response.checksum_sha256()),
                ("SHA512", response.checksum_sha512()),
                ("MD5", response.checksum_md5()),
                ("XXHASH64", response.checksum_xxhash64()),
                ("XXHASH3", response.checksum_xxhash3()),
                ("XXHASH128", response.checksum_xxhash128()),
            ]),
            checksum_type: response
                .checksum_type()
                .map(|kind| kind.as_str().to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upload_result_accepts_receipts_without_checksum_fields() {
        let old = serde_json::json!({
            "bucket": "bucket", "key": "file", "etag": "etag",
            "location": "s3://bucket/file", "version_id": null,
            "file_size": 3, "content_type": "text/plain", "upload_id": null,
        });
        let result: UploadResult = serde_json::from_value(old.clone()).unwrap();
        assert!(result.checksums.is_empty());
        assert!(result.checksum_type.is_none());
        assert_eq!(serde_json::to_value(result).unwrap(), old);
    }

    #[test]
    fn test_bucket_info_serialization() {
        let bucket = BucketInfo {
            name: "test-bucket".to_string(),
            creation_date: Some("2024-01-01T00:00:00Z".to_string()),
        };

        let json = serde_json::to_string(&bucket).unwrap();
        let deserialized: BucketInfo = serde_json::from_str(&json).unwrap();

        assert_eq!(bucket.name, deserialized.name);
        assert_eq!(bucket.creation_date, deserialized.creation_date);
    }

    #[test]
    fn test_get_object_options_default() {
        let options = GetObjectOptions::default();
        assert!(options.version_id.is_none());
        assert!(options.part_number.is_none());
        assert!(options.range.is_none());
        assert!(options.if_modified_since.is_none());
        assert!(options.if_unmodified_since.is_none());
        assert!(options.max_content_size.is_none());
    }

    #[test]
    fn test_list_objects_options_default() {
        let options = ListObjectsOptions::default();
        assert!(options.prefix.is_none());
        assert!(options.delimiter.is_none());
        assert!(options.max_keys.is_none());
        assert!(options.continuation_token.is_none());
        assert!(options.start_after.is_none());
    }

    #[test]
    fn test_list_objects_v1_options_default() {
        let options = ListObjectsV1Options::default();
        assert!(options.prefix.is_none());
        assert!(options.delimiter.is_none());
        assert!(options.max_keys.is_none());
        assert!(options.marker.is_none());
        assert!(options.encoding_type.is_none());
    }

    #[test]
    fn test_list_objects_v1_result_serialization() {
        let result = ListObjectsV1Result {
            objects: vec![ObjectInfo {
                key: "doc.txt".to_string(),
                size: Some(3),
                last_modified: Some("2026-12-05T00:00:00Z".to_string()),
                etag: Some("\"abc\"".to_string()),
                storage_class: Some("STANDARD".to_string()),
                owner: Some("rustfs (owner-1)".to_string()),
            }],
            common_prefixes: vec!["reports/".to_string()],
            is_truncated: true,
            next_marker: Some("doc.txt".to_string()),
            max_keys: Some(2),
        };

        let json = serde_json::to_string(&result).unwrap();
        let deserialized: ListObjectsV1Result = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.objects[0].key, "doc.txt");
        assert_eq!(
            deserialized.objects[0].owner.as_deref(),
            Some("rustfs (owner-1)")
        );
        assert_eq!(deserialized.common_prefixes, ["reports/"]);
        assert!(deserialized.is_truncated);
        assert_eq!(deserialized.next_marker.as_deref(), Some("doc.txt"));
        assert_eq!(deserialized.max_keys, Some(2));
    }

    #[test]
    fn test_detected_file_type_serialization() {
        let test_cases = vec![
            DetectedFileType::Text,
            DetectedFileType::NonText("image/png".to_string()),
            DetectedFileType::NonText("audio/mpeg".to_string()),
            DetectedFileType::NonText("application/octet-stream".to_string()),
        ];

        for file_type in test_cases {
            let json = serde_json::to_string(&file_type).unwrap();
            let deserialized: DetectedFileType = serde_json::from_str(&json).unwrap();

            match (&file_type, &deserialized) {
                (DetectedFileType::Text, DetectedFileType::Text) => {}
                (DetectedFileType::NonText(a), DetectedFileType::NonText(b)) => assert_eq!(a, b),
                _ => panic!("Serialization/deserialization mismatch"),
            }
        }
    }

    #[test]
    fn test_get_object_options_debug_redacts_sse_c_key() {
        let opts = GetObjectOptions {
            sse_customer_algorithm: Some("AES256".into()),
            sse_customer_key: Some("secret-sse-c-key".into()),
            sse_customer_key_md5: Some("secret-sse-c-md5".into()),
            ..Default::default()
        };
        let rendered = format!("{opts:?}");
        assert!(!rendered.contains("secret-sse-c-key"), "{rendered}");
        assert!(!rendered.contains("secret-sse-c-md5"), "{rendered}");
        assert!(rendered.contains("[redacted]"), "{rendered}");
    }
}
