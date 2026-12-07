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
use aws_sdk_s3::types::ChecksumType;
use serde::{Deserialize, Serialize};
use tracing::info;

use super::S3Client;
use super::types::UploadFileOptions;
use super::upload_options::validate_upload_options;

/// Result payload for multipart upload initiation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultipartInitResult {
    pub bucket: String,
    pub key: String,
    pub upload_id: String,
}

impl S3Client {
    /// Initiate a multipart upload and return its upload ID.
    ///
    /// The multipart create carries the write options the part tools can
    /// honor: the object's headers, its server-side encryption, its Object
    /// Lock record, and its checksum algorithm all belong to the object and
    /// are set here, once. For SSE-C, use the same customer key with
    /// [`S3Client::upload_part_with_sse`], [`S3Client::upload_part_copy_with_encryption`],
    /// and [`S3Client::complete_multipart_upload_with_sse`].
    pub async fn initiate_multipart_upload(
        &self,
        bucket_name: &str,
        object_key: &str,
        options: UploadFileOptions,
    ) -> Result<MultipartInitResult> {
        self.initiate_multipart_upload_with_checksum_type(bucket_name, object_key, options, None)
            .await
    }

    /// Initiate with an optional explicit FULL_OBJECT or COMPOSITE checksum type.
    pub async fn initiate_multipart_upload_with_checksum_type(
        &self,
        bucket_name: &str,
        object_key: &str,
        mut options: UploadFileOptions,
        checksum_type: Option<&str>,
    ) -> Result<MultipartInitResult> {
        info!(
            "Initiating multipart upload: s3://{}/{}",
            bucket_name, object_key
        );

        let dates = validate_upload_options(&mut options)?;
        let checksum_type = checksum_type
            .map(|kind| match (kind, options.checksum_algorithm.as_deref()) {
                ("FULL_OBJECT", Some("CRC32" | "CRC32C" | "CRC64NVME")) => Ok(ChecksumType::FullObject),
                ("FULL_OBJECT", _) => anyhow::bail!("checksum_type FULL_OBJECT requires checksum_algorithm CRC32, CRC32C or CRC64NVME"),
                ("COMPOSITE", Some("CRC32" | "CRC32C" | "SHA1" | "SHA256")) => Ok(ChecksumType::Composite),
                ("COMPOSITE", _) => anyhow::bail!("checksum_type COMPOSITE requires checksum_algorithm CRC32, CRC32C, SHA1 or SHA256"),
                _ => anyhow::bail!("Invalid checksum_type: expected FULL_OBJECT or COMPOSITE"),
            })
            .transpose()?;
        if options.sse_customer_key.is_some() {
            self.ensure_multipart_sse_transport()?;
        }
        anyhow::ensure!(
            options.if_match.is_none() && options.if_none_match.is_none(),
            "Conditional writes with if_match or if_none_match use upload_file, upload_content or complete_multipart_upload."
        );

        let mut request = self
            .client
            .create_multipart_upload()
            .set_checksum_type(checksum_type)
            .bucket(bucket_name)
            .key(object_key);

        if let Some(content_type) = &options.content_type {
            request = request.content_type(content_type);
        }
        if let Some(storage_class) = &options.storage_class {
            request = request.storage_class(storage_class.as_str().into());
        }
        if let Some(cache_control) = &options.cache_control {
            request = request.cache_control(cache_control);
        }
        if let Some(metadata_map) = &options.metadata {
            for (key, value) in metadata_map {
                request = request.metadata(key, value);
            }
        }
        if let Some(sse) = &options.server_side_encryption {
            request = request.server_side_encryption(sse.as_str().into());
        }
        if let (Some(algorithm), Some(key), Some(md5)) = (
            &options.sse_customer_algorithm,
            &options.sse_customer_key,
            &options.sse_customer_key_md5,
        ) {
            request = request
                .sse_customer_algorithm(algorithm)
                .sse_customer_key(key)
                .sse_customer_key_md5(md5);
        }
        if let Some(kms_key_id) = &options.ssekms_key_id {
            request = request.ssekms_key_id(kms_key_id);
        }
        if let Some(tagging) = &options.tagging {
            request = request.tagging(tagging);
        }
        if let Some(content_disposition) = &options.content_disposition {
            request = request.content_disposition(content_disposition);
        }
        if let Some(content_encoding) = &options.content_encoding {
            request = request.content_encoding(content_encoding);
        }
        if let Some(content_language) = &options.content_language {
            request = request.content_language(content_language);
        }
        if let Some(redirect) = &options.website_redirect_location {
            request = request.website_redirect_location(redirect);
        }
        if let Some(algorithm) = &options.checksum_algorithm {
            request = request.checksum_algorithm(algorithm.as_str().into());
        }
        if let Some(mode) = &options.object_lock_mode {
            request = request.object_lock_mode(mode.as_str().into());
        }
        if let Some(status) = &options.object_lock_legal_hold_status {
            request = request.object_lock_legal_hold_status(status.as_str().into());
        }

        let response = request
            .set_object_lock_retain_until_date(dates.retain_until)
            .set_expires(dates.expires)
            .send()
            .await
            .with_context(|| {
                format!("Failed to initiate multipart upload for s3://{bucket_name}/{object_key}")
            })?;

        let upload_id = response
            .upload_id()
            .context("S3 did not return an upload ID")?
            .to_string();

        info!("Multipart upload initiated with ID: {}", upload_id);

        Ok(MultipartInitResult {
            bucket: bucket_name.to_string(),
            key: object_key.to_string(),
            upload_id,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::s3_client::fake_s3::{Answer, FakeS3};

    /// The empty-ish document S3 answers a multipart create with.
    fn initiate_answer() -> Answer {
        Answer::ok(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
             <InitiateMultipartUploadResult><Bucket>bucket</Bucket><Key>big.bin</Key>\
             <UploadId>upload-1</UploadId></InitiateMultipartUploadResult>",
        )
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_initiate_carries_the_object_write_options() {
        let endpoint = FakeS3::start(|_| initiate_answer());
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let result = client
            .initiate_multipart_upload(
                "bucket",
                "big.bin",
                UploadFileOptions {
                    content_type: Some("text/plain".to_string()),
                    checksum_algorithm: Some("SHA256".to_string()),
                    object_lock_mode: Some("GOVERNANCE".to_string()),
                    object_lock_retain_until_date: Some("2030-01-01T00:00:00Z".to_string()),
                    object_lock_legal_hold_status: Some("ON".to_string()),
                    website_redirect_location: Some("/moved".to_string()),
                    expires: Some("Sat, 05 Jan 2030 00:00:00 GMT".to_string()),
                    ..Default::default()
                },
            )
            .await
            .expect("the upload id parses back");
        assert_eq!(result.upload_id, "upload-1");

        // What belongs to the object is set when the object is created:
        // its checksum algorithm, its Object Lock record, its headers.
        let request = &endpoint.requests()[0];
        assert_eq!(request.method, "POST");
        assert!(request.has("uploads"));
        assert_eq!(request.header("x-amz-checksum-algorithm"), Some("SHA256"));
        assert_eq!(request.header("x-amz-object-lock-mode"), Some("GOVERNANCE"));
        assert_eq!(
            request.header("x-amz-object-lock-retain-until-date"),
            Some("2030-01-01T00:00:00Z")
        );
        assert_eq!(request.header("x-amz-object-lock-legal-hold"), Some("ON"));
        assert_eq!(
            request.header("x-amz-website-redirect-location"),
            Some("/moved")
        );
        assert!(
            request.header("expires").is_some(),
            "the Expires header travels"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_initiate_refuses_bad_options_before_sending() {
        let endpoint = FakeS3::start(|_| initiate_answer());
        let client = S3Client::for_endpoint(endpoint.endpoint());

        // The validation runs on the options that are sent, not on a copy.
        let error = client
            .initiate_multipart_upload(
                "bucket",
                "big.bin",
                UploadFileOptions {
                    expires: Some("tomorrow".to_string()),
                    ..Default::default()
                },
            )
            .await
            .expect_err("an unparseable Expires is refused")
            .to_string();
        assert!(error.contains("Invalid expires"), "{error}");

        let error = client
            .initiate_multipart_upload(
                "bucket",
                "big.bin",
                UploadFileOptions {
                    if_none_match: Some("*".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap_err();
        assert!(error.to_string().contains("Conditional writes"));

        assert!(endpoint.requests().is_empty(), "nothing was sent");
    }

    #[test]
    fn test_multipart_init_result_serialization() {
        let init = MultipartInitResult {
            bucket: "test-bucket".to_string(),
            key: "big/video.mp4".to_string(),
            upload_id: "abc123".to_string(),
        };
        let json = serde_json::to_string(&init).unwrap();
        let deserialized: MultipartInitResult = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.upload_id, "abc123");
    }
}
