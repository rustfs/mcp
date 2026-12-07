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

use anyhow::Result;
use aws_sdk_s3::types::{ChecksumType, CompletedMultipartUpload, CompletedPart};
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use tracing::info;

use super::{Checksum, S3Client, ensure_part_number, object_attributes::checksums_from_fields};

/// Result payload for completing a multipart upload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompletedMultipartResult {
    pub bucket: String,
    pub key: String,
    pub location: Option<String>,
    pub etag: Option<String>,
    pub version_id: Option<String>,
    /// Checksums of the assembled object, not of an individual part.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checksums: Vec<Checksum>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checksum_type: Option<String>,
}

/// Options that apply only at multipart completion, not at initiation.
#[derive(Default)]
pub(crate) struct MultipartCompletionOptions<'a> {
    pub(crate) sse: (Option<&'a str>, Option<&'a str>),
    pub(crate) expected_checksum: Option<&'a Checksum>,
    pub(crate) if_match: Option<&'a str>,
    pub(crate) if_none_match: Option<&'a str>,
}

impl MultipartCompletionOptions<'_> {
    fn validate_conditions(&self) -> Result<()> {
        anyhow::ensure!(
            self.if_match.is_none() || self.if_none_match.is_none(),
            "Set only one of if_match or if_none_match for multipart completion"
        );
        anyhow::ensure!(
            self.if_match.is_none_or(|etag| !etag.trim().is_empty()),
            "if_match must not be empty"
        );
        anyhow::ensure!(
            self.if_none_match.is_none_or(|value| value == "*"),
            "if_none_match must be \"*\" for multipart completion"
        );
        Ok(())
    }
}

impl S3Client {
    /// Complete a multipart upload from the collected parts.
    ///
    /// Parts are sorted by part number ascending, as S3 requires.
    pub async fn complete_multipart_upload(
        &self,
        bucket_name: &str,
        object_key: &str,
        upload_id: &str,
        mut parts: Vec<(i32, String)>,
    ) -> Result<CompletedMultipartResult> {
        parts.sort_unstable_by_key(|(number, _)| *number);
        self.complete_sorted_multipart_parts(
            bucket_name,
            object_key,
            upload_id,
            parts.into_iter().map(|(number, etag)| (number, etag, None)),
            MultipartCompletionOptions::default(),
        )
        .await
    }

    /// Complete an upload using the checksums returned when its parts were uploaded.
    pub async fn complete_multipart_upload_with_checksums(
        &self,
        bucket_name: &str,
        object_key: &str,
        upload_id: &str,
        parts: Vec<(i32, String, Option<Checksum>)>,
    ) -> Result<CompletedMultipartResult> {
        self.complete_multipart_upload_with_sse(
            bucket_name,
            object_key,
            upload_id,
            parts,
            (None, None),
        )
        .await
    }

    /// Complete a multipart upload using part ETags and available checksums.
    /// Parts are sorted by part number. For SSE-C, pass the (algorithm, Base64 key)
    /// pair from initiation.
    pub async fn complete_multipart_upload_with_sse(
        &self,
        bucket_name: &str,
        object_key: &str,
        upload_id: &str,
        parts: Vec<(i32, String, Option<Checksum>)>,
        sse: (Option<&str>, Option<&str>),
    ) -> Result<CompletedMultipartResult> {
        self.complete_multipart_upload_with_expected_checksum(
            bucket_name,
            object_key,
            upload_id,
            parts,
            sse,
            None,
        )
        .await
    }

    /// Complete a FULL_OBJECT multipart upload with an independently expected CRC.
    /// Existing callers can omit the expected digest.
    pub async fn complete_multipart_upload_with_expected_checksum(
        &self,
        bucket_name: &str,
        object_key: &str,
        upload_id: &str,
        mut parts: Vec<(i32, String, Option<Checksum>)>,
        sse: (Option<&str>, Option<&str>),
        expected_checksum: Option<&Checksum>,
    ) -> Result<CompletedMultipartResult> {
        parts.sort_unstable_by_key(|(number, _, _)| *number);
        self.complete_sorted_multipart_parts(
            bucket_name,
            object_key,
            upload_id,
            parts.into_iter(),
            MultipartCompletionOptions {
                sse,
                expected_checksum,
                ..Default::default()
            },
        )
        .await
    }

    /// Consume a part-number-ordered iterator and build the SDK input once.
    pub(crate) async fn complete_sorted_multipart_parts(
        &self,
        bucket_name: &str,
        object_key: &str,
        upload_id: &str,
        parts: impl ExactSizeIterator<Item = (i32, String, Option<Checksum>)> + Send,
        options: MultipartCompletionOptions<'_>,
    ) -> Result<CompletedMultipartResult> {
        options.validate_conditions()?;
        let sse = super::validate_sse_pair("sse_customer", options.sse.0, options.sse.1)?;
        if sse.is_some() {
            self.ensure_multipart_sse_transport()?;
        }
        info!(
            "Completing multipart upload '{}' with {} part(s): s3://{}/{}",
            upload_id,
            parts.len(),
            bucket_name,
            object_key
        );

        let parts = build_sorted_parts(parts)?;
        let completed_upload = CompletedMultipartUpload::builder()
            .set_parts(Some(parts))
            .build();

        let mut request = self
            .client
            .complete_multipart_upload()
            .bucket(bucket_name)
            .key(object_key)
            .upload_id(upload_id)
            .multipart_upload(completed_upload)
            .set_if_match(options.if_match.map(str::to_owned))
            .set_if_none_match(options.if_none_match.map(str::to_owned));
        if let Some(sse) = sse {
            request = request
                .sse_customer_algorithm(sse.algorithm)
                .sse_customer_key(sse.key)
                .sse_customer_key_md5(sse.key_md5.as_str());
        }
        if let Some(checksum) = options.expected_checksum {
            let value_len = match checksum.algorithm.as_str() {
                "CRC32" | "CRC32C" => 4,
                "CRC64NVME" => 8,
                _ => {
                    anyhow::bail!("expected_checksum algorithm must be CRC32, CRC32C or CRC64NVME")
                }
            };
            anyhow::ensure!(
                base64::engine::general_purpose::STANDARD
                    .decode(&checksum.value)
                    .is_ok_and(|raw| raw.len() == value_len),
                "expected_checksum value must be the standard Base64 encoding of {value_len} bytes"
            );
            request = request.checksum_type(ChecksumType::FullObject);
            request = match checksum.algorithm.as_str() {
                "CRC32" => request.checksum_crc32(&checksum.value),
                "CRC32C" => request.checksum_crc32_c(&checksum.value),
                "CRC64NVME" => request.checksum_crc64_nvme(&checksum.value),
                _ => unreachable!("algorithm validated above"),
            };
        }
        let response = request.send().await.map_err(|error| {
            let target = format!("s3://{bucket_name}/{object_key}");
            let status = error.raw_response().map(|response| response.status().as_u16());
            let conditional = options.if_match.is_some() || options.if_none_match.is_some();
            let context = match (conditional, status) {
                (true, Some(412)) => format!(
                    "Destination precondition failed (HTTP 412) for {target}. Check the current object before deciding whether to try again"
                ),
                (true, Some(409)) => format!(
                    "Multipart completion conflict (HTTP 409) for {target}. Check the current object and the backend's instructions before starting a new upload or retrying"
                ),
                _ => format!("Failed to complete multipart upload for {target}"),
            };
            anyhow::Error::new(error).context(context)
        })?;

        info!("Multipart upload completed successfully");

        let checksums = checksums_from_fields([
            ("CRC32", response.checksum_crc32()),
            ("CRC32C", response.checksum_crc32_c()),
            ("CRC64NVME", response.checksum_crc64_nvme()),
            ("SHA1", response.checksum_sha1()),
            ("SHA256", response.checksum_sha256()),
            ("SHA512", response.checksum_sha512()),
            ("MD5", response.checksum_md5()),
            ("XXHASH64", response.checksum_xxhash64()),
            ("XXHASH3", response.checksum_xxhash3()),
            ("XXHASH128", response.checksum_xxhash128()),
        ]);
        let checksum_type = response
            .checksum_type()
            .map(|kind| kind.as_str().to_string());

        Ok(CompletedMultipartResult {
            bucket: bucket_name.to_string(),
            key: object_key.to_string(),
            location: response.location,
            etag: response.e_tag,
            version_id: response.version_id,
            checksums,
            checksum_type,
        })
    }
}

fn build_sorted_parts(
    parts: impl ExactSizeIterator<Item = (i32, String, Option<Checksum>)>,
) -> Result<Vec<CompletedPart>> {
    anyhow::ensure!(
        parts.len() != 0,
        "No parts provided; at least one uploaded part is required"
    );
    let mut previous = 0;
    let mut completed = Vec::with_capacity(parts.len());
    for (number, etag, checksum) in parts {
        if number <= previous {
            ensure_part_number(number)?;
            anyhow::bail!("Multipart completion contains a duplicate or out-of-order part number");
        }
        previous = number;
        let mut part = CompletedPart::builder().part_number(number).e_tag(etag);
        if let Some(Checksum { algorithm, value }) = checksum {
            anyhow::ensure!(!value.is_empty(), "Part {number} checksum is empty");
            part = match algorithm.as_str() {
                "CRC32" => part.checksum_crc32(value),
                "CRC32C" => part.checksum_crc32_c(value),
                "CRC64NVME" => part.checksum_crc64_nvme(value),
                "SHA1" => part.checksum_sha1(value),
                "SHA256" => part.checksum_sha256(value),
                _ => anyhow::bail!(
                    "Unsupported multipart checksum algorithm '{algorithm}' for part {number}"
                ),
            };
        }
        completed.push(part.build());
    }
    ensure_part_number(previous)?;
    Ok(completed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_completed_multipart_result_serialization() {
        let old = serde_json::json!({
            "bucket": "test-bucket",
            "key": "big/video.mp4",
            "location": "https://example.com/test-bucket/big/video.mp4",
            "etag": "\"combined-etag\"",
            "version_id": null,
        });
        let completed: CompletedMultipartResult = serde_json::from_value(old.clone()).unwrap();
        assert!(completed.checksums.is_empty());
        assert!(completed.checksum_type.is_none());
        assert_eq!(serde_json::to_value(completed).unwrap(), old);
    }
}
