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
use serde::{Deserialize, Serialize};
use tracing::info;

use super::{Checksum, S3Client};

/// Result payload for a single multipart part upload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadedPart {
    pub part_number: i32,
    pub etag: String,
    pub size: u64,
}

/// Options of one part uploaded from a file.
#[derive(Debug, Clone, Default)]
pub struct UploadPartOptions {
    /// Algorithm the part is checksummed with; the SDK computes the value.
    /// A multipart upload created with a checksum algorithm only accepts
    /// parts that carry a checksum of that same algorithm.
    pub checksum_algorithm: Option<String>,
}

impl S3Client {
    /// Upload a local file as a single multipart part, with no checksum of
    /// its own named.
    pub async fn upload_part_from_file(
        &self,
        local_path: &str,
        bucket_name: &str,
        object_key: &str,
        upload_id: &str,
        part_number: i32,
    ) -> Result<UploadedPart> {
        self.upload_part(
            local_path,
            bucket_name,
            object_key,
            upload_id,
            part_number,
            UploadPartOptions::default(),
        )
        .await
    }

    /// Upload a local file as a single multipart part.
    ///
    /// The whole file is sent as one part identified by `part_number`
    /// (1-10000). Record the returned ETag for the completion call. When the
    /// multipart upload was created with a checksum algorithm, the part needs
    /// the same one in `options`: S3 requires it, and RustFS answers a part
    /// without it with an internal error.
    pub async fn upload_part(
        &self,
        local_path: &str,
        bucket_name: &str,
        object_key: &str,
        upload_id: &str,
        part_number: i32,
        options: UploadPartOptions,
    ) -> Result<UploadedPart> {
        self.upload_part_with_checksum(
            local_path,
            bucket_name,
            object_key,
            upload_id,
            part_number,
            options,
        )
        .await
        .map(|(part, _)| part)
    }

    /// Upload a part and return the checksum S3 returned for completion.
    pub async fn upload_part_with_checksum(
        &self,
        local_path: &str,
        bucket_name: &str,
        object_key: &str,
        upload_id: &str,
        part_number: i32,
        options: UploadPartOptions,
    ) -> Result<(UploadedPart, Option<Checksum>)> {
        self.upload_part_with_sse(
            local_path,
            bucket_name,
            object_key,
            upload_id,
            part_number,
            options,
            (None, None),
        )
        .await
    }

    /// Upload a part and return its checksum when the backend provides one.
    /// For an SSE-C destination, pass the (algorithm, Base64 key) pair from initiation.
    #[allow(clippy::too_many_arguments)]
    pub async fn upload_part_with_sse(
        &self,
        local_path: &str,
        bucket_name: &str,
        object_key: &str,
        upload_id: &str,
        part_number: i32,
        options: UploadPartOptions,
        sse: (Option<&str>, Option<&str>),
    ) -> Result<(UploadedPart, Option<Checksum>)> {
        let sse = super::validate_sse_pair("sse_customer", sse.0, sse.1)?;
        if sse.is_some() {
            self.ensure_multipart_sse_transport()?;
        }
        info!(
            "Uploading part {} for multipart upload '{}': '{}' -> s3://{}/{}",
            part_number, upload_id, local_path, bucket_name, object_key
        );

        super::ensure_part_number(part_number)?;
        if let Some(algorithm) = &options.checksum_algorithm {
            super::upload_options::validate_checksum_algorithm(algorithm)?;
        }

        let (_, byte_stream, size) = super::upload_file::open_upload_stream(local_path).await?;

        let mut request = self
            .client
            .upload_part()
            .bucket(bucket_name)
            .key(object_key)
            .upload_id(upload_id)
            .part_number(part_number)
            .content_length(size)
            .body(byte_stream);
        // The SDK computes the checksum of the streamed part while it sends.
        if let Some(algorithm) = &options.checksum_algorithm {
            request = request.checksum_algorithm(algorithm.as_str().into());
        }

        if let Some(sse) = sse {
            request = request
                .sse_customer_algorithm(sse.algorithm)
                .sse_customer_key(sse.key)
                .sse_customer_key_md5(sse.key_md5.as_str());
        }

        let response = request.send().await.context(format!(
            "Failed to upload part {part_number} for s3://{bucket_name}/{object_key}"
        ))?;

        let etag = response
            .e_tag
            .context("S3 did not return an ETag for the uploaded part")?;
        let checksum = super::upload_options::part_checksum(
            options.checksum_algorithm.as_deref(),
            [
                response.checksum_crc32,
                response.checksum_crc32_c,
                response.checksum_sha1,
                response.checksum_sha256,
                response.checksum_crc64_nvme,
            ],
        );

        info!(
            "Part {} uploaded successfully ({} bytes, ETag {})",
            part_number, size, etag
        );

        Ok((
            UploadedPart {
                part_number,
                etag,
                size: size as u64,
            },
            checksum,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_uploaded_part_serialization() {
        let part = UploadedPart {
            part_number: 1,
            etag: "\"etag1\"".to_string(),
            size: 5 * 1024 * 1024,
        };
        let json = serde_json::to_string(&part).unwrap();
        let deserialized: UploadedPart = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.part_number, 1);
        assert_eq!(deserialized.size, 5 * 1024 * 1024);
    }
}
