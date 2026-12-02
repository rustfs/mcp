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
use tracing::info;

use super::super::S3Client;

impl S3Client {
    /// Remove the public access block configuration of a bucket. With no
    /// configuration in the way, public access is again whatever the
    /// bucket's ACLs and policy grant.
    pub async fn delete_public_access_block(&self, bucket_name: &str) -> Result<()> {
        info!(
            "Removing the public access block configuration of bucket '{}'",
            bucket_name
        );

        // Some S3 implementations answer the delete for a missing
        // configuration with a success; the caller reads the configuration
        // back to see what is actually set.
        self.client
            .delete_public_access_block()
            .bucket(bucket_name)
            .send()
            .await
            .context(format!(
                "Failed to delete the public access block configuration of bucket '{bucket_name}'"
            ))?;

        info!(
            "Public access block configuration of bucket '{}' deleted",
            bucket_name
        );

        Ok(())
    }
}

#[cfg(test)]
mod backend_tests {
    use super::*;
    use crate::s3_client::fake_s3::{Answer, FakeS3, OK};

    /// The error and everything behind it, the way a tool response shows it.
    fn shown(error: anyhow::Error) -> String {
        format!("{error:#}")
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_delete_addresses_the_subresource() {
        let endpoint = FakeS3::start(|_| OK);
        let client = S3Client::for_endpoint(endpoint.endpoint());

        client.delete_public_access_block("open").await.unwrap();

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, "DELETE");
        assert!(requests[0].has("publicAccessBlock"));
        assert_eq!(requests[0].key, "");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_delete_keeps_failures() {
        let endpoint = FakeS3::start(|request| match request.bucket.as_str() {
            "absent" => Answer::error(404, "NoSuchBucket", "The specified bucket does not exist"),
            "denied" => Answer::error(403, "AccessDenied", "Access Denied"),
            _ => OK,
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let error = shown(
            client
                .delete_public_access_block("absent")
                .await
                .unwrap_err(),
        );
        assert!(
            error.starts_with(
                "Failed to delete the public access block configuration of bucket 'absent'"
            ),
            "{error}"
        );
        assert!(error.contains("NoSuchBucket"), "{error}");

        let error = shown(
            client
                .delete_public_access_block("denied")
                .await
                .unwrap_err(),
        );
        assert!(error.contains("AccessDenied"), "{error}");
    }
}
