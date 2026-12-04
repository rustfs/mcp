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
use tracing::{debug, info};

use super::S3Client;
use super::types::{DetectedFileType, GetObjectOptions, GetObjectResult};

impl S3Client {
    /// Fetch object content and metadata from S3.
    pub async fn get_object(
        &self,
        bucket_name: &str,
        object_key: &str,
        options: GetObjectOptions,
    ) -> Result<GetObjectResult> {
        info!("Getting object: s3://{}/{}", bucket_name, object_key);

        // An SSE-C read only travels as the pair — `AES256` with the key it
        // was written under — and the pair is validated before anything is
        // sent, so a half-specified pair or a misspelled algorithm fails
        // locally instead of leaving as an unencrypted GET.
        let sse_key_md5 = super::validate_sse_customer_pair(
            options.sse_customer_algorithm.as_deref(),
            options.sse_customer_key.as_deref(),
        )?
        .or(options.sse_customer_key_md5);

        let mut request = self.client.get_object().bucket(bucket_name).key(object_key);

        if let Some(version_id) = &options.version_id {
            request = request.version_id(version_id);
        }

        if let Some(range) = &options.range {
            request = request.range(range);
        }

        if let Some(if_match) = &options.if_match {
            request = request.if_match(if_match);
        }

        if let Some(if_none_match) = &options.if_none_match {
            request = request.if_none_match(if_none_match);
        }

        if let Some(if_modified_since) = &options.if_modified_since {
            request = request.if_modified_since(
                aws_sdk_s3::primitives::DateTime::from_str(
                    if_modified_since,
                    aws_sdk_s3::primitives::DateTimeFormat::DateTime,
                )
                .context("Failed to parse if_modified_since date")?,
            );
        }

        if let Some(if_unmodified_since) = &options.if_unmodified_since {
            request = request.if_unmodified_since(
                aws_sdk_s3::primitives::DateTime::from_str(
                    if_unmodified_since,
                    aws_sdk_s3::primitives::DateTimeFormat::DateTime,
                )
                .context("Failed to parse if_unmodified_since date")?,
            );
        }

        // The response-header overrides change what this read answers with,
        // without touching the object itself.
        if let Some(value) = &options.response_content_type {
            request = request.response_content_type(value);
        }
        if let Some(value) = &options.response_content_language {
            request = request.response_content_language(value);
        }
        if let Some(value) = &options.response_expires {
            // The SDK types this override as a timestamp; both documented
            // spellings parse (ISO 8601 or an HTTP date).
            request = request.response_expires(
                super::upload_options::parse_amz_date(value)
                    .context("Failed to parse response_expires date")?,
            );
        }
        if let Some(value) = &options.response_cache_control {
            request = request.response_cache_control(value);
        }
        if let Some(value) = &options.response_content_disposition {
            request = request.response_content_disposition(value);
        }
        if let Some(value) = &options.response_content_encoding {
            request = request.response_content_encoding(value);
        }
        if options.checksum_mode {
            request = request.checksum_mode(aws_sdk_s3::types::ChecksumMode::Enabled);
        }

        // An SSE-C-encrypted object only answers reads that carry the key
        // it was written with.
        if let Some(key) = &options.sse_customer_key {
            request = request
                .sse_customer_algorithm(
                    options
                        .sse_customer_algorithm
                        .as_deref()
                        .unwrap_or("AES256"),
                )
                .sse_customer_key(key);
            if let Some(key_md5) = &sse_key_md5 {
                request = request.sse_customer_key_md5(key_md5);
            }
        }

        debug!("Executing S3 get_object request");
        let response = request.send().await.context(format!(
            "Failed to get object from s3://{bucket_name}/{object_key}"
        ))?;

        let content_type = response
            .content_type()
            .unwrap_or("application/octet-stream")
            .to_string();
        let content_length = response.content_length().unwrap_or(0) as u64;
        let last_modified = response.last_modified().map(|dt| {
            dt.fmt(aws_sdk_s3::primitives::DateTimeFormat::DateTime)
                .unwrap()
        });
        let etag = response.e_tag().map(|e| e.to_string());
        let version_id = response.version_id().map(|v| v.to_string());

        let max_size = options.max_content_size.unwrap_or(10 * 1024 * 1024);
        let mut content = Vec::new();
        let mut byte_stream = response.body;
        let mut total_read = 0;

        while let Some(bytes_result) = byte_stream
            .try_next()
            .await
            .context("Failed to read object content")?
        {
            if total_read + bytes_result.len() > max_size {
                anyhow::bail!("Object size exceeds maximum allowed size of {max_size} bytes");
            }
            content.extend_from_slice(&bytes_result);
            total_read += bytes_result.len();
        }

        debug!("Read {} bytes from object", content.len());

        let detected_type = Self::detect_file_type(Some(&content_type), &content);
        debug!("Detected file type: {detected_type:?}");

        let text_content = match &detected_type {
            DetectedFileType::Text => match std::str::from_utf8(&content) {
                Ok(text) => Some(text.to_string()),
                Err(_) => {
                    debug!("Failed to decode content as UTF-8, treating as binary");
                    None
                }
            },
            _ => None,
        };

        let result = GetObjectResult {
            bucket: bucket_name.to_string(),
            key: object_key.to_string(),
            content_type,
            content_length,
            last_modified,
            etag,
            version_id,
            detected_type,
            content: Some(content),
            text_content,
        };

        info!(
            "Object retrieved successfully: {} bytes from s3://{}/{}",
            result.content_length, bucket_name, object_key
        );

        Ok(result)
    }
}

/// The response-header overrides and the checksum mode travel on the wire
/// the way S3 spells them.
#[cfg(test)]
mod override_tests {
    use super::*;
    use crate::s3_client::fake_s3::{Answer, FakeS3};

    #[tokio::test(flavor = "multi_thread")]
    async fn test_response_overrides_and_checksum_mode_travel_as_query_and_header() {
        let endpoint = FakeS3::start(|_| Answer::ok("hello"));
        let client = S3Client::for_endpoint(endpoint.endpoint());

        client
            .get_object(
                "bucket",
                "doc.txt",
                GetObjectOptions {
                    response_content_type: Some("application/x-probe".to_string()),
                    response_content_disposition: Some("attachment; filename=x".to_string()),
                    response_expires: Some("Sat, 01 Jan 2030 00:00:00 GMT".to_string()),
                    checksum_mode: true,
                    ..GetObjectOptions::default()
                },
            )
            .await
            .unwrap();

        let request = &endpoint.requests()[0];
        assert_eq!(
            request.query("response-content-type"),
            Some("application/x-probe")
        );
        assert_eq!(
            request.query("response-content-disposition"),
            Some("attachment; filename=x")
        );
        assert!(
            request.query("response-expires").is_some(),
            "the expires override reaches the query string"
        );
        assert_eq!(request.header("x-amz-checksum-mode"), Some("ENABLED"));
    }
}

/// SSE-C reads travel as the validated pair, or they do not travel at all.
#[cfg(test)]
mod sse_c_tests {
    use super::*;
    use crate::s3_client::fake_s3::{Answer, FakeS3};

    /// The base64-encoded 32-byte key `01234567890123456789012345678901`.
    const SSE_KEY: &str = "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MEA=";
    /// Its MD5, base64-encoded.
    const SSE_KEY_MD5: &str = "V3TvT/tj7W6+pjtmO2Hfkw==";

    #[tokio::test(flavor = "multi_thread")]
    async fn test_sse_c_pair_travels_as_headers_with_locally_computed_md5() {
        let endpoint = FakeS3::start(|_| Answer::ok("hello"));
        let client = S3Client::for_endpoint(endpoint.endpoint());

        client
            .get_object(
                "bucket",
                "doc.txt",
                GetObjectOptions {
                    sse_customer_algorithm: Some("AES256".to_string()),
                    sse_customer_key: Some(SSE_KEY.to_string()),
                    ..GetObjectOptions::default()
                },
            )
            .await
            .unwrap();

        let request = &endpoint.requests()[0];
        assert_eq!(
            request.header("x-amz-server-side-encryption-customer-algorithm"),
            Some("AES256")
        );
        assert_eq!(
            request.header("x-amz-server-side-encryption-customer-key"),
            Some(SSE_KEY)
        );
        assert_eq!(
            request.header("x-amz-server-side-encryption-customer-key-md5"),
            Some(SSE_KEY_MD5)
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_half_specified_and_misspelled_sse_c_reads_fail_before_sending() {
        let endpoint = FakeS3::start(|_| Answer::ok("hello"));
        let client = S3Client::for_endpoint(endpoint.endpoint());

        async fn refuse(
            label: &str,
            client: &S3Client,
            endpoint: &FakeS3,
            options: GetObjectOptions,
        ) -> String {
            let error = client
                .get_object("bucket", "doc.txt", options)
                .await
                .expect_err(label)
                .to_string();
            assert_eq!(
                endpoint.requests().len(),
                0,
                "{label}: nothing may reach the endpoint"
            );
            error
        }

        let error = refuse(
            "key without algorithm",
            &client,
            &endpoint,
            GetObjectOptions {
                sse_customer_key: Some(SSE_KEY.to_string()),
                ..GetObjectOptions::default()
            },
        )
        .await;
        assert!(error.contains("go together"), "{error}");

        let error = refuse(
            "algorithm without key",
            &client,
            &endpoint,
            GetObjectOptions {
                sse_customer_algorithm: Some("AES256".to_string()),
                ..GetObjectOptions::default()
            },
        )
        .await;
        assert!(error.contains("go together"), "{error}");

        let error = refuse(
            "non-AES256 algorithm",
            &client,
            &endpoint,
            GetObjectOptions {
                sse_customer_algorithm: Some("aws:kms".to_string()),
                sse_customer_key: Some(SSE_KEY.to_string()),
                ..GetObjectOptions::default()
            },
        )
        .await;
        assert!(error.contains("AES256"), "{error}");

        let error = refuse(
            "key that does not decode to 32 bytes",
            &client,
            &endpoint,
            GetObjectOptions {
                sse_customer_algorithm: Some("AES256".to_string()),
                sse_customer_key: Some("c2hvcnQ=".to_string()),
                ..GetObjectOptions::default()
            },
        )
        .await;
        assert!(error.contains("32 bytes"), "{error}");
    }
}
