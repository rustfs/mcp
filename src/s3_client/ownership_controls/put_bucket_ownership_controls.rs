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
use super::get_bucket_ownership_controls::BucketObjectOwnership;

impl S3Client {
    /// Set who owns the objects uploaded to a bucket. Under
    /// `BucketOwnerEnforced`, ACLs are disabled for the bucket: ACL puts
    /// are rejected and ACL grants stop mattering, so the ACL tools will
    /// not change anything until the ownership moves off it.
    pub async fn put_bucket_ownership_controls(
        &self,
        bucket_name: &str,
        object_ownership: BucketObjectOwnership,
    ) -> Result<()> {
        info!(
            "Setting the ownership controls of bucket '{}' to {}",
            bucket_name,
            object_ownership.as_str()
        );

        // Some S3 implementations accept the configuration for a bucket
        // that does not exist and only apply it once the bucket is created.
        // Confirm the bucket first so a typo is not reported as a
        // successful update.
        self.client
            .head_bucket()
            .bucket(bucket_name)
            .send()
            .await
            .with_context(|| {
                format!(
                    "Failed to set the ownership controls of bucket '{bucket_name}': \
                     the bucket does not exist or is not accessible"
                )
            })?;

        let controls = aws_sdk_s3::types::OwnershipControls::builder()
            .rules(
                aws_sdk_s3::types::OwnershipControlsRule::builder()
                    .object_ownership(object_ownership.to_sdk())
                    .build()
                    .expect("the ownership rule is complete"),
            )
            .build()
            .context("Failed to build the ownership controls")?;

        self.client
            .put_bucket_ownership_controls()
            .bucket(bucket_name)
            .ownership_controls(controls)
            .send()
            .await
            .context(format!(
                "Failed to set the ownership controls of bucket '{bucket_name}'"
            ))?;

        info!("Ownership controls of bucket '{}' updated", bucket_name);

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
    async fn test_write_confirms_the_bucket_then_sends_the_ownership() {
        let endpoint = FakeS3::start(|request| {
            if request.method == "HEAD" && request.bucket == "absent" {
                Answer::error(404, "NoSuchBucket", "The specified bucket does not exist")
            } else {
                OK
            }
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        client
            .put_bucket_ownership_controls("shared", BucketObjectOwnership::BucketOwnerPreferred)
            .await
            .unwrap();
        client
            .put_bucket_ownership_controls("shared", BucketObjectOwnership::BucketOwnerEnforced)
            .await
            .unwrap();

        let requests = endpoint.requests();
        let shape: Vec<(&str, bool)> = requests
            .iter()
            .map(|request| (request.method.as_str(), request.has("ownershipControls")))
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

        // The ownership travels in the document S3 defines, under its namespace.
        let body = requests[1].body_text();
        assert!(
            body.starts_with(
                "<OwnershipControls xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\">"
            ),
            "{body}"
        );
        assert!(
            body.contains("<Rule><ObjectOwnership>BucketOwnerPreferred</ObjectOwnership></Rule>"),
            "{body}"
        );
        assert!(
            requests[3]
                .body_text()
                .contains("<ObjectOwnership>BucketOwnerEnforced</ObjectOwnership>")
        );

        // A bucket that does not exist is refused before anything is sent.
        let error = shown(
            client
                .put_bucket_ownership_controls("absent", BucketObjectOwnership::ObjectWriter)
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
                    ("PUT", "broken") => {
                        Answer::error(500, "InternalError", "We encountered an internal error.")
                    }
                    _ => OK,
                },
            );
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let error = shown(
            client
                .put_bucket_ownership_controls("absent", BucketObjectOwnership::ObjectWriter)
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
                .put_bucket_ownership_controls("broken", BucketObjectOwnership::ObjectWriter)
                .await
                .unwrap_err(),
        );
        assert!(
            error.starts_with("Failed to set the ownership controls of bucket 'broken'"),
            "{error}"
        );
        assert!(error.contains("InternalError"), "{error}");
    }
}
