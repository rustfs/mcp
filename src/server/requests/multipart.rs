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
}
