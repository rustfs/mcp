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
use aws_sdk_s3::types::{ChecksumAlgorithm, CopyObjectResult};
use serde::{Deserialize, Serialize};
use tracing::{debug, info};

use super::HeadObjectOptions;
use super::S3Client;
use super::copy_source::copy_source_header;
use super::head_object::HeadObjectResult;
use super::object_attributes::{Checksum, checksums_from_fields};
use super::upload_options::{SseCustomerKey, parse_amz_date, validate_sse_pair};

/// Options for server-side object copy.
#[derive(Clone, Default)]
pub struct CopyObjectOptions {
    pub content_type: Option<String>,
    pub storage_class: Option<String>,
    pub cache_control: Option<String>,
    /// Request a destination checksum algorithm instead of inheriting the source one.
    pub checksum_algorithm: Option<String>,
    /// Copy this specific version of the source object (the latest one when
    /// unset), e.g. to roll back to an earlier version.
    pub source_version_id: Option<String>,
    /// User metadata to store on the copy instead of the source's.
    pub metadata: Option<std::collections::HashMap<String, String>>,
    pub content_disposition: Option<String>,
    pub content_encoding: Option<String>,
    pub content_language: Option<String>,
    /// Copy only when the source object's ETag matches; the copy answers
    /// PreconditionFailed otherwise.
    pub copy_source_if_match: Option<String>,
    /// Copy only when the source object's ETag differs.
    pub copy_source_if_none_match: Option<String>,
    /// Copy only when the source object was modified after this moment
    /// (ISO 8601); the copy answers PreconditionFailed otherwise.
    pub copy_source_if_modified_since: Option<String>,
    /// Copy only when the source object was not modified after this moment.
    pub copy_source_if_unmodified_since: Option<String>,
    /// Server-side encryption of the copy (`AES256`, `aws:kms`,
    /// `aws:kms:dsse`).
    pub server_side_encryption: Option<String>,
    /// KMS key to encrypt the copy with; needs `server_side_encryption` of
    /// `aws:kms` or `aws:kms:dsse`.
    pub kms_key_id: Option<String>,
    /// The SSE-C pair to store the copy with: the destination's customer
    /// key. Not together with the server-managed encryption.
    pub sse_customer_algorithm: Option<String>,
    pub sse_customer_key: Option<String>,
    /// The SSE-C pair the source version is encrypted with, when it is: a
    /// copy reads the source, and a version under a customer key is not
    /// readable without the key.
    pub copy_source_sse_customer_algorithm: Option<String>,
    pub copy_source_sse_customer_key: Option<String>,
    /// URL-encoded tag set to store on the copy, e.g. `tier=critical`.
    pub tagging: Option<String>,
    /// Whether the copy keeps (`COPY`, the S3 default) or replaces
    /// (`REPLACE`) the source tags; `tagging` needs `REPLACE`.
    pub tagging_directive: Option<String>,
}

impl std::fmt::Debug for CopyObjectOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CopyObjectOptions")
            .field("content_type", &self.content_type)
            .field("storage_class", &self.storage_class)
            .field("cache_control", &self.cache_control)
            .field("checksum_algorithm", &self.checksum_algorithm)
            .field("source_version_id", &self.source_version_id)
            .field("metadata", &self.metadata)
            .field("content_disposition", &self.content_disposition)
            .field("content_encoding", &self.content_encoding)
            .field("content_language", &self.content_language)
            .field("copy_source_if_match", &self.copy_source_if_match)
            .field("copy_source_if_none_match", &self.copy_source_if_none_match)
            .field(
                "copy_source_if_modified_since",
                &self.copy_source_if_modified_since,
            )
            .field(
                "copy_source_if_unmodified_since",
                &self.copy_source_if_unmodified_since,
            )
            .field("server_side_encryption", &self.server_side_encryption)
            .field("kms_key_id", &self.kms_key_id)
            .field("sse_customer_algorithm", &self.sse_customer_algorithm)
            .field(
                "sse_customer_key",
                &self.sse_customer_key.as_ref().map(|_| "[redacted]"),
            )
            .field(
                "copy_source_sse_customer_algorithm",
                &self.copy_source_sse_customer_algorithm,
            )
            .field(
                "copy_source_sse_customer_key",
                &self
                    .copy_source_sse_customer_key
                    .as_ref()
                    .map(|_| "[redacted]"),
            )
            .field("tagging", &self.tagging)
            .field("tagging_directive", &self.tagging_directive)
            .finish()
    }
}

/// Validated values the request builder uses directly.
struct ValidatedCopy<'a> {
    destination: Option<SseCustomerKey<'a>>,
    source: Option<SseCustomerKey<'a>>,
    modified_since: Option<DateTime>,
    unmodified_since: Option<DateTime>,
    checksum_algorithm: Option<ChecksumAlgorithm>,
}

/// Validate the copy options that S3 would otherwise refuse on the wire,
/// before anything is sent.
fn validate_copy_options(options: &CopyObjectOptions) -> Result<ValidatedCopy<'_>> {
    let destination = validate_sse_pair(
        "sse_customer",
        options.sse_customer_algorithm.as_deref(),
        options.sse_customer_key.as_deref(),
    )?;
    let source = validate_sse_pair(
        "copy_source_sse_customer",
        options.copy_source_sse_customer_algorithm.as_deref(),
        options.copy_source_sse_customer_key.as_deref(),
    )?;
    if let Some(encryption) = &options.server_side_encryption {
        super::upload_options::validate_server_side_encryption(encryption)?;
    }

    if options.kms_key_id.is_some()
        && !matches!(
            options.server_side_encryption.as_deref(),
            Some("aws:kms" | "aws:kms:dsse")
        )
    {
        anyhow::bail!(
            "kms_key_id requires server_side_encryption to be \"aws:kms\" or \"aws:kms:dsse\""
        );
    }

    // The copy is stored with one kind of encryption: RustFS answers a
    // request naming both with "a request may name a server-managed
    // encryption algorithm or a customer-provided key, not both".
    if destination.is_some()
        && (options.server_side_encryption.is_some() || options.kms_key_id.is_some())
    {
        anyhow::bail!(
            "sse_customer_algorithm and sse_customer_key go alone: a request names either \
             server_side_encryption (with kms_key_id) or a customer-provided key, not both"
        );
    }

    if let Some(tagging) = &options.tagging {
        super::upload_options::validate_tagging(tagging)?;
    }

    if let Some(directive) = &options.tagging_directive
        && !matches!(directive.as_str(), "COPY" | "REPLACE")
    {
        anyhow::bail!(
            "Invalid tagging_directive '{directive}': the source tags are kept with \
             \"COPY\" or replaced with \"REPLACE\""
        );
    }

    // A tag set only reaches the copy with the REPLACE directive: with COPY
    // S3 stores no tags at all, and backends that enforce the pair answer
    // InvalidRequest.
    if options.tagging.is_some() && options.tagging_directive.as_deref() != Some("REPLACE") {
        anyhow::bail!(
            "tagging requires tagging_directive to be \"REPLACE\": with \"COPY\" the copy \
             carries no tags"
        );
    }

    let checksum_algorithm = options
        .checksum_algorithm
        .as_deref()
        .map(|algorithm| {
            if !ChecksumAlgorithm::values().contains(&algorithm) {
                anyhow::bail!(
                    "Invalid checksum_algorithm '{algorithm}' for copy_object: expected one of {}",
                    ChecksumAlgorithm::values().join(", ")
                );
            }
            Ok(ChecksumAlgorithm::from(algorithm))
        })
        .transpose()?;

    Ok(ValidatedCopy {
        checksum_algorithm,
        destination,
        source,
        modified_since: options
            .copy_source_if_modified_since
            .as_deref()
            .map(parse_amz_date)
            .transpose()
            .context("Invalid copy_source_if_modified_since")?,
        unmodified_since: options
            .copy_source_if_unmodified_since
            .as_deref()
            .map(parse_amz_date)
            .transpose()
            .context("Invalid copy_source_if_unmodified_since")?,
    })
}

/// Result payload for server-side object copy.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CopyObjectResultData {
    pub source_bucket: String,
    pub source_key: String,
    pub destination_bucket: String,
    pub destination_key: String,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub version_id: Option<String>,
    /// Digests returned by the storage backend, separate from the ETag.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checksums: Vec<Checksum>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checksum_type: Option<String>,
    pub content_type: Option<String>,
    pub storage_class: Option<String>,
    /// How the copy is encrypted at rest, when the storage backend reports
    /// it (AES256, aws:kms, ...).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_side_encryption: Option<String>,
}

fn copy_checksums(result: &CopyObjectResult) -> Vec<Checksum> {
    checksums_from_fields([
        ("CRC32", result.checksum_crc32()),
        ("CRC32C", result.checksum_crc32_c()),
        ("CRC64NVME", result.checksum_crc64_nvme()),
        ("SHA1", result.checksum_sha1()),
        ("SHA256", result.checksum_sha256()),
        ("SHA512", result.checksum_sha512()),
        ("MD5", result.checksum_md5()),
        ("XXHASH64", result.checksum_xxhash64()),
        ("XXHASH3", result.checksum_xxhash3()),
        ("XXHASH128", result.checksum_xxhash128()),
    ])
}

/// Metadata values to apply on a REPLACE copy: overrides win, everything
/// else falls back to the source object's current values.
#[derive(Debug, Clone, PartialEq)]
struct EffectiveCopyMetadata {
    content_type: Option<String>,
    cache_control: Option<String>,
    content_encoding: Option<String>,
    content_disposition: Option<String>,
    content_language: Option<String>,
    user_metadata: std::collections::HashMap<String, String>,
}

/// Compute the metadata applied when copying with the REPLACE directive,
/// preserving source headers and user metadata that are not overridden.
fn effective_copy_metadata(
    options: &CopyObjectOptions,
    source: &HeadObjectResult,
) -> EffectiveCopyMetadata {
    EffectiveCopyMetadata {
        content_type: options
            .content_type
            .clone()
            .or_else(|| source.content_type.clone()),
        cache_control: options
            .cache_control
            .clone()
            .or_else(|| source.cache_control.clone()),
        content_encoding: options
            .content_encoding
            .clone()
            .or_else(|| source.content_encoding.clone()),
        content_disposition: options
            .content_disposition
            .clone()
            .or_else(|| source.content_disposition.clone()),
        content_language: options
            .content_language
            .clone()
            .or_else(|| source.content_language.clone()),
        user_metadata: options
            .metadata
            .clone()
            .unwrap_or_else(|| source.user_metadata.clone()),
    }
}

impl S3Client {
    /// Copy an object server-side within or across buckets.
    pub async fn copy_object(
        &self,
        source_bucket: &str,
        source_key: &str,
        destination_bucket: &str,
        destination_key: &str,
        options: CopyObjectOptions,
    ) -> Result<CopyObjectResultData> {
        self.copy_object_with_source_version(
            source_bucket,
            source_key,
            destination_bucket,
            destination_key,
            options,
        )
        .await
        .map(|(result, _)| result)
    }

    /// Copy an object and retain the source version reported by this same request.
    pub(crate) async fn copy_object_with_source_version(
        &self,
        source_bucket: &str,
        source_key: &str,
        destination_bucket: &str,
        destination_key: &str,
        options: CopyObjectOptions,
    ) -> Result<(CopyObjectResultData, Option<String>)> {
        info!(
            "Copying object: s3://{}/{} -> s3://{}/{}",
            source_bucket, source_key, destination_bucket, destination_key
        );

        let validated = validate_copy_options(&options)?;
        if validated.source.is_some() || validated.destination.is_some() {
            self.ensure_sse_c_transport()?;
        }
        let copy_source = copy_source_header(
            source_bucket,
            source_key,
            options.source_version_id.as_deref(),
        );

        let mut request = self
            .client
            .copy_object()
            .bucket(destination_bucket)
            .key(destination_key)
            .copy_source(copy_source)
            .set_checksum_algorithm(validated.checksum_algorithm)
            .set_copy_source_if_modified_since(validated.modified_since)
            .set_copy_source_if_unmodified_since(validated.unmodified_since);

        // The source's key decrypts what is read; the destination's key
        // encrypts what is stored. Each travels with its MD5.
        if let Some(pair) = &validated.source {
            request = request
                .copy_source_sse_customer_algorithm(pair.algorithm)
                .copy_source_sse_customer_key(pair.key)
                .copy_source_sse_customer_key_md5(pair.key_md5.as_str());
        }
        if let Some(pair) = &validated.destination {
            request = request
                .sse_customer_algorithm(pair.algorithm)
                .sse_customer_key(pair.key)
                .sse_customer_key_md5(pair.key_md5.as_str());
        }

        // The source conditionals apply whatever the metadata directives do.
        if let Some(if_match) = &options.copy_source_if_match {
            request = request.copy_source_if_match(if_match);
        }
        if let Some(if_none_match) = &options.copy_source_if_none_match {
            request = request.copy_source_if_none_match(if_none_match);
        }

        // The copy's own encryption and tags, applied on the destination.
        if let Some(sse) = &options.server_side_encryption {
            request = request.server_side_encryption(sse.as_str().into());
        }
        if let Some(kms_key_id) = &options.kms_key_id {
            request = request.ssekms_key_id(kms_key_id);
        }
        if let Some(directive) = &options.tagging_directive {
            request = request.tagging_directive(directive.as_str().into());
        }
        if let Some(tagging) = &options.tagging {
            request = request.tagging(tagging);
        }

        // Metadata overrides require the REPLACE directive, which resets all
        // metadata. Storage class, however, is applied independently of the
        // directive and does not affect metadata.
        let mut effective = None;
        if options.content_type.is_some()
            || options.cache_control.is_some()
            || options.metadata.is_some()
            || options.content_disposition.is_some()
            || options.content_encoding.is_some()
            || options.content_language.is_some()
        {
            // Read the source version's current headers so that anything not
            // overridden is preserved instead of being reset by REPLACE.
            // The source metadata is read with the source's own key: a
            // version under a customer key answers nothing without it.
            let (source_meta, expires, website_redirect_location) = self
                .head_object_with_copy_headers(
                    source_bucket,
                    source_key,
                    HeadObjectOptions {
                        version_id: options.source_version_id.clone(),
                        sse_customer_algorithm: validated
                            .source
                            .as_ref()
                            .map(|pair| pair.algorithm.to_string()),
                        sse_customer_key: validated
                            .source
                            .as_ref()
                            .map(|pair| pair.key.to_string()),
                        ..HeadObjectOptions::default()
                    },
                )
                .await
                .context(format!(
                    "Failed to read source metadata from s3://{source_bucket}/{source_key} before applying copy overrides"
                ))?;

            // Resolve latest only once. Otherwise a concurrent overwrite could
            // pair these inherited headers with a different object's bytes.
            // A null version is mutable. Use the observed ETag for mutable
            // sources only when the caller did not supply a source condition.
            if options.source_version_id.is_none()
                && let Some(version_id) = source_meta
                    .version_id
                    .as_deref()
                    .filter(|id| !id.is_empty() && *id != "null")
            {
                request = request.copy_source(copy_source_header(
                    source_bucket,
                    source_key,
                    Some(version_id),
                ));
            } else if matches!(options.source_version_id.as_deref(), None | Some("null"))
                && options.copy_source_if_match.is_none()
                && options.copy_source_if_none_match.is_none()
                && options.copy_source_if_modified_since.is_none()
                && options.copy_source_if_unmodified_since.is_none()
                && let Some(etag) = source_meta.etag.as_deref().filter(|etag| !etag.is_empty())
            {
                request = request.copy_source_if_match(etag);
            }

            let metadata = effective_copy_metadata(&options, &source_meta);

            request = request
                .metadata_directive(aws_sdk_s3::types::MetadataDirective::Replace)
                .set_expires(expires)
                .set_website_redirect_location(website_redirect_location);

            if let Some(ref content_type) = metadata.content_type {
                request = request.content_type(content_type);
            }
            if let Some(ref cache_control) = metadata.cache_control {
                request = request.cache_control(cache_control);
            }
            if let Some(ref content_encoding) = metadata.content_encoding {
                request = request.content_encoding(content_encoding);
            }
            if let Some(ref content_disposition) = metadata.content_disposition {
                request = request.content_disposition(content_disposition);
            }
            if let Some(ref content_language) = metadata.content_language {
                request = request.content_language(content_language);
            }
            for (key, value) in &metadata.user_metadata {
                request = request.metadata(key, value);
            }

            effective = Some(metadata);
        }

        if let Some(storage_class) = &options.storage_class {
            request = request.storage_class(storage_class.as_str().into());
        }

        debug!("Executing S3 copy_object request");
        let response = request.send().await.context(format!(
            "Failed to copy s3://{source_bucket}/{source_key} to s3://{destination_bucket}/{destination_key}"
        ))?;

        let copy_result = response.copy_object_result();
        let server_side_encryption = if validated.destination.is_some() {
            Some("AES256 (SSE-C)".to_string())
        } else {
            response
                .server_side_encryption()
                .map(|sse| sse.as_str().to_string())
        };

        let result = CopyObjectResultData {
            source_bucket: source_bucket.to_string(),
            source_key: source_key.to_string(),
            destination_bucket: destination_bucket.to_string(),
            destination_key: destination_key.to_string(),
            etag: copy_result.and_then(|r| r.e_tag()).map(|e| e.to_string()),
            last_modified: copy_result.and_then(|r| r.last_modified()).and_then(|dt| {
                dt.fmt(aws_sdk_s3::primitives::DateTimeFormat::DateTime)
                    .ok()
            }),
            version_id: response.version_id().map(|v| v.to_string()),
            checksums: copy_result.map(copy_checksums).unwrap_or_default(),
            checksum_type: copy_result
                .and_then(CopyObjectResult::checksum_type)
                .map(|kind| kind.as_str().to_string()),
            // CopyObjectOutput does not echo these back; report what was applied.
            content_type: effective.as_ref().and_then(|m| m.content_type.clone()),
            storage_class: options.storage_class,
            server_side_encryption,
        };

        info!(
            "Object copied successfully: s3://{}/{} -> s3://{}/{}",
            source_bucket, source_key, destination_bucket, destination_key
        );

        Ok((result, response.copy_source_version_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_copy_object_options_default() {
        let options = CopyObjectOptions::default();
        assert!(options.content_type.is_none());
        assert!(options.storage_class.is_none());
        assert!(options.cache_control.is_none());
        assert!(options.source_version_id.is_none());
        assert!(options.checksum_algorithm.is_none());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_copy_overrides_pin_the_version_used_for_inherited_metadata() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        for (requested, head_version, expected_source) in [
            (None, Some("v1+/"), "source/key?versionId=v1%2B%2F"),
            (
                Some("explicit"),
                Some("different"),
                "source/key?versionId=explicit",
            ),
            (Some("null"), Some("null"), "source/key?versionId=null"),
            (None, Some("null"), "source/key"),
            (None, None, "source/key"),
        ] {
            let endpoint = FakeS3::start(move |request| match request.method.as_str() {
                "HEAD" => Answer::with_headers(
                    200,
                    "",
                    [
                        ("Cache-Control", "max-age=17"),
                        ("x-amz-meta-origin", "from-head"),
                    ]
                    .into_iter()
                    .chain(head_version.map(|id| ("x-amz-version-id", id))),
                ),
                "PUT" => {
                    // Latest has moved to v2 by the time CopyObject runs.
                    let version = match request.header("x-amz-copy-source").unwrap() {
                        "source/key?versionId=v1%2B%2F" => "v1+/",
                        "source/key?versionId=explicit" => "explicit",
                        "source/key?versionId=null" => "null",
                        _ => "v2",
                    };
                    Answer::with_headers(
                        200,
                        "<CopyObjectResult><ETag>copy-etag</ETag></CopyObjectResult>",
                        [("x-amz-copy-source-version-id", version)],
                    )
                }
                _ => unreachable!(),
            });
            let client = S3Client::for_endpoint(endpoint.endpoint());
            let (_, receipt_version) = client
                .copy_object_with_source_version(
                    "source",
                    "key",
                    "destination",
                    "copy",
                    CopyObjectOptions {
                        source_version_id: requested.map(str::to_string),
                        content_type: Some("text/plain".to_string()),
                        copy_source_if_match: Some("\"original-etag\"".to_string()),
                        ..Default::default()
                    },
                )
                .await
                .unwrap();

            let requests = endpoint.requests();
            assert_eq!(requests.len(), 2);
            assert_eq!(requests[0].method, "HEAD");
            assert_eq!(requests[0].query("versionId"), requested);
            assert_eq!(requests[1].method, "PUT");
            assert_eq!(
                requests[1].header("x-amz-copy-source"),
                Some(expected_source)
            );
            assert_eq!(
                requests[1].header("x-amz-metadata-directive"),
                Some("REPLACE")
            );
            assert_eq!(requests[1].header("content-type"), Some("text/plain"));
            assert_eq!(requests[1].header("cache-control"), Some("max-age=17"));
            assert_eq!(requests[1].header("x-amz-meta-origin"), Some("from-head"));
            assert_eq!(
                requests[1].header("x-amz-copy-source-if-match"),
                Some("\"original-etag\"")
            );
            let expected_receipt = requested
                .or(head_version.filter(|id| *id != "null"))
                .unwrap_or("v2");
            assert_eq!(receipt_version.as_deref(), Some(expected_receipt));
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_copy_checksum_override_and_reported_values() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|request| {
            let checksums = match request.key.as_str() {
                "inherited" => {
                    "<ChecksumSHA256>c2hhMjU2-2</ChecksumSHA256><ChecksumType>COMPOSITE</ChecksumType>"
                }
                "override" => {
                    "<ChecksumXXHASH3>eHhoYXNo</ChecksumXXHASH3><ChecksumType>FULL_OBJECT</ChecksumType>"
                }
                _ => "",
            };
            Answer::ok(format!(
                "<CopyObjectResult><ETag>etag</ETag>{checksums}</CopyObjectResult>"
            ))
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        for (key, requested, expected) in [
            (
                "inherited",
                None,
                Some(("SHA256", "c2hhMjU2-2", "COMPOSITE")),
            ),
            (
                "override",
                Some("XXHASH3"),
                Some(("XXHASH3", "eHhoYXNo", "FULL_OBJECT")),
            ),
            ("omitted", None, None),
        ] {
            let result = client
                .copy_object(
                    "source",
                    "key",
                    "destination",
                    key,
                    CopyObjectOptions {
                        checksum_algorithm: requested.map(str::to_string),
                        ..Default::default()
                    },
                )
                .await
                .unwrap();
            assert_eq!(result.etag.as_deref(), Some("etag"));
            match expected {
                Some((algorithm, value, kind)) => {
                    assert_eq!(
                        result.checksums,
                        [Checksum {
                            algorithm: algorithm.into(),
                            value: value.into()
                        }]
                    );
                    assert_eq!(result.checksum_type.as_deref(), Some(kind));
                }
                None => {
                    assert!(result.checksums.is_empty());
                    assert!(result.checksum_type.is_none());
                }
            }
        }

        let error = client
            .copy_object(
                "source",
                "key",
                "destination",
                "bad",
                CopyObjectOptions {
                    checksum_algorithm: Some("SHA3".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap_err();
        assert!(error.to_string().contains("Invalid checksum_algorithm"));

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 3);
        assert!(requests.iter().all(|request| request.method == "PUT"));
        assert_eq!(requests[0].header("x-amz-checksum-algorithm"), None);
        assert_eq!(
            requests[1].header("x-amz-checksum-algorithm"),
            Some("XXHASH3")
        );
        assert_eq!(requests[2].header("x-amz-checksum-algorithm"), None);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_copy_with_content_type_override_preserves_http_expires() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        const EXPIRES: &str = "Mon, 01 Jan 2035 00:00:00 GMT";
        let endpoint = FakeS3::start(|request| match request.method.as_str() {
            "HEAD" => Answer::with_headers(
                200,
                "",
                [("Cache-Control", "max-age=42")]
                    .into_iter()
                    .chain((request.key == "with-expires").then_some(("Expires", EXPIRES))),
            ),
            "PUT" => Answer::ok("<CopyObjectResult><ETag>etag</ETag></CopyObjectResult>"),
            _ => unreachable!(),
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());
        for key in ["with-expires", "without-expires"] {
            client
                .copy_object(
                    "src",
                    key,
                    "dst",
                    key,
                    CopyObjectOptions {
                        content_type: Some("application/pdf".to_string()),
                        ..Default::default()
                    },
                )
                .await
                .unwrap();
        }
        client
            .copy_object(
                "src",
                "with-expires",
                "dst",
                "plain-copy",
                Default::default(),
            )
            .await
            .unwrap();

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 5);
        let (copy_pairs, _) = requests[..4].as_chunks::<2>();
        for (pair, expected_expires) in copy_pairs.iter().zip([Some(EXPIRES), None]) {
            assert_eq!(pair[0].method, "HEAD");
            assert_eq!(pair[1].method, "PUT");
            assert_eq!(pair[1].header("x-amz-metadata-directive"), Some("REPLACE"));
            assert_eq!(pair[1].header("content-type"), Some("application/pdf"));
            assert_eq!(pair[1].header("cache-control"), Some("max-age=42"));
            assert_eq!(pair[1].header("expires"), expected_expires);
        }
        assert_eq!(requests[4].method, "PUT");
        assert_eq!(requests[4].header("x-amz-metadata-directive"), None);
        assert_eq!(requests[4].header("expires"), None);
    }

    #[test]
    fn test_effective_copy_metadata_preserves_source() {
        let source = HeadObjectResult {
            bucket: "src".to_string(),
            key: "data.gz".to_string(),
            size: Some(1024),
            last_modified: None,
            etag: None,
            content_type: Some("application/octet-stream".to_string()),
            cache_control: Some("max-age=60".to_string()),
            content_encoding: Some("gzip".to_string()),
            content_disposition: Some("attachment".to_string()),
            content_language: Some("en-US".to_string()),
            storage_class: Some("STANDARD".to_string()),
            server_side_encryption: None,
            sse_customer_algorithm: None,
            sse_customer_key_md5: None,
            version_id: None,
            user_metadata: std::collections::HashMap::from([(
                "owner".to_string(),
                "rustfs".to_string(),
            )]),
            object_lock_mode: None,
            object_lock_retain_until: None,
            object_lock_legal_hold: None,
            restore_in_progress: None,
            restore_expiry: None,
            parts_count: None,
            checksum_crc32: None,
            checksum_crc32_c: None,
            checksum_crc64_nvme: None,
            checksum_sha1: None,
            checksum_sha256: None,
            checksum_sha512: None,
            checksum_md5: None,
            checksum_xxhash3: None,
            checksum_xxhash64: None,
            checksum_xxhash128: None,
            checksum_type: None,
        };

        // Overrides take precedence; unspecified fields fall back to the source.
        let options = CopyObjectOptions {
            content_type: Some("text/plain".to_string()),
            cache_control: None,
            storage_class: Some("REDUCED_REDUNDANCY".to_string()),
            source_version_id: None,
            metadata: None,
            content_disposition: None,
            content_encoding: None,
            content_language: None,
            copy_source_if_match: None,
            copy_source_if_none_match: None,
            ..CopyObjectOptions::default()
        };
        let effective = effective_copy_metadata(&options, &source);

        assert_eq!(effective.content_type, Some("text/plain".to_string()));
        assert_eq!(effective.cache_control, Some("max-age=60".to_string()));
        assert_eq!(effective.content_encoding, Some("gzip".to_string()));
        assert_eq!(
            effective.user_metadata.get("owner"),
            Some(&"rustfs".to_string())
        );

        // No content-type/cache-control overrides keeps source values as-is.
        let options = CopyObjectOptions::default();
        let effective = effective_copy_metadata(&options, &source);

        assert_eq!(
            effective.content_type,
            Some("application/octet-stream".to_string())
        );
        assert_eq!(effective.cache_control, Some("max-age=60".to_string()));
    }

    #[test]
    fn test_validate_copy_options_refuses_unusable_combinations() {
        let kms_without_sse = CopyObjectOptions {
            kms_key_id: Some("key-123".to_string()),
            ..CopyObjectOptions::default()
        };
        assert!(validate_copy_options(&kms_without_sse).is_err());

        let aes_with_kms_key = CopyObjectOptions {
            server_side_encryption: Some("AES256".to_string()),
            kms_key_id: Some("key-123".to_string()),
            ..CopyObjectOptions::default()
        };
        assert!(validate_copy_options(&aes_with_kms_key).is_err());

        let tagging_without_replace = CopyObjectOptions {
            tagging: Some("tier=critical".to_string()),
            tagging_directive: Some("COPY".to_string()),
            ..CopyObjectOptions::default()
        };
        assert!(validate_copy_options(&tagging_without_replace).is_err());

        let unknown_directive = CopyObjectOptions {
            tagging_directive: Some("replace".to_string()),
            ..CopyObjectOptions::default()
        };
        assert!(validate_copy_options(&unknown_directive).is_err());

        let valid = CopyObjectOptions {
            server_side_encryption: Some("aws:kms".to_string()),
            kms_key_id: Some("key-123".to_string()),
            tagging: Some("tier=critical".to_string()),
            tagging_directive: Some("REPLACE".to_string()),
            ..CopyObjectOptions::default()
        };
        assert!(validate_copy_options(&valid).is_ok());
    }

    /// A copy names two customer keys: the source's, which decrypts what is
    /// read, and the destination's, which encrypts what is stored. A REPLACE
    /// copy reads the source metadata with the source key.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_copy_carries_the_source_and_destination_customer_keys() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        const SOURCE_KEY: &str = "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MEA=";
        const SOURCE_MD5: &str = "V3TvT/tj7W6+pjtmO2Hfkw==";
        const DESTINATION_KEY: &str = "MTExMTExMTExMTExMTExMTExMTExMTExMTExMTExMTE=";
        const DESTINATION_MD5: &str = "GoDL8oWeAZVZNl1r5Hh5Tg==";

        let endpoint = FakeS3::start(|request| {
            if request.method == "HEAD" {
                Answer::with_headers(
                    200,
                    "",
                    vec![
                        ("content-type", "text/plain"),
                        ("x-amz-server-side-encryption-customer-algorithm", "AES256"),
                    ],
                )
            } else {
                Answer::ok("<CopyObjectResult><ETag>\"e\"</ETag></CopyObjectResult>")
            }
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let result = client
            .copy_object(
                "src",
                "secret.txt",
                "dst",
                "copy.txt",
                CopyObjectOptions {
                    content_type: Some("text/x-copy".to_string()),
                    copy_source_sse_customer_algorithm: Some("AES256".to_string()),
                    copy_source_sse_customer_key: Some(SOURCE_KEY.to_string()),
                    sse_customer_algorithm: Some("AES256".to_string()),
                    sse_customer_key: Some(DESTINATION_KEY.to_string()),
                    ..CopyObjectOptions::default()
                },
            )
            .await
            .unwrap();
        // The answer does not echo SSE-C: it is reported from what was
        // applied, spelled apart from the server-managed AES256.
        assert_eq!(
            result.server_side_encryption.as_deref(),
            Some("AES256 (SSE-C)")
        );

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 2);
        let (head, copy) = (&requests[0], &requests[1]);

        // The metadata read before REPLACE goes out with the source key.
        assert_eq!(head.method, "HEAD");
        assert_eq!(head.bucket, "src");
        assert_eq!(
            head.header("x-amz-server-side-encryption-customer-key"),
            Some(SOURCE_KEY)
        );

        assert_eq!(copy.method, "PUT");
        assert_eq!(
            copy.header("x-amz-copy-source-server-side-encryption-customer-algorithm"),
            Some("AES256")
        );
        assert_eq!(
            copy.header("x-amz-copy-source-server-side-encryption-customer-key"),
            Some(SOURCE_KEY)
        );
        assert_eq!(
            copy.header("x-amz-copy-source-server-side-encryption-customer-key-md5"),
            Some(SOURCE_MD5)
        );
        assert_eq!(
            copy.header("x-amz-server-side-encryption-customer-algorithm"),
            Some("AES256")
        );
        assert_eq!(
            copy.header("x-amz-server-side-encryption-customer-key"),
            Some(DESTINATION_KEY)
        );
        assert_eq!(
            copy.header("x-amz-server-side-encryption-customer-key-md5"),
            Some(DESTINATION_MD5)
        );
    }

    #[test]
    fn test_copy_options_debug_redacts_customer_keys() {
        let options = CopyObjectOptions {
            sse_customer_key: Some("destination-secret".to_owned()),
            copy_source_sse_customer_key: Some("source-secret".to_owned()),
            ..CopyObjectOptions::default()
        };
        let debug = format!("{options:?}");
        assert!(!debug.contains("destination-secret") && !debug.contains("source-secret"));
    }

    /// Both pairs follow the rule of the reads, each refused by its own
    /// name, and the destination key cannot travel with the server-managed
    /// encryption. The source key can: it decrypts, it does not encrypt.
    #[test]
    fn test_copy_customer_keys_are_validated_by_name_and_cannot_mix() {
        const KEY: &str = "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MEA=";

        fn refusal(options: &CopyObjectOptions) -> String {
            let error = validate_copy_options(options)
                .err()
                .expect("the options are refused");
            format!("{error:#}")
        }

        let (source_algorithm, source_key) = (Some("AES256".to_string()), Some(KEY.to_string()));
        let (destination_algorithm, destination_key) =
            (Some("AES256".to_string()), Some(KEY.to_string()));

        let half_source = CopyObjectOptions {
            copy_source_sse_customer_key: source_key.clone(),
            ..CopyObjectOptions::default()
        };
        assert!(
            refusal(&half_source).contains(
                "copy_source_sse_customer_algorithm and copy_source_sse_customer_key go together"
            ),
            "{}",
            refusal(&half_source)
        );
        let bad_source = CopyObjectOptions {
            copy_source_sse_customer_algorithm: Some("aes256".to_string()),
            copy_source_sse_customer_key: source_key.clone(),
            ..CopyObjectOptions::default()
        };
        assert!(
            refusal(&bad_source).contains("copy_source_sse_customer_algorithm must be \"AES256\""),
            "{}",
            refusal(&bad_source)
        );

        let half_destination = CopyObjectOptions {
            sse_customer_algorithm: destination_algorithm.clone(),
            ..CopyObjectOptions::default()
        };
        assert!(
            refusal(&half_destination)
                .contains("sse_customer_algorithm and sse_customer_key go together"),
            "{}",
            refusal(&half_destination)
        );

        for server_managed in [
            CopyObjectOptions {
                server_side_encryption: Some("AES256".to_string()),
                ..CopyObjectOptions::default()
            },
            CopyObjectOptions {
                server_side_encryption: Some("aws:kms".to_string()),
                kms_key_id: Some("key-123".to_string()),
                ..CopyObjectOptions::default()
            },
        ] {
            let mixed = CopyObjectOptions {
                sse_customer_algorithm: destination_algorithm.clone(),
                sse_customer_key: destination_key.clone(),
                ..server_managed
            };
            let error = refusal(&mixed);
            assert!(error.contains("not both"), "{error}");
        }

        // The source key decrypts what is read and the copy is stored with
        // the server-managed encryption: the two travel together.
        let decrypt_only = CopyObjectOptions {
            copy_source_sse_customer_algorithm: source_algorithm,
            copy_source_sse_customer_key: source_key,
            server_side_encryption: Some("AES256".to_string()),
            ..CopyObjectOptions::default()
        };
        assert!(validate_copy_options(&decrypt_only).is_ok());
    }

    /// An unknown encryption, a tag set that is no set of pairs, and a date
    /// that is no date are refused by naming the field.
    #[test]
    fn test_validate_copy_options_names_the_refused_field() {
        fn refusal(options: &CopyObjectOptions) -> String {
            let error = validate_copy_options(options)
                .err()
                .expect("the options are refused");
            format!("{error:#}")
        }

        let bad_encryption = CopyObjectOptions {
            server_side_encryption: Some("aes256".to_string()),
            ..CopyObjectOptions::default()
        };
        assert!(
            refusal(&bad_encryption).contains("Invalid server_side_encryption 'aes256'"),
            "{}",
            refusal(&bad_encryption)
        );

        for tagging in ["tier", "=critical", "tier=critical&env", "a=b%2"] {
            let bad_tags = CopyObjectOptions {
                tagging: Some(tagging.to_string()),
                tagging_directive: Some("REPLACE".to_string()),
                ..CopyObjectOptions::default()
            };
            let error = refusal(&bad_tags);
            assert!(
                error.contains(&format!("Invalid tagging '{tagging}'")),
                "{error}"
            );
        }

        let bad_date = CopyObjectOptions {
            copy_source_if_modified_since: Some("yesterday".to_string()),
            ..CopyObjectOptions::default()
        };
        assert!(
            refusal(&bad_date).contains("Invalid copy_source_if_modified_since"),
            "{}",
            refusal(&bad_date)
        );
        let bad_date = CopyObjectOptions {
            copy_source_if_unmodified_since: Some("yesterday".to_string()),
            ..CopyObjectOptions::default()
        };
        assert!(refusal(&bad_date).contains("Invalid copy_source_if_unmodified_since"));

        // What the fields accept: the three algorithms, encoded pairs, and
        // the two date spellings.
        for encryption in ["AES256", "aws:kms", "aws:kms:dsse"] {
            let options = CopyObjectOptions {
                server_side_encryption: Some(encryption.to_string()),
                ..CopyObjectOptions::default()
            };
            assert!(validate_copy_options(&options).is_ok(), "{encryption}");
        }
        for tagging in [
            "tier=critical%20data&env=prod&note=",
            // The value may carry a '=' and an encoded one.
            "filter=a=b&where=x%3Dy",
        ] {
            let tagged = CopyObjectOptions {
                tagging: Some(tagging.to_string()),
                tagging_directive: Some("REPLACE".to_string()),
                ..CopyObjectOptions::default()
            };
            assert!(validate_copy_options(&tagged).is_ok(), "{tagging}");
        }
        for date in ["2030-01-05T00:00:00Z", "Sat, 05 Jan 2030 00:00:00 GMT"] {
            let options = CopyObjectOptions {
                copy_source_if_modified_since: Some(date.to_string()),
                ..CopyObjectOptions::default()
            };
            assert!(validate_copy_options(&options).is_ok(), "{date}");
        }
    }

    /// The copy's encryption, tags, and source date conditionals travel as
    /// request headers, the way the wire expects them.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_encrypted_tagged_conditional_copy_travels_as_headers() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| {
            Answer::ok("<CopyObjectResult><ETag>\"e\"</ETag></CopyObjectResult>")
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        client
            .copy_object(
                "src",
                "doc.txt",
                "dst",
                "copy.txt",
                CopyObjectOptions {
                    server_side_encryption: Some("aws:kms".to_string()),
                    kms_key_id: Some("key-123".to_string()),
                    tagging: Some("tier=critical".to_string()),
                    tagging_directive: Some("REPLACE".to_string()),
                    copy_source_if_modified_since: Some("2026-01-01T00:00:00Z".to_string()),
                    copy_source_if_unmodified_since: Some("2030-01-01T00:00:00Z".to_string()),
                    ..CopyObjectOptions::default()
                },
            )
            .await
            .unwrap();

        let request = &endpoint.requests()[0];
        assert_eq!(
            request.header("x-amz-server-side-encryption"),
            Some("aws:kms")
        );
        assert_eq!(
            request.header("x-amz-server-side-encryption-aws-kms-key-id"),
            Some("key-123")
        );
        assert_eq!(request.header("x-amz-tagging"), Some("tier=critical"));
        assert_eq!(request.header("x-amz-tagging-directive"), Some("REPLACE"));
        assert!(
            request
                .header("x-amz-copy-source-if-modified-since")
                .is_some(),
            "the source date conditional travels as a header"
        );
        assert!(
            request
                .header("x-amz-copy-source-if-unmodified-since")
                .is_some()
        );
    }

    #[tokio::test]
    async fn test_non_multipart_sse_c_rejects_non_loopback_http() {
        const KEY: &str = "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MEA=";
        let insecure = S3Client::for_endpoint("http://storage.example.com:9000");

        let copy_err = insecure
            .copy_object(
                "src",
                "a.txt",
                "dst",
                "b.txt",
                CopyObjectOptions {
                    sse_customer_algorithm: Some("AES256".into()),
                    sse_customer_key: Some(KEY.into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap_err()
            .to_string();
        assert!(
            copy_err.contains("HTTPS endpoint or a loopback IP"),
            "{copy_err}"
        );

        let get_err = insecure
            .get_object(
                "src",
                "a.txt",
                crate::s3_client::GetObjectOptions {
                    sse_customer_algorithm: Some("AES256".into()),
                    sse_customer_key: Some(KEY.into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap_err()
            .to_string();
        assert!(
            get_err.contains("HTTPS endpoint or a loopback IP"),
            "{get_err}"
        );

        let upload_err = insecure
            .upload_content(
                "hello",
                "dst",
                "a.txt",
                crate::s3_client::UploadFileOptions {
                    sse_customer_algorithm: Some("AES256".into()),
                    sse_customer_key: Some(KEY.into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap_err()
            .to_string();
        assert!(
            upload_err.contains("HTTPS endpoint or a loopback IP"),
            "{upload_err}"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_copy_replace_preserves_redirect_and_respects_source_preconditions() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|request| match request.method.as_str() {
            "HEAD" => Answer::with_headers(
                200,
                "",
                [
                    ("ETag", "\"src-etag-1\""),
                    ("x-amz-website-redirect-location", "/moved-here"),
                ],
            ),
            "PUT" => Answer::ok("<CopyObjectResult><ETag>\"dst-etag\"</ETag></CopyObjectResult>"),
            _ => unreachable!(),
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        for (version_id, if_unmodified_since) in [
            (None, None),
            (Some("null"), None),
            (None, Some("2026-01-01T00:00:00Z")),
        ] {
            client
                .copy_object(
                    "src",
                    "page.html",
                    "dst",
                    "page.html",
                    CopyObjectOptions {
                        cache_control: Some("max-age=60".into()),
                        source_version_id: version_id.map(str::to_owned),
                        copy_source_if_unmodified_since: if_unmodified_since.map(str::to_owned),
                        ..Default::default()
                    },
                )
                .await
                .unwrap();
        }

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 6);
        for request in [&requests[1], &requests[3], &requests[5]] {
            assert_eq!(
                request.header("x-amz-website-redirect-location"),
                Some("/moved-here")
            );
        }
        for request in [&requests[1], &requests[3]] {
            assert_eq!(
                request.header("x-amz-copy-source-if-match"),
                Some("\"src-etag-1\"")
            );
        }
        assert_eq!(
            requests[3].header("x-amz-copy-source"),
            Some("src/page.html?versionId=null")
        );
        assert_eq!(requests[5].header("x-amz-copy-source-if-match"), None);
        assert_eq!(
            requests[5].header("x-amz-copy-source-if-unmodified-since"),
            Some("Thu, 01 Jan 2026 00:00:00 GMT")
        );
    }
}
