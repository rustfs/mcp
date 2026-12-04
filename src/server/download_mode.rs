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

use crate::s3_client::GetObjectOptions;
use tracing::{error, info};

use super::RustfsMcpServer;
use super::requests::GetObjectRequest;

impl RustfsMcpServer {
    pub(super) async fn handle_download_mode(&self, req: GetObjectRequest) -> String {
        let local_path = match req.local_path {
            Some(ref path) => path,
            None => {
                return "❌ **Error:** local_path is required when using download mode.\n\n\
                        **Example:**\n```json\n{\n  \"mode\": \"download\",\n  \"local_path\": \"/path/to/save/file.ext\"\n}\n```"
                    .to_string();
            }
        };

        let mut options = GetObjectOptions {
            version_id: req.version_id.clone(),
            range: req.range.clone(),
            if_modified_since: req.if_modified_since.clone(),
            if_unmodified_since: req.if_unmodified_since.clone(),
            if_match: req.if_match.clone(),
            if_none_match: req.if_none_match.clone(),
            sse_customer_algorithm: req.sse_customer_algorithm.clone(),
            sse_customer_key: req.sse_customer_key.clone(),
            ..GetObjectOptions::default()
        };

        // An SSE-C download needs the key's MD5; compute and validate it
        // here, so a bad key fails before anything is sent.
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
                        "❌ **Failed to download file from S3**\n\n\
                         **S3 Location:** s3://{}/{}\n\
                         **Local Path:** {}\n\
                         **Error:** {e:#}\n\n\
                         **Note:** sse_customer_key must be a base64-encoded \
                         32-byte key, and it goes together with \
                         sse_customer_algorithm \"AES256\".\n",
                        req.bucket_name, req.object_key, local_path
                    );
                }
            }
        }

        match self
            .s3_client
            .download_object_to_file(&req.bucket_name, &req.object_key, local_path, options)
            .await
        {
            Ok((bytes_downloaded, absolute_path)) => {
                info!(
                    "Successfully downloaded object s3://{}/{} to {} ({} bytes)",
                    req.bucket_name, req.object_key, absolute_path, bytes_downloaded
                );

                let mut result_text = format!(
                    "✅ **File downloaded successfully!**\n\n\
                     **S3 Location:** s3://{}/{}\n\
                     **Local Path (requested):** {}\n\
                     **Absolute Path:** {}\n",
                    req.bucket_name, req.object_key, local_path, absolute_path
                );
                if let Some(ref range) = req.range {
                    result_text.push_str(&format!("**Range:** {range} (partial read)\n"));
                }
                result_text.push_str(&format!(
                    "**File Size:** {} bytes ({:.2} MB)\n\n\
                     **✨ File saved successfully!** You can now access it at:\n\
                     `{}`",
                    bytes_downloaded,
                    bytes_downloaded as f64 / 1_048_576.0,
                    absolute_path
                ));
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to download object s3://{}/{} to {}: {:?}",
                    req.bucket_name, req.object_key, local_path, e
                );

                format!(
                    "❌ **Failed to download file from S3**\n\n\
                     **S3 Location:** s3://{}/{}\n\
                     **Local Path:** {}\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Object does not exist in the specified bucket\n\
                     • AWS credentials lack permissions to read this object\n\
                     • Cannot write to the specified local path\n\
                     • Insufficient disk space\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the object exists using list_objects\n\
                     2. Check your AWS credentials and permissions\n\
                     3. Ensure the local directory exists and is writable\n\
                     4. Check available disk space",
                    req.bucket_name, req.object_key, local_path, e
                )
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

    /// A download whose SSE-C key does not decode to 32 bytes fails in the
    /// tool response, before any request reaches the endpoint.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_download_mode_reports_invalid_sse_c_key_before_sending() {
        let endpoint = FakeS3::start(|_| Answer::ok("hello"));

        let config = Config {
            access_key_id: Some("test_key".to_string()),
            secret_access_key: Some("test_secret".to_string()),
            endpoint_url: Some(endpoint.endpoint().to_string()),
            force_path_style: true,
            ..Config::default()
        };
        let server = RustfsMcpServer::new(config).await.unwrap();

        let local_path = std::env::temp_dir()
            .join(format!("rustfs-mcp-sse-c-{}.txt", std::process::id()))
            .to_string_lossy()
            .into_owned();

        let output = server
            .handle_download_mode(GetObjectRequest {
                bucket_name: "bucket".to_string(),
                object_key: "doc.txt".to_string(),
                version_id: None,
                range: None,
                if_match: None,
                if_none_match: None,
                if_modified_since: None,
                if_unmodified_since: None,
                mode: GetObjectMode::Download,
                local_path: Some(local_path),
                max_content_size: 1024 * 1024,
                response_content_type: None,
                response_content_language: None,
                response_expires: None,
                response_cache_control: None,
                response_content_disposition: None,
                response_content_encoding: None,
                checksum_mode: false,
                sse_customer_algorithm: Some("AES256".to_string()),
                sse_customer_key: Some("c2hvcnQ=".to_string()),
            })
            .await;

        assert!(output.contains("Failed to download"), "{output}");
        assert!(output.contains("32 bytes"), "{output}");
        assert!(
            endpoint.requests().is_empty(),
            "a bad key must fail before any request leaves"
        );
    }

    /// A half-specified SSE-C pair fails in the tool response as well; the
    /// pair is validated before any request reaches the endpoint.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_download_mode_reports_unpaired_sse_c_options_before_sending() {
        let endpoint = FakeS3::start(|_| Answer::ok("hello"));

        let config = Config {
            access_key_id: Some("test_key".to_string()),
            secret_access_key: Some("test_secret".to_string()),
            endpoint_url: Some(endpoint.endpoint().to_string()),
            force_path_style: true,
            ..Config::default()
        };
        let server = RustfsMcpServer::new(config).await.unwrap();

        let local_path = std::env::temp_dir()
            .join(format!("rustfs-mcp-sse-c-pair-{}.txt", std::process::id()))
            .to_string_lossy()
            .into_owned();

        let output = server
            .handle_download_mode(GetObjectRequest {
                bucket_name: "bucket".to_string(),
                object_key: "doc.txt".to_string(),
                version_id: None,
                range: None,
                if_match: None,
                if_none_match: None,
                if_modified_since: None,
                if_unmodified_since: None,
                mode: GetObjectMode::Download,
                local_path: Some(local_path),
                max_content_size: 1024 * 1024,
                response_content_type: None,
                response_content_language: None,
                response_expires: None,
                response_cache_control: None,
                response_content_disposition: None,
                response_content_encoding: None,
                checksum_mode: false,
                sse_customer_algorithm: Some("AES256".to_string()),
                sse_customer_key: None,
            })
            .await;

        assert!(output.contains("go together"), "{output}");
        assert!(
            endpoint.requests().is_empty(),
            "a half-specified pair must fail before any request leaves"
        );
    }
}
