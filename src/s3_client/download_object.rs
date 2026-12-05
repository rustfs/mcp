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
use tokio::io::AsyncWriteExt;
use tracing::{debug, info};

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

        // An SSE-C download only travels as the pair — `AES256` with the key
        // it was written under — and the pair is validated before anything is
        // sent, so a half-specified pair or a misspelled algorithm fails
        // locally instead of leaving as an unencrypted GET.
        let sse_key_md5 = super::validate_sse_customer_pair(
            options.sse_customer_algorithm.as_deref(),
            options.sse_customer_key.as_deref(),
            options.sse_customer_key_md5.as_deref(),
        )?;

        let mut request = self.client.get_object().bucket(bucket_name).key(object_key);

        if let Some(version_id) = &options.version_id {
            request = request.version_id(version_id);
        }

        if let Some(range) = &options.range {
            super::get_object::validate_range_header(range)?;
            request = request.range(range);
        }

        if let Some(if_match) = &options.if_match {
            request = request.if_match(if_match);
        }

        if let Some(if_none_match) = &options.if_none_match {
            request = request.if_none_match(if_none_match);
        }

        // The same two spellings as the reads in memory accept.
        if let Some(if_modified_since) = &options.if_modified_since {
            let date = super::upload_options::parse_amz_date(if_modified_since)
                .context("Failed to parse if_modified_since date")?;
            request = request.if_modified_since(date);
        }

        if let Some(if_unmodified_since) = &options.if_unmodified_since {
            let date = super::upload_options::parse_amz_date(if_unmodified_since)
                .context("Failed to parse if_unmodified_since date")?;
            request = request.if_unmodified_since(date);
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

        debug!("Executing S3 get_object request for download");
        // A failed conditional read (`304` or `412`) arrives without a body;
        // its outcome is named instead of the bare unhandled error.
        let response = match request.send().await {
            Ok(response) => response,
            Err(err) => {
                if let Some(failure) = super::conditional_read_failure(
                    &err,
                    &format!("s3://{bucket_name}/{object_key}"),
                ) {
                    return Err(failure);
                }
                return Err(err).context(format!(
                    "Failed to get object from s3://{bucket_name}/{object_key}"
                ));
            }
        };

        let local_file_path = Path::new(local_path);

        if let Some(parent) = local_file_path.parent() {
            tokio::fs::create_dir_all(parent).await.context(format!(
                "Failed to create parent directories for {local_path}"
            ))?;
        }

        let mut file = tokio::fs::File::create(local_file_path)
            .await
            .context(format!("Failed to create local file: {local_path}"))?;

        let mut byte_stream = response.body;
        let mut total_bytes = 0u64;

        while let Some(bytes_result) = byte_stream
            .try_next()
            .await
            .context("Failed to read object content")?
        {
            file.write_all(&bytes_result)
                .await
                .context(format!("Failed to write to local file: {local_path}"))?;
            total_bytes += bytes_result.len() as u64;
        }

        file.flush().await.context("Failed to flush file to disk")?;

        let absolute_path = local_file_path
            .canonicalize()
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
    async fn test_download_sends_etag_precondition_headers() {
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
