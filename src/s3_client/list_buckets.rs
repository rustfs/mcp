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
            .map(|bucket| {
                let name = bucket.name().unwrap_or("unknown").to_string();
                let creation_date = bucket.creation_date().map(|dt| {
                    dt.fmt(aws_sdk_s3::primitives::DateTimeFormat::DateTime)
                        .unwrap()
                });

                BucketInfo {
                    name,
                    creation_date,
                }
            })
            .collect();

        // The answer carries the next token only when the listing was
        // truncated, so the token doubles as the truncation flag.
        let next_continuation_token = response.continuation_token().map(|token| token.to_string());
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
