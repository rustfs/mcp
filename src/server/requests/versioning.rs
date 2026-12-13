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
    #[serde(default)]
    #[schemars(
        description = "RustFS/MinIO extension: fetch each version's user metadata, tags, and erasure layout with the listing instead of one HEAD per version (set true; on backends without the extension the listing degrades to the standard result). Requires --endpoint-url"
    )]
    pub include_metadata: Option<bool>,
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
