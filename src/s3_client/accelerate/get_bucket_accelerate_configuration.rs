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

/// Whether transfer acceleration is enabled for a bucket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub enum BucketAccelerateStatus {
    /// Requests to the bucket can use the acceleration endpoints, which
    /// route transfers over the AWS edge network for a fee.
    #[serde(rename = "Enabled")]
    Enabled,
    /// The bucket keeps its acceleration endpoints reserved but no request
    /// uses them.
    #[serde(rename = "Suspended")]
    Suspended,
}

impl BucketAccelerateStatus {
    /// Map the SDK enum. A value this crate does not know is reported
    /// instead of guessed at.
    fn from_sdk(status: &aws_sdk_s3::types::BucketAccelerateStatus) -> Result<Self> {
        match status {
            aws_sdk_s3::types::BucketAccelerateStatus::Enabled => Ok(Self::Enabled),
            aws_sdk_s3::types::BucketAccelerateStatus::Suspended => Ok(Self::Suspended),
            other => Err(anyhow::anyhow!(
                "The storage backend reported the acceleration status '{}', which this tool does not know",
                other.as_str()
            )),
        }
    }

    pub(super) fn to_sdk(self) -> aws_sdk_s3::types::BucketAccelerateStatus {
        match self {
            Self::Enabled => aws_sdk_s3::types::BucketAccelerateStatus::Enabled,
            Self::Suspended => aws_sdk_s3::types::BucketAccelerateStatus::Suspended,
        }
    }

    /// The name S3 uses for the status.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Enabled => "Enabled",
            Self::Suspended => "Suspended",
        }
    }
}

/// Result payload for reading a bucket's accelerate configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BucketAccelerateConfiguration {
    pub bucket: String,
    /// The acceleration status; `None` when the bucket has never had one
    /// set, which means acceleration is not enabled.
    pub status: Option<BucketAccelerateStatus>,
}

impl S3Client {
    /// Read a bucket's transfer acceleration configuration.
    ///
    /// A bucket that has never had a configuration is returned with a
    /// status of `None` — AWS S3 and RustFS answer the read with an empty
    /// configuration instead of an error.
    pub async fn get_bucket_accelerate_configuration(
        &self,
        bucket_name: &str,
    ) -> Result<BucketAccelerateConfiguration> {
        debug!(
            "Fetching the accelerate configuration of bucket '{}'",
            bucket_name
        );

        let response = self
            .client
            .get_bucket_accelerate_configuration()
            .bucket(bucket_name)
            .send()
            .await
            .context(format!(
                "Failed to get the accelerate configuration of bucket '{bucket_name}'"
            ))?;

        // An answer without a status means the bucket has never had a
        // configuration; the SDK flattens the configuration into the status.
        let status = response
            .status()
            .map(BucketAccelerateStatus::from_sdk)
            .transpose()
            .context(format!(
                "Failed to get the accelerate configuration of bucket '{bucket_name}'"
            ))?;
        debug!("Bucket '{}' acceleration status: {:?}", bucket_name, status);

        Ok(BucketAccelerateConfiguration {
            bucket: bucket_name.to_string(),
            status,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_status_sdk_round_trip_and_serialization() {
        for status in [
            BucketAccelerateStatus::Enabled,
            BucketAccelerateStatus::Suspended,
        ] {
            let sdk = status.to_sdk();
            assert_eq!(BucketAccelerateStatus::from_sdk(&sdk).unwrap(), status);
        }

        // A status this tool does not know is reported, not guessed at.
        let unknown = aws_sdk_s3::types::BucketAccelerateStatus::from("FutureStatus");
        let error = BucketAccelerateStatus::from_sdk(&unknown).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("the acceleration status 'FutureStatus'"),
            "{error}"
        );

        assert_eq!(
            serde_json::to_string(&BucketAccelerateStatus::Enabled).unwrap(),
            r#""Enabled""#
        );
        let parsed: BucketAccelerateStatus = serde_json::from_str(r#""Suspended""#).unwrap();
        assert_eq!(parsed, BucketAccelerateStatus::Suspended);
        assert!(serde_json::from_str::<BucketAccelerateStatus>("\"Turbo\"").is_err());

        assert_eq!(BucketAccelerateStatus::Enabled.as_str(), "Enabled");
        assert_eq!(BucketAccelerateStatus::Suspended.as_str(), "Suspended");
    }

    #[test]
    fn test_accelerate_configuration_serialization() {
        let configured = BucketAccelerateConfiguration {
            bucket: "fast".to_string(),
            status: Some(BucketAccelerateStatus::Enabled),
        };
        let json = serde_json::to_string(&configured).unwrap();
        assert_eq!(json, r#"{"bucket":"fast","status":"Enabled"}"#);
        let deserialized: BucketAccelerateConfiguration = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, configured);

        // A bucket that never had a configuration keeps a status of None.
        let never_set = BucketAccelerateConfiguration {
            bucket: "slow".to_string(),
            status: None,
        };
        let json = serde_json::to_string(&never_set).unwrap();
        assert_eq!(json, r#"{"bucket":"slow","status":null}"#);
    }
}

/// The accelerate reads against an endpoint that answers the way the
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
        let endpoint = FakeS3::start(|request| match request.bucket.as_str() {
            "fast" => Answer::ok(
                "<AccelerateConfiguration><Status>Enabled</Status></AccelerateConfiguration>",
            ),
            "paused" => Answer::ok(
                "<AccelerateConfiguration><Status>Suspended</Status></AccelerateConfiguration>",
            ),
            // A bucket that never had a configuration: an empty answer.
            "never" => Answer::ok("<AccelerateConfiguration></AccelerateConfiguration>"),
            _ => OK,
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let read = client
            .get_bucket_accelerate_configuration("fast")
            .await
            .unwrap();
        assert_eq!(read.status, Some(BucketAccelerateStatus::Enabled));
        let read = client
            .get_bucket_accelerate_configuration("paused")
            .await
            .unwrap();
        assert_eq!(read.status, Some(BucketAccelerateStatus::Suspended));
        let read = client
            .get_bucket_accelerate_configuration("never")
            .await
            .unwrap();
        assert_eq!(read.status, None);

        // The request addresses the accelerate subresource.
        let requests = endpoint.requests();
        assert_eq!(requests.len(), 3);
        assert!(requests.iter().all(|request| request.method == "GET"
            && request.has("accelerate")
            && request.key.is_empty()));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_read_keeps_failures() {
        let endpoint = FakeS3::start(|request| match request.bucket.as_str() {
            // A status this tool does not know: not guessed at.
            "future" => Answer::ok(
                "<AccelerateConfiguration><Status>Hyper</Status></AccelerateConfiguration>",
            ),
            // MinIO does not implement the setting.
            "minio" => Answer::error(
                501,
                "NotImplemented",
                "A header or query you provided implies functionality that is not implemented",
            ),
            "absent" => Answer::error(404, "NoSuchBucket", "The specified bucket does not exist"),
            _ => OK,
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let error = shown(
            client
                .get_bucket_accelerate_configuration("future")
                .await
                .unwrap_err(),
        );
        assert!(error.contains("the acceleration status 'Hyper'"), "{error}");

        let error = shown(
            client
                .get_bucket_accelerate_configuration("minio")
                .await
                .unwrap_err(),
        );
        assert!(
            error.starts_with("Failed to get the accelerate configuration of bucket 'minio'"),
            "{error}"
        );
        assert!(error.contains("NotImplemented"), "{error}");

        let error = shown(
            client
                .get_bucket_accelerate_configuration("absent")
                .await
                .unwrap_err(),
        );
        assert!(error.contains("NoSuchBucket"), "{error}");
    }
}
