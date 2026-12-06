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

use super::super::S3Client;

/// The error code AWS S3 answers with for a bucket without a public access
/// block configuration (`404 NoSuchPublicAccessBlockConfiguration`). Older
/// RustFS releases return HTTP 500 with the same code, so the read
/// matches the code instead of the status; MinIO does not implement the
/// subresource and answers `NotImplemented`.
const UNSET_PUBLIC_ACCESS_BLOCK_ERROR_CODE: &str = "NoSuchPublicAccessBlockConfiguration";

/// The four public access block settings of a bucket. Every setting is
/// stored as `true` or `false`; an element a backend leaves out of its
/// answer means `false`, the S3 default.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
pub struct PublicAccessBlockSettings {
    /// Reject requests that grant public ACLs, and ACLs that arrive public
    /// on an object or bucket put.
    #[serde(default)]
    #[schemars(description = "New ACLs and puts carrying a public ACL are rejected")]
    pub block_public_acls: bool,
    /// Ignore public ACLs on existing objects and buckets while authorizing.
    #[serde(default)]
    #[schemars(description = "Public ACLs on existing objects and buckets are ignored")]
    pub ignore_public_acls: bool,
    /// Reject bucket policies that grant public access.
    #[serde(default)]
    #[schemars(description = "Bucket policies that grant public access are rejected")]
    pub block_public_policy: bool,
    /// Restrict access to this bucket to AWS service principals and
    /// authorized users only, whatever the bucket policy allows.
    #[serde(default)]
    #[schemars(
        description = "Access is restricted to authorized users and service principals only"
    )]
    pub restrict_public_buckets: bool,
}

impl PublicAccessBlockSettings {
    /// Read the settings out of the SDK configuration. An element the
    /// backend leaves out means `false`, the S3 default for every flag.
    fn from_sdk(configuration: &aws_sdk_s3::types::PublicAccessBlockConfiguration) -> Self {
        Self {
            block_public_acls: configuration.block_public_acls().unwrap_or(false),
            ignore_public_acls: configuration.ignore_public_acls().unwrap_or(false),
            block_public_policy: configuration.block_public_policy().unwrap_or(false),
            restrict_public_buckets: configuration.restrict_public_buckets().unwrap_or(false),
        }
    }

    /// The settings as the SDK configuration of a put request.
    pub(super) fn to_sdk(self) -> aws_sdk_s3::types::PublicAccessBlockConfiguration {
        aws_sdk_s3::types::PublicAccessBlockConfiguration::builder()
            .block_public_acls(self.block_public_acls)
            .ignore_public_acls(self.ignore_public_acls)
            .block_public_policy(self.block_public_policy)
            .restrict_public_buckets(self.restrict_public_buckets)
            .build()
    }

    /// The settings that are on, for a summary line.
    pub fn active_settings(&self) -> Vec<&'static str> {
        [
            ("BlockPublicACLs", self.block_public_acls),
            ("IgnorePublicACLs", self.ignore_public_acls),
            ("BlockPublicPolicy", self.block_public_policy),
            ("RestrictPublicBuckets", self.restrict_public_buckets),
        ]
        .into_iter()
        .filter(|(_, on)| *on)
        .map(|(name, _)| name)
        .collect()
    }
}

/// Result payload for reading a bucket's public access block configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BucketPublicAccessBlock {
    pub bucket: String,
    /// `None` when no public access block configuration is set on the
    /// bucket, which means no setting restricts public access.
    pub settings: Option<PublicAccessBlockSettings>,
}

impl S3Client {
    /// Read a bucket's public access block configuration.
    ///
    /// A bucket without a configuration is returned with settings of
    /// `None`. AWS S3 answers a missing configuration with
    /// `404 NoSuchPublicAccessBlockConfiguration`, as does updated RustFS.
    /// The read also accepts the same code with HTTP 500 on older RustFS
    /// and confirms the bucket exists before reporting "not configured".
    /// MinIO answers `NotImplemented` for the subresource.
    pub async fn get_public_access_block(
        &self,
        bucket_name: &str,
    ) -> Result<BucketPublicAccessBlock> {
        debug!(
            "Fetching the public access block configuration of bucket '{}'",
            bucket_name
        );

        let response = match self
            .client
            .get_public_access_block()
            .bucket(bucket_name)
            .send()
            .await
        {
            Ok(response) => response,
            Err(err)
                if err
                    .as_service_error()
                    .and_then(aws_sdk_s3::error::ProvideErrorMetadata::code)
                    == Some(UNSET_PUBLIC_ACCESS_BLOCK_ERROR_CODE) =>
            {
                // Some S3 implementations answer with the same code for a
                // bucket that does not exist, so check that the bucket is
                // reachable before claiming there is no configuration.
                if !self.bucket_is_reachable(bucket_name).await {
                    return Err(anyhow::anyhow!(
                        "Failed to get the public access block configuration of bucket '{bucket_name}': \
                         the bucket does not exist or is not accessible"
                    ));
                }

                debug!(
                    "Bucket '{}' has no public access block configuration",
                    bucket_name
                );
                return Ok(BucketPublicAccessBlock {
                    bucket: bucket_name.to_string(),
                    settings: None,
                });
            }
            Err(err) => {
                return Err(err).context(format!(
                    "Failed to get the public access block configuration of bucket '{bucket_name}'"
                ));
            }
        };

        let configuration = response
            .public_access_block_configuration()
            .context("The storage backend answered without a public access block configuration")?;

        let settings = PublicAccessBlockSettings::from_sdk(configuration);
        debug!(
            "Bucket '{}' public access block settings: {:?}",
            bucket_name, settings
        );

        Ok(BucketPublicAccessBlock {
            bucket: bucket_name.to_string(),
            settings: Some(settings),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_settings_from_sdk_defaults_absent_flags_to_false() {
        // An answer without any of the flags: every setting is off.
        let empty = aws_sdk_s3::types::PublicAccessBlockConfiguration::builder().build();
        assert_eq!(
            PublicAccessBlockSettings::from_sdk(&empty),
            PublicAccessBlockSettings::default()
        );

        // Flags that are set survive; the absent ones stay off.
        let partial = aws_sdk_s3::types::PublicAccessBlockConfiguration::builder()
            .block_public_policy(true)
            .build();
        assert_eq!(
            PublicAccessBlockSettings::from_sdk(&partial),
            PublicAccessBlockSettings {
                block_public_policy: true,
                ..PublicAccessBlockSettings::default()
            }
        );
    }

    #[test]
    fn test_settings_sdk_round_trip_serialization_and_active_names() {
        let settings = PublicAccessBlockSettings {
            block_public_acls: true,
            ignore_public_acls: false,
            block_public_policy: true,
            restrict_public_buckets: false,
        };

        let sdk = settings.to_sdk();
        assert_eq!(PublicAccessBlockSettings::from_sdk(&sdk), settings);

        let json = serde_json::to_string(&settings).unwrap();
        assert_eq!(
            json,
            r#"{"block_public_acls":true,"ignore_public_acls":false,"block_public_policy":true,"restrict_public_buckets":false}"#
        );
        let deserialized: PublicAccessBlockSettings = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, settings);

        assert_eq!(
            settings.active_settings(),
            vec!["BlockPublicACLs", "BlockPublicPolicy"]
        );
        assert!(
            PublicAccessBlockSettings::default()
                .active_settings()
                .is_empty()
        );
    }

    #[test]
    fn test_not_configured_serialization() {
        let read = BucketPublicAccessBlock {
            bucket: "open".to_string(),
            settings: None,
        };
        let json = serde_json::to_string(&read).unwrap();
        assert_eq!(json, r#"{"bucket":"open","settings":null}"#);
        let deserialized: BucketPublicAccessBlock = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, read);
    }
}

/// The public access block reads against an endpoint that answers the way
/// the backends do, so that the real SDK delivers their answers.
#[cfg(test)]
mod backend_tests {
    use super::*;
    use crate::s3_client::fake_s3::{Answer, FakeS3, OK};

    /// The document every backend that has a configuration answers.
    fn configured(flags: &[&str]) -> Answer {
        Answer::ok(format!(
            "<PublicAccessBlockConfiguration>{}</PublicAccessBlockConfiguration>",
            flags.join("")
        ))
    }

    /// The error and everything behind it, the way a tool response shows it.
    fn shown(error: anyhow::Error) -> String {
        format!("{error:#}")
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_read_reports_the_settings() {
        let endpoint = FakeS3::start(|request| match request.bucket.as_str() {
            "guarded" => configured(&["<BlockPublicPolicy>true</BlockPublicPolicy>"]),
            // Flags the backend leaves out mean false.
            "partial" => configured(&["<RestrictPublicBuckets>true</RestrictPublicBuckets>"]),
            _ => OK,
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let read = client.get_public_access_block("guarded").await.unwrap();
        assert_eq!(
            read.settings,
            Some(PublicAccessBlockSettings {
                block_public_policy: true,
                ..PublicAccessBlockSettings::default()
            })
        );
        let read = client.get_public_access_block("partial").await.unwrap();
        assert_eq!(
            read.settings,
            Some(PublicAccessBlockSettings {
                restrict_public_buckets: true,
                ..PublicAccessBlockSettings::default()
            })
        );

        // The request addresses the publicAccessBlock subresource.
        let requests = endpoint.requests();
        assert_eq!(requests.len(), 2);
        assert!(requests.iter().all(|request| request.method == "GET"
            && request.has("publicAccessBlock")
            && request.key.is_empty()));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_read_reports_unconfigured_across_backend_statuses() {
        let endpoint =
            FakeS3::start(
                |request| match (request.method.as_str(), request.bucket.as_str()) {
                    // A bucket HEAD proves the bucket is there, whatever the read answers.
                    ("HEAD", "aws" | "rustfs-current" | "rustfs-legacy") => OK,
                    // AWS S3 and updated RustFS return 404 for an unset configuration.
                    ("GET", "aws" | "rustfs-current") => Answer::error(
                        404,
                        "NoSuchPublicAccessBlockConfiguration",
                        "The public access block configuration does not exist",
                    ),
                    // Older RustFS returns the same code with HTTP 500.
                    ("GET", "rustfs-legacy") => Answer::error(
                        500,
                        "NoSuchPublicAccessBlockConfiguration",
                        "Public access block configuration does not exist",
                    ),
                    // Updated RustFS distinguishes a missing bucket from an unset config.
                    (_, "rustfs-current-absent") => {
                        Answer::error(404, "NoSuchBucket", "The specified bucket does not exist")
                    }
                    // Older RustFS can return the unset code for a missing bucket.
                    (_, "absent") => Answer::error(
                        500,
                        "NoSuchPublicAccessBlockConfiguration",
                        "Public access block configuration does not exist",
                    ),
                    _ => OK,
                },
            );
        let client = S3Client::for_endpoint(endpoint.endpoint());

        for bucket in ["aws", "rustfs-current", "rustfs-legacy"] {
            let read = client.get_public_access_block(bucket).await.unwrap();
            assert_eq!(
                read.settings, None,
                "bucket '{bucket}' has no configuration"
            );
        }

        // The unset answer is only believed for a bucket that is there.
        let absent_error = client
            .get_public_access_block("absent")
            .await
            .unwrap_err()
            .to_string();
        assert_eq!(
            absent_error,
            "Failed to get the public access block configuration of bucket 'absent': \
             the bucket does not exist or is not accessible"
        );

        let error = shown(
            client
                .get_public_access_block("rustfs-current-absent")
                .await
                .unwrap_err(),
        );
        assert!(error.contains("NoSuchBucket"), "{error}");

        // Only the unset configuration code triggers a bucket HEAD.
        let requests = endpoint.requests();
        let heads: Vec<&str> = requests
            .iter()
            .filter(|request| request.method == "HEAD")
            .map(|request| request.bucket.as_str())
            .collect();
        assert_eq!(
            heads,
            vec!["aws", "rustfs-current", "rustfs-legacy", "absent"]
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_read_keeps_other_failures() {
        let endpoint =
            FakeS3::start(
                |request| match (request.method.as_str(), request.bucket.as_str()) {
                    // An answer without the configuration element is a failure, not an unset state.
                    ("GET", "malformed") => Answer::ok("<NotAConfiguration/>"),
                    (_, "denied") => Answer::error(403, "AccessDenied", "Access Denied"),
                    _ => OK,
                },
            );
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let error = shown(
            client
                .get_public_access_block("malformed")
                .await
                .unwrap_err(),
        );
        // An answer the SDK cannot parse as the configuration is a failure
        // with the read's context, not an unset state.
        assert!(
            error.starts_with(
                "Failed to get the public access block configuration of bucket 'malformed'"
            ),
            "{error}"
        );

        let error = shown(client.get_public_access_block("denied").await.unwrap_err());
        assert!(
            error.starts_with(
                "Failed to get the public access block configuration of bucket 'denied'"
            ),
            "{error}"
        );
        assert!(error.contains("AccessDenied"), "{error}");
    }
}
