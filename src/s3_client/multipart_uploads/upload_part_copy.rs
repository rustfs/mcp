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
use aws_sdk_s3::operation::upload_part_copy::UploadPartCopyOutput;
use aws_sdk_s3::primitives::{DateTime, DateTimeFormat};
use serde::{Deserialize, Serialize};
use tracing::{debug, info};

use super::super::copy_source::copy_source_header;
use super::super::upload_options::{parse_amz_date, validate_sse_pair};
use super::super::{Checksum, S3Client, ensure_part_number, upload_options::part_checksum};

/// Inclusive byte range of the source object copied into one part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CopyRange {
    /// Offset of the first byte copied, zero-based.
    pub start: u64,
    /// Offset of the last byte copied.
    pub end: u64,
}

/// Result payload for one part uploaded by a server-side copy.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CopiedPart {
    pub part_number: i32,
    pub etag: String,
    /// Byte count of a successful ranged copy. Whole-object copies report no size.
    pub size: Option<i64>,
    pub last_modified: Option<String>,
}

impl CopyRange {
    /// Parse a range written as `"<start>-<end>"`, e.g. `"0-5242879"`.
    ///
    /// Both offsets must be non-negative integers; surrounding whitespace is
    /// ignored. Everything else is rejected, including HTTP range syntax such
    /// as `"bytes=0-9"` and the suffix form `"-500"`.
    pub fn parse(input: &str) -> Result<Self> {
        let (start, end) = input.trim().split_once('-').ok_or_else(|| {
            invalid_range(
                input,
                "it is missing the '-' between the start and end offsets",
            )
        })?;

        let start = parse_offset(start, "start", input)?;
        let end = parse_offset(end, "end", input)?;

        if start > end {
            return Err(invalid_range(
                input,
                &format!("the start offset {start} is greater than the end offset {end}"),
            ));
        }

        Ok(Self { start, end })
    }

    /// `x-amz-copy-source-range` header value for this range.
    pub fn to_header(self) -> String {
        format!("bytes={}-{}", self.start, self.end)
    }

    fn byte_count(self) -> Option<i64> {
        let count = self.end.checked_sub(self.start)?.checked_add(1)?;
        i64::try_from(count).ok()
    }
}

/// Explain that `input` is not a range of the form `"<start>-<end>"`.
fn invalid_range(input: &str, reason: &str) -> anyhow::Error {
    anyhow::anyhow!(
        "Invalid range '{input}': {reason}; expected \"<start>-<end>\", e.g. \"0-5242879\""
    )
}

/// Parse one offset of range `input`. Digits only: a sign, whitespace, or a
/// `bytes=` prefix would make the offset something else entirely.
fn parse_offset(offset: &str, name: &str, input: &str) -> Result<u64> {
    if offset.is_empty() || !offset.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(invalid_range(
            input,
            &format!("the {name} offset '{offset}' is not a non-negative integer"),
        ));
    }

    offset
        .parse()
        .map_err(|_| invalid_range(input, &format!("the {name} offset is too large")))
}

fn format_timestamp(dt: &DateTime) -> String {
    dt.fmt(DateTimeFormat::DateTime).unwrap_or_default()
}

/// Extract the details of the copied part from an `UploadPartCopy` response.
fn copied_part(part_number: i32, response: &UploadPartCopyOutput) -> Result<CopiedPart> {
    let etag = response
        .copy_part_result()
        .and_then(|result| result.e_tag())
        .context("S3 did not return an ETag for the copied part")?;

    Ok(CopiedPart {
        part_number,
        etag: etag.to_string(),
        // S3 reports no size for a copied part, so none is made up here.
        size: None,
        last_modified: response
            .copy_part_result()
            .and_then(|result| result.last_modified())
            .map(format_timestamp),
    })
}

pub(crate) struct PartCopyReceipt {
    pub(crate) part: CopiedPart,
    pub(crate) checksum: Option<Checksum>,
    pub(crate) source_version_id: Option<String>,
}

/// Conditions evaluated against the selected source revision by S3.
#[derive(Default)]
pub(crate) struct PartCopySourceConditions<'a> {
    pub(crate) if_match: Option<&'a str>,
    pub(crate) if_none_match: Option<&'a str>,
    pub(crate) modified_since: Option<&'a str>,
    pub(crate) unmodified_since: Option<&'a str>,
}

impl S3Client {
    /// Upload one part of a multipart upload by copying an existing object
    /// server-side: either the whole object or an inclusive byte `range` of
    /// it. Record the returned ETag for the completion call. The storage
    /// computes the checksum of a copied part itself, so a multipart upload
    /// created with a checksum algorithm needs nothing extra here.
    // Each parameter maps to one header of S3's UploadPartCopy request, so
    // the call keeps them separate instead of hiding them in a struct.
    #[allow(clippy::too_many_arguments)]
    pub async fn upload_part_copy(
        &self,
        bucket_name: &str,
        object_key: &str,
        upload_id: &str,
        part_number: i32,
        source_bucket: &str,
        source_key: &str,
        source_version_id: Option<&str>,
        range: Option<CopyRange>,
    ) -> Result<CopiedPart> {
        self.upload_part_copy_with_checksum(
            bucket_name,
            object_key,
            upload_id,
            part_number,
            source_bucket,
            source_key,
            source_version_id,
            range,
        )
        .await
        .map(|(part, _)| part)
    }

    /// Copy a part and return the checksum S3 returned for completion.
    #[allow(clippy::too_many_arguments)]
    pub async fn upload_part_copy_with_checksum(
        &self,
        bucket_name: &str,
        object_key: &str,
        upload_id: &str,
        part_number: i32,
        source_bucket: &str,
        source_key: &str,
        source_version_id: Option<&str>,
        range: Option<CopyRange>,
    ) -> Result<(CopiedPart, Option<Checksum>)> {
        self.upload_part_copy_with_source_encryption(
            bucket_name,
            object_key,
            upload_id,
            part_number,
            source_bucket,
            source_key,
            source_version_id,
            range,
            None,
            None,
        )
        .await
    }

    /// Copy a part from an optional SSE-C source and return its checksum.
    #[allow(clippy::too_many_arguments)]
    pub async fn upload_part_copy_with_source_encryption(
        &self,
        bucket_name: &str,
        object_key: &str,
        upload_id: &str,
        part_number: i32,
        source_bucket: &str,
        source_key: &str,
        source_version_id: Option<&str>,
        range: Option<CopyRange>,
        copy_source_sse_customer_algorithm: Option<&str>,
        copy_source_sse_customer_key: Option<&str>,
    ) -> Result<(CopiedPart, Option<Checksum>)> {
        self.upload_part_copy_with_encryption(
            bucket_name,
            object_key,
            upload_id,
            part_number,
            source_bucket,
            source_key,
            source_version_id,
            range,
            copy_source_sse_customer_algorithm,
            copy_source_sse_customer_key,
            (None, None),
        )
        .await
    }

    /// Copy a part and return its available checksum. For an SSE-C destination,
    /// pass the (algorithm, Base64 key) pair from initiation in `destination_sse`.
    /// The `copy_source_sse_customer_*` parameters describe the source object.
    #[allow(clippy::too_many_arguments)]
    pub async fn upload_part_copy_with_encryption(
        &self,
        bucket_name: &str,
        object_key: &str,
        upload_id: &str,
        part_number: i32,
        source_bucket: &str,
        source_key: &str,
        source_version_id: Option<&str>,
        range: Option<CopyRange>,
        copy_source_sse_customer_algorithm: Option<&str>,
        copy_source_sse_customer_key: Option<&str>,
        destination_sse: (Option<&str>, Option<&str>),
    ) -> Result<(CopiedPart, Option<Checksum>)> {
        self.upload_part_copy_conditionally(
            bucket_name,
            object_key,
            upload_id,
            part_number,
            source_bucket,
            source_key,
            source_version_id,
            range,
            copy_source_sse_customer_algorithm,
            copy_source_sse_customer_key,
            destination_sse,
            PartCopySourceConditions::default(),
        )
        .await
        .map(|receipt| (receipt.part, receipt.checksum))
    }

    /// Copy a part with source conditions on the same request as version, range and SSE-C.
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn upload_part_copy_conditionally(
        &self,
        bucket_name: &str,
        object_key: &str,
        upload_id: &str,
        part_number: i32,
        source_bucket: &str,
        source_key: &str,
        source_version_id: Option<&str>,
        range: Option<CopyRange>,
        copy_source_sse_customer_algorithm: Option<&str>,
        copy_source_sse_customer_key: Option<&str>,
        destination_sse: (Option<&str>, Option<&str>),
        conditions: PartCopySourceConditions<'_>,
    ) -> Result<PartCopyReceipt> {
        info!(
            "Copying part {} for multipart upload '{}': s3://{}/{} -> s3://{}/{}",
            part_number, upload_id, source_bucket, source_key, bucket_name, object_key
        );

        ensure_part_number(part_number)?;
        let source_encryption = validate_sse_pair(
            "copy_source_sse_customer",
            copy_source_sse_customer_algorithm,
            copy_source_sse_customer_key,
        )?;

        let destination_sse =
            validate_sse_pair("sse_customer", destination_sse.0, destination_sse.1)?;
        if source_encryption.is_some() || destination_sse.is_some() {
            self.ensure_multipart_sse_transport()?;
        }
        let modified_since = conditions
            .modified_since
            .map(parse_amz_date)
            .transpose()
            .context("Invalid copy_source_if_modified_since")?;
        let unmodified_since = conditions
            .unmodified_since
            .map(parse_amz_date)
            .transpose()
            .context("Invalid copy_source_if_unmodified_since")?;
        let mut request = self
            .client
            .upload_part_copy()
            .set_copy_source_if_match(conditions.if_match.map(str::to_owned))
            .set_copy_source_if_none_match(conditions.if_none_match.map(str::to_owned))
            .set_copy_source_if_modified_since(modified_since)
            .set_copy_source_if_unmodified_since(unmodified_since)
            .bucket(bucket_name)
            .key(object_key)
            .upload_id(upload_id)
            .part_number(part_number)
            .copy_source(copy_source_header(
                source_bucket,
                source_key,
                source_version_id,
            ));

        if let Some(pair) = source_encryption {
            request = request
                .copy_source_sse_customer_algorithm(pair.algorithm)
                .copy_source_sse_customer_key(pair.key)
                .copy_source_sse_customer_key_md5(pair.key_md5.as_str());
        }
        if let Some(sse) = destination_sse {
            request = request
                .sse_customer_algorithm(sse.algorithm)
                .sse_customer_key(sse.key)
                .sse_customer_key_md5(sse.key_md5.as_str());
        }
        if let Some(range) = range {
            request = request.copy_source_range(range.to_header());
        }

        debug!("Executing S3 upload_part_copy request");
        let response = request.send().await.map_err(|error| {
            let source = format!("s3://{source_bucket}/{source_key}");
            let status = error.raw_response().map(|response| response.status().as_u16());
            let context = if status == Some(412) {
                format!("Source precondition failed (HTTP 412) for {source}. Verify the source ETag or version before copying more parts")
            } else {
                format!("Failed to copy part {part_number} for s3://{bucket_name}/{object_key} from {source}")
            };
            anyhow::Error::new(error).context(context)
        })?;

        let mut result = copied_part(part_number, &response)?;
        // A successful inclusive-range copy has a known size without a HEAD request.
        result.size = range.and_then(CopyRange::byte_count);

        info!(
            "Part {} uploaded by server-side copy from s3://{}/{} (ETag {})",
            part_number, source_bucket, source_key, result.etag
        );

        let checksum = response.copy_part_result.and_then(|part| {
            part_checksum(
                None,
                [
                    part.checksum_crc32,
                    part.checksum_crc32_c,
                    part.checksum_sha1,
                    part.checksum_sha256,
                    part.checksum_crc64_nvme,
                ],
            )
        });
        Ok(PartCopyReceipt {
            part: result,
            checksum,
            source_version_id: response.copy_source_version_id,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aws_sdk_s3::types::CopyPartResult;

    #[test]
    fn test_copy_range_parse_accepts_inclusive_offsets() {
        assert_eq!(
            CopyRange::parse("0-5242879").unwrap(),
            CopyRange {
                start: 0,
                end: 5_242_879
            }
        );
        assert_eq!(
            CopyRange::parse("6291456-12582911").unwrap(),
            CopyRange {
                start: 6_291_456,
                end: 12_582_911
            }
        );

        // A single byte, and the full 64-bit address space.
        assert_eq!(
            CopyRange::parse("7-7").unwrap(),
            CopyRange { start: 7, end: 7 }
        );
        assert_eq!(
            CopyRange::parse("0-18446744073709551615").unwrap(),
            CopyRange {
                start: 0,
                end: u64::MAX
            }
        );
    }

    #[test]
    fn test_copy_range_parse_ignores_surrounding_whitespace() {
        assert_eq!(
            CopyRange::parse("  0-9\n").unwrap(),
            CopyRange { start: 0, end: 9 }
        );
        assert_eq!(
            CopyRange::parse("\t100-200\t").unwrap(),
            CopyRange {
                start: 100,
                end: 200
            }
        );
    }

    #[test]
    fn test_copy_range_parse_rejects_reversed_offsets() {
        let error = CopyRange::parse("500-100").unwrap_err().to_string();

        assert!(error.contains("Invalid range '500-100'"), "{error}");
        assert!(error.contains("start offset 500"), "{error}");
        assert!(error.contains("end offset 100"), "{error}");
        assert!(error.contains("\"<start>-<end>\""), "{error}");
    }

    #[test]
    fn test_copy_range_parse_rejects_other_formats() {
        for input in [
            // Non-numeric offsets.
            "abc",
            "a-b",
            "1-x",
            "x-1",
            "1.5-2",
            "0x10-20",
            "1_000-2000",
            "+1-2",
            // No dash, or a missing offset.
            "0",
            "",
            "   ",
            "5-",
            "-5",
            // Negative offsets.
            "-5-10",
            "5--10",
            // HTTP range syntax instead of bare offsets.
            "bytes=0-9",
            "bytes=-500",
            "bytes=0-9/",
            // Whitespace inside the range.
            "0 - 5",
            "0- 5",
            "0 -5",
            // Offsets beyond 64 bits.
            "18446744073709551616-1",
            "0-99999999999999999999",
        ] {
            let error = CopyRange::parse(input).unwrap_err().to_string();
            assert!(error.contains("\"<start>-<end>\""), "{input:?}: {error}");
        }
    }

    #[test]
    fn test_copy_range_to_header() {
        assert_eq!(
            CopyRange {
                start: 0,
                end: 5_242_879
            }
            .to_header(),
            "bytes=0-5242879"
        );
        assert_eq!(
            CopyRange {
                start: 6_291_456,
                end: 12_582_911
            }
            .to_header(),
            "bytes=6291456-12582911"
        );

        for input in ["0-5242879", "6291456-12582911", "0-0"] {
            assert_eq!(
                CopyRange::parse(input).unwrap().to_header(),
                format!("bytes={input}")
            );
        }
    }

    #[test]
    fn test_copy_source_header_without_version() {
        assert_eq!(
            copy_source_header("src", "plain.txt", None),
            "src/plain.txt"
        );

        assert_eq!(
            copy_source_header("src", "with spaces/文件 name.txt", None),
            "src/with%20spaces/%E6%96%87%E4%BB%B6%20name.txt"
        );

        // Characters that would otherwise read as separators are encoded.
        assert_eq!(
            copy_source_header("src", "special~chars_-.,()", None),
            "src/special~chars_-.%2C%28%29"
        );
        assert_eq!(
            copy_source_header("src", "a?b=c&d.txt", None),
            "src/a%3Fb%3Dc%26d.txt"
        );
    }

    #[test]
    fn test_copy_source_header_with_version() {
        assert_eq!(
            copy_source_header(
                "src",
                "a.txt",
                Some("3sL4kqtJlcpXroDTDmJ+rmSpXd3dIbrHY+MTRCxf3vjVBH40Nr8X8gdRQBpUMLUo")
            ),
            "src/a.txt?versionId=3sL4kqtJlcpXroDTDmJ%2BrmSpXd3dIbrHY%2BMTRCxf3vjVBH40Nr8X8gdRQBpUMLUo"
        );

        // The version ID follows the key, and its `/` is encoded.
        assert_eq!(
            copy_source_header("src", "with spaces/a b.txt", Some("a/b=c")),
            "src/with%20spaces/a%20b.txt?versionId=a%2Fb%3Dc"
        );
    }

    #[test]
    fn test_ensure_part_number_accepts_the_full_range_only() {
        assert!(ensure_part_number(1).is_ok());
        assert!(ensure_part_number(10_000).is_ok());
    }

    #[test]
    fn test_ensure_part_number_rejects_other_values() {
        for part_number in [0, -1, 10_001] {
            let error = ensure_part_number(part_number).unwrap_err().to_string();
            assert!(
                error.contains("between 1 and 10000") && error.contains(&part_number.to_string()),
                "{part_number}: {error}"
            );
        }
    }

    #[test]
    fn test_copied_part_reads_the_copy_result() {
        let output = UploadPartCopyOutput::builder()
            .copy_part_result(
                CopyPartResult::builder()
                    .e_tag("\"d41d8cd98f00b204e9800998ecf8427e-2\"")
                    .last_modified(DateTime::from_secs(1_000_000_000))
                    .build(),
            )
            .build();

        let part = copied_part(3, &output).unwrap();
        assert_eq!(part.part_number, 3);
        assert_eq!(part.etag, "\"d41d8cd98f00b204e9800998ecf8427e-2\"");
        // S3 reports no size for a copied part.
        assert_eq!(part.size, None);
        assert_eq!(part.last_modified, Some("2001-09-09T01:46:40Z".to_string()));
    }

    #[test]
    fn test_copied_part_without_etag_is_an_error() {
        for output in [
            UploadPartCopyOutput::builder().build(),
            UploadPartCopyOutput::builder()
                .copy_part_result(
                    CopyPartResult::builder()
                        .last_modified(DateTime::from_secs(0))
                        .build(),
                )
                .build(),
        ] {
            let error = copied_part(1, &output).unwrap_err().to_string();
            assert!(error.contains("ETag"), "{error}");
        }

        // An ETag alone is enough.
        let output = UploadPartCopyOutput::builder()
            .copy_part_result(CopyPartResult::builder().e_tag("\"etag\"").build())
            .build();
        let part = copied_part(1, &output).unwrap();
        assert_eq!(part.etag, "\"etag\"");
        assert_eq!(part.last_modified, None);
    }

    /// A source under a customer key is copied with the pair, the key's MD5
    /// included; a broken pair is refused before the request.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_part_copy_carries_the_source_customer_key() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        const KEY: &str = "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MEA=";
        const KEY_MD5: &str = "V3TvT/tj7W6+pjtmO2Hfkw==";

        let endpoint = FakeS3::start(|_| {
            Answer::ok(
                "<CopyPartResult><ETag>\"part\"</ETag><ChecksumSHA256>dGVzdA==</ChecksumSHA256></CopyPartResult>",
            )
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let (_, checksum) = client
            .upload_part_copy_with_source_encryption(
                "dst",
                "assembled.bin",
                "upload-1",
                1,
                "src",
                "secret.txt",
                None,
                None,
                Some("AES256"),
                Some(KEY),
            )
            .await
            .unwrap();

        assert_eq!(
            checksum,
            Some(Checksum {
                algorithm: "SHA256".into(),
                value: "dGVzdA==".into()
            })
        );
        let request = &endpoint.requests()[0];
        assert_eq!(
            request.header("x-amz-copy-source-server-side-encryption-customer-algorithm"),
            Some("AES256")
        );
        assert_eq!(
            request.header("x-amz-copy-source-server-side-encryption-customer-key"),
            Some(KEY)
        );
        assert_eq!(
            request.header("x-amz-copy-source-server-side-encryption-customer-key-md5"),
            Some(KEY_MD5)
        );

        let error = client
            .upload_part_copy_with_source_encryption(
                "dst",
                "assembled.bin",
                "upload-1",
                2,
                "src",
                "secret.txt",
                None,
                None,
                Some("AES256"),
                None,
            )
            .await
            .expect_err("a half pair is refused");
        let error = format!("{error:#}");
        assert!(
            error.contains(
                "copy_source_sse_customer_algorithm and copy_source_sse_customer_key go together"
            ),
            "{error}"
        );
        assert_eq!(endpoint.requests().len(), 1, "nothing more was sent");
    }

    #[test]
    fn test_copied_part_serialization() {
        let part = CopiedPart {
            part_number: 2,
            etag: "\"etag2\"".to_string(),
            size: None,
            last_modified: Some("2026-11-25T00:00:00Z".to_string()),
        };

        let json = serde_json::to_string(&part).unwrap();
        let deserialized: CopiedPart = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.part_number, 2);
        assert_eq!(deserialized.etag, "\"etag2\"");
        assert_eq!(deserialized.size, None);
        assert_eq!(
            deserialized.last_modified,
            Some("2026-11-25T00:00:00Z".to_string())
        );
    }
}
