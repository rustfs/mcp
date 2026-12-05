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

use crate::s3_client::{DetectedFileType, GetObjectOptions};
use tracing::{debug, error};

use super::RustfsMcpServer;
use super::requests::GetObjectRequest;

/// The largest read into memory the read mode serves, whatever the caller
/// asks for: the content is buffered in this process and handed to the
/// caller as text.
const MAX_READ_BYTES: usize = 100 * 1024 * 1024;

impl RustfsMcpServer {
    pub(super) async fn handle_read_mode(&self, req: GetObjectRequest) -> String {
        // Reading into memory is for content the caller can take in: an
        // empty allowance would refuse every object, and an unbounded one
        // would buffer whatever the bucket holds.
        if req.max_content_size == 0 || req.max_content_size > MAX_READ_BYTES {
            return format!(
                "❌ **Invalid max_content_size: {}**\n\n\
                 The read mode takes 1 to {MAX_READ_BYTES} bytes (default: 1 MB), and a larger \
                 object fails instead of flooding the caller. Download mode saves objects of \
                 any size to a local file.",
                req.max_content_size
            );
        }

        let mut options = GetObjectOptions {
            version_id: req.version_id.clone(),
            range: req.range.clone(),
            if_modified_since: req.if_modified_since.clone(),
            if_unmodified_since: req.if_unmodified_since.clone(),
            if_match: req.if_match.clone(),
            if_none_match: req.if_none_match.clone(),
            max_content_size: Some(req.max_content_size),
            response_content_type: req.response_content_type.clone(),
            response_content_language: req.response_content_language.clone(),
            response_expires: req.response_expires.clone(),
            response_cache_control: req.response_cache_control.clone(),
            response_content_disposition: req.response_content_disposition.clone(),
            response_content_encoding: req.response_content_encoding.clone(),
            checksum_mode: req.checksum_mode,
            sse_customer_algorithm: req.sse_customer_algorithm.clone(),
            sse_customer_key: req.sse_customer_key.clone(),
            sse_customer_key_md5: None,
        };

        // An SSE-C read needs the key's MD5; compute and validate it here,
        // so a bad key fails before anything is sent.
        if options.sse_customer_key.is_some() {
            match crate::s3_client::compute_sse_customer_key_md5(
                options.sse_customer_key.as_deref().unwrap_or_default(),
            ) {
                Ok(key_md5) => options.sse_customer_key_md5 = Some(key_md5),
                Err(e) => {
                    error!(
                        "Invalid SSE-C key for s3://{}/{}: {:#}",
                        req.bucket_name, req.object_key, e
                    );
                    return format!(
                        "❌ **Failed to read object from S3 bucket '{}'**\n\n\
                         **Object Key:** {}\n\
                         **Error:** {e:#}\n",
                        req.bucket_name, req.object_key
                    );
                }
            }
        }

        match self
            .s3_client
            .get_object(&req.bucket_name, &req.object_key, options)
            .await
        {
            Ok(result) => {
                debug!(
                    "Successfully retrieved object s3://{}/{} ({} bytes)",
                    req.bucket_name, req.object_key, result.content_length
                );

                match result.detected_type {
                    DetectedFileType::Text => {
                        if let Some(ref text_content) = result.text_content {
                            let mut result_text = format!(
                                "✅ **Text file content retrieved!**\n\n\
                                 **S3 Location:** s3://{}/{}\n",
                                result.bucket, result.key
                            );
                            if let Some(ref range) = req.range {
                                result_text
                                    .push_str(&format!("**Range:** {range} (partial read)\n"));
                            }
                            result_text.push_str(&format!(
                                "**File Size:** {} bytes\n\
                                 **Content Type:** {}\n\n\
                                 **Content:**\n```\n{}\n```",
                                result.content_length, result.content_type, text_content
                            ));
                            result_text
                        } else {
                            format!(
                                "⚠️ **Text file detected but content could not be decoded!**\n\n\
                                 **S3 Location:** s3://{}/{}\n\
                                 **File Size:** {} bytes\n\
                                 **Content Type:** {}\n\n\
                                 **Note:** Could not decode file as UTF-8 text. \
                                 Try using download mode instead.",
                                result.bucket,
                                result.key,
                                result.content_length,
                                result.content_type
                            )
                        }
                    }
                    DetectedFileType::NonText(ref mime_type) => {
                        let file_category = if mime_type.starts_with("image/") {
                            "Image"
                        } else if mime_type.starts_with("audio/") {
                            "Audio"
                        } else if mime_type.starts_with("video/") {
                            "Video"
                        } else {
                            "Binary"
                        };

                        format!(
                            "⚠️ **Non-text file detected!**\n\n\
                             **S3 Location:** s3://{}/{}\n\
                             **File Type:** {} ({})\n\
                             **File Size:** {} bytes ({:.2} MB)\n\n\
                             **Note:** This file type cannot be displayed as text.\n\
                             Please use download mode to save it to a local file:\n\n\
                             ```json\n{{\n  \"mode\": \"download\",\n  \"local_path\": \"/path/to/save/file\"\n}}\n```",
                            result.bucket,
                            result.key,
                            file_category,
                            mime_type,
                            result.content_length,
                            result.content_length as f64 / 1_048_576.0
                        )
                    }
                }
            }
            Err(e) => {
                error!(
                    "Failed to read object s3://{}/{}: {:?}",
                    req.bucket_name, req.object_key, e
                );
                self.format_error_message(&req, e)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::s3_client::fake_s3::{Answer, FakeS3};
    use crate::server::GetObjectMode;

    fn read_request(bucket: &str, key: &str, max_content_size: usize) -> GetObjectRequest {
        GetObjectRequest {
            bucket_name: bucket.to_string(),
            object_key: key.to_string(),
            version_id: None,
            range: None,
            if_match: None,
            if_none_match: None,
            if_modified_since: None,
            if_unmodified_since: None,
            mode: GetObjectMode::Read,
            local_path: None,
            max_content_size,
            response_content_type: None,
            response_content_language: None,
            response_expires: None,
            response_cache_control: None,
            response_content_disposition: None,
            response_content_encoding: None,
            checksum_mode: false,
            sse_customer_algorithm: None,
            sse_customer_key: None,
        }
    }

    async fn server(endpoint: &FakeS3) -> RustfsMcpServer {
        let config = Config {
            access_key_id: Some("test_key".to_string()),
            secret_access_key: Some("test_secret".to_string()),
            endpoint_url: Some(endpoint.endpoint().to_string()),
            force_path_style: true,
            ..Config::default()
        };
        RustfsMcpServer::new(config).await.unwrap()
    }

    /// A text object comes back as text, with the fields that place it.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_read_mode_returns_text_content() {
        // The endpoint answers with its default `application/xml`, a text type.
        let endpoint = FakeS3::start(|_| Answer::ok("hello world"));
        let server = server(&endpoint).await;

        let output = server
            .handle_read_mode(read_request("bucket", "docs/hello.txt", 1024 * 1024))
            .await;

        assert!(output.contains("Text file content retrieved!"), "{output}");
        assert!(output.contains("s3://bucket/docs/hello.txt"), "{output}");
        assert!(output.contains("hello world"), "{output}");
        assert_eq!(endpoint.requests().len(), 1);
    }

    /// An allowance no object can fit in, or one that would buffer the
    /// whole bucket, is refused before any request leaves.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_read_mode_refuses_an_allowance_out_of_bounds_before_sending() {
        let endpoint = FakeS3::start(|_| Answer::ok("hello"));
        let server = server(&endpoint).await;

        for allowance in [0, MAX_READ_BYTES + 1, usize::MAX] {
            let output = server
                .handle_read_mode(read_request("bucket", "doc.txt", allowance))
                .await;
            assert!(
                output.starts_with(&format!("❌ **Invalid max_content_size: {allowance}**")),
                "{output}"
            );
            assert!(
                output.contains("Download mode saves objects of any size"),
                "{output}"
            );
        }
        assert!(endpoint.requests().is_empty(), "nothing was sent");
    }
}
