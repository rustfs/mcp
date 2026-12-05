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
use std::path::Path;
use tokio::io::{AsyncWriteExt, BufWriter};
use tracing::info;

use super::S3Client;
use super::types::GetObjectOptions;

impl S3Client {
    /// Download an S3 object directly to a local file path.
    pub async fn download_object_to_file(
        &self,
        bucket_name: &str,
        object_key: &str,
        local_path: &str,
        options: GetObjectOptions,
    ) -> Result<(u64, String)> {
        info!(
            "Downloading object: s3://{}/{} -> {}",
            bucket_name, object_key, local_path
        );

        let response = self
            .send_get_object(bucket_name, object_key, options)
            .await?;

        let local_file_path = Path::new(local_path);

        if let Some(parent) = local_file_path.parent() {
            tokio::fs::create_dir_all(parent).await.context(format!(
                "Failed to create parent directories for {local_path}"
            ))?;
        }

        let file = tokio::fs::File::create(local_file_path)
            .await
            .with_context(|| format!("Failed to create local file: {local_path}"))?;
        let mut file = BufWriter::with_capacity(64 * 1024, file);

        let mut byte_stream = response.body;
        let mut total_bytes = 0u64;

        while let Some(chunk) = byte_stream
            .try_next()
            .await
            .context("Failed to read object content")?
        {
            file.write_all(&chunk)
                .await
                .with_context(|| format!("Failed to write to local file: {local_path}"))?;
            total_bytes += chunk.len() as u64;
        }

        file.flush().await.context("Failed to flush file to disk")?;

        let absolute_path = tokio::fs::canonicalize(local_file_path)
            .await
            .unwrap_or_else(|_| local_file_path.to_path_buf())
            .to_string_lossy()
            .to_string();

        info!(
            "Object downloaded successfully: {} bytes from s3://{}/{} to {}",
            total_bytes, bucket_name, object_key, absolute_path
        );

        Ok((total_bytes, absolute_path))
    }
}

#[cfg(test)]
mod backend_tests {
    use super::*;
    use crate::s3_client::fake_s3::{Answer, FakeS3};

    #[tokio::test(flavor = "multi_thread")]
    async fn test_download_sends_etag_preconditions_and_get_options() {
        let endpoint = FakeS3::start(|_| Answer::ok("hello"));
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let tmp = std::env::temp_dir().join(format!(
            "rustfs-mcp-download-test-{}.txt",
            std::process::id()
        ));
        let path = tmp.to_string_lossy().to_string();

        let options = GetObjectOptions {
            if_match: Some("\"etag-1\"".to_string()),
            if_none_match: Some("\"etag-2\"".to_string()),
            checksum_mode: true,
            response_content_type: Some("text/plain".into()),
            ..GetObjectOptions::default()
        };
        let (bytes, _) = client
            .download_object_to_file("bucket", "doc.txt", &path, options)
            .await
            .unwrap();
        let _ = std::fs::remove_file(&tmp);

        assert_eq!(bytes, 5);
        let requests = endpoint.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].header("if-match"), Some("\"etag-1\""));
        assert_eq!(requests[0].header("if-none-match"), Some("\"etag-2\""));
        assert_eq!(requests[0].header("x-amz-checksum-mode"), Some("ENABLED"));
        assert_eq!(
            requests[0].query("response-content-type"),
            Some("text/plain")
        );
    }

    /// The base64-encoded 32-byte key `01234567890123456789012345678901`.
    const SSE_KEY: &str = "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MEA=";
    /// Its MD5, base64-encoded.
    const SSE_KEY_MD5: &str = "V3TvT/tj7W6+pjtmO2Hfkw==";

    #[tokio::test(flavor = "multi_thread")]
    async fn test_download_carries_sse_c_headers_and_refuses_bad_pairs() {
        let endpoint = FakeS3::start(|_| Answer::ok("hello"));
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let tmp = std::env::temp_dir().join(format!(
            "rustfs-mcp-download-sse-{}.txt",
            std::process::id()
        ));
        let path = tmp.to_string_lossy().to_string();

        // A valid pair travels as the three SSE-C headers.
        let options = GetObjectOptions {
            sse_customer_algorithm: Some("AES256".to_string()),
            sse_customer_key: Some(SSE_KEY.to_string()),
            ..GetObjectOptions::default()
        };
        let (bytes, _) = client
            .download_object_to_file("bucket", "doc.txt", &path, options)
            .await
            .unwrap();
        let _ = std::fs::remove_file(&tmp);
        assert_eq!(bytes, 5);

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

        // A key-only download is refused before anything is sent.
        let options = GetObjectOptions {
            sse_customer_key: Some(SSE_KEY.to_string()),
            ..GetObjectOptions::default()
        };
        let error = client
            .download_object_to_file("bucket", "doc.txt", &path, options)
            .await
            .unwrap_err()
            .to_string();
        assert!(error.contains("go together"), "{error}");
        assert_eq!(
            endpoint.requests().len(),
            1,
            "the refused download must not reach the endpoint"
        );
    }
}
