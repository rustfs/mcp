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

use crate::s3_client::PresignMethod;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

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

#[cfg(test)]
mod tests {
    use super::*;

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
}
