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

mod abort_multipart;
mod accelerate;
mod acl;
mod bucket_admin;
mod bucket_probe;
mod complete_multipart;
mod copy_object;
mod copy_source;
mod cors;
mod create_bucket;
mod delete_bucket;
mod delete_object;
mod delete_objects;
mod detect_file_type;
mod download_object;
pub(crate) use download_object::{remove_staged_path, stage_download, stage_download_no_symlink};
mod encryption;
#[cfg(test)]
pub(crate) mod fake_s3;
mod get_object;
pub(crate) use get_object::{GetChecksumReceipt, InlineObjectContent};
mod get_object_torrent;
mod head_object;
mod health_check;
mod initiate_multipart;
mod lifecycle;
mod list_buckets;
mod list_objects;
mod list_objects_v1;
mod list_parts;
mod logging;
mod multipart_uploads;
mod notification;
mod object_attributes;
mod object_lock;
mod ownership_controls;
mod presigned_post;
mod presigned_url;
mod public_access_block;
mod replication;
mod restore_object;
mod select_object_content;
mod sts;
mod tagging;
mod types;
mod upload_content;
mod upload_file;
mod upload_options;
use upload_options::{validate_sse_customer_pair, validate_sse_pair};
mod upload_part;
mod versioning;
mod website;

/// The RustFS metadata-listing extension: raw listing queries and the
/// parser for the extension elements the typed SDK drops. The server layer
/// drives it directly; nothing here is re-exported as a public type.
pub(crate) mod metadata_listing;

// Re-export the operation-specific types so external paths
// (`rustfs_mcp::s3_client::*`) stay stable across the split.
pub use accelerate::*;
pub use acl::*;
pub use bucket_admin::*;
pub use complete_multipart::*;
pub use copy_object::*;
pub use cors::*;
pub use delete_objects::*;
pub use encryption::*;
pub use head_object::*;
pub use initiate_multipart::*;
pub use lifecycle::*;
pub use list_buckets::{BucketListPage, ListBucketsOptions};
pub use list_parts::*;
pub use logging::*;
pub(crate) use multipart_uploads::PartCopySourceConditions;
pub use multipart_uploads::*;
pub use notification::*;
pub use object_attributes::{Checksum, ObjectAttributesInfo, ObjectPart};
pub use object_lock::*;
pub use ownership_controls::*;
pub use presigned_post::*;
pub use presigned_url::*;
pub use public_access_block::*;
pub use replication::*;
pub use restore_object::*;
pub use select_object_content::*;
pub use sts::*;
pub use tagging::*;
pub use types::*;
pub use upload_content::*;
pub use upload_part::*;
pub use versioning::*;
pub use website::*;

use anyhow::Result;
use aws_sdk_s3::config::timeout::TimeoutConfig;
use aws_sdk_s3::config::{Credentials, Region};
use aws_sdk_s3::{Client, Config as S3Config};
use aws_smithy_http_client::Builder as SmithyHttpClientBuilder;
use std::time::Duration;
use tracing::{debug, info};

use crate::config::{Config, redact_endpoint_url};

/// Default TCP/TLS connect timeout for S3 and STS operations.
pub(super) const S3_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Default response header / idle socket read timeout for S3 and STS operations.
pub(super) const S3_READ_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Debug, Clone)]
pub struct S3Client {
    client: Client,
    multipart_sse_endpoint_allowed: bool,
    /// Whether the requests travel as path-style `/{bucket}/{key}` targets:
    /// RustFS admits its Object Lambda reads only on those, so a virtual
    /// hosted read would answer the plain object where a transform was
    /// asked for.
    path_style: bool,
}

impl S3Client {
    /// Create an S3 client from validated [`Config`].
    pub async fn new(config: &Config) -> Result<Self> {
        info!("Initializing S3 client from configuration");
        config.validate()?;

        let access_key = config.access_key_id();
        let secret_key = config.secret_access_key();

        debug!("Using AWS region: {}", config.region);
        if let Some(ref endpoint) = config.endpoint_url {
            debug!("Using custom endpoint: {}", redact_endpoint_url(endpoint));
        }

        let session_token = config.normalized_session_token().map(str::to_string);
        let credentials = Credentials::new(
            access_key,
            secret_key,
            session_token,
            None,
            "rustfs-mcp-server",
        );

        let timeout_config = TimeoutConfig::builder()
            .connect_timeout(S3_CONNECT_TIMEOUT)
            .read_timeout(S3_READ_TIMEOUT)
            .build();

        let mut config_builder = S3Config::builder()
            .credentials_provider(credentials)
            .region(Region::new(config.region.clone()))
            .timeout_config(timeout_config)
            .behavior_version(aws_sdk_s3::config::BehaviorVersion::latest());

        if is_plain_http_endpoint(config.endpoint_url.as_deref()) {
            config_builder =
                config_builder.http_client(SmithyHttpClientBuilder::new().build_http());
        }

        // Set force path style if custom endpoint or explicitly requested
        let should_force_path_style = config.endpoint_url.is_some() || config.force_path_style;
        if should_force_path_style {
            config_builder = config_builder.force_path_style(true);
        }

        if let Some(endpoint) = &config.endpoint_url {
            config_builder = config_builder.endpoint_url(endpoint);
        }

        let s3_config = config_builder.build();
        let client = Client::from_conf(s3_config);

        info!("S3 client initialized successfully");

        Ok(Self {
            client,
            multipart_sse_endpoint_allowed: https_or_loopback_endpoint_allowed(
                config.endpoint_url.as_deref(),
            ),
            path_style: should_force_path_style,
        })
    }

    fn ensure_multipart_sse_transport(&self) -> Result<()> {
        anyhow::ensure!(
            self.multipart_sse_endpoint_allowed,
            "SSE-C multipart requests require an HTTPS endpoint or a loopback IP for local HTTP"
        );
        Ok(())
    }

    pub(super) fn ensure_sse_c_transport(&self) -> Result<()> {
        anyhow::ensure!(
            self.multipart_sse_endpoint_allowed,
            "SSE-C requests require an HTTPS endpoint or a loopback IP for local HTTP"
        );
        Ok(())
    }

    pub(super) fn ensure_presigned_url_transport(&self) -> Result<()> {
        anyhow::ensure!(
            self.multipart_sse_endpoint_allowed,
            "Presigned URLs require an HTTPS endpoint or a loopback IP for local HTTP"
        );
        Ok(())
    }
}

/// Whether `endpoint` uses plain `http://` (case-insensitive scheme).
pub(super) fn is_plain_http_endpoint(endpoint: Option<&str>) -> bool {
    endpoint.is_some_and(|endpoint| {
        endpoint
            .get(..7)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("http://"))
    })
}

/// Whether the endpoint speaks a transport this client trusts with a
/// credential-bearing body: HTTPS always, or plain HTTP only on a loopback
/// address for local setups. The SSE-C requests, presigned credentials, and
/// STS requests share the rule — all carry secrets an observer could replay.
pub(super) fn https_or_loopback_endpoint_allowed(endpoint: Option<&str>) -> bool {
    endpoint.is_none_or(|endpoint| {
        endpoint
            .parse::<http::Uri>()
            .is_ok_and(|uri| https_or_loopback_uri_allowed(&uri))
    })
}

pub(crate) fn https_or_loopback_uri_allowed(uri: &http::Uri) -> bool {
    match (uri.scheme_str(), uri.host()) {
        (Some(scheme), Some(_)) if scheme.eq_ignore_ascii_case("https") => true,
        (Some(scheme), Some(host)) if scheme.eq_ignore_ascii_case("http") => host
            .trim_start_matches('[')
            .trim_end_matches(']')
            .parse::<std::net::IpAddr>()
            .is_ok_and(|address| address.is_loopback()),
        _ => false,
    }
}

/// Reject a part number outside the 1-10000 range S3 numbers parts in:
/// the tools that name a part — its upload, its copy, its metadata — all
/// share it.
pub(super) fn ensure_part_number(part_number: i32) -> Result<()> {
    if !(1..=10000).contains(&part_number) {
        anyhow::bail!("part_number must be between 1 and 10000, got {part_number}");
    }
    Ok(())
}

/// The error that replaces a failed conditional read's own error when the
/// answer says which condition failed: `304` means "not modified" (the read
/// asked for a change and found none), `412` that a precondition did not
/// hold. Neither answer carries a body, so the SDK reports a bare unhandled
/// error; this names the outcome instead. Every other failure returns
/// `None` and keeps its error.
///
/// `resource` names what was read, e.g. `s3://bucket/key`.
pub(super) fn conditional_read_failure<E>(
    error: &aws_sdk_s3::error::SdkError<E>,
    resource: &str,
) -> Option<anyhow::Error> {
    let status = match error {
        aws_sdk_s3::error::SdkError::ServiceError(context) => Some(context.raw().status().as_u16()),
        aws_sdk_s3::error::SdkError::ResponseError(context) => {
            Some(context.raw().status().as_u16())
        }
        _ => None,
    };
    match status {
        Some(304) => Some(anyhow::anyhow!(
            "The object is not modified: the conditional read matched (if_none_match or \
             if_modified_since), so there is nothing new to report for {resource}"
        )),
        Some(412) => Some(anyhow::anyhow!(
            "Precondition failed: a conditional read did not hold (if_match or \
             if_unmodified_since) for {resource}"
        )),
        _ => None,
    }
}

#[cfg(test)]
impl S3Client {
    /// A client for the in-process endpoint of [`fake_s3`]: path-style,
    /// without retries, so that a scripted 5xx answer comes back at once
    /// instead of after the retry backoff.
    pub(crate) fn for_endpoint(endpoint: &str) -> Self {
        let config = S3Config::builder()
            .credentials_provider(Credentials::new("key", "secret", None, None, "test"))
            .region(Region::new("us-east-1"))
            .behavior_version(aws_sdk_s3::config::BehaviorVersion::latest())
            .endpoint_url(endpoint)
            .force_path_style(true)
            .http_client(SmithyHttpClientBuilder::new().build_http())
            .retry_config(aws_sdk_s3::config::retry::RetryConfig::disabled())
            .build();

        Self {
            client: Client::from_conf(config),
            multipart_sse_endpoint_allowed: https_or_loopback_endpoint_allowed(Some(endpoint)),
            path_style: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::s3_client::fake_s3::{Answer, FakeS3, OK};

    #[test]
    fn multipart_sse_requires_tls_for_custom_non_loopback_endpoints() {
        assert!(https_or_loopback_endpoint_allowed(None));
        for endpoint in [
            "https://storage.example:9000/s3",
            "http://127.0.0.1:9000",
            "http://[::1]:9000",
        ] {
            assert!(
                https_or_loopback_endpoint_allowed(Some(endpoint)),
                "{endpoint}"
            );
        }
        for endpoint in [
            "http://storage.example",
            "http://192.0.2.1:9000",
            "http://127.0.0.1.example",
            "http://localhost:9000",
            "storage.example",
        ] {
            assert!(
                !https_or_loopback_endpoint_allowed(Some(endpoint)),
                "{endpoint}"
            );
        }
    }

    #[tokio::test]
    async fn multipart_sse_refuses_insecure_transport_before_any_request() {
        let backend = FakeS3::start(|_| Answer::ok("<ListPartsResult/>"));
        let mut client = S3Client::for_endpoint(backend.endpoint());
        client.multipart_sse_endpoint_allowed = false;
        let key = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
        let sse = (Some("AES256"), Some(key));
        let errors = [
            client
                .initiate_multipart_upload(
                    "bucket",
                    "key",
                    UploadFileOptions {
                        sse_customer_algorithm: Some("AES256".into()),
                        sse_customer_key: Some(key.into()),
                        ..Default::default()
                    },
                )
                .await
                .unwrap_err(),
            client
                .upload_part_with_sse(
                    "unused",
                    "bucket",
                    "key",
                    "id",
                    1,
                    UploadPartOptions::default(),
                    sse,
                )
                .await
                .unwrap_err(),
            client
                .upload_part_copy_with_encryption(
                    "bucket", "key", "id", 1, "bucket", "source", None, None, None, None, sse,
                )
                .await
                .unwrap_err(),
            client
                .upload_part_copy_with_source_encryption(
                    "bucket", "key", "id", 1, "bucket", "source", None, None, sse.0, sse.1,
                )
                .await
                .unwrap_err(),
            client
                .list_parts_with_sse("bucket", "key", "id", sse)
                .await
                .unwrap_err(),
            client
                .complete_multipart_upload_with_sse(
                    "bucket",
                    "key",
                    "id",
                    vec![(1, "etag".into(), None)],
                    sse,
                )
                .await
                .unwrap_err(),
        ];
        for error in errors {
            let message = error.to_string();
            assert!(message.contains("require an HTTPS endpoint"), "{message}");
            assert!(!message.contains(key));
        }
        assert!(backend.requests().is_empty());
        assert!(
            client
                .list_parts("bucket", "key", "id")
                .await
                .unwrap()
                .is_empty()
        );
        assert_eq!(backend.requests().len(), 1);
    }

    #[test]
    fn multipart_sse_does_not_render_the_key_during_validation_or_debugging() {
        const KEY: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
        const DIGEST: &str = "cLyPS3KoaSFGi/joRB3OUQ==";
        let options = UploadFileOptions {
            content_type: Some("application/octet-stream".into()),
            sse_customer_algorithm: Some("AES256".into()),
            sse_customer_key: Some(KEY.into()),
            sse_customer_key_md5: Some(DIGEST.into()),
            ..Default::default()
        };
        let debug = format!("{options:?}");
        assert!(debug.contains("application/octet-stream"));
        assert!(!debug.contains(KEY) && !debug.contains(DIGEST));
        for prefix in ["sse_customer", "copy_source_sse_customer"] {
            let Err(error) = validate_sse_pair(prefix, Some(KEY), None) else {
                panic!("a half pair was accepted");
            };
            let message = error.to_string();
            assert!(message.contains(prefix));
            assert!(!message.contains(KEY));
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_fake_endpoint_round_trip() {
        // The scripted answers reach the client as parsed S3 results, and
        // the endpoint sees the requests the client makes.
        let endpoint = FakeS3::start(|request| {
            if request.method == "HEAD" && request.bucket == "missing" {
                Answer::error(404, "NoSuchBucket", "The specified bucket does not exist")
            } else {
                OK
            }
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        assert!(client.bucket_is_reachable("locked").await);
        assert!(!client.bucket_is_reachable("missing").await);

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].method, "HEAD");
        assert_eq!(requests[0].bucket, "locked");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_session_token_sent_as_security_token_header() {
        let endpoint = FakeS3::start(|_| OK);

        let config_with_token = Config {
            access_key_id: Some("ASIAEXAMPLE".to_string()),
            secret_access_key: Some("secret".to_string()),
            session_token: Some("sts-session-token-123".to_string()),
            endpoint_url: Some(endpoint.endpoint().to_string()),
            force_path_style: true,
            ..Config::default()
        };
        let client_with_token = S3Client::new(&config_with_token).await.unwrap();
        assert!(client_with_token.bucket_is_reachable("prod").await);

        let config_blank_token = Config {
            access_key_id: Some("AKIAEXAMPLE".to_string()),
            secret_access_key: Some("secret".to_string()),
            session_token: Some("   ".to_string()),
            endpoint_url: Some(endpoint.endpoint().to_string()),
            force_path_style: true,
            ..Config::default()
        };
        let client_blank_token = S3Client::new(&config_blank_token).await.unwrap();
        assert!(client_blank_token.bucket_is_reachable("prod").await);

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 2);
        assert_eq!(
            requests[0].header("x-amz-security-token"),
            Some("sts-session-token-123")
        );
        assert_eq!(requests[1].header("x-amz-security-token"), None);
    }

    #[tokio::test]
    #[ignore] // Requires AWS credentials
    async fn test_s3_client_creation() {
        let config = Config {
            access_key_id: Some("test_key".to_string()),
            secret_access_key: Some("test_secret".to_string()),
            region: "us-east-1".to_string(),
            ..Config::default()
        };

        let result = S3Client::new(&config).await;
        assert!(result.is_ok());
    }
}
