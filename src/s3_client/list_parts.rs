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
        self.list_parts_as(
            bucket_name,
            object_key,
            upload_id,
            (None, None),
            |part, _| PartInfo::from(part),
        )
        .await
    }

    /// List uploaded parts with their backend checksums when available.
    pub async fn list_parts_with_checksums(
        &self,
        bucket_name: &str,
        object_key: &str,
        upload_id: &str,
    ) -> Result<Vec<(PartInfo, Option<Checksum>)>> {
        self.list_parts_with_sse(bucket_name, object_key, upload_id, (None, None))
            .await
    }

    /// List all uploaded parts and their available checksums. For an SSE-C upload,
    /// the supplied (algorithm, Base64 key) pair is sent on every page.
    pub async fn list_parts_with_sse(
        &self,
        bucket_name: &str,
        object_key: &str,
        upload_id: &str,
        sse: (Option<&str>, Option<&str>),
    ) -> Result<Vec<(PartInfo, Option<Checksum>)>> {
        self.list_parts_as(
            bucket_name,
            object_key,
            upload_id,
            sse,
            |mut part, algorithm| {
                let checksum = part_checksum(
                    algorithm,
                    [
                        part.checksum_crc32.take(),
                        part.checksum_crc32_c.take(),
                        part.checksum_sha1.take(),
                        part.checksum_sha256.take(),
                        part.checksum_crc64_nvme.take(),
                    ],
                );
                (PartInfo::from(part), checksum)
            },
        )
        .await
    }

    async fn list_parts_as<T>(
        &self,
        bucket_name: &str,
        object_key: &str,
        upload_id: &str,
        sse: (Option<&str>, Option<&str>),
        mut project: impl FnMut(Part, Option<&str>) -> T,
    ) -> Result<Vec<T>> {
        let sse = super::validate_sse_pair("sse_customer", sse.0, sse.1)?;
        if sse.is_some() {
            self.ensure_multipart_sse_transport()?;
        }
        debug!(
            "Listing parts for multipart upload '{}': s3://{}/{}",
            upload_id, bucket_name, object_key
        );

        let mut parts = Vec::new();
        let mut marker = None;
        let mut last_marker = 0;
        let mut checksum_algorithm = None;

        // S3 returns at most 1,000 parts per page; follow the part number
        // marker while the response is truncated so the caller always sees
        // the complete inventory.
        loop {
            let mut request = self
                .client
                .list_parts()
                .bucket(bucket_name)
                .key(object_key)
                .upload_id(upload_id)
                .set_part_number_marker(marker.take());
            if let Some(sse) = &sse {
                request = request
                    .sse_customer_algorithm(sse.algorithm)
                    .sse_customer_key(sse.key)
                    .sse_customer_key_md5(sse.key_md5.as_str());
            }
            let mut response = request.send().await.with_context(|| {
                format!("Failed to list parts for s3://{bucket_name}/{object_key}")
            })?;

            if let Some(algorithm) = response.checksum_algorithm.take() {
                anyhow::ensure!(
                    checksum_algorithm
                        .as_ref()
                        .is_none_or(|previous| previous == &algorithm),
                    "ListParts changed its checksum algorithm between pages"
                );
                checksum_algorithm = Some(algorithm);
            }
            let algorithm = checksum_algorithm
                .as_ref()
                .map(|algorithm| algorithm.as_str());
            let mut last_part = last_marker;
            for part in response.parts.take().unwrap_or_default() {
                let number = part
                    .part_number
                    .context("ListParts response omitted a part number")?;
                super::ensure_part_number(number).context("Invalid ListParts part number")?;
                anyhow::ensure!(
                    number > last_part,
                    "ListParts returned a duplicate or out-of-order part number"
                );
                last_part = number;
                parts.push(project(part, algorithm));
            }

            if response.is_truncated != Some(true) {
                break;
            }
            let next = response
                .next_part_number_marker
                .context("Truncated ListParts response omitted the next part number marker")?;
            let next_number = next
                .parse::<i32>()
                .context("Invalid ListParts part number marker")?;
            super::ensure_part_number(next_number)
                .context("Invalid ListParts part number marker")?;
            anyhow::ensure!(
                next_number > last_marker,
                "ListParts did not advance its part number marker"
            );
            anyhow::ensure!(
                last_part == last_marker || next_number == last_part,
                "ListParts marker did not match the last part on the page"
            );
            last_marker = next_number;
            marker = Some(next);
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
    use crate::s3_client::fake_s3::{Answer, FakeS3};

    #[tokio::test]
    async fn list_parts_uses_negotiated_checksum_across_pages() {
        let backend = FakeS3::start(|request| {
            if request.query("part-number-marker") == Some("1") {
                return Answer::ok(
                    "<ListPartsResult><IsTruncated>false</IsTruncated><Part><PartNumber>2</PartNumber><ETag>two</ETag><ChecksumCRC32>other</ChecksumCRC32><ChecksumSHA256>second</ChecksumSHA256></Part></ListPartsResult>",
                );
            }
            Answer::ok(
                "<ListPartsResult><IsTruncated>true</IsTruncated><NextPartNumberMarker>1</NextPartNumberMarker><ChecksumAlgorithm>SHA256</ChecksumAlgorithm><Part><PartNumber>1</PartNumber><ETag>one</ETag><ChecksumCRC32>other</ChecksumCRC32><ChecksumSHA256>first</ChecksumSHA256></Part></ListPartsResult>",
            )
        });
        let client = S3Client::for_endpoint(backend.endpoint());
        let parts = client
            .list_parts_with_checksums("bucket", "key", "upload-1")
            .await
            .unwrap();
        assert_eq!(parts.len(), 2);
        let checksum = parts[0].1.as_ref().unwrap();
        assert_eq!(
            (checksum.algorithm.as_str(), checksum.value.as_str()),
            ("SHA256", "first")
        );
        assert_eq!(parts[1].0.part_number, 2);
        assert_eq!(parts[1].1.as_ref().unwrap().value, "second");
        assert_eq!(backend.requests().len(), 2);
    }

    #[tokio::test]
    async fn list_parts_rejects_truncated_results_that_cannot_advance() {
        for (marker, requests) in [
            ("", 1),
            ("<NextPartNumberMarker>1</NextPartNumberMarker>", 2),
            ("<NextPartNumberMarker>10001</NextPartNumberMarker>", 1),
        ] {
            let backend = FakeS3::start(move |_| {
                Answer::ok(format!(
                    "<ListPartsResult><IsTruncated>true</IsTruncated>{marker}</ListPartsResult>"
                ))
            });
            let client = S3Client::for_endpoint(backend.endpoint());
            let result = client
                .list_parts("bucket", "key", "upload-1")
                .await
                .unwrap_err();
            assert!(result.to_string().contains("part number marker"));
            assert_eq!(backend.requests().len(), requests);
        }
    }

    #[tokio::test]
    async fn list_parts_rejects_malformed_part_numbers_and_skipping_markers() {
        for (body, expected) in [
            (
                "<Part><ETag>no-number</ETag></Part>",
                "omitted a part number",
            ),
            (
                "<Part><PartNumber>1</PartNumber></Part><Part><PartNumber>1</PartNumber></Part>",
                "duplicate or out-of-order",
            ),
            (
                "<Part><PartNumber>10001</PartNumber></Part>",
                "Invalid ListParts part number",
            ),
            (
                "<IsTruncated>true</IsTruncated><NextPartNumberMarker>4</NextPartNumberMarker><Part><PartNumber>2</PartNumber></Part>",
                "marker did not match",
            ),
        ] {
            let backend = FakeS3::start(move |_| {
                Answer::ok(format!("<ListPartsResult>{body}</ListPartsResult>"))
            });
            let client = S3Client::for_endpoint(backend.endpoint());
            let error = client
                .list_parts("bucket", "key", "upload-1")
                .await
                .unwrap_err();
            assert!(format!("{error:#}").contains(expected), "{error:#}");
            assert_eq!(backend.requests().len(), 1);
        }
    }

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
