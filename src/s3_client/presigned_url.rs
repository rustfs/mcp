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

/// HTTP method a presigned URL grants.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub enum PresignMethod {
    /// Presigned URL for downloading the object (HTTP GET).
    #[serde(rename = "get")]
    Get,
    /// Presigned URL for uploading the object (HTTP PUT).
    #[serde(rename = "put")]
    Put,
}

/// Result payload for presigned URL generation.
#[derive(Clone, Serialize, Deserialize)]
pub struct PresignedUrlResult {
    pub url: String,
    pub method: String,
    pub bucket: String,
    pub key: String,
    pub expires_in_secs: u64,
}

impl std::fmt::Debug for PresignedUrlResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PresignedUrlResult")
            .field("url", &"[redacted]")
            .field("method", &self.method)
            .field("bucket", &self.bucket)
            .field("key", &self.key)
            .field("expires_in_secs", &self.expires_in_secs)
            .finish()
    }
}

impl S3Client {
    /// Generate a presigned URL for downloading or uploading an object.
    ///
    /// The URL embeds SigV4 authentication in its query string, so the
    /// caller can perform the operation without credentials until it expires.
    #[allow(clippy::too_many_arguments)]
    pub async fn presigned_url(
        &self,
        bucket_name: &str,
        object_key: &str,
        method: PresignMethod,
        expires_in_secs: u64,
        version_id: Option<&str>,
        content_type: Option<&str>,
        response_content_type: Option<&str>,
        response_content_disposition: Option<&str>,
    ) -> Result<PresignedUrlResult> {
        info!(
            "Generating presigned {:?} URL for s3://{}/{} (expires in {}s)",
            method, bucket_name, object_key, expires_in_secs
        );

        self.ensure_presigned_url_transport()?;

        if !(1..=604800).contains(&expires_in_secs) {
            anyhow::bail!(
                "expires_in_secs must be between 1 and 604800 seconds (7 days), got {expires_in_secs}"
            );
        }

        match method {
            PresignMethod::Get => {
                if content_type.is_some() {
                    anyhow::bail!(
                        "content_type applies only to PUT presigned URLs; use response_content_type to override the Content-Type of a GET download"
                    );
                }
            }
            PresignMethod::Put => {
                if version_id.is_some()
                    || response_content_type.is_some()
                    || response_content_disposition.is_some()
                {
                    anyhow::bail!(
                        "version_id, response_content_type, and response_content_disposition apply only to GET presigned URLs"
                    );
                }
            }
        }

        let presigning_config = aws_sdk_s3::presigning::PresigningConfig::builder()
            .expires_in(std::time::Duration::from_secs(expires_in_secs))
            .build()
            .context("Failed to build presigning config")?;

        let presigned = match method {
            PresignMethod::Get => {
                let mut request = self.client.get_object().bucket(bucket_name).key(object_key);
                if let Some(version_id) = version_id {
                    request = request.version_id(version_id);
                }
                if let Some(content_type) = response_content_type {
                    request = request.response_content_type(content_type);
                }
                if let Some(disposition) = response_content_disposition {
                    request = request.response_content_disposition(disposition);
                }
                request.presigned(presigning_config).await.context(format!(
                    "Failed to generate presigned URL for s3://{bucket_name}/{object_key}"
                ))?
            }
            PresignMethod::Put => {
                let mut request = self.client.put_object().bucket(bucket_name).key(object_key);
                if let Some(content_type) = content_type {
                    // Signing the type binds the URL to uploads that send
                    // exactly it.
                    request = request.content_type(content_type);
                }
                request.presigned(presigning_config).await.context(format!(
                    "Failed to generate presigned URL for s3://{bucket_name}/{object_key}"
                ))?
            }
        };

        let method_label = match method {
            PresignMethod::Get => "GET",
            PresignMethod::Put => "PUT",
        };

        // Never log the URL itself: it embeds SigV4 credentials in its query string.
        debug!(
            "Presigned {} URL generated for s3://{}/{}",
            method_label, bucket_name, object_key
        );

        Ok(PresignedUrlResult {
            url: presigned.uri().to_string(),
            method: method_label.to_string(),
            bucket: bucket_name.to_string(),
            key: object_key.to_string(),
            expires_in_secs,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_presign_method_serialization() {
        let json = serde_json::to_string(&PresignMethod::Put).unwrap();
        assert_eq!(json, r#""put""#);

        let deserialized: PresignMethod = serde_json::from_str(r#""get""#).unwrap();
        assert_eq!(deserialized, PresignMethod::Get);
    }

    #[test]
    fn test_presigned_url_result_serialization() {
        let result = PresignedUrlResult {
            url: "https://example.com/bucket/key?X-Amz-Signature=abc".to_string(),
            method: "GET".to_string(),
            bucket: "test-bucket".to_string(),
            key: "docs/a.txt".to_string(),
            expires_in_secs: 3600,
        };

        let json = serde_json::to_string(&result).unwrap();
        let deserialized: PresignedUrlResult = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.method, "GET");
        assert_eq!(deserialized.expires_in_secs, 3600);
        assert!(deserialized.url.contains("X-Amz-Signature"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_presigned_url_rejects_method_mismatched_options_and_signs_valid_ones() {
        let client = S3Client::for_endpoint("http://127.0.0.1:9000");

        // GET rejects content_type.
        let err = client
            .presigned_url(
                "bucket",
                "file.bin",
                PresignMethod::Get,
                300,
                None,
                Some("application/pdf"),
                None,
                None,
            )
            .await
            .unwrap_err();
        assert!(err.to_string().contains("PUT presigned URLs"), "{err}");

        // PUT rejects GET-only options.
        for (version, rct, rcd) in [
            (Some("v1"), None, None),
            (None, Some("text/plain"), None),
            (None, None, Some("attachment; filename=a.txt")),
        ] {
            let err = client
                .presigned_url(
                    "bucket",
                    "file.bin",
                    PresignMethod::Put,
                    300,
                    version,
                    None,
                    rct,
                    rcd,
                )
                .await
                .unwrap_err();
            assert!(err.to_string().contains("GET presigned URLs"), "{err}");
        }

        // Valid GET options land in the signed query string.
        let get = client
            .presigned_url(
                "bucket",
                "file.bin",
                PresignMethod::Get,
                300,
                Some("v2"),
                None,
                Some("application/pdf"),
                Some("attachment; filename=report.pdf"),
            )
            .await
            .unwrap();
        assert!(get.url.contains("versionId=v2"), "{}", get.url);
        assert!(get.url.contains("response-content-type="), "{}", get.url);
        assert!(
            get.url.contains("response-content-disposition="),
            "{}",
            get.url
        );

        // Valid PUT with content_type signs the content-type header.
        let put = client
            .presigned_url(
                "bucket",
                "file.bin",
                PresignMethod::Put,
                300,
                None,
                Some("application/json"),
                None,
                None,
            )
            .await
            .unwrap();
        assert!(put.url.contains("content-type"), "{}", put.url);
    }

    #[tokio::test]
    async fn test_presigned_url_rejects_non_loopback_http_and_redacts_debug() {
        let insecure = S3Client::for_endpoint("http://storage.example.com:9000");
        let err = insecure
            .presigned_url(
                "bucket",
                "doc.txt",
                PresignMethod::Get,
                60,
                None,
                None,
                None,
                None,
            )
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("HTTPS endpoint or a loopback IP"), "{err}");

        let result = PresignedUrlResult {
            url: "https://example.com/b/k?X-Amz-Signature=deadbeef".to_string(),
            method: "GET".to_string(),
            bucket: "b".to_string(),
            key: "k".to_string(),
            expires_in_secs: 60,
        };
        let debug = format!("{result:?}");
        assert!(!debug.contains("deadbeef"), "{debug}");
        assert!(debug.contains("[redacted]"), "{debug}");
    }
}
