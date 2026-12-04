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

use anyhow::{Context, Result};
use tracing::debug;

use super::S3Client;
use super::types::{ListObjectsOptions, ListObjectsResult, ObjectInfo};

impl S3Client {
    /// List objects in a bucket with optional pagination/filtering.
    pub async fn list_objects_v2(
        &self,
        bucket_name: &str,
        options: ListObjectsOptions,
    ) -> Result<ListObjectsResult> {
        debug!(
            "Listing objects in bucket '{}' with options: {:?}",
            bucket_name, options
        );

        let mut request = self.client.list_objects_v2().bucket(bucket_name);

        if let Some(prefix) = options.prefix {
            request = request.prefix(prefix);
        }

        if let Some(delimiter) = options.delimiter {
            request = request.delimiter(delimiter);
        }

        if let Some(max_keys) = options.max_keys {
            request = request.max_keys(max_keys);
        }

        if let Some(continuation_token) = options.continuation_token {
            request = request.continuation_token(continuation_token);
        }

        if let Some(start_after) = options.start_after {
            request = request.start_after(start_after);
        }

        // `encoding-type=url` keeps keys with spaces or non-ASCII characters
        // readable in XML answers; the keys arrive still encoded, like on
        // AWS S3.
        if let Some(encoding_type) = &options.encoding_type {
            request = request.encoding_type(encoding_type.as_str().into());
        }

        // Unlike AWS S3's default, naming the owner costs an extra query.
        request = request.fetch_owner(options.fetch_owner);

        let response = request
            .send()
            .await
            .context(format!("Failed to list objects in bucket '{bucket_name}'"))?;

        let objects: Vec<ObjectInfo> = response
            .contents()
            .iter()
            .map(|obj| {
                let key = obj.key().unwrap_or("unknown").to_string();
                let size = obj.size();
                let last_modified = obj.last_modified().map(|dt| {
                    dt.fmt(aws_sdk_s3::primitives::DateTimeFormat::DateTime)
                        .unwrap()
                });
                let etag = obj.e_tag().map(|e| e.to_string());
                let storage_class = obj.storage_class().map(|sc| sc.as_str().to_string());
                let owner = obj.owner().map(|owner| match owner.display_name() {
                    Some(name) => format!("{name} ({})", owner.id().unwrap_or_default()),
                    None => owner.id().unwrap_or_default().to_string(),
                });

                ObjectInfo {
                    key,
                    size,
                    last_modified,
                    etag,
                    storage_class,
                    owner,
                }
            })
            .collect();

        let common_prefixes: Vec<String> = response
            .common_prefixes()
            .iter()
            .filter_map(|cp| cp.prefix())
            .map(|p| p.to_string())
            .collect();

        let result = ListObjectsResult {
            objects,
            common_prefixes,
            is_truncated: response.is_truncated().unwrap_or(false),
            next_continuation_token: response.next_continuation_token().map(|t| t.to_string()),
            max_keys: response.max_keys(),
            key_count: response.key_count().unwrap_or(0),
        };

        debug!(
            "Found {} objects and {} common prefixes in bucket '{}'",
            result.objects.len(),
            result.common_prefixes.len(),
            bucket_name
        );

        Ok(result)
    }
}

/// The listing options of the data-path parity work travel on the wire,
/// and a fetched owner is named in the answer.
#[cfg(test)]
mod listing_option_tests {
    use super::*;
    use crate::s3_client::fake_s3::{Answer, FakeS3};

    #[tokio::test(flavor = "multi_thread")]
    async fn test_encoding_type_and_fetch_owner_reach_the_query() {
        let endpoint = FakeS3::start(|_| {
            Answer::ok(
                "<ListBucketResult><IsTruncated>false</IsTruncated>\
                 <Contents><Key>doc.txt</Key><Owner><ID>owner-1</ID>\
                 <DisplayName>rustfs</DisplayName></Owner></Contents>\
                 </ListBucketResult>",
            )
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let page = client
            .list_objects_v2(
                "bucket",
                ListObjectsOptions {
                    encoding_type: Some("url".to_string()),
                    fetch_owner: true,
                    ..ListObjectsOptions::default()
                },
            )
            .await
            .unwrap();

        let request = &endpoint.requests()[0];
        assert_eq!(request.query("encoding-type"), Some("url"));
        assert_eq!(request.query("fetch-owner"), Some("true"));
        assert_eq!(page.objects[0].owner.as_deref(), Some("rustfs (owner-1)"));
    }
}
