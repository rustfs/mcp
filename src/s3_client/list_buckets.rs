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
use serde::{Deserialize, Serialize};
use tracing::debug;

use super::S3Client;
use super::types::BucketInfo;

/// Filters and pagination for a bucket listing.
#[derive(Debug, Clone, Default)]
pub struct ListBucketsOptions {
    /// Only buckets whose names begin with this prefix.
    pub prefix: Option<String>,
    /// At most this many buckets per page (the backend may return fewer).
    pub max_buckets: Option<i32>,
    /// The token of a previous truncated response, to fetch the next page.
    pub continuation_token: Option<String>,
    /// Only buckets in this region.
    pub bucket_region: Option<String>,
}

/// One page of a bucket listing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BucketListPage {
    pub buckets: Vec<BucketInfo>,
    /// Whether more buckets follow this page.
    pub is_truncated: bool,
    /// The token for the next page, when the listing was truncated.
    pub next_continuation_token: Option<String>,
}

impl S3Client {
    /// List the accessible buckets, with an optional name prefix and
    /// pagination. A truncated page carries the token for the next one.
    pub async fn list_buckets(&self, options: &ListBucketsOptions) -> Result<BucketListPage> {
        debug!("Listing S3 buckets");

        let mut request = self.client.list_buckets();
        if let Some(prefix) = &options.prefix {
            request = request.prefix(prefix);
        }
        if let Some(max_buckets) = options.max_buckets {
            if !(1..=10_000).contains(&max_buckets) {
                anyhow::bail!("max_buckets must be between 1 and 10000, got {max_buckets}");
            }
            request = request.max_buckets(max_buckets);
        }
        if let Some(token) = &options.continuation_token {
            request = request.continuation_token(token);
        }
        if let Some(region) = &options.bucket_region {
            request = request.bucket_region(region);
        }

        let response = request.send().await.context("Failed to list S3 buckets")?;

        let buckets: Vec<BucketInfo> = response
            .buckets()
            .iter()
            // Some S3-compatible servers (including RustFS) accept the
            // query parameter but return every accessible bucket.
            .filter(|bucket| {
                options
                    .prefix
                    .as_deref()
                    .is_none_or(|prefix| bucket.name().is_some_and(|name| name.starts_with(prefix)))
            })
            .map(|bucket| {
                let name = bucket.name().unwrap_or("unknown").to_string();
                let creation_date = bucket.creation_date().and_then(|dt| {
                    dt.fmt(aws_sdk_s3::primitives::DateTimeFormat::DateTime)
                        .ok()
                });

                BucketInfo {
                    name,
                    creation_date,
                }
            })
            .collect();

        // The answer carries the next token only when the listing was
        // truncated, so the token doubles as the truncation flag.
        let next_continuation_token = response
            .continuation_token()
            .filter(|token| !token.is_empty())
            .map(str::to_string);
        let page = BucketListPage {
            is_truncated: next_continuation_token.is_some(),
            next_continuation_token,
            buckets,
        };
        debug!(
            "Found {} buckets (truncated: {})",
            page.buckets.len(),
            page.is_truncated
        );
        Ok(page)
    }
}

#[cfg(test)]
mod backend_tests {
    use super::*;
    use crate::s3_client::fake_s3::{Answer, FakeS3};

    #[tokio::test(flavor = "multi_thread")]
    async fn test_list_buckets_validates_max_buckets_and_passes_filters() {
        let endpoint = FakeS3::start(|_| {
            Answer::ok(
                "<ListAllMyBucketsResult>\
                 <Buckets><Bucket><Name>prod-a</Name></Bucket><Bucket><Name>other</Name></Bucket></Buckets>\
                 <ContinuationToken>next-page-token</ContinuationToken>\
                 </ListAllMyBucketsResult>",
            )
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        for bad in [0, -1, 10_001] {
            let err = client
                .list_buckets(&ListBucketsOptions {
                    max_buckets: Some(bad),
                    ..ListBucketsOptions::default()
                })
                .await
                .unwrap_err();
            assert!(
                err.to_string().contains("max_buckets must be between"),
                "{err}"
            );
        }
        assert!(endpoint.requests().is_empty());

        let page = client
            .list_buckets(&ListBucketsOptions {
                prefix: Some("prod-".to_string()),
                max_buckets: Some(50),
                continuation_token: Some("tok-1".to_string()),
                bucket_region: Some("us-east-1".to_string()),
            })
            .await
            .unwrap();

        assert_eq!(page.buckets.len(), 1);
        assert_eq!(page.buckets[0].name, "prod-a");
        assert!(page.is_truncated);
        assert_eq!(
            page.next_continuation_token.as_deref(),
            Some("next-page-token")
        );

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].query("prefix"), Some("prod-"));
        assert_eq!(requests[0].query("max-buckets"), Some("50"));
        assert_eq!(requests[0].query("continuation-token"), Some("tok-1"));
        assert_eq!(requests[0].query("bucket-region"), Some("us-east-1"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_list_buckets_ignores_empty_continuation_token_and_out_of_range_date() {
        let endpoint = FakeS3::start(|_| {
            Answer::ok(
                "<ListAllMyBucketsResult>\
                 <Buckets><Bucket><Name>alpha</Name><CreationDate>0000-01-01T00:00:00Z</CreationDate></Bucket></Buckets>\
                 <ContinuationToken></ContinuationToken>\
                 </ListAllMyBucketsResult>",
            )
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());
        let page = client
            .list_buckets(&ListBucketsOptions::default())
            .await
            .unwrap();
        assert_eq!(page.buckets.len(), 1);
        assert_eq!(page.buckets[0].name, "alpha");
        assert_eq!(page.buckets[0].creation_date, None);
        assert!(!page.is_truncated);
        assert_eq!(page.next_continuation_token, None);
    }
}
