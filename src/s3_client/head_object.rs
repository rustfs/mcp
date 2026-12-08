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
use aws_sdk_s3::primitives::DateTime;
use aws_sdk_s3::types::ChecksumMode;
use serde::{Deserialize, Serialize};
use tracing::debug;

use super::S3Client;

/// Result payload for object metadata retrieval (HEAD).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeadObjectResult {
    pub bucket: String,
    pub key: String,
    pub size: Option<i64>,
    pub last_modified: Option<String>,
    pub etag: Option<String>,
    pub content_type: Option<String>,
    pub cache_control: Option<String>,
    pub content_encoding: Option<String>,
    pub content_disposition: Option<String>,
    pub content_language: Option<String>,
    pub storage_class: Option<String>,
    /// How the version is encrypted at rest, when the storage backend
    /// reports it (AES256, aws:kms, ...).
    pub server_side_encryption: Option<String>,
    /// The SSE-C the read named and the storage backend confirmed: the
    /// algorithm (`AES256`) and the MD5 of the customer key it decrypted
    /// with. A version under a customer key answers nothing else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sse_customer_algorithm: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sse_customer_key_md5: Option<String>,
    pub version_id: Option<String>,
    pub user_metadata: std::collections::HashMap<String, String>,
    /// Retention mode of the version, when it carries a retention period.
    pub object_lock_mode: Option<super::ObjectLockRetentionMode>,
    /// ISO 8601 timestamp until which the version stays retained.
    pub object_lock_retain_until: Option<String>,
    /// Legal hold status of the version, when the storage backend reports one.
    pub object_lock_legal_hold: Option<super::ObjectLockLegalHoldStatus>,
    /// Whether a restore of the archived version is still running, when
    /// the storage backend reports one (`x-amz-restore`).
    pub restore_in_progress: Option<bool>,
    /// ISO 8601 timestamp until which the retrieved copy of an archived
    /// version stays available, when the storage backend reports one.
    pub restore_expiry: Option<String>,
    /// Number of parts a multipart object was assembled from, when the
    /// storage backend reports it (`x-amz-mp-parts-count`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parts_count: Option<i32>,
    /// The checksums the version was stored with, reported when the read
    /// asked for them (`checksum_mode`): the Base64 values of the response
    /// headers (`x-amz-checksum-*`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checksum_crc32: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checksum_crc32_c: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checksum_crc64_nvme: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checksum_sha1: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checksum_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checksum_sha512: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checksum_md5: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checksum_xxhash3: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checksum_xxhash64: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checksum_xxhash128: Option<String>,
    /// How part-level checksums combine into the object-level one
    /// (`COMPOSITE` or `FULL_OBJECT`), when the backend reports it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checksum_type: Option<String>,
}

/// The options of a metadata read: which version, which part of a
/// multipart object, and the RFC 7232 conditional reads that turn the
/// answer into `304 Not Modified` or `412 PreconditionFailed`.
#[derive(Clone, Default)]
pub struct HeadObjectOptions {
    pub version_id: Option<String>,
    /// Read the metadata of one part of a multipart object (1-10000); the
    /// answer carries the part's size and the total parts count.
    pub part_number: Option<i32>,
    /// Ask the storage backend to report the checksums the version was
    /// stored with (`x-amz-checksum-mode: ENABLED`).
    pub checksum_mode: bool,
    pub if_match: Option<String>,
    pub if_none_match: Option<String>,
    /// ISO 8601 timestamps for the date conditionals.
    pub if_modified_since: Option<String>,
    pub if_unmodified_since: Option<String>,
    /// The SSE-C pair a version written with a customer key needs to be
    /// read at all: without it the storage backend answers `400`, not the
    /// metadata.
    pub sse_customer_algorithm: Option<String>,
    pub sse_customer_key: Option<String>,
}

impl std::fmt::Debug for HeadObjectOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HeadObjectOptions")
            .field("version_id", &self.version_id)
            .field("part_number", &self.part_number)
            .field("checksum_mode", &self.checksum_mode)
            .field("if_match", &self.if_match)
            .field("if_none_match", &self.if_none_match)
            .field("if_modified_since", &self.if_modified_since)
            .field("if_unmodified_since", &self.if_unmodified_since)
            .field("sse_customer_algorithm", &self.sse_customer_algorithm)
            .field(
                "sse_customer_key",
                &self.sse_customer_key.as_ref().map(|_| "[redacted]"),
            )
            .finish()
    }
}

/// Parse the `x-amz-restore` header, e.g.
/// `ongoing-request="false", expiry-date="Fri, 23 Dec 2026 00:00:00 GMT"`.
/// The expiry keeps the raw string of the header: S3 spells it in the
/// RFC 7231 date format, not in ISO 8601 like the rest of the metadata.
pub(crate) fn parse_restore_header(header: &str) -> (Option<bool>, Option<String>) {
    let mut in_progress = None;
    let mut expiry = None;

    for part in split_header_parameters(header) {
        let part = part.trim();
        if let Some(value) = part.strip_prefix("ongoing-request=") {
            in_progress = Some(value.trim_matches('"').eq_ignore_ascii_case("true"));
        } else if let Some(value) = part.strip_prefix("expiry-date=") {
            expiry = Some(value.trim_matches('"').to_string());
        }
    }

    (in_progress, expiry)
}

/// Split a header of `key="value"` parameters at its commas. A comma inside
/// a quoted value — the RFC 7231 date format spells one — does not split.
fn split_header_parameters(header: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut in_quotes = false;

    for (index, character) in header.char_indices() {
        match character {
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => {
                parts.push(&header[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(&header[start..]);

    parts
}

impl S3Client {
    /// Retrieve object metadata without downloading its content.
    pub async fn head_object(
        &self,
        bucket_name: &str,
        object_key: &str,
        version_id: Option<&str>,
    ) -> Result<HeadObjectResult> {
        self.head_object_detailed(
            bucket_name,
            object_key,
            HeadObjectOptions {
                version_id: version_id.map(|version| version.to_string()),
                ..HeadObjectOptions::default()
            },
        )
        .await
    }

    /// Retrieve object metadata without downloading its content, naming a
    /// part of a multipart object or carrying RFC 7232 conditional reads.
    pub async fn head_object_detailed(
        &self,
        bucket_name: &str,
        object_key: &str,
        options: HeadObjectOptions,
    ) -> Result<HeadObjectResult> {
        self.head_object_with_copy_headers(bucket_name, object_key, options)
            .await
            .map(|(result, _, _)| result)
    }

    /// Keep the HTTP cache deadline and website redirect location for callers
    /// reconstructing COPY metadata.
    pub(super) async fn head_object_with_copy_headers(
        &self,
        bucket_name: &str,
        object_key: &str,
        options: HeadObjectOptions,
    ) -> Result<(HeadObjectResult, Option<DateTime>, Option<String>)> {
        debug!(
            "Fetching metadata for object: s3://{}/{}",
            bucket_name, object_key
        );

        let mut request = self
            .client
            .head_object()
            .bucket(bucket_name)
            .key(object_key);

        if let Some(version_id) = &options.version_id {
            request = request.version_id(version_id);
        }
        if let Some(part_number) = options.part_number {
            // Anything outside the range is a typo the backend answers with
            // a bare `InvalidArgument`.
            super::ensure_part_number(part_number)?;
            request = request.part_number(part_number);
        }
        if options.checksum_mode {
            request = request.checksum_mode(ChecksumMode::Enabled);
        }
        if let Some(if_match) = &options.if_match {
            request = request.if_match(if_match);
        }
        if let Some(if_none_match) = &options.if_none_match {
            request = request.if_none_match(if_none_match);
        }
        // The same two spellings the reads accept: the HTTP date S3 reports,
        // or ISO 8601.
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
        // A version under a customer key is not readable without it, its
        // metadata included. The key's MD5 goes along: the backends refuse
        // a pair without it.
        if let Some(pair) = super::validate_sse_pair(
            "sse_customer",
            options.sse_customer_algorithm.as_deref(),
            options.sse_customer_key.as_deref(),
        )? {
            self.ensure_sse_c_transport()?;
            request = request
                .sse_customer_algorithm(pair.algorithm)
                .sse_customer_key(pair.key)
                .sse_customer_key_md5(pair.key_md5.as_str());
        }

        let response = match request.send().await {
            Ok(response) => response,
            Err(err) => {
                // A failed conditional read arrives as an unhandled answer
                // without an S3 error code: `304` carries no body at all,
                // and `412` on a HEAD does not either. Name the outcome
                // instead of passing the bare status through.
                if let Some(failure) = super::conditional_read_failure(
                    &err,
                    &format!("s3://{bucket_name}/{object_key}"),
                ) {
                    return Err(failure);
                }
                return Err(err).context(format!(
                    "Failed to fetch metadata for s3://{bucket_name}/{object_key}"
                ));
            }
        };

        let last_modified = response.last_modified().and_then(|dt| {
            dt.fmt(aws_sdk_s3::primitives::DateTimeFormat::DateTime)
                .ok()
        });

        // A version can carry a retention period, a legal hold, or both;
        // they are read from the headers of the same response.
        let object_lock_mode = response
            .object_lock_mode()
            .and_then(super::ObjectLockRetentionMode::from_sdk_head);
        let object_lock_retain_until = super::iso8601(response.object_lock_retain_until_date());

        // An archived version reports its restore state in the same
        // response, as a header of parameters.
        let (restore_in_progress, restore_expiry) = response
            .restore()
            .map(parse_restore_header)
            .unwrap_or((None, None));

        let result = HeadObjectResult {
            bucket: bucket_name.to_string(),
            key: object_key.to_string(),
            size: response.content_length(),
            last_modified,
            etag: response.e_tag().map(|e| e.to_string()),
            content_type: response.content_type().map(|ct| ct.to_string()),
            cache_control: response.cache_control().map(|cc| cc.to_string()),
            content_encoding: response.content_encoding().map(|ce| ce.to_string()),
            content_disposition: response.content_disposition().map(|cd| cd.to_string()),
            content_language: response.content_language().map(|cl| cl.to_string()),
            storage_class: response.storage_class().map(|sc| sc.as_str().to_string()),
            server_side_encryption: response
                .server_side_encryption()
                .map(|sse| sse.as_str().to_string()),
            sse_customer_algorithm: response.sse_customer_algorithm().map(str::to_string),
            sse_customer_key_md5: response.sse_customer_key_md5().map(str::to_string),
            version_id: response.version_id().map(|v| v.to_string()),
            user_metadata: response.metadata().cloned().unwrap_or_default(),
            object_lock_mode,
            object_lock_retain_until,
            object_lock_legal_hold: response
                .object_lock_legal_hold_status()
                .and_then(super::ObjectLockLegalHoldStatus::from_sdk),
            restore_in_progress,
            restore_expiry,
            // The parts count travels with a partNumber read of a multipart
            // object; backends that do not report it leave it out (RustFS
            // does), so it stays optional.
            parts_count: response.parts_count(),
            // The checksums only travel with a read that asked for them
            // (checksum_mode); the same answer reports how part-level
            // checksums combine, when the backend knows.
            checksum_crc32: response.checksum_crc32().map(str::to_string),
            checksum_crc32_c: response.checksum_crc32_c().map(str::to_string),
            checksum_crc64_nvme: response.checksum_crc64_nvme().map(str::to_string),
            checksum_sha1: response.checksum_sha1().map(str::to_string),
            checksum_sha256: response.checksum_sha256().map(str::to_string),
            checksum_sha512: response.checksum_sha512().map(str::to_string),
            checksum_md5: response.checksum_md5().map(str::to_string),
            checksum_xxhash3: response.checksum_xxhash3().map(str::to_string),
            checksum_xxhash64: response.checksum_xxhash64().map(str::to_string),
            checksum_xxhash128: response.checksum_xxhash128().map(str::to_string),
            checksum_type: response
                .checksum_type()
                .map(|checksum_type| checksum_type.as_str().to_string()),
        };

        debug!(
            "Object metadata retrieved: {} bytes",
            result.size.unwrap_or(0)
        );

        // The locked SDK maps the standard HTTP Expires header to this
        // typed field; its expires_string accessor reads ExpiresString.
        #[allow(
            deprecated,
            reason = "the locked S3 SDK puts HTTP Expires in this field"
        )]
        let expires = response.expires;
        let website_redirect_location = response.website_redirect_location;
        Ok((result, expires, website_redirect_location))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_head_object_result_serialization() {
        let result = HeadObjectResult {
            bucket: "test-bucket".to_string(),
            key: "docs/report.pdf".to_string(),
            size: Some(2048),
            last_modified: Some("2026-11-23T00:00:00Z".to_string()),
            etag: Some("\"abc123\"".to_string()),
            content_type: Some("application/pdf".to_string()),
            cache_control: Some("max-age=3600".to_string()),
            content_encoding: Some("gzip".to_string()),
            content_disposition: Some("attachment".to_string()),
            content_language: Some("en-US".to_string()),
            storage_class: Some("STANDARD".to_string()),
            server_side_encryption: Some("AES256".to_string()),
            sse_customer_algorithm: Some("AES256".to_string()),
            sse_customer_key_md5: Some("V3TvT/tj7W6+pjtmO2Hfkw==".to_string()),
            version_id: Some("v1".to_string()),
            user_metadata: std::collections::HashMap::from([(
                "author".to_string(),
                "rustfs".to_string(),
            )]),
            object_lock_mode: Some(crate::s3_client::ObjectLockRetentionMode::Compliance),
            object_lock_retain_until: Some("2030-01-01T00:00:00Z".to_string()),
            object_lock_legal_hold: Some(crate::s3_client::ObjectLockLegalHoldStatus::On),
            restore_in_progress: Some(false),
            restore_expiry: Some("Fri, 23 Dec 2026 00:00:00 GMT".to_string()),
            parts_count: Some(4),
            checksum_crc32: Some("zzZZ1w==".to_string()),
            checksum_crc32_c: None,
            checksum_crc64_nvme: None,
            checksum_sha1: None,
            checksum_sha256: Some("zqI91Lh+iwDRn7nMqu+T6XNTxzU+IHDzuvBa6zmV3/Q=".to_string()),
            checksum_sha512: None,
            checksum_md5: Some("CY9rzUYh03PK3k6DJie09g==".to_string()),
            checksum_xxhash3: None,
            checksum_xxhash64: None,
            checksum_xxhash128: None,
            checksum_type: Some("FULL_OBJECT".to_string()),
        };

        let json = serde_json::to_string(&result).unwrap();
        let deserialized: HeadObjectResult = serde_json::from_str(&json).unwrap();
        assert_eq!(
            deserialized.checksum_md5.as_deref(),
            Some("CY9rzUYh03PK3k6DJie09g==")
        );
        assert!(!json.contains("checksum_xxhash3"));
        assert!(!json.contains("checksum_xxhash64"));
        assert!(!json.contains("checksum_xxhash128"));
        assert!(deserialized.checksum_xxhash3.is_none());
        assert!(deserialized.checksum_xxhash64.is_none());
        assert!(deserialized.checksum_xxhash128.is_none());

        assert_eq!(deserialized.key, "docs/report.pdf");
        assert_eq!(deserialized.size, Some(2048));
        assert_eq!(deserialized.content_encoding, Some("gzip".to_string()));
        assert_eq!(
            deserialized.user_metadata.get("author"),
            Some(&"rustfs".to_string())
        );
        assert_eq!(
            deserialized.object_lock_mode,
            Some(crate::s3_client::ObjectLockRetentionMode::Compliance)
        );
        assert_eq!(
            deserialized.object_lock_retain_until.as_deref(),
            Some("2030-01-01T00:00:00Z")
        );
        assert_eq!(
            deserialized.object_lock_legal_hold,
            Some(crate::s3_client::ObjectLockLegalHoldStatus::On)
        );
        assert_eq!(deserialized.restore_in_progress, Some(false));
        assert_eq!(
            deserialized.restore_expiry.as_deref(),
            Some("Fri, 23 Dec 2026 00:00:00 GMT")
        );
        assert_eq!(deserialized.checksum_crc32.as_deref(), Some("zzZZ1w=="));
        assert_eq!(deserialized.checksum_type.as_deref(), Some("FULL_OBJECT"));
        assert!(deserialized.checksum_crc32_c.is_none());
    }

    #[test]
    fn test_parse_restore_header_reads_both_parameters() {
        let (in_progress, expiry) = parse_restore_header(
            "ongoing-request=\"false\", expiry-date=\"Fri, 23 Dec 2026 00:00:00 GMT\"",
        );
        assert_eq!(in_progress, Some(false));
        assert_eq!(expiry.as_deref(), Some("Fri, 23 Dec 2026 00:00:00 GMT"));

        // A running restore has no expiry yet, in either parameter order.
        let (in_progress, expiry) = parse_restore_header("ongoing-request=\"true\"");
        assert_eq!(in_progress, Some(true));
        assert_eq!(expiry, None);

        let (in_progress, expiry) = parse_restore_header(
            "expiry-date=\"Wed, 21 Oct 2026 07:28:00 GMT\", ongoing-request=\"false\"",
        );
        assert_eq!(in_progress, Some(false));
        assert_eq!(expiry.as_deref(), Some("Wed, 21 Oct 2026 07:28:00 GMT"));

        // A header without the parameters parses to nothing.
        let (in_progress, expiry) = parse_restore_header("unexpected");
        assert_eq!(in_progress, None);
        assert_eq!(expiry, None);
    }

    /// The restore state arrives in the HEAD answer's `x-amz-restore`
    /// header, the way the backends send it for an archived version.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_head_reports_the_restore_state() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|request| {
            if request.key == "restored.txt" {
                // A completed restore: not ongoing, with an expiry.
                Answer::with_headers(
                    200,
                    "",
                    vec![
                        ("etag", "\"archived\""),
                        (
                            "x-amz-restore",
                            "ongoing-request=\"false\", expiry-date=\"Fri, 23 Dec 2026 00:00:00 GMT\"",
                        ),
                    ],
                )
            } else if request.key == "restoring.txt" {
                // A restore still running: no expiry yet.
                Answer::with_headers(200, "", vec![("x-amz-restore", "ongoing-request=\"true\"")])
            } else {
                // A regular object: no restore header at all.
                Answer::with_headers(200, "", vec![("etag", "\"plain\"")])
            }
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let head = client
            .head_object("bucket", "restored.txt", None)
            .await
            .unwrap();
        assert_eq!(head.restore_in_progress, Some(false));
        assert_eq!(
            head.restore_expiry.as_deref(),
            Some("Fri, 23 Dec 2026 00:00:00 GMT")
        );

        let head = client
            .head_object("bucket", "restoring.txt", None)
            .await
            .unwrap();
        assert_eq!(head.restore_in_progress, Some(true));
        assert_eq!(head.restore_expiry, None);

        let head = client
            .head_object("bucket", "plain.txt", None)
            .await
            .unwrap();
        assert_eq!(head.restore_in_progress, None);
        assert_eq!(head.restore_expiry, None);
    }

    /// A partNumber read of a multipart object names the part on the wire
    /// and reports the total parts count the backend sends along; the
    /// conditional-read headers travel with the request.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_head_names_the_part_and_carries_the_conditionals() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| {
            Answer::with_headers(
                200,
                "",
                vec![("etag", "\"multipart\""), ("x-amz-mp-parts-count", "3")],
            )
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let head = client
            .head_object_detailed(
                "bucket",
                "big.bin",
                HeadObjectOptions {
                    part_number: Some(2),
                    if_match: Some("\"etag-1\"".to_string()),
                    if_none_match: Some("\"etag-2\"".to_string()),
                    if_modified_since: Some("2026-01-01T00:00:00Z".to_string()),
                    if_unmodified_since: Some("2030-01-01T00:00:00Z".to_string()),
                    ..HeadObjectOptions::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(head.parts_count, Some(3));

        let request = &endpoint.requests()[0];
        assert_eq!(request.query("partNumber"), Some("2"));
        assert_eq!(request.header("if-match"), Some("\"etag-1\""));
        assert_eq!(request.header("if-none-match"), Some("\"etag-2\""));
        assert!(
            request.header("if-modified-since").is_some(),
            "the date conditional travels as a header"
        );
        assert!(request.header("if-unmodified-since").is_some());
    }

    /// An object under a customer key is read with the pair — the key's
    /// MD5 travels along, since the backends refuse a pair without it — and
    /// the answer confirms the algorithm and that MD5.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_head_carries_the_customer_key_and_reports_it() {
        use crate::s3_client::fake_s3::{Answer, FakeS3, OK};

        const KEY: &str = "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MEA=";
        const KEY_MD5: &str = "V3TvT/tj7W6+pjtmO2Hfkw==";

        let endpoint = FakeS3::start(|_| {
            Answer::with_headers(
                200,
                "",
                vec![
                    ("x-amz-server-side-encryption-customer-algorithm", "AES256"),
                    ("x-amz-server-side-encryption-customer-key-md5", KEY_MD5),
                ],
            )
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let head = client
            .head_object_detailed(
                "bucket",
                "secret.txt",
                HeadObjectOptions {
                    sse_customer_algorithm: Some("AES256".to_string()),
                    sse_customer_key: Some(KEY.to_string()),
                    ..HeadObjectOptions::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(head.sse_customer_algorithm.as_deref(), Some("AES256"));
        assert_eq!(head.sse_customer_key_md5.as_deref(), Some(KEY_MD5));

        let request = &endpoint.requests()[0];
        assert_eq!(
            request.header("x-amz-server-side-encryption-customer-algorithm"),
            Some("AES256")
        );
        assert_eq!(
            request.header("x-amz-server-side-encryption-customer-key"),
            Some(KEY)
        );
        assert_eq!(
            request.header("x-amz-server-side-encryption-customer-key-md5"),
            Some(KEY_MD5)
        );

        // A plain object reports no customer key, and none is sent.
        let endpoint = FakeS3::start(|_| OK);
        let head = S3Client::for_endpoint(endpoint.endpoint())
            .head_object("bucket", "plain.txt", None)
            .await
            .unwrap();
        assert_eq!(head.sse_customer_algorithm, None);
        assert_eq!(head.sse_customer_key_md5, None);
        assert!(
            endpoint.requests()[0]
                .header("x-amz-server-side-encryption-customer-key")
                .is_none()
        );
    }

    /// A broken pair is refused before anything is sent, by naming the
    /// field: the backends answer it with a bare `400`.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_head_refuses_a_broken_customer_key_pair_before_sending() {
        use crate::s3_client::fake_s3::{FakeS3, OK};

        const KEY: &str = "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MEA=";

        let endpoint = FakeS3::start(|_| OK);
        let client = S3Client::for_endpoint(endpoint.endpoint());

        for (algorithm, key, reason) in [
            (
                Some("AES256"),
                None,
                "sse_customer_algorithm and sse_customer_key go together",
            ),
            (
                None,
                Some(KEY),
                "sse_customer_algorithm and sse_customer_key go together",
            ),
            (
                Some("aes256"),
                Some(KEY),
                "sse_customer_algorithm must be \"AES256\"",
            ),
            (
                Some("AES256"),
                Some("c2hvcnQ="),
                "sse_customer_key must decode to 32 bytes",
            ),
        ] {
            let error = client
                .head_object_detailed(
                    "bucket",
                    "secret.txt",
                    HeadObjectOptions {
                        sse_customer_algorithm: algorithm.map(str::to_string),
                        sse_customer_key: key.map(str::to_string),
                        ..HeadObjectOptions::default()
                    },
                )
                .await
                .expect_err("the pair is refused");
            let error = format!("{error:#}");
            assert!(error.contains(reason), "{error}");
        }
        assert!(endpoint.requests().is_empty());
    }

    /// The conditional dates take the HTTP date a listing reports, like the
    /// reads do, and a part number outside 1-10000 is refused before it
    /// reaches the backend.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_head_dates_accept_the_http_spelling_and_the_part_number_is_checked() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| Answer::with_headers(200, "", vec![("etag", "\"e\"")]));
        let client = S3Client::for_endpoint(endpoint.endpoint());

        client
            .head_object_detailed(
                "bucket",
                "doc.txt",
                HeadObjectOptions {
                    if_modified_since: Some("Sat, 05 Jan 2030 00:00:00 GMT".to_string()),
                    ..HeadObjectOptions::default()
                },
            )
            .await
            .expect("the conditional read is sent");
        assert_eq!(
            endpoint.requests()[0].header("if-modified-since"),
            Some("Sat, 05 Jan 2030 00:00:00 GMT")
        );

        for part_number in [0, -1, 10001] {
            let error = client
                .head_object_detailed(
                    "bucket",
                    "doc.txt",
                    HeadObjectOptions {
                        part_number: Some(part_number),
                        ..HeadObjectOptions::default()
                    },
                )
                .await
                .expect_err("only parts 1 to 10000 exist")
                .to_string();
            assert!(
                error.contains("part_number must be between 1 and 10000"),
                "{error}"
            );
        }
        assert_eq!(endpoint.requests().len(), 1, "only the valid read was sent");
    }

    /// `checksum_mode` asks the backend to report the checksums the version
    /// was stored with: the request carries `x-amz-checksum-mode`, and the
    /// checksums of the answer are part of the result.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_head_checksum_mode_is_sent_and_the_checksums_are_reported() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|request| {
            if request.header("x-amz-checksum-mode") == Some("ENABLED") {
                Answer::with_headers(
                    200,
                    "",
                    vec![
                        ("etag", "\"checksummed\""),
                        ("x-amz-checksum-crc32", "zzZZ1w=="),
                        ("x-amz-checksum-crc32c", "PjAgZsU="),
                        (
                            "x-amz-checksum-sha256",
                            "zqI91Lh+iwDRn7nMqu+T6XNTxzU+IHDzuvBa6zmV3/Q=",
                        ),
                        ("x-amz-checksum-type", "FULL_OBJECT"),
                    ],
                )
            } else {
                Answer::with_headers(200, "", vec![("etag", "\"plain\"")])
            }
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let head = client
            .head_object_detailed(
                "bucket",
                "doc.txt",
                HeadObjectOptions {
                    checksum_mode: true,
                    ..HeadObjectOptions::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(head.checksum_crc32.as_deref(), Some("zzZZ1w=="));
        assert_eq!(head.checksum_crc32_c.as_deref(), Some("PjAgZsU="));
        assert_eq!(
            head.checksum_sha256.as_deref(),
            Some("zqI91Lh+iwDRn7nMqu+T6XNTxzU+IHDzuvBa6zmV3/Q=")
        );
        assert_eq!(head.checksum_type.as_deref(), Some("FULL_OBJECT"));
        assert!(head.checksum_sha1.is_none() && head.checksum_crc64_nvme.is_none());

        // A read without the mode sends no header, and the answer's
        // checksums stay empty.
        let head = client.head_object("bucket", "doc.txt", None).await.unwrap();
        assert!(head.checksum_crc32.is_none() && head.checksum_type.is_none());
        assert!(
            endpoint.requests()[1]
                .header("x-amz-checksum-mode")
                .is_none(),
            "the plain read sends no checksum mode"
        );
    }

    /// A failed conditional read arrives as a bare `304` or `412` without
    /// an S3 error code; the read names the outcome instead.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_failed_conditionals_are_named() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|request| match request.header("if-none-match") {
            Some("\"matching\"") => Answer::with_headers(304, "", Vec::new()),
            _ => Answer::with_headers(412, "", Vec::new()),
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let error = client
            .head_object_detailed(
                "bucket",
                "doc.txt",
                HeadObjectOptions {
                    if_none_match: Some("\"matching\"".to_string()),
                    ..HeadObjectOptions::default()
                },
            )
            .await
            .unwrap_err()
            .to_string();
        assert!(
            error.starts_with("The object is not modified: the conditional read matched"),
            "{error}"
        );

        let error = client
            .head_object_detailed(
                "bucket",
                "doc.txt",
                HeadObjectOptions {
                    if_none_match: Some("\"other\"".to_string()),
                    if_match: Some("\"x\"".to_string()),
                    ..HeadObjectOptions::default()
                },
            )
            .await
            .unwrap_err()
            .to_string();
        assert!(
            error.starts_with("Precondition failed: a conditional read did not hold"),
            "{error}"
        );
    }
}
