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
use aws_sdk_s3::primitives::ByteStream;
use std::path::PathBuf;
use tracing::{debug, info};

use super::S3Client;
use super::types::{UploadFileOptions, UploadResult};
use super::upload_options::{apply_put_object_options, validate_upload_options};

impl S3Client {
    /// Upload a local file to S3.
    pub async fn upload_file(
        &self,
        local_path: &str,
        bucket_name: &str,
        object_key: &str,
        options: UploadFileOptions,
    ) -> Result<UploadResult> {
        info!(
            "Starting file upload: '{}' -> s3://{}/{}",
            local_path, bucket_name, object_key
        );

        let mut options = options;
        let dates = validate_upload_options(&mut options)?;
        let (canonical_path, byte_stream, file_size) = open_upload_stream(local_path).await?;
        debug!("File size: {file_size} bytes");

        let content_type = options.content_type.clone().unwrap_or_else(|| {
            let detected = mime_guess::from_path(&canonical_path)
                .first_or_octet_stream()
                .to_string();
            debug!("Auto-detected content type: {detected}");
            detected
        });

        let request = apply_put_object_options(
            self.client
                .put_object()
                .bucket(bucket_name)
                .key(object_key)
                .body(byte_stream)
                .content_type(&content_type)
                .content_length(file_size),
            &options,
            dates,
        );

        debug!("Executing S3 put_object request");
        let response = request.send().await.context(format!(
            "Failed to upload file to s3://{bucket_name}/{object_key}"
        ))?;

        let etag = response.e_tag().unwrap_or("unknown").to_string();
        let version_id = response.version_id().map(|v| v.to_string());

        let location = format!("s3://{bucket_name}/{object_key}");

        let upload_result = UploadResult {
            bucket: bucket_name.to_string(),
            key: object_key.to_string(),
            etag,
            location,
            version_id,
            file_size: file_size as u64,
            content_type,
            upload_id: None,
        };

        info!(
            "File upload completed successfully: {} bytes uploaded to s3://{}/{}",
            file_size, bucket_name, object_key
        );

        Ok(upload_result)
    }
}

/// Use a retryable SDK file stream and derive Content-Length from that stream.
pub(super) async fn open_upload_stream(local_path: &str) -> Result<(PathBuf, ByteStream, i64)> {
    let path = tokio::fs::canonicalize(local_path)
        .await
        .with_context(|| format!("Failed to resolve file path: {local_path}"))?;
    let metadata = tokio::fs::metadata(&path)
        .await
        .with_context(|| format!("Failed to read file metadata: {local_path}"))?;
    anyhow::ensure!(metadata.is_file(), "Path is not a file: {local_path}");
    let stream = ByteStream::from_path(&path)
        .await
        .with_context(|| format!("Failed to open file for streaming: {local_path}"))?;
    let length = i64::try_from(stream.size_hint().0)
        .context("File size exceeds the S3 Content-Length range")?;
    Ok((path, stream, length))
}
