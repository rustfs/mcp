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
use tracing::{debug, info};

use super::S3Client;

/// How fast the archive copy is retrieved. The retrieve runs in the
/// storage backend and bills per retrieved GiB; the tiers trade speed for
/// cost on AWS S3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub enum RestoreTier {
    /// Minutes, for archives up to 250 MB; the most expensive tier on AWS S3.
    #[serde(rename = "Expedited")]
    Expedited,
    /// Hours (typically 3-5 on AWS S3); the default tier.
    #[serde(rename = "Standard")]
    Standard,
    /// Half a day or more; the cheapest tier on AWS S3, without a cap on
    /// the retrievals per day.
    #[serde(rename = "Bulk")]
    Bulk,
}

impl RestoreTier {
    /// Map the SDK enum. A value this crate does not know is reported
    /// instead of guessed at. The restore write never reads a tier back,
    /// so the mapping only runs in the tests that pin the SDK spellings.
    #[cfg(test)]
    fn from_sdk(tier: &aws_sdk_s3::types::Tier) -> Result<Self> {
        match tier {
            aws_sdk_s3::types::Tier::Expedited => Ok(Self::Expedited),
            aws_sdk_s3::types::Tier::Standard => Ok(Self::Standard),
            aws_sdk_s3::types::Tier::Bulk => Ok(Self::Bulk),
            other => Err(anyhow::anyhow!(
                "The storage backend reported the restore tier '{}', which this tool does not know",
                other.as_str()
            )),
        }
    }

    pub(super) fn to_sdk(self) -> aws_sdk_s3::types::Tier {
        match self {
            Self::Expedited => aws_sdk_s3::types::Tier::Expedited,
            Self::Standard => aws_sdk_s3::types::Tier::Standard,
            Self::Bulk => aws_sdk_s3::types::Tier::Bulk,
        }
    }

    /// The name S3 uses for the tier.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Expedited => "Expedited",
            Self::Standard => "Standard",
            Self::Bulk => "Bulk",
        }
    }

    /// The tier an omitting caller gets, the S3 default.
    pub fn default_tier() -> Self {
        Self::Standard
    }
}

/// Result payload for a restore request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestoreObjectResult {
    pub bucket: String,
    pub key: String,
    /// The version that was restored; `None` for the unversioned bucket or
    /// the latest version, whichever the request addressed.
    pub version_id: Option<String>,
    /// How many days the retrieved copy stays available.
    pub days: i32,
    /// The retrieval tier the request asked for.
    pub tier: RestoreTier,
}

impl S3Client {
    /// Request the restore of an archived object version: the storage
    /// backend retrieves the archived copy and keeps it available for
    /// `days` days, after which the copy is dropped and only the archive
    /// remains. Restoring an already-restored version refreshes the copy.
    ///
    /// The days are validated locally first: `days` must be at least 1
    /// (both AWS S3 and RustFS reject non-positive values). For regular
    /// archive restores, S3 expects the retrieval tier inside
    /// `GlacierJobParameters` rather than on the top-level `Tier` element
    /// (which is reserved for SELECT restore requests).
    pub async fn restore_object(
        &self,
        bucket_name: &str,
        object_key: &str,
        version_id: Option<&str>,
        days: i32,
        tier: Option<RestoreTier>,
    ) -> Result<RestoreObjectResult> {
        info!(
            "Requesting the restore of s3://{}/{} for {} days (tier {:?})",
            bucket_name, object_key, days, tier
        );

        if days < 1 {
            return Err(anyhow::anyhow!(
                "Invalid restore days {days}: the restored copy must stay available for at least 1 day"
            ));
        }

        let tier = tier.unwrap_or_else(RestoreTier::default_tier);

        let glacier_job_parameters = aws_sdk_s3::types::GlacierJobParameters::builder()
            .tier(tier.to_sdk())
            .build()
            .context("Failed to build GlacierJobParameters for restore request")?;

        let restore_request = aws_sdk_s3::types::RestoreRequest::builder()
            .days(days)
            .glacier_job_parameters(glacier_job_parameters)
            .build();

        let mut request = self
            .client
            .restore_object()
            .bucket(bucket_name)
            .key(object_key)
            .restore_request(restore_request);

        if let Some(version_id) = version_id {
            request = request.version_id(version_id);
        }

        let response = request.send().await.context(format!(
            "Failed to request the restore of s3://{bucket_name}/{object_key}"
        ))?;

        // The answer carries no version of its own: what was restored is
        // the version the request addressed, or the latest one.
        let _ = response;
        let result = RestoreObjectResult {
            bucket: bucket_name.to_string(),
            key: object_key.to_string(),
            version_id: version_id.map(|version| version.to_string()),
            days,
            tier,
        };
        debug!("Restore requested: {:?}", result);

        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tier_sdk_round_trip_serialization_and_default() {
        for tier in [
            RestoreTier::Expedited,
            RestoreTier::Standard,
            RestoreTier::Bulk,
        ] {
            let sdk = tier.to_sdk();
            assert_eq!(RestoreTier::from_sdk(&sdk).unwrap(), tier);
        }

        // A tier this tool does not know is reported, not guessed at.
        let unknown = aws_sdk_s3::types::Tier::from("Instant");
        let error = RestoreTier::from_sdk(&unknown).unwrap_err();
        assert!(
            error.to_string().contains("the restore tier 'Instant'"),
            "{error}"
        );

        assert_eq!(
            serde_json::to_string(&RestoreTier::Expedited).unwrap(),
            r#""Expedited""#
        );
        let parsed: RestoreTier = serde_json::from_str(r#""Bulk""#).unwrap();
        assert_eq!(parsed, RestoreTier::Bulk);
        assert!(serde_json::from_str::<RestoreTier>(r#""Overnight""#).is_err());

        assert_eq!(RestoreTier::Bulk.as_str(), "Bulk");
        assert_eq!(RestoreTier::default_tier(), RestoreTier::Standard);
    }

    #[test]
    fn test_restore_result_serialization() {
        let result = RestoreObjectResult {
            bucket: "archive".to_string(),
            key: "tape/2025.bak".to_string(),
            version_id: Some("v1".to_string()),
            days: 7,
            tier: RestoreTier::Bulk,
        };
        let json = serde_json::to_string(&result).unwrap();
        assert!(
            json.contains(r#""days":7"#) && json.contains(r#""tier":"Bulk""#),
            "{json}"
        );
        let deserialized: RestoreObjectResult = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.version_id, Some("v1".to_string()));
    }
}

/// The restore requests against an endpoint that answers the way the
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
    async fn test_restore_addresses_the_object_with_the_request_document() {
        let endpoint = FakeS3::start(|_| OK);
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let restored = client
            .restore_object(
                "archive",
                "tape/2025.bak",
                Some("v1"),
                7,
                Some(RestoreTier::Bulk),
            )
            .await
            .unwrap();
        assert_eq!(restored.days, 7);
        assert_eq!(restored.tier, RestoreTier::Bulk);
        assert_eq!(restored.version_id.as_deref(), Some("v1"));

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 1);
        let request = &requests[0];
        assert_eq!(request.method, "POST");
        assert_eq!(request.bucket, "archive");
        assert_eq!(request.key, "tape/2025.bak");
        assert_eq!(request.query("versionId"), Some("v1"));
        assert!(request.has("restore"));
        let body = request.body_text();
        assert!(
            body.starts_with("<RestoreRequest xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\">"),
            "{body}"
        );
        assert!(body.contains("<Days>7</Days>"), "{body}");
        assert!(
            body.contains("<GlacierJobParameters><Tier>Bulk</Tier></GlacierJobParameters>"),
            "{body}"
        );

        // The tier defaults to Standard when the caller leaves it out, and
        // retention windows longer than 30 days are accepted.
        client
            .restore_object("archive", "tape/2026.bak", None, 90, None)
            .await
            .unwrap();
        let requests = endpoint.requests();
        assert_eq!(requests.len(), 2);
        assert!(!requests[1].has("versionId"));
        assert!(requests[1].body_text().contains("<Days>90</Days>"));
        assert!(
            requests[1]
                .body_text()
                .contains("<GlacierJobParameters><Tier>Standard</Tier></GlacierJobParameters>")
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_restore_refuses_illegal_days_before_sending() {
        let endpoint = FakeS3::start(|_| OK);
        let client = S3Client::for_endpoint(endpoint.endpoint());

        for days in [0, -1, -30] {
            let error = shown(
                client
                    .restore_object("archive", "tape.bak", None, days, None)
                    .await
                    .unwrap_err(),
            );
            assert!(
                error.starts_with(&format!("Invalid restore days {days}:")),
                "{error}"
            );
        }

        // Nothing was sent: the validation runs locally.
        assert!(endpoint.requests().is_empty());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_restore_keeps_failures() {
        let endpoint =
            FakeS3::start(
                |request| match (request.method.as_str(), request.bucket.as_str()) {
                    // A restore is already running for the archive copy.
                    (_, "inflight") => Answer::error(
                        409,
                        "RestoreAlreadyInProgress",
                        "Object restore is already in progress.",
                    ),
                    // The object is not archived at all.
                    (_, "hot") => Answer::error(
                        403,
                        "InvalidObjectState",
                        "The operation is not valid for the object's storage class",
                    ),
                    // A missing object: an error, not a restore.
                    (_, "absent") => {
                        Answer::error(404, "NoSuchKey", "The specified key does not exist.")
                    }
                    _ => OK,
                },
            );
        let client = S3Client::for_endpoint(endpoint.endpoint());

        for (bucket, code) in [
            ("inflight", "RestoreAlreadyInProgress"),
            ("hot", "InvalidObjectState"),
            ("absent", "NoSuchKey"),
        ] {
            let error = shown(
                client
                    .restore_object(bucket, "tape.bak", None, 3, None)
                    .await
                    .unwrap_err(),
            );
            assert!(
                error.starts_with(&format!(
                    "Failed to request the restore of s3://{bucket}/tape.bak"
                )),
                "{error}"
            );
            assert!(error.contains(code), "{error}");
        }
    }
}
