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

use crate::s3_client::GetObjectOptions;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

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
    #[schemars(
        description = "RustFS extension: read the object through an Object Lambda webhook target (ARN of the form arn:<partition>:<service>:<region>:<account>:webhook[-name]); the server transforms the content server-side. Not supported by AWS S3 or MinIO; the read refuses part_number when this is set"
    )]
    pub lambda_arn: Option<String>,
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
    pub(in crate::server) fn take_s3_options(&mut self) -> GetObjectOptions {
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
            lambda_arn: self.lambda_arn.take(),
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
            lambda_arn: None,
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
            lambda_arn: None,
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
}
