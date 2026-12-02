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
use super::get_bucket_accelerate_configuration::BucketAccelerateStatus;

impl S3Client {
    /// Set the transfer acceleration status of a bucket.
    pub async fn put_bucket_accelerate_configuration(
        &self,
        bucket_name: &str,
        status: BucketAccelerateStatus,
    ) -> Result<()> {
        info!(
            "Setting the accelerate configuration of bucket '{}' to {}",
            bucket_name,
            status.as_str()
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
                    "Failed to set the accelerate configuration of bucket '{bucket_name}': \
                     the bucket does not exist or is not accessible"
                )
            })?;

        let configuration = aws_sdk_s3::types::AccelerateConfiguration::builder()
            .status(status.to_sdk())
            .build();

        self.client
            .put_bucket_accelerate_configuration()
            .bucket(bucket_name)
            .accelerate_configuration(configuration)
            .send()
            .await
            .context(format!(
                "Failed to set the accelerate configuration of bucket '{bucket_name}'"
            ))?;

        info!(
            "Accelerate configuration of bucket '{}' updated",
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
    async fn test_write_confirms_the_bucket_then_sends_the_status() {
        let endpoint = FakeS3::start(|request| {
            if request.method == "HEAD" && request.bucket == "absent" {
                Answer::error(404, "NoSuchBucket", "The specified bucket does not exist")
            } else {
                OK
            }
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        client
            .put_bucket_accelerate_configuration("fast", BucketAccelerateStatus::Enabled)
            .await
            .unwrap();
        client
            .put_bucket_accelerate_configuration("fast", BucketAccelerateStatus::Suspended)
            .await
            .unwrap();

        let requests = endpoint.requests();
        let shape: Vec<(&str, bool)> = requests
            .iter()
            .map(|request| (request.method.as_str(), request.has("accelerate")))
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

        // The status travels in the document S3 defines, under its namespace.
        let body = requests[1].body_text();
        assert!(
            body.starts_with(
                "<AccelerateConfiguration xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\">"
            ),
            "{body}"
        );
        assert!(body.contains("<Status>Enabled</Status>"), "{body}");
        assert!(
            requests[3]
                .body_text()
                .contains("<Status>Suspended</Status>")
        );

        // A bucket that does not exist is refused before anything is sent.
        let error = shown(
            client
                .put_bucket_accelerate_configuration("absent", BucketAccelerateStatus::Enabled)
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
                .put_bucket_accelerate_configuration("absent", BucketAccelerateStatus::Enabled)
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
                .put_bucket_accelerate_configuration("broken", BucketAccelerateStatus::Enabled)
                .await
                .unwrap_err(),
        );
        assert!(
            error.starts_with("Failed to set the accelerate configuration of bucket 'broken'"),
            "{error}"
        );
        assert!(error.contains("InternalError"), "{error}");
    }
}
