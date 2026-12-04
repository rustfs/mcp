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

impl RustfsMcpServer {
    pub(super) async fn handle_read_mode(&self, req: GetObjectRequest) -> String {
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
