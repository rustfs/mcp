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

/// The error code AWS S3 answers with for a bucket without ownership
/// controls (`OwnershipControlsNotFoundError`), plus a legacy alias accepted
/// in case an S3-compatible backend spells it that way.
const UNSET_OWNERSHIP_CONTROLS_ERROR_CODE: &str = "OwnershipControlsNotFoundError";
const LEGACY_UNSET_OWNERSHIP_CONTROLS_ERROR_CODE: &str = "NoSuchOwnershipControlsError";

fn is_unset_ownership_controls_error(code: Option<&str>) -> bool {
    matches!(
        code,
        Some(UNSET_OWNERSHIP_CONTROLS_ERROR_CODE | LEGACY_UNSET_OWNERSHIP_CONTROLS_ERROR_CODE)
    )
}

/// Who owns the objects uploaded to a bucket, and what ACLs are worth there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub enum BucketObjectOwnership {
    /// New objects are owned by the uploading account. ACLs keep working.
    #[serde(rename = "BucketOwnerPreferred")]
    BucketOwnerPreferred,
    /// The uploading account keeps ownership of the objects it writes.
    #[serde(rename = "ObjectWriter")]
    ObjectWriter,
    /// ACLs are off for the bucket: every object belongs to the bucket
    /// owner, and ACL puts and public ACL grants change nothing.
    #[serde(rename = "BucketOwnerEnforced")]
    BucketOwnerEnforced,
}

impl BucketObjectOwnership {
    /// Map the SDK enum. A value this crate does not know is reported
    /// instead of guessed at.
    fn from_sdk(ownership: &aws_sdk_s3::types::ObjectOwnership) -> Result<Self> {
        match ownership {
            aws_sdk_s3::types::ObjectOwnership::BucketOwnerPreferred => {
                Ok(Self::BucketOwnerPreferred)
            }
            aws_sdk_s3::types::ObjectOwnership::ObjectWriter => Ok(Self::ObjectWriter),
            aws_sdk_s3::types::ObjectOwnership::BucketOwnerEnforced => {
                Ok(Self::BucketOwnerEnforced)
            }
            other => Err(anyhow::anyhow!(
                "The storage backend reported the object ownership '{}', which this tool does not know",
                other.as_str()
            )),
        }
    }

    pub(super) fn to_sdk(self) -> aws_sdk_s3::types::ObjectOwnership {
        match self {
            Self::BucketOwnerPreferred => aws_sdk_s3::types::ObjectOwnership::BucketOwnerPreferred,
            Self::ObjectWriter => aws_sdk_s3::types::ObjectOwnership::ObjectWriter,
            Self::BucketOwnerEnforced => aws_sdk_s3::types::ObjectOwnership::BucketOwnerEnforced,
        }
    }

    /// The name S3 uses for the ownership.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::BucketOwnerPreferred => "BucketOwnerPreferred",
            Self::ObjectWriter => "ObjectWriter",
            Self::BucketOwnerEnforced => "BucketOwnerEnforced",
        }
    }

    /// Whether ACLs change anything under this ownership.
    pub fn acls_enabled(&self) -> bool {
        !matches!(self, Self::BucketOwnerEnforced)
    }
}

/// Result payload for reading a bucket's ownership controls.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BucketOwnershipControls {
    pub bucket: String,
    /// Who owns the objects uploaded to the bucket.
    pub object_ownership: BucketObjectOwnership,
}

impl S3Client {
    /// Read a bucket's ownership controls: who owns the objects uploaded
    /// to it.
    ///
    /// A bucket without ownership controls is reported as such instead of
    /// a failure, with the bucket confirmed to exist first: AWS S3
    /// answers `OwnershipControlsNotFoundError` for a bucket without them.
    pub async fn get_bucket_ownership_controls(
        &self,
        bucket_name: &str,
    ) -> Result<Option<BucketOwnershipControls>> {
        debug!(
            "Fetching the ownership controls of bucket '{}'",
            bucket_name
        );

        let response = match self
            .client
            .get_bucket_ownership_controls()
            .bucket(bucket_name)
            .send()
            .await
        {
            Ok(response) => response,
            Err(err)
                if is_unset_ownership_controls_error(
                    err.as_service_error()
                        .and_then(aws_sdk_s3::error::ProvideErrorMetadata::code),
                ) =>
            {
                if !self.bucket_is_reachable(bucket_name).await {
                    return Err(anyhow::anyhow!(
                        "Failed to get the ownership controls of bucket '{bucket_name}': \
                         the bucket does not exist or is not accessible"
                    ));
                }

                debug!("Bucket '{}' has no ownership controls", bucket_name);
                return Ok(None);
            }
            Err(err) => {
                return Err(err).context(format!(
                    "Failed to get the ownership controls of bucket '{bucket_name}'"
                ));
            }
        };

        // The SDK flattens the controls into the ownership rule.
        let ownership = response
            .ownership_controls()
            .and_then(|controls| controls.rules().first())
            .map(|rule| BucketObjectOwnership::from_sdk(rule.object_ownership()))
            .transpose()
            .context(format!(
                "Failed to get the ownership controls of bucket '{bucket_name}'"
            ))?
            .context("The storage backend answered without an object ownership rule")?;

        debug!("Bucket '{}' object ownership: {:?}", bucket_name, ownership);

        Ok(Some(BucketOwnershipControls {
            bucket: bucket_name.to_string(),
            object_ownership: ownership,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ownership_sdk_round_trip_serialization_and_acls() {
        for ownership in [
            BucketObjectOwnership::BucketOwnerPreferred,
            BucketObjectOwnership::ObjectWriter,
            BucketObjectOwnership::BucketOwnerEnforced,
        ] {
            let sdk = ownership.to_sdk();
            assert_eq!(BucketObjectOwnership::from_sdk(&sdk).unwrap(), ownership);
        }

        // An ownership this tool does not know is reported, not guessed at.
        let unknown = aws_sdk_s3::types::ObjectOwnership::from("Shared");
        let error = BucketObjectOwnership::from_sdk(&unknown).unwrap_err();
        assert!(
            error.to_string().contains("the object ownership 'Shared'"),
            "{error}"
        );

        assert_eq!(
            serde_json::to_string(&BucketObjectOwnership::BucketOwnerEnforced).unwrap(),
            r#""BucketOwnerEnforced""#
        );
        let parsed: BucketObjectOwnership = serde_json::from_str(r#""ObjectWriter""#).unwrap();
        assert_eq!(parsed, BucketObjectOwnership::ObjectWriter);
        assert!(serde_json::from_str::<BucketObjectOwnership>(r#""Shared""#).is_err());

        assert_eq!(
            BucketObjectOwnership::BucketOwnerEnforced.as_str(),
            "BucketOwnerEnforced"
        );
        // ACLs are only worth something without BucketOwnerEnforced.
        assert!(!BucketObjectOwnership::BucketOwnerEnforced.acls_enabled());
        assert!(BucketObjectOwnership::ObjectWriter.acls_enabled());
        assert!(BucketObjectOwnership::BucketOwnerPreferred.acls_enabled());
    }
}

/// The ownership reads against an endpoint that answers the way the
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
    async fn test_read_reports_the_ownership() {
        let endpoint = FakeS3::start(|request| match request.bucket.as_str() {
            "enforced" => Answer::ok(
                "<OwnershipControls><Rule><ObjectOwnership>BucketOwnerEnforced</ObjectOwnership></Rule></OwnershipControls>",
            ),
            "writer" => Answer::ok(
                "<OwnershipControls><Rule><ObjectOwnership>ObjectWriter</ObjectOwnership></Rule></OwnershipControls>",
            ),
            _ => OK,
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let read = client
            .get_bucket_ownership_controls("enforced")
            .await
            .unwrap();
        assert_eq!(
            read.map(|controls| controls.object_ownership),
            Some(BucketObjectOwnership::BucketOwnerEnforced)
        );
        let read = client
            .get_bucket_ownership_controls("writer")
            .await
            .unwrap();
        assert_eq!(
            read.map(|controls| controls.object_ownership),
            Some(BucketObjectOwnership::ObjectWriter)
        );

        // The request addresses the ownershipControls subresource.
        let requests = endpoint.requests();
        assert_eq!(requests.len(), 2);
        assert!(requests.iter().all(|request| request.method == "GET"
            && request.has("ownershipControls")
            && request.key.is_empty()));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_read_reports_unset_and_keeps_failures() {
        let endpoint = FakeS3::start(|request| {
            match (request.method.as_str(), request.bucket.as_str()) {
                // A bucket HEAD proves the bucket is there, whatever the read answers.
                ("HEAD", "unset") => OK,
                // AWS S3 answers a bucket without controls with a 404.
                ("GET", "unset") => Answer::error(
                    404,
                    "OwnershipControlsNotFoundError",
                    "The bucket ownership controls were not found",
                ),
                // A missing bucket answers with the same code.
                (_, "absent") => Answer::error(
                    404,
                    "OwnershipControlsNotFoundError",
                    "The bucket ownership controls were not found",
                ),
                // MinIO does not implement the setting.
                (_, "minio") => Answer::error(
                    501,
                    "NotImplemented",
                    "A header or query you provided implies functionality that is not implemented",
                ),
                _ => OK,
            }
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let read = client.get_bucket_ownership_controls("unset").await.unwrap();
        assert_eq!(read, None);

        let error = client
            .get_bucket_ownership_controls("absent")
            .await
            .unwrap_err()
            .to_string();
        assert_eq!(
            error,
            "Failed to get the ownership controls of bucket 'absent': \
             the bucket does not exist or is not accessible"
        );

        let error = shown(
            client
                .get_bucket_ownership_controls("minio")
                .await
                .unwrap_err(),
        );
        assert!(
            error.starts_with("Failed to get the ownership controls of bucket 'minio'"),
            "{error}"
        );
        assert!(error.contains("NotImplemented"), "{error}");
    }
}
