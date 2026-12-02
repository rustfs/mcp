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

use anyhow::Result;
use aws_sdk_s3::operation::put_object::builders::PutObjectFluentBuilder;

use super::types::UploadFileOptions;

/// Validate upload options locally before sending a request to S3.
///
/// A KMS key ID only applies when server-side encryption is `aws:kms` or
/// `aws:kms:dsse`; passing one without KMS encryption fails with
/// `InvalidArgument` on S3.
pub(super) fn validate_upload_options(options: &UploadFileOptions) -> Result<()> {
    if options.ssekms_key_id.is_some()
        && !matches!(
            options.server_side_encryption.as_deref(),
            Some("aws:kms" | "aws:kms:dsse")
        )
    {
        anyhow::bail!(
            "kms_key_id requires server_side_encryption to be \"aws:kms\" or \"aws:kms:dsse\""
        );
    }
    Ok(())
}

/// Apply the object-level upload options — storage class, standard content
/// headers, server-side encryption, and user metadata — to a `PutObject`
/// request.
pub(super) fn apply_put_object_options(
    mut request: PutObjectFluentBuilder,
    options: &UploadFileOptions,
) -> PutObjectFluentBuilder {
    if let Some(storage_class) = &options.storage_class {
        request = request.storage_class(storage_class.as_str().into());
    }

    if let Some(cache_control) = &options.cache_control {
        request = request.cache_control(cache_control);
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

    if let Some(sse) = &options.server_side_encryption {
        request = request.server_side_encryption(sse.as_str().into());
    }

    if let Some(kms_key_id) = &options.ssekms_key_id {
        request = request.ssekms_key_id(kms_key_id);
    }

    if let Some(tagging) = &options.tagging {
        request = request.tagging(tagging);
    }

    if let Some(if_match) = &options.if_match {
        request = request.if_match(if_match);
    }

    if let Some(if_none_match) = &options.if_none_match {
        request = request.if_none_match(if_none_match);
    }

    if let Some(metadata_map) = &options.metadata {
        for (key, value) in metadata_map {
            request = request.metadata(key, value);
        }
    }

    request
}

#[cfg(test)]
mod backend_tests {
    use super::*;
    use crate::s3_client::S3Client;
    use crate::s3_client::fake_s3::{FakeS3, OK};

    #[test]
    fn test_validate_upload_options_rejects_kms_key_without_kms_sse() {
        let missing_sse = UploadFileOptions {
            ssekms_key_id: Some("key-123".to_string()),
            ..UploadFileOptions::default()
        };
        assert!(validate_upload_options(&missing_sse).is_err());

        let aes_with_kms_key = UploadFileOptions {
            server_side_encryption: Some("AES256".to_string()),
            ssekms_key_id: Some("key-123".to_string()),
            ..UploadFileOptions::default()
        };
        assert!(validate_upload_options(&aes_with_kms_key).is_err());

        for sse in ["aws:kms", "aws:kms:dsse"] {
            let valid = UploadFileOptions {
                server_side_encryption: Some(sse.to_string()),
                ssekms_key_id: Some("key-123".to_string()),
                ..UploadFileOptions::default()
            };
            assert!(validate_upload_options(&valid).is_ok(), "{sse}");
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_conditional_and_encrypted_writes_travel_as_headers() {
        let endpoint = FakeS3::start(|_| OK);
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let options = UploadFileOptions {
            server_side_encryption: Some("aws:kms".to_string()),
            ssekms_key_id: Some("key-123".to_string()),
            tagging: Some("tier=critical".to_string()),
            if_none_match: Some("*".to_string()),
            ..UploadFileOptions::default()
        };
        let request = client.client.put_object().bucket("bucket").key("doc.txt");
        let request = apply_put_object_options(request, &options);
        request.send().await.unwrap();

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(
            requests[0].header("x-amz-server-side-encryption"),
            Some("aws:kms")
        );
        assert_eq!(
            requests[0].header("x-amz-server-side-encryption-aws-kms-key-id"),
            Some("key-123")
        );
        assert_eq!(requests[0].header("x-amz-tagging"), Some("tier=critical"));
        assert_eq!(requests[0].header("if-none-match"), Some("*"));

        // An if-match write sends its header as well.
        let options = UploadFileOptions {
            if_match: Some("\"etag-1\"".to_string()),
            ..UploadFileOptions::default()
        };
        let request = client.client.put_object().bucket("bucket").key("doc.txt");
        let request = apply_put_object_options(request, &options);
        request.send().await.unwrap();
        let requests = endpoint.requests();
        assert_eq!(requests[1].header("if-match"), Some("\"etag-1\""));
    }
}
