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

/// Error code S3 answers with when a bucket has no policy, so it cannot
/// grant public access through one.
const NO_POLICY_ERROR_CODE: &str = "NoSuchBucketPolicy";

/// Result payload for reading a bucket's policy status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BucketPolicyStatus {
    pub bucket: String,
    /// Whether the bucket's policy grants public access.
    pub is_public: bool,
    /// Whether the bucket has a policy at all; a bucket without one is
    /// never public through a policy.
    pub policy_set: bool,
}

impl S3Client {
    /// Read whether a bucket's policy grants public access.
    ///
    /// A bucket without a policy is reported as not public with
    /// `policy_set` of `false`; AWS S3 answers `NoSuchBucketPolicy` for it,
    /// while RustFS evaluates the bucket's access and answers
    /// `is_public: false`. The setting does not say anything about ACLs: a
    /// bucket can be public through them with any policy status.
    pub async fn get_bucket_policy_status(&self, bucket_name: &str) -> Result<BucketPolicyStatus> {
        debug!("Fetching the policy status of bucket '{}'", bucket_name);

        let response = match self
            .client
            .get_bucket_policy_status()
            .bucket(bucket_name)
            .send()
            .await
        {
            Ok(response) => response,
            // A bucket without a policy answers with a dedicated error code;
            // report that as "not public, no policy" instead of a failure.
            Err(err)
                if err
                    .as_service_error()
                    .and_then(aws_sdk_s3::error::ProvideErrorMetadata::code)
                    == Some(NO_POLICY_ERROR_CODE) =>
            {
                // Some S3 implementations answer with the same code for a
                // bucket that does not exist, so check that the bucket is
                // reachable before claiming it merely has no policy.
                if !self.bucket_is_reachable(bucket_name).await {
                    return Err(anyhow::anyhow!(
                        "Failed to get the policy status of bucket '{bucket_name}': \
                         the bucket does not exist or is not accessible"
                    ));
                }

                debug!("Bucket '{}' has no policy", bucket_name);
                return Ok(BucketPolicyStatus {
                    bucket: bucket_name.to_string(),
                    is_public: false,
                    policy_set: false,
                });
            }
            Err(err) => {
                return Err(err).context(format!(
                    "Failed to get the policy status of bucket '{bucket_name}'"
                ));
            }
        };

        // An answer without a status must not be mistaken for a private
        // bucket: the server reported something else.
        let policy_status = response
            .policy_status()
            .context("The storage backend answered without a policy status")?;

        // RustFS and MinIO answer the status read with `200` even for a
        // bucket that has no policy at all, so the `200` alone says nothing
        // about whether one is set. The policy read decides it: AWS S3,
        // MinIO, and RustFS all answer `NoSuchBucketPolicy` for a bucket
        // without one, which `get_bucket_policy` reports as no policy.
        let policy_set = self
            .get_bucket_policy(bucket_name)
            .await
            .context(format!(
                "Failed to confirm whether bucket '{bucket_name}' has a policy"
            ))?
            .policy
            .is_some();

        // An answer that does not say whether the policy is public is not a
        // private bucket: reading it as one would vouch for the bucket.
        let is_public = policy_status.is_public().with_context(|| {
            format!(
                "Failed to get the policy status of bucket '{bucket_name}': the storage backend \
                 answered without saying whether the policy is public"
            )
        })?;

        let status = BucketPolicyStatus {
            bucket: bucket_name.to_string(),
            is_public,
            policy_set,
        };
        debug!("Bucket '{}' policy status: {:?}", bucket_name, status);

        Ok(status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_policy_status_serialization() {
        let status = BucketPolicyStatus {
            bucket: "open".to_string(),
            is_public: true,
            policy_set: true,
        };
        let json = serde_json::to_string(&status).unwrap();
        assert_eq!(
            json,
            r#"{"bucket":"open","is_public":true,"policy_set":true}"#
        );
        let deserialized: BucketPolicyStatus = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, status);
    }
}

/// The policy status reads against an endpoint that answers the way the
/// backends do, so that the real SDK delivers their answers.
#[cfg(test)]
mod backend_tests {
    use super::*;
    use crate::s3_client::fake_s3::{Answer, FakeS3, OK};

    /// The error and everything behind it, the way a tool response shows it.
    fn shown(error: anyhow::Error) -> String {
        format!("{error:#}")
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_read_reports_the_status() {
        let endpoint = FakeS3::start(|request| {
            match (
                request.method.as_str(),
                request.bucket.as_str(),
                request.has("policy"),
            ) {
                // A set policy travels with the status read.
                ("GET", "open", true) | ("GET", "private", true) => Answer::ok(
                    r#"{"Version":"2012-10-17","Statement":[{"Effect":"Allow","Principal":"*","Action":"s3:GetObject","Resource":"arn:aws:s3:::b/*"}]}"#,
                ),
                ("GET", "open", false) => {
                    Answer::ok("<PolicyStatus><IsPublic>true</IsPublic></PolicyStatus>")
                }
                ("GET", "private", false) => {
                    Answer::ok("<PolicyStatus><IsPublic>false</IsPublic></PolicyStatus>")
                }
                _ => OK,
            }
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let read = client.get_bucket_policy_status("open").await.unwrap();
        assert_eq!(
            read,
            BucketPolicyStatus {
                bucket: "open".to_string(),
                is_public: true,
                policy_set: true,
            }
        );
        let read = client.get_bucket_policy_status("private").await.unwrap();
        assert!(!read.is_public);
        assert!(read.policy_set);

        // Both reads went out: the status, and the policy that decides
        // whether one is set at all.
        let requests = endpoint.requests();
        assert_eq!(requests.len(), 4);
        assert!(requests.iter().all(|request| request.method == "GET"
            && (request.has("policyStatus") || request.has("policy"))
            && request.key.is_empty()));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_read_reports_a_bucket_without_policy() {
        let endpoint = FakeS3::start(|request| {
            match (
                request.method.as_str(),
                request.bucket.as_str(),
                request.has("policy"),
            ) {
                // A bucket HEAD proves the bucket is there, whatever the read answers.
                ("HEAD", "aws", _) => OK,
                // AWS S3 answers NoSuchBucketPolicy for a bucket without a policy.
                ("GET", "aws", false) => Answer::error(
                    404,
                    "NoSuchBucketPolicy",
                    "The bucket policy does not exist",
                ),
                // RustFS evaluates the bucket's access instead: `200` for the
                // status even with no policy, and `NoSuchBucketPolicy` for the
                // policy itself.
                ("GET", "rustfs", false) => {
                    Answer::ok("<PolicyStatus><IsPublic>false</IsPublic></PolicyStatus>")
                }
                ("GET", "rustfs", true) => Answer::error(
                    404,
                    "NoSuchBucketPolicy",
                    "The bucket policy does not exist",
                ),
                // A missing bucket answers with the same code on RustFS.
                (_, "absent", _) => Answer::error(
                    404,
                    "NoSuchBucketPolicy",
                    "The bucket policy does not exist",
                ),
                _ => OK,
            }
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let read = client.get_bucket_policy_status("aws").await.unwrap();
        assert_eq!(
            read,
            BucketPolicyStatus {
                bucket: "aws".to_string(),
                is_public: false,
                policy_set: false,
            }
        );
        // The RustFS shape used to be reported as "a policy is set" because
        // the status read alone cannot tell; the policy read decides it.
        let read = client.get_bucket_policy_status("rustfs").await.unwrap();
        assert!(!read.is_public);
        assert!(!read.policy_set);

        let error = client
            .get_bucket_policy_status("absent")
            .await
            .unwrap_err()
            .to_string();
        assert_eq!(
            error,
            "Failed to get the policy status of bucket 'absent': \
             the bucket does not exist or is not accessible"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_read_surfaces_a_failed_policy_confirmation() {
        let endpoint = FakeS3::start(|request| {
            match (request.method.as_str(), request.has("policy")) {
                ("GET", false) => {
                    Answer::ok("<PolicyStatus><IsPublic>false</IsPublic></PolicyStatus>")
                }
                // The policy read is denied, so whether a policy is set
                // cannot be confirmed and the whole read fails.
                _ => Answer::error(403, "AccessDenied", "Access Denied"),
            }
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let error = shown(client.get_bucket_policy_status("denied").await.unwrap_err());
        assert!(
            error.starts_with(
                "Failed to confirm whether bucket 'denied' has a policy: \
                 Failed to get the policy of bucket 'denied'"
            ),
            "{error}"
        );
        assert!(error.contains("AccessDenied"), "{error}");
    }

    /// A status element without the public flag used to be reported as
    /// `is_public: false`, which is a claim about the bucket nobody made.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_read_refuses_an_answer_without_the_public_flag() {
        let endpoint =
            FakeS3::start(
                |request| match (request.method.as_str(), request.has("policy")) {
                    ("GET", false) => Answer::ok("<PolicyStatus/>"),
                    _ => Answer::error(
                        404,
                        "NoSuchBucketPolicy",
                        "The bucket policy does not exist",
                    ),
                },
            );
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let error = shown(client.get_bucket_policy_status("mute").await.unwrap_err());
        assert_eq!(
            error,
            "Failed to get the policy status of bucket 'mute': the storage backend answered \
             without saying whether the policy is public"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_read_keeps_other_failures() {
        let endpoint = FakeS3::start(|request| match request.bucket.as_str() {
            // An answer without the status element is a failure, not a private bucket.
            "empty" => Answer::ok("<NotAStatus/>"),
            // A backend that does not implement policyStatus answers NotImplemented.
            "unsupported" => Answer::error(
                501,
                "NotImplemented",
                "A header or query you provided implies functionality that is not implemented",
            ),
            "denied" => Answer::error(403, "AccessDenied", "Access Denied"),
            _ => OK,
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let error = shown(client.get_bucket_policy_status("empty").await.unwrap_err());
        assert!(
            error.starts_with("Failed to get the policy status of bucket 'empty'"),
            "{error}"
        );
        assert!(error.contains("error parsing XML"), "{error}");

        let error = shown(
            client
                .get_bucket_policy_status("unsupported")
                .await
                .unwrap_err(),
        );
        assert!(
            error.starts_with("Failed to get the policy status of bucket 'unsupported'"),
            "{error}"
        );
        assert!(error.contains("NotImplemented"), "{error}");

        let error = shown(client.get_bucket_policy_status("denied").await.unwrap_err());
        assert!(error.contains("AccessDenied"), "{error}");
    }
}
