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
use aws_sdk_s3::primitives::DateTimeFormat;
use aws_sdk_s3::types::ObjectAttributes;
use serde::{Deserialize, Serialize};
use tracing::debug;

use super::{S3Client, validate_sse_pair};

/// Largest number of parts S3 lists per response.
const MAX_PARTS_PER_PAGE: i32 = 1000;

/// A checksum the object was stored with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Checksum {
    /// Algorithm, e.g. `CRC32`, `CRC64NVME`, `SHA256`, or `SHA512`.
    pub algorithm: String,
    /// Base64-encoded checksum value.
    pub value: String,
}

/// One part of a multipart object, as reported by the storage backend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectPart {
    pub part_number: Option<i32>,
    pub size: Option<i64>,
    /// Checksum values the storage backend reports for this part.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checksums: Vec<Checksum>,
}

/// Result payload for reading the attributes of an object version.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectAttributesInfo {
    pub bucket: String,
    pub key: String,
    /// Version whose attributes were read; the current version when unset.
    pub version_id: Option<String>,
    pub last_modified: Option<String>,
    pub etag: Option<String>,
    pub size: Option<i64>,
    pub storage_class: Option<String>,
    /// Whether the version is a delete marker.
    pub delete_marker: bool,
    /// Checksums the object was stored with; empty when none was recorded.
    pub checksums: Vec<Checksum>,
    /// Whether each checksum covers the whole object (`FULL_OBJECT`) or the
    /// parts of it (`COMPOSITE`); `None` when the backend does not say.
    pub checksum_type: Option<String>,
    /// The parts reported for the object; empty when the storage backend
    /// reported no part details.
    pub parts: Vec<ObjectPart>,
    pub total_parts_count: Option<i32>,
}

/// The checksums an SDK value carries, in a fixed order.
fn checksums_from_sdk(checksum: Option<&aws_sdk_s3::types::Checksum>) -> Vec<Checksum> {
    let Some(checksum) = checksum else {
        return Vec::new();
    };
    checksums_from_fields([
        ("CRC32", checksum.checksum_crc32()),
        ("CRC32C", checksum.checksum_crc32_c()),
        ("CRC64NVME", checksum.checksum_crc64_nvme()),
        ("SHA1", checksum.checksum_sha1()),
        ("SHA256", checksum.checksum_sha256()),
        ("SHA512", checksum.checksum_sha512()),
        ("MD5", checksum.checksum_md5()),
        ("XXHASH64", checksum.checksum_xxhash64()),
        ("XXHASH3", checksum.checksum_xxhash3()),
        ("XXHASH128", checksum.checksum_xxhash128()),
    ])
}

pub(super) fn checksums_from_fields<'a>(
    fields: impl IntoIterator<Item = (&'a str, Option<&'a str>)>,
) -> Vec<Checksum> {
    fields
        .into_iter()
        .filter_map(|(algorithm, value)| {
            value.map(|value| Checksum {
                algorithm: algorithm.to_string(),
                value: value.to_string(),
            })
        })
        .collect()
}

/// An ETag in the quoted form the other tools report it in. Some storage
/// backends (RustFS among them) return the value of this operation without
/// the surrounding quotes.
fn quoted_etag(etag: &str) -> String {
    if etag.starts_with('"') {
        etag.to_string()
    } else {
        format!("\"{etag}\"")
    }
}

impl S3Client {
    /// Read the attributes of an object, or of one specific version of it,
    /// without downloading its content: ETag, checksums, the parts it was
    /// assembled from, storage class, and size.
    ///
    /// The parts list follows S3's pagination markers, so objects with more
    /// than 1,000 parts report every part.
    pub async fn get_object_attributes(
        &self,
        bucket_name: &str,
        object_key: &str,
        version_id: Option<&str>,
    ) -> Result<ObjectAttributesInfo> {
        self.get_object_attributes_with_sse_customer_key(
            bucket_name,
            object_key,
            version_id,
            None,
            None,
        )
        .await
    }

    /// Read object attributes using an optional SSE-C algorithm and customer key.
    /// Supply both arguments for an SSE-C object; the key MD5 is computed locally.
    pub async fn get_object_attributes_with_sse_customer_key(
        &self,
        bucket_name: &str,
        object_key: &str,
        version_id: Option<&str>,
        sse_customer_algorithm: Option<&str>,
        sse_customer_key: Option<&str>,
    ) -> Result<ObjectAttributesInfo> {
        let sse = validate_sse_pair("sse_customer", sse_customer_algorithm, sse_customer_key)?;
        if sse.is_some() {
            self.ensure_sse_c_transport()?;
        }
        debug!(
            "Fetching attributes for object: s3://{}/{}",
            bucket_name, object_key
        );

        let request = |version_id: Option<&str>| {
            let mut request = self
                .client
                .get_object_attributes()
                .bucket(bucket_name)
                .key(object_key)
                .object_attributes(ObjectAttributes::Etag)
                .object_attributes(ObjectAttributes::Checksum)
                .object_attributes(ObjectAttributes::ObjectParts)
                .object_attributes(ObjectAttributes::ObjectSize)
                .object_attributes(ObjectAttributes::StorageClass)
                .max_parts(MAX_PARTS_PER_PAGE);

            if let Some(version_id) = version_id {
                request = request.version_id(version_id);
            }
            if let Some(sse) = &sse {
                request = request
                    .sse_customer_algorithm(sse.algorithm)
                    .sse_customer_key(sse.key)
                    .sse_customer_key_md5(sse.key_md5.as_str());
            }
            request
        };

        let first = request(version_id).send().await.context(format!(
            "Failed to get the attributes of s3://{bucket_name}/{object_key}"
        ))?;
        let pinned_version = version_id.or(first.version_id()).map(str::to_owned);

        // Every response carries the whole object's attributes; only the
        // parts list is paginated.
        let checksum = first.checksum();
        let mut result = ObjectAttributesInfo {
            bucket: bucket_name.to_string(),
            key: object_key.to_string(),
            version_id: pinned_version.clone(),
            last_modified: first
                .last_modified()
                .and_then(|dt| dt.fmt(DateTimeFormat::DateTime).ok()),
            etag: first.e_tag().map(quoted_etag),
            size: first.object_size(),
            storage_class: first
                .storage_class()
                .map(|class| class.as_str().to_string()),
            delete_marker: first.delete_marker().unwrap_or(false),
            checksums: checksums_from_sdk(checksum),
            checksum_type: checksum
                .and_then(|checksum| checksum.checksum_type())
                .map(|kind| kind.as_str().to_string()),
            parts: Vec::new(),
            total_parts_count: first.object_parts().and_then(|p| p.total_parts_count()),
        };

        // Pin the explicit request version or the version reported on the
        // first page. Some backends do not echo a version header.
        let mut page = first;
        let mut observed_etag = result.etag.clone();
        let mut last_marker = 0;
        loop {
            if let (Some(expected), Some(actual)) = (pinned_version.as_deref(), page.version_id()) {
                anyhow::ensure!(
                    actual == expected,
                    "GetObjectAttributes returned version {actual:?} instead of {expected:?}"
                );
            }
            if let Some(etag) = page.e_tag().map(quoted_etag) {
                anyhow::ensure!(
                    observed_etag
                        .as_ref()
                        .is_none_or(|expected| expected == &etag),
                    "GetObjectAttributes returned a different ETag across parts pages"
                );
                observed_etag = Some(etag);
            }
            let Some(object_parts) = page.object_parts() else {
                anyhow::ensure!(
                    last_marker == 0,
                    "GetObjectAttributes continuation omitted ObjectParts after part {last_marker}"
                );
                break;
            };

            if let Some(total) = object_parts.total_parts_count() {
                anyhow::ensure!(
                    result
                        .total_parts_count
                        .is_none_or(|expected| expected == total),
                    "GetObjectAttributes reported a different total parts count across pages"
                );
                result.total_parts_count = Some(total);
            }

            anyhow::ensure!(
                result.parts.len() + object_parts.parts().len() <= 10_000,
                "GetObjectAttributes returned more than the S3 maximum of 10000 parts"
            );
            let mut last_part = last_marker;
            for part in object_parts.parts() {
                if let Some(number) = part.part_number() {
                    super::ensure_part_number(number)
                        .context("Invalid GetObjectAttributes part number")?;
                    anyhow::ensure!(
                        number > last_part,
                        "GetObjectAttributes returned a duplicate or out-of-order part number"
                    );
                    last_part = number;
                }
                result.parts.push(ObjectPart {
                    part_number: part.part_number(),
                    size: part.size(),
                    checksums: checksums_from_fields([
                        ("CRC32", part.checksum_crc32()),
                        ("CRC32C", part.checksum_crc32_c()),
                        ("CRC64NVME", part.checksum_crc64_nvme()),
                        ("SHA1", part.checksum_sha1()),
                        ("SHA256", part.checksum_sha256()),
                        ("SHA512", part.checksum_sha512()),
                        ("MD5", part.checksum_md5()),
                        ("XXHASH64", part.checksum_xxhash64()),
                        ("XXHASH3", part.checksum_xxhash3()),
                        ("XXHASH128", part.checksum_xxhash128()),
                    ]),
                });
            }

            let is_truncated = object_parts.is_truncated() == Some(true);
            if let Some(total) = result.total_parts_count {
                let total = usize::try_from(total)
                    .context("Invalid GetObjectAttributes total parts count")?;
                let observed = result.parts.len();
                // General-purpose S3 can report the total while omitting every part detail.
                // After following a marker, the final count must still match.
                let details_omitted = last_marker == 0 && observed == 0;
                anyhow::ensure!(
                    observed <= total && (is_truncated || details_omitted || observed == total),
                    "GetObjectAttributes returned {observed} parts but reported a total of {total}"
                );
            }
            if !is_truncated {
                break;
            }
            let next_marker = object_parts.next_part_number_marker().context(
                "Truncated GetObjectAttributes response omitted the next part number marker",
            )?;
            let next_number = next_marker
                .parse::<i32>()
                .context("Invalid GetObjectAttributes part number marker")?;
            super::ensure_part_number(next_number)
                .context("Invalid GetObjectAttributes part number marker")?;
            anyhow::ensure!(
                next_number > last_marker,
                "GetObjectAttributes did not advance its part number marker"
            );
            if let Some(last_part) = object_parts.parts().last() {
                let last_number = last_part.part_number().context(
                    "Truncated GetObjectAttributes page ended with a part missing PartNumber",
                )?;
                anyhow::ensure!(
                    next_number == last_number,
                    "GetObjectAttributes marker did not match the last part on the page"
                );
            }
            last_marker = next_number;
            page = request(pinned_version.as_deref())
                .part_number_marker(next_marker)
                .send()
                .await
                .context(format!(
                    "Failed to list the parts of s3://{bucket_name}/{object_key} after part {next_marker}"
                ))?;
        }

        debug!(
            "Attributes of s3://{}/{} read: {} part(s), {} checksum(s)",
            bucket_name,
            object_key,
            result.parts.len(),
            result.checksums.len()
        );

        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::s3_client::fake_s3::{Answer, FakeS3};

    fn part_page(parts: Option<&str>, version: Option<&'static str>) -> Answer {
        let parts = parts.map_or_else(String::new, |p| format!("<ObjectParts>{p}</ObjectParts>"));
        Answer::with_headers(
            200,
            format!("<GetObjectAttributesOutput>{parts}</GetObjectAttributesOutput>"),
            version.into_iter().map(|v| ("x-amz-version-id", v)),
        )
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_attributes_rejects_invalid_or_incomplete_part_pagination() {
        let endpoint = FakeS3::start(|request| {
            let continuation = request.header("x-amz-part-number-marker").is_some();
            let (rows, marker, truncated) = match (request.key.as_str(), continuation) {
                ("omitted", true) => return part_page(None, None),
                ("missing-marker", _) => ("", "", true),
                ("empty-marker", _) => ("", "<NextPartNumberMarker/>", true),
                ("malformed", _) => ("", "<NextPartNumberMarker>abc</NextPartNumberMarker>", true),
                ("out-of-range", _) => (
                    "",
                    "<NextPartNumberMarker>10001</NextPartNumberMarker>",
                    true,
                ),
                ("missing-part-number", _) => (
                    "<Part><Size>1</Size></Part>",
                    "<NextPartNumberMarker>2</NextPartNumberMarker>",
                    true,
                ),
                ("wrong-last", _) => (
                    "<Part><PartNumber>1</PartNumber></Part>",
                    "<NextPartNumberMarker>2</NextPartNumberMarker>",
                    true,
                ),
                ("repeat", true) => ("", "<NextPartNumberMarker>02</NextPartNumberMarker>", true),
                ("backwards", true) => ("", "<NextPartNumberMarker>1</NextPartNumberMarker>", true),
                ("duplicate", true) => ("<Part><PartNumber>2</PartNumber></Part>", "", false),
                (_, _) => (
                    "<Part><PartNumber>2</PartNumber></Part>",
                    "<NextPartNumberMarker>2</NextPartNumberMarker>",
                    true,
                ),
            };
            part_page(
                Some(&format!(
                    "<IsTruncated>{truncated}</IsTruncated>{marker}{rows}"
                )),
                None,
            )
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());
        for (key, expected) in [
            ("missing-marker", "omitted the next part number marker"),
            ("empty-marker", "part number marker"),
            (
                "malformed",
                "Invalid GetObjectAttributes part number marker",
            ),
            (
                "out-of-range",
                "Invalid GetObjectAttributes part number marker",
            ),
            ("wrong-last", "did not match the last part"),
            (
                "missing-part-number",
                "ended with a part missing PartNumber",
            ),
            ("repeat", "did not advance"),
            ("backwards", "did not advance"),
            ("duplicate", "duplicate or out-of-order part number"),
            ("omitted", "continuation omitted ObjectParts"),
        ] {
            let err = client
                .get_object_attributes("bucket", key, None)
                .await
                .unwrap_err();
            assert!(format!("{err:#}").contains(expected), "{key}: {err:#}");
        }
        assert_eq!(endpoint.requests().len(), 14);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_attributes_version_pinning_and_optional_headers() {
        let endpoint = FakeS3::start(|req| {
            let continuation = req.header("x-amz-part-number-marker").is_some();
            const FIRST: &str = "<IsTruncated>true</IsTruncated><NextPartNumberMarker>3</NextPartNumberMarker><PartsCount>3</PartsCount><Part><PartNumber>1</PartNumber></Part><Part><PartNumber>3</PartNumber></Part>";
            const LAST: &str =
                "<IsTruncated>false</IsTruncated><Part><PartNumber>8</PartNumber></Part>";
            match (req.key.as_str(), continuation) {
                ("wrong-first", _) => part_page(Some(FIRST), Some("wrong-v")),
                ("wrong-later", false) => part_page(Some(FIRST), Some("pinned-v")),
                ("wrong-later", true) => part_page(Some(LAST), Some("wrong-v")),
                ("no-parts", _) => part_page(None, None),
                (_, false) => part_page(Some(FIRST), None),
                (_, true) => part_page(Some(LAST), None),
            }
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let err = client
            .get_object_attributes("bucket", "wrong-first", Some("pinned-v"))
            .await
            .unwrap_err();
        assert!(err.to_string().contains("instead of"), "{err:#}");
        let err = client
            .get_object_attributes("bucket", "wrong-later", None)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("instead of"), "{err:#}");
        let sparse = client
            .get_object_attributes("bucket", "no-echo", Some("pinned-v"))
            .await
            .unwrap();
        assert_eq!(sparse.version_id.as_deref(), Some("pinned-v"));
        assert_eq!(
            sparse
                .parts
                .iter()
                .map(|p| p.part_number)
                .collect::<Vec<_>>(),
            [Some(1), Some(3), Some(8)]
        );
        let unversioned = client
            .get_object_attributes("bucket", "unversioned", None)
            .await
            .unwrap();
        assert!(unversioned.version_id.is_none());
        assert_eq!(unversioned.parts.len(), 3);
        let no_parts = client
            .get_object_attributes("bucket", "no-parts", None)
            .await
            .unwrap();
        assert!(no_parts.parts.is_empty());

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 8);
        assert_eq!(requests[0].query("versionId"), Some("pinned-v"));
        assert_eq!(requests[1].query("versionId"), None);
        for request in &requests[2..5] {
            assert_eq!(request.query("versionId"), Some("pinned-v"));
        }
        for request in &requests[5..] {
            assert_eq!(request.query("versionId"), None);
        }
        for request in [&requests[2], &requests[4], &requests[6]] {
            assert_eq!(request.header("x-amz-part-number-marker"), Some("3"));
        }
    }

    #[tokio::test]
    async fn test_attributes_accepts_positive_count_without_part_details() {
        let endpoint = FakeS3::start(|req| {
            let checksum = if req.key == "full-checksum" {
                "<Checksum><ChecksumCRC64NVME>AAAAAAAAAAA=</ChecksumCRC64NVME><ChecksumType>FULL_OBJECT</ChecksumType></Checksum>"
            } else {
                ""
            };
            Answer::ok(format!(
                "<GetObjectAttributesOutput><ETag>object-etag</ETag><ObjectSize>24</ObjectSize>{checksum}<ObjectParts><PartsCount>2</PartsCount><IsTruncated>false</IsTruncated></ObjectParts></GetObjectAttributesOutput>"
            ))
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());
        for (key, checksum_type) in [
            ("no-checksum", None),
            ("full-checksum", Some("FULL_OBJECT")),
        ] {
            let result = client
                .get_object_attributes("bucket", key, None)
                .await
                .unwrap();
            assert_eq!(result.total_parts_count, Some(2));
            assert!(result.parts.is_empty());
            assert_eq!(result.size, Some(24));
            assert_eq!(result.etag.as_deref(), Some("\"object-etag\""));
            assert_eq!(result.checksum_type.as_deref(), checksum_type);
        }
        let requests = endpoint.requests();
        assert_eq!(requests.len(), 2);
        assert!(
            requests
                .iter()
                .all(|req| req.header("x-amz-part-number-marker").is_none())
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_attributes_checks_paged_etags_and_reported_part_counts() {
        let endpoint = FakeS3::start(|req| {
            let continuation = req.header("x-amz-part-number-marker").is_some();
            let etag = match (req.key.as_str(), continuation) {
                ("etag-changed", true) => "replacement",
                (_, true) => "&quot;original&quot;",
                _ => "original",
            };
            let reported = match (req.key.as_str(), continuation) {
                ("no-count", _) | ("late-count", false) | ("short", true) => String::new(),
                ("count-changed", true) | ("short", false) => {
                    "<PartsCount>3</PartsCount>".to_string()
                }
                _ => "<PartsCount>2</PartsCount>".to_string(),
            };
            let parts = match (req.key.as_str(), continuation) {
                ("empty-pages", false) => {
                    "<IsTruncated>true</IsTruncated><NextPartNumberMarker>3</NextPartNumberMarker>"
                }
                ("empty-pages", true) => "<IsTruncated>false</IsTruncated>",
                (_, true) => {
                    "<IsTruncated>false</IsTruncated><Part><PartNumber>8</PartNumber></Part>"
                }
                (_, false) => {
                    "<IsTruncated>true</IsTruncated><NextPartNumberMarker>3</NextPartNumberMarker><Part><PartNumber>3</PartNumber></Part>"
                }
            };
            Answer::ok(format!(
                "<GetObjectAttributesOutput><ETag>{etag}</ETag><ObjectParts>{reported}{parts}</ObjectParts></GetObjectAttributesOutput>"
            ))
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        for (key, expected) in [
            ("etag-changed", "different ETag"),
            ("count-changed", "different total parts count"),
            ("short", "returned 2 parts but reported a total of 3"),
            ("empty-pages", "returned 0 parts but reported a total of 2"),
        ] {
            let err = client
                .get_object_attributes("bucket", key, None)
                .await
                .unwrap_err();
            assert!(format!("{err:#}").contains(expected), "{key}: {err:#}");
        }

        for (key, total) in [("no-count", None), ("late-count", Some(2))] {
            let result = client
                .get_object_attributes("bucket", key, None)
                .await
                .unwrap();
            assert_eq!(result.total_parts_count, total);
            assert_eq!(result.parts.len(), 2);
        }
        assert_eq!(endpoint.requests().len(), 12);
    }

    use aws_sdk_s3::types::Checksum as SdkChecksum;

    #[test]
    fn test_checksums_from_sdk_keeps_the_set_values_in_a_fixed_order() {
        let checksum = SdkChecksum::builder()
            .checksum_sha256("sha-value")
            .checksum_crc32("crc-value")
            .checksum_crc64_nvme("nvme-value")
            .checksum_type(aws_sdk_s3::types::ChecksumType::FullObject)
            .build();

        assert_eq!(
            checksums_from_sdk(Some(&checksum)),
            [
                Checksum {
                    algorithm: "CRC32".to_string(),
                    value: "crc-value".to_string()
                },
                Checksum {
                    algorithm: "CRC64NVME".to_string(),
                    value: "nvme-value".to_string()
                },
                Checksum {
                    algorithm: "SHA256".to_string(),
                    value: "sha-value".to_string()
                },
            ]
        );

        // An empty checksum element - how some backends report "none" - and
        // a missing one both mean that nothing was recorded.
        assert!(checksums_from_sdk(Some(&SdkChecksum::builder().build())).is_empty());
        assert!(checksums_from_sdk(None).is_empty());
    }

    #[test]
    fn test_quoted_etag_matches_the_form_of_the_other_tools() {
        assert_eq!(quoted_etag("\"abc123\""), "\"abc123\"");
        assert_eq!(quoted_etag("abc123"), "\"abc123\"");
        assert_eq!(quoted_etag("\"abc-2\""), "\"abc-2\"");
    }

    #[test]
    fn test_object_attributes_info_serialization() {
        let info = ObjectAttributesInfo {
            bucket: "test-bucket".to_string(),
            key: "backups/db.dump".to_string(),
            version_id: Some("v1".to_string()),
            last_modified: Some("2026-11-26T00:00:00Z".to_string()),
            etag: Some("\"abc123-2\"".to_string()),
            size: Some(5_242_889),
            storage_class: Some("STANDARD".to_string()),
            delete_marker: false,
            checksums: vec![Checksum {
                algorithm: "CRC64NVME".to_string(),
                value: "AAAAAA==".to_string(),
            }],
            checksum_type: Some("COMPOSITE".to_string()),
            parts: vec![
                ObjectPart {
                    part_number: Some(1),
                    size: Some(5_242_880),
                    checksums: vec![Checksum {
                        algorithm: "SHA256".into(),
                        value: "cGFydDE=".into(),
                    }],
                },
                ObjectPart {
                    part_number: Some(2),
                    size: Some(9),
                    checksums: Vec::new(),
                },
            ],
            total_parts_count: Some(2),
        };

        let json = serde_json::to_string(&info).unwrap();
        let deserialized: ObjectAttributesInfo = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.key, "backups/db.dump");
        assert_eq!(deserialized.size, Some(5_242_889));
        assert_eq!(deserialized.checksums, info.checksums);
        assert_eq!(deserialized.checksum_type.as_deref(), Some("COMPOSITE"));
        assert_eq!(deserialized.parts, info.parts);
        let encoded = serde_json::to_value(&info).unwrap();
        assert_eq!(encoded["parts"][0]["checksums"][0]["algorithm"], "SHA256");
        assert!(encoded["parts"][1].get("checksums").is_none());
        let legacy: ObjectPart = serde_json::from_str(r#"{"part_number":3,"size":18}"#).unwrap();
        assert!(legacy.checksums.is_empty());
        assert_eq!(deserialized.total_parts_count, Some(2));
    }
}
