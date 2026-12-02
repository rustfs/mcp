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
use super::get_public_access_block::PublicAccessBlockSettings;

impl S3Client {
    /// Set the public access block configuration of a bucket, replacing
    /// whatever configuration is there. A configuration of all-`false`
    /// settings is what the S3 default looks like; use
    /// [`delete_public_access_block`](super::delete_public_access_block::S3Client::delete_public_access_block)
    /// to remove the configuration instead.
    pub async fn put_public_access_block(
        &self,
        bucket_name: &str,
        settings: PublicAccessBlockSettings,
    ) -> Result<()> {
        info!(
            "Setting the public access block configuration of bucket '{}' to {:?}",
            bucket_name, settings
        );

        // Some S3 implementations accept the configuration for a bucket that
        // does not exist and only apply it once the bucket is created.
        // Confirm the bucket first so a typo is not reported as a successful
        // update.
        self.client
            .head_bucket()
            .bucket(bucket_name)
            .send()
            .await
            .with_context(|| {
                format!(
                    "Failed to set the public access block configuration of bucket '{bucket_name}': \
                     the bucket does not exist or is not accessible"
                )
            })?;

        self.client
            .put_public_access_block()
            .bucket(bucket_name)
            .public_access_block_configuration(settings.to_sdk())
            .send()
            .await
            .context(format!(
                "Failed to set the public access block configuration of bucket '{bucket_name}'"
            ))?;

        info!(
            "Public access block configuration of bucket '{}' updated",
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
    async fn test_write_confirms_the_bucket_then_sends_the_settings() {
        let endpoint = FakeS3::start(|request| {
            if request.method == "HEAD" && request.bucket == "absent" {
                Answer::error(404, "NoSuchBucket", "The specified bucket does not exist")
            } else {
                OK
            }
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let settings = PublicAccessBlockSettings {
            block_public_policy: true,
            restrict_public_buckets: true,
            ..PublicAccessBlockSettings::default()
        };
        client
            .put_public_access_block("guarded", settings)
            .await
            .unwrap();
        // The S3 default as an explicit all-off configuration.
        client
            .put_public_access_block("guarded", PublicAccessBlockSettings::default())
            .await
            .unwrap();

        let requests = endpoint.requests();
        let shape: Vec<(&str, bool)> = requests
            .iter()
            .map(|request| (request.method.as_str(), request.has("publicAccessBlock")))
            .collect();
        assert_eq!(
            shape,
            [
                ("HEAD", false),
                ("PUT", true),
                ("HEAD", false),
                ("PUT", true)
            ]
        );

        // The settings travel in the document S3 defines, under its namespace.
        let body = requests[1].body_text();
        assert!(
            body.starts_with(
                "<PublicAccessBlockConfiguration xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\">"
            ),
            "{body}"
        );
        assert!(
            body.contains("<BlockPublicPolicy>true</BlockPublicPolicy>"),
            "{body}"
        );
        assert!(
            body.contains("<RestrictPublicBuckets>true</RestrictPublicBuckets>"),
            "{body}"
        );
        assert!(
            body.contains("<BlockPublicAcls>false</BlockPublicAcls>"),
            "{body}"
        );

        // A bucket that does not exist is refused before anything is sent.
        let error = shown(
            client
                .put_public_access_block("absent", PublicAccessBlockSettings::default())
                .await
                .unwrap_err(),
        );
        assert!(
            error.contains("the bucket does not exist or is not accessible"),
            "{error}"
        );
        assert_eq!(endpoint.requests().len(), 5);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_write_keeps_failures() {
        let endpoint =
            FakeS3::start(
                |request| match (request.method.as_str(), request.bucket.as_str()) {
                    ("HEAD", "absent") => {
                        Answer::error(404, "NoSuchBucket", "The specified bucket does not exist")
                    }
                    // MinIO-style: the write went through the bucket check first.
                    ("PUT", "broken") => {
                        Answer::error(500, "InternalError", "We encountered an internal error.")
                    }
                    _ => OK,
                },
            );
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let error = shown(
            client
                .put_public_access_block("absent", PublicAccessBlockSettings::default())
                .await
                .unwrap_err(),
        );
        // A HEAD without a body comes back as the SDK's NotFound.
        assert!(
            error.contains("the bucket does not exist or is not accessible"),
            "{error}"
        );

        let error = shown(
            client
                .put_public_access_block("broken", PublicAccessBlockSettings::default())
                .await
                .unwrap_err(),
        );
        assert!(
            error.starts_with(
                "Failed to set the public access block configuration of bucket 'broken'"
            ),
            "{error}"
        );
        assert!(error.contains("InternalError"), "{error}");
    }
}
