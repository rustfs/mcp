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

use crate::s3_client::{GetChecksumReceipt, InlineObjectContent};
use std::fmt::Write as _;
use tracing::{debug, error};

use super::RustfsMcpServer;
use super::requests::GetObjectRequest;

/// The largest read into memory the read mode serves, whatever the caller
/// asks for: the content is buffered in this process and handed to the
/// caller as text.
const MAX_READ_BYTES: usize = 100 * 1024 * 1024;

pub(super) fn append_get_checksum(receipt: &mut String, checksum: Option<&GetChecksumReceipt>) {
    if let Some(checksum) = checksum {
        if let Some(ref version_id) = checksum.version_id {
            let _ = writeln!(receipt, "**Version ID:** {version_id}");
        }
        receipt.push_str("**Object Checksums (reported by S3):**\n");
        for digest in &checksum.checksums {
            let _ = writeln!(receipt, "• {}: `{}`", digest.algorithm, digest.value);
        }
        if let Some(ref kind) = checksum.checksum_type {
            let _ = writeln!(receipt, "• Type: {kind}");
        }
    }
}

impl RustfsMcpServer {
    pub(super) async fn handle_read_mode(&self, mut req: GetObjectRequest) -> String {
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

        let via_lambda = req.lambda_arn.is_some();
        let lambda_arn = req.lambda_arn.clone().unwrap_or_default();
        let options = req.take_s3_options();
        match self
            .s3_client
            .read_inline_object(&req.bucket_name, &req.object_key, options)
            .await
        {
            Ok(result) => {
                debug!(
                    "Successfully retrieved object s3://{}/{} ({} bytes)",
                    req.bucket_name, req.object_key, result.size
                );

                match result.content {
                    InlineObjectContent::Text(text_content) => {
                        let mut result_text = format!(
                            "✅ **Text file content retrieved!**\n\n\
                                 **S3 Location:** s3://{}/{}\n",
                            req.bucket_name, req.object_key
                        );
                        if let Some(ref range) = req.range {
                            result_text.push_str(&format!("**Range:** {range} (partial read)\n"));
                        }
                        if let Some(part_number) = req.part_number {
                            result_text.push_str(&format!(
                                "**Part Number:** {part_number} (partial read)\n"
                            ));
                        }
                        write!(
                            result_text,
                            "**File Size:** {} bytes\n\
                                 **Content Type:** {}\n",
                            result.size, result.content_type
                        )
                        .expect("writing to a String cannot fail");
                        append_get_checksum(&mut result_text, result.checksum.as_ref());
                        if via_lambda {
                            result_text.push_str(&format!(
                                "\n**Object Lambda:** transformed server-side via target `{lambda_arn}`\n"
                            ));
                        }
                        result_text.push_str("\n**Content:**\n```\n");
                        let closing_fence = "\n```";
                        result_text.reserve(text_content.len() + closing_fence.len());
                        result_text.push_str(&text_content);
                        result_text.push_str(closing_fence);
                        result_text
                    }
                    InlineObjectContent::InvalidUtf8 => {
                        let base = format!(
                            "⚠️ **Text file detected but content could not be decoded!**\n\n\
                                 **S3 Location:** s3://{}/{}\n\
                                 **File Size:** {} bytes\n\
                                 **Content Type:** {}\n\n\
                                 **Note:** Could not decode file as UTF-8 text. \
                                 Try using download mode instead.",
                            req.bucket_name, req.object_key, result.size, result.content_type
                        );
                        if via_lambda {
                            return format!(
                                "{base}\n**Object Lambda:** transformed server-side via \
                                 target `{lambda_arn}`\n"
                            );
                        }
                        base
                    }
                    InlineObjectContent::NonText(mime_type) => {
                        let file_category = if mime_type.starts_with("image/") {
                            "Image"
                        } else if mime_type.starts_with("audio/") {
                            "Audio"
                        } else if mime_type.starts_with("video/") {
                            "Video"
                        } else {
                            "Binary"
                        };

                        let mut result_text = format!(
                            "⚠️ **Non-text file detected!**\n\n\
                             **S3 Location:** s3://{}/{}\n\
                             **File Type:** {} ({})\n\
                             **File Size:** {} bytes ({:.2} MB)\n\n\
                             **Note:** This file type cannot be displayed as text.\n\
                             Please use download mode to save it to a local file:\n\n\
                             ```json\n{{\n  \"mode\": \"download\",\n  \"local_path\": \"/path/to/save/file\"\n}}\n```",
                            req.bucket_name,
                            req.object_key,
                            file_category,
                            mime_type,
                            result.size,
                            result.size as f64 / 1_048_576.0
                        );
                        if via_lambda {
                            result_text.push_str(&format!(
                                "\n**Object Lambda:** transformed server-side via target \
                                 `{lambda_arn}`\n"
                            ));
                        }
                        result_text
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
            part_number: None,
            range: None,
            if_match: None,
            if_none_match: None,
            if_modified_since: None,
            if_unmodified_since: None,
            mode: GetObjectMode::Read,
            local_path: None,
            lambda_arn: None,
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

    #[tokio::test(flavor = "multi_thread")]
    async fn both_get_modes_report_checksums_only_for_requested_full_reads() {
        const DIGEST: &str = "ungWv48Bz+pBQUDeXa4iI7ADYaOWF3qctBD/YfIAFa0=";
        let endpoint = FakeS3::start(|request| {
            let mut headers = vec![("x-amz-version-id", "v1")];
            if request.key != "omitted.txt" {
                headers.push(("x-amz-checksum-sha256", DIGEST));
                headers.push(("x-amz-checksum-type", "FULL_OBJECT"));
            }
            if request.header("range").is_some() || request.key == "partial-response.txt" {
                headers.push(("content-range", "bytes 0-2/6"));
                Answer::with_headers(206, "abc", headers)
            } else {
                Answer::with_headers(200, "abc", headers)
            }
        });
        let server = server(&endpoint).await;
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("download.txt");

        for (key, mode, range, part, shown) in [
            ("full.txt", true, None, None, true),
            ("full.txt", false, None, None, false),
            ("omitted.txt", true, None, None, false),
            ("full.txt", true, Some("bytes=0-2"), None, false),
            ("full.txt", true, None, Some(1), false),
            ("partial-response.txt", true, None, None, false),
        ] {
            let request = || {
                let mut req = read_request("bucket", key, 100);
                req.version_id = Some("v1".to_string());
                req.checksum_mode = mode;
                req.range = range.map(str::to_string);
                req.part_number = part;
                req
            };
            let read = server.handle_read_mode(request()).await;
            assert!(read.contains("Text file content retrieved!"), "{read}");
            assert!(read.contains("```\nabc\n```"), "{read}");
            let mut download = request();
            download.mode = GetObjectMode::Download;
            download.local_path = Some(path.to_string_lossy().into_owned());
            let download = server.handle_download_mode(download).await;
            assert!(
                download.contains("File downloaded successfully!"),
                "{download}"
            );
            assert_eq!(tokio::fs::read(&path).await.unwrap(), b"abc");
            for reply in [read, download] {
                assert_eq!(
                    reply.contains("**Object Checksums (reported by S3):**"),
                    shown,
                    "{reply}"
                );
                assert_eq!(
                    reply.contains(&format!("• SHA256: `{DIGEST}`")),
                    shown,
                    "{reply}"
                );
                assert_eq!(reply.contains("• Type: FULL_OBJECT"), shown, "{reply}");
                assert_eq!(reply.contains("**Version ID:** v1"), shown, "{reply}");
            }
        }
        let requests = endpoint.requests();
        assert_eq!(requests.len(), 12);
        assert!(requests.iter().all(|r| r.query("versionId") == Some("v1")));
        for (i, request) in requests.iter().enumerate() {
            // When the tool does not ask, SDK defaults may still request
            // validation; the tool must not display those checksums.
            if !(2..4).contains(&i) {
                assert_eq!(request.header("x-amz-checksum-mode"), Some("ENABLED"));
            }
        }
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
