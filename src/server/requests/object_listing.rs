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
        description = "Optional maximum number of entries per page (0-1000, default 1000); 0 requests no entries"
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
    #[serde(default)]
    #[schemars(
        description = "RustFS/MinIO extension: fetch each object's user metadata, tags, and erasure layout with the listing instead of one HEAD per object (set true; on backends without the extension the listing degrades to the standard result). Requires --endpoint-url"
    )]
    pub include_metadata: Option<bool>,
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
