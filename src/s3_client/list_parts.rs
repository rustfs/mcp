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
use aws_sdk_s3::{primitives::DateTimeFormat, types::Part};
use serde::{Deserialize, Serialize};
use tracing::debug;

use super::{Checksum, S3Client, upload_options::part_checksum};

/// Information about an already-uploaded part.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartInfo {
    pub part_number: i32,
    pub etag: Option<String>,
    pub size: Option<i64>,
    pub last_modified: Option<String>,
}

impl S3Client {
    /// List the parts uploaded so far for a multipart upload.
    pub async fn list_parts(
        &self,
        bucket_name: &str,
        object_key: &str,
        upload_id: &str,
    ) -> Result<Vec<PartInfo>> {
        self.list_parts_as(bucket_name, object_key, upload_id, PartInfo::from)
            .await
    }

    /// List uploaded parts with their backend checksums when available.
    pub async fn list_parts_with_checksums(
        &self,
        bucket_name: &str,
        object_key: &str,
        upload_id: &str,
    ) -> Result<Vec<(PartInfo, Option<Checksum>)>> {
        self.list_parts_as(bucket_name, object_key, upload_id, |mut part| {
            let checksum = part_checksum([
                part.checksum_crc32.take(),
                part.checksum_crc32_c.take(),
                part.checksum_sha1.take(),
                part.checksum_sha256.take(),
                part.checksum_crc64_nvme.take(),
            ]);
            (PartInfo::from(part), checksum)
        })
        .await
    }

    async fn list_parts_as<T>(
        &self,
        bucket_name: &str,
        object_key: &str,
        upload_id: &str,
        mut project: impl FnMut(Part) -> T,
    ) -> Result<Vec<T>> {
        debug!(
            "Listing parts for multipart upload '{}': s3://{}/{}",
            upload_id, bucket_name, object_key
        );

        let mut parts = Vec::new();
        let mut request = self
            .client
            .list_parts()
            .bucket(bucket_name)
            .key(object_key)
            .upload_id(upload_id);

        // S3 returns at most 1,000 parts per page; follow the part number
        // marker while the response is truncated so the caller always sees
        // the complete inventory.
        loop {
            let mut response = request.send().await.with_context(|| {
                format!("Failed to list parts for s3://{bucket_name}/{object_key}")
            })?;

            parts.extend(
                response
                    .parts
                    .take()
                    .unwrap_or_default()
                    .into_iter()
                    .map(&mut project),
            );

            match response.is_truncated() {
                Some(true) => match response.next_part_number_marker() {
                    Some(marker) => {
                        request = self
                            .client
                            .list_parts()
                            .bucket(bucket_name)
                            .key(object_key)
                            .upload_id(upload_id)
                            .part_number_marker(marker);
                    }
                    None => break,
                },
                _ => break,
            }
        }

        debug!("Found {} part(s)", parts.len());

        Ok(parts)
    }
}

impl From<Part> for PartInfo {
    fn from(part: Part) -> Self {
        Self {
            part_number: part.part_number.unwrap_or_default(),
            etag: part.e_tag,
            size: part.size,
            last_modified: part
                .last_modified
                .and_then(|date| date.fmt(DateTimeFormat::DateTime).ok()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_part_info_serialization() {
        let info = PartInfo {
            part_number: 2,
            etag: Some("\"etag2\"".to_string()),
            size: Some(1024),
            last_modified: Some("2026-11-25T00:00:00Z".to_string()),
        };
        let json = serde_json::to_string(&info).unwrap();
        let deserialized: PartInfo = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.etag, Some("\"etag2\"".to_string()));
    }
}
