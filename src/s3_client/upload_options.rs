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
use aws_sdk_s3::operation::put_object::builders::PutObjectFluentBuilder;
use aws_sdk_s3::primitives::{DateTime, DateTimeFormat};
use base64::Engine as _;
use md5::Digest;

use super::types::UploadFileOptions;

/// Validate an SSE-C customer key and return its MD5, base64-encoded: the
/// key has to decode to the 32 bytes AES-256 uses.
fn compute_sse_customer_key_md5(prefix: &str, key: &str) -> Result<String> {
    let raw = base64::engine::general_purpose::STANDARD
        .decode(key)
        .map_err(|_| anyhow::anyhow!("{prefix}_key must be a base64-encoded 32-byte key"))?;
    if raw.len() != 32 {
        anyhow::bail!(
            "{prefix}_key must decode to 32 bytes; this one decodes to {}",
            raw.len()
        );
    }
    Ok(base64::engine::general_purpose::STANDARD.encode(md5::Md5::digest(raw)))
}

/// The reads spell SSE-C like the writes do: algorithm and key go together,
/// the algorithm is `AES256`, and the key has to decode to the 32 bytes
/// AES-256 uses. Returns the key's base64-encoded MD5 so the request carries
/// it, or `None` when no SSE-C pair was given. A `key_md5` without the pair
/// is refused: the MD5 is derived from the key, so it is not a way around
/// providing one.
pub(crate) fn validate_sse_customer_pair(
    algorithm: Option<&str>,
    key: Option<&str>,
    key_md5: Option<&str>,
) -> Result<Option<String>> {
    match (algorithm, key) {
        (None, None) if key_md5.is_some() => anyhow::bail!(
            "sse_customer_key_md5 is the MD5 of sse_customer_key and needs the key and \
             sse_customer_algorithm; omit it and it is computed from the key"
        ),
        _ => {
            let Some(pair) = validate_sse_pair("sse_customer", algorithm, key)? else {
                return Ok(None);
            };
            if let Some(provided) = key_md5 {
                anyhow::ensure!(
                    provided == pair.key_md5,
                    "sse_customer_key_md5 does not match the MD5 of sse_customer_key"
                );
            }
            Ok(Some(pair.key_md5))
        }
    }
}

/// Validate an SSE-C pair the way the reads do, under the parameter names a
/// copy uses: `prefix` is `sse_customer` for the copy's destination and
/// `copy_source_sse_customer` for its source, so a refusal names the field.
pub(super) struct SseCustomerKey<'a> {
    pub algorithm: &'static str,
    pub key: &'a str,
    pub key_md5: String,
}

pub(super) fn validate_sse_pair<'a>(
    prefix: &str,
    algorithm: Option<&str>,
    key: Option<&'a str>,
) -> Result<Option<SseCustomerKey<'a>>> {
    match (algorithm, key) {
        (None, None) => Ok(None),
        (Some(algorithm), Some(key)) => {
            if algorithm != "AES256" {
                anyhow::bail!("{prefix}_algorithm must be \"AES256\"");
            }
            Ok(Some(SseCustomerKey {
                algorithm: "AES256",
                key,
                key_md5: compute_sse_customer_key_md5(prefix, key)?,
            }))
        }
        _ => anyhow::bail!("{prefix}_algorithm and {prefix}_key go together"),
    }
}

/// The checksum algorithms S3 accepts on a write.
const CHECKSUM_ALGORITHMS: [&str; 5] = ["CRC32", "CRC32C", "SHA1", "SHA256", "CRC64NVME"];

/// The `x-amz-server-side-encryption` algorithms S3 defines, by their
/// exact spelling.
const SERVER_SIDE_ENCRYPTION: [&str; 3] = ["AES256", "aws:kms", "aws:kms:dsse"];

/// Refuse a checksum algorithm S3 does not define, by its exact spelling.
/// The object and its parts are checksummed with the same set.
pub(super) fn validate_checksum_algorithm(algorithm: &str) -> Result<()> {
    if !CHECKSUM_ALGORITHMS.contains(&algorithm) {
        anyhow::bail!(
            "Invalid checksum_algorithm '{algorithm}': the checksum is one of CRC32, CRC32C, \
             SHA1, SHA256, CRC64NVME (exact spelling, case-sensitive)"
        );
    }
    Ok(())
}

/// Prefer the negotiated checksum. Without it, only an unambiguous response
/// identifies which digest belongs in multipart completion.
pub(super) fn part_checksum(
    algorithm: Option<&str>,
    values: [Option<String>; 5],
) -> Option<super::Checksum> {
    let mut returned = CHECKSUM_ALGORITHMS
        .into_iter()
        .zip(values)
        .filter_map(|(name, value)| value.map(|value| (name, value)));
    let (name, value) = match algorithm {
        Some(expected) => returned.find(|(name, _)| *name == expected)?,
        None => {
            let first = returned.next()?;
            if returned.next().is_some() {
                return None;
            }
            first
        }
    };
    Some(super::Checksum {
        algorithm: name.into(),
        value,
    })
}

/// Refuse an `x-amz-server-side-encryption` algorithm S3 does not define,
/// by its exact spelling. An object takes it when it is written, when it is
/// copied, and when its multipart upload starts.
pub(super) fn validate_server_side_encryption(encryption: &str) -> Result<()> {
    if !SERVER_SIDE_ENCRYPTION.contains(&encryption) {
        anyhow::bail!(
            "Invalid server_side_encryption '{encryption}': it is AES256, aws:kms, or \
             aws:kms:dsse (exact spelling, case-sensitive)"
        );
    }
    Ok(())
}

/// Refuse a tag set that is not what the `x-amz-tagging` header carries:
/// URL-encoded `key=value` pairs joined by `&`, every key non-empty, every
/// percent escape complete. Whether the values are encoded correctly is
/// the backend's call; the shape is checked here because a set without it
/// is stored as one odd tag (RustFS reads a bare `tier` as a tag with an
/// empty value) or refused with an error that names no field. An empty
/// pair between two `&` is skipped, as the backends do.
pub(super) fn validate_tagging(tagging: &str) -> Result<()> {
    let invalid = |reason: String| {
        anyhow::anyhow!(
            "Invalid tagging '{tagging}': {reason}; expected URL-encoded key=value pairs \
             joined by '&', e.g. tier=critical&env=prod"
        )
    };
    if tagging.is_empty() {
        return Err(invalid("it is empty".to_string()));
    }
    let mut pairs = tagging
        .split('&')
        .filter(|pair| !pair.is_empty())
        .peekable();
    if pairs.peek().is_none() {
        return Err(invalid("it has no tag pairs".to_string()));
    }
    for pair in pairs {
        let Some((key, _)) = pair.split_once('=') else {
            return Err(invalid(format!("'{pair}' has no '='")));
        };
        if key.is_empty() {
            return Err(invalid(format!("'{pair}' has an empty key")));
        }
        let bytes = pair.as_bytes();
        for (index, byte) in bytes.iter().enumerate() {
            if *byte == b'%'
                && !bytes
                    .get(index + 1..index + 3)
                    .is_some_and(|escape| escape.iter().all(u8::is_ascii_hexdigit))
            {
                return Err(invalid("'%' is not followed by two hex digits".to_string()));
            }
        }
    }
    Ok(())
}

/// Validate upload options locally before sending a request to S3.
///
/// These are the combinations the backends answer with `InvalidArgument`,
/// refused here with a message that names the field: a KMS key ID only
/// applies with `aws:kms` or `aws:kms:dsse`, a request names either the
/// server-managed encryption or a customer-provided key (never both), the
/// SSE-C and Object Lock pairs go together, and the dates have to parse.
pub(super) fn validate_upload_options(options: &mut UploadFileOptions) -> Result<UploadDates> {
    if let Some(encryption) = &options.server_side_encryption {
        validate_server_side_encryption(encryption)?;
    }

    if let Some(tagging) = &options.tagging {
        validate_tagging(tagging)?;
    }

    if options.ssekms_key_id.is_some()
        && !matches!(
            options.server_side_encryption.as_deref(),
            Some("aws:kms" | "aws:kms:dsse")
        )
    {
        anyhow::bail!(
            "kms_key_id requires server_side_encryption to be \"aws:kms\" or \"aws:kms:dsse\""
        );
    }

    // S3 and RustFS refuse a request that names both kinds of encryption.
    let server_managed =
        options.server_side_encryption.is_some() || options.ssekms_key_id.is_some();
    let customer_key = options.sse_customer_algorithm.is_some()
        || options.sse_customer_key.is_some()
        || options.sse_customer_key_md5.is_some();
    if server_managed && customer_key {
        anyhow::bail!(
            "sse_customer_algorithm and sse_customer_key go alone: a request names either \
             server_side_encryption (with kms_key_id) or a customer-provided key, not both"
        );
    }

    if let Some(algorithm) = &options.checksum_algorithm {
        validate_checksum_algorithm(algorithm)?;
    }

    // SSE-C: the pair, the `AES256` spelling, and the refusal of a lone
    // MD5 are enforced by the shared helper, and the key's MD5 is computed
    // here, so the caller does not have to.
    if let Some(key_md5) = validate_sse_customer_pair(
        options.sse_customer_algorithm.as_deref(),
        options.sse_customer_key.as_deref(),
        options.sse_customer_key_md5.as_deref(),
    )? {
        options.sse_customer_key_md5 = Some(key_md5);
    }

    // Object Lock headers: the mode and the retain-until date only work as
    // a pair, and only on a lock-enabled bucket. Whether the date lies in
    // the future is the backend's call: it decides with its own clock.
    let retain_until = match (
        options.object_lock_mode.as_deref(),
        options.object_lock_retain_until_date.as_deref(),
    ) {
        (None, None) => None,
        (Some(mode), Some(date)) => {
            if mode != "GOVERNANCE" && mode != "COMPLIANCE" {
                anyhow::bail!(
                    "Invalid object_lock_mode '{mode}': the retention is \"GOVERNANCE\" \
                     or \"COMPLIANCE\""
                );
            }
            Some(parse_amz_date(date).context("Invalid object_lock_retain_until_date")?)
        }
        (mode, date) => {
            anyhow::bail!(
                "object_lock_mode and object_lock_retain_until_date go together: got \
                 mode={mode:?}, date={date:?}"
            );
        }
    };

    if let Some(status) = &options.object_lock_legal_hold_status
        && status != "ON"
        && status != "OFF"
    {
        anyhow::bail!(
            "Invalid object_lock_legal_hold_status '{status}': the hold is \"ON\" or \"OFF\""
        );
    }

    let expires = options
        .expires
        .as_deref()
        .map(parse_amz_date)
        .transpose()
        .context("Invalid expires")?;
    Ok(UploadDates {
        retain_until,
        expires,
    })
}

/// Parsed dates can be transferred directly to PUT or multipart creation.
#[derive(Debug)]
pub(super) struct UploadDates {
    pub retain_until: Option<DateTime>,
    pub expires: Option<DateTime>,
}

/// Parse a timestamp the way the tools take their dates, on writes and on
/// reads alike: ISO 8601 (`Z` or a numeric offset), then the RFC 7231
/// HTTP-date format S3 spells its headers in.
pub(super) fn parse_amz_date(value: &str) -> Result<DateTime> {
    DateTime::from_str(value, DateTimeFormat::DateTimeWithOffset)
        .or_else(|_| DateTime::from_str(value, DateTimeFormat::HttpDate))
        .map_err(|_| {
            anyhow::anyhow!(
                "invalid date '{value}': expected an ISO 8601 timestamp (e.g. \
                 2030-01-01T00:00:00Z or 2030-01-01T08:00:00+08:00) or an HTTP date (e.g. \
                 Sat, 05 Jan 2030 00:00:00 GMT)"
            )
        })
}

/// Apply the object-level upload options — storage class, standard content
/// headers, server-side encryption, and user metadata — to a `PutObject`
/// request.
pub(super) fn apply_put_object_options(
    mut request: PutObjectFluentBuilder,
    options: &UploadFileOptions,
    dates: UploadDates,
) -> PutObjectFluentBuilder {
    if let Some(storage_class) = &options.storage_class {
        request = request.storage_class(storage_class.as_str().into());
    }

    if let Some(cache_control) = &options.cache_control {
        request = request.cache_control(cache_control);
    }

    if let Some(content_disposition) = &options.content_disposition {
        request = request.content_disposition(content_disposition);
    }

    if let Some(content_encoding) = &options.content_encoding {
        request = request.content_encoding(content_encoding);
    }

    if let Some(content_language) = &options.content_language {
        request = request.content_language(content_language);
    }

    if let Some(sse) = &options.server_side_encryption {
        request = request.server_side_encryption(sse.as_str().into());
    }

    if let Some(kms_key_id) = &options.ssekms_key_id {
        request = request.ssekms_key_id(kms_key_id);
    }

    if let Some(tagging) = &options.tagging {
        request = request.tagging(tagging);
    }

    if let Some(if_match) = &options.if_match {
        request = request.if_match(if_match);
    }

    if let Some(if_none_match) = &options.if_none_match {
        request = request.if_none_match(if_none_match);
    }

    if let Some(metadata_map) = &options.metadata {
        for (key, value) in metadata_map {
            request = request.metadata(key, value);
        }
    }

    if let Some(algorithm) = &options.checksum_algorithm {
        request = request.checksum_algorithm(algorithm.as_str().into());
    }

    if let (Some(algorithm), Some(key)) =
        (&options.sse_customer_algorithm, &options.sse_customer_key)
    {
        request = request
            .sse_customer_algorithm(algorithm.as_str())
            .sse_customer_key(key);
        if let Some(key_md5) = &options.sse_customer_key_md5 {
            request = request.sse_customer_key_md5(key_md5);
        }
    }

    if let Some(mode) = &options.object_lock_mode {
        request = request.object_lock_mode(mode.as_str().into());
    }
    if let Some(status) = &options.object_lock_legal_hold_status {
        request = request.object_lock_legal_hold_status(status.as_str().into());
    }

    if let Some(redirect) = &options.website_redirect_location {
        request = request.website_redirect_location(redirect);
    }
    request
        .set_object_lock_retain_until_date(dates.retain_until)
        .set_expires(dates.expires)
}

#[cfg(test)]
mod backend_tests {
    use super::*;
    use crate::s3_client::S3Client;
    use crate::s3_client::fake_s3::{FakeS3, OK};

    #[test]
    fn test_validate_upload_options_rejects_kms_key_without_kms_sse() {
        let mut missing_sse = UploadFileOptions {
            ssekms_key_id: Some("key-123".to_string()),
            ..UploadFileOptions::default()
        };
        assert!(validate_upload_options(&mut missing_sse).is_err());

        let mut aes_with_kms_key = UploadFileOptions {
            server_side_encryption: Some("AES256".to_string()),
            ssekms_key_id: Some("key-123".to_string()),
            ..UploadFileOptions::default()
        };
        assert!(validate_upload_options(&mut aes_with_kms_key).is_err());

        for sse in ["aws:kms", "aws:kms:dsse"] {
            let mut valid = UploadFileOptions {
                server_side_encryption: Some(sse.to_string()),
                ssekms_key_id: Some("key-123".to_string()),
                ..UploadFileOptions::default()
            };
            assert!(validate_upload_options(&mut valid).is_ok(), "{sse}");
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_conditional_and_encrypted_writes_travel_as_headers() {
        let endpoint = FakeS3::start(|_| OK);
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let mut options = UploadFileOptions {
            server_side_encryption: Some("aws:kms".to_string()),
            ssekms_key_id: Some("key-123".to_string()),
            tagging: Some("tier=critical".to_string()),
            if_none_match: Some("*".to_string()),
            ..UploadFileOptions::default()
        };
        let dates = validate_upload_options(&mut options).unwrap();
        let request = client.client.put_object().bucket("bucket").key("doc.txt");
        let request = apply_put_object_options(request, &options, dates);
        request.send().await.unwrap();

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(
            requests[0].header("x-amz-server-side-encryption"),
            Some("aws:kms")
        );
        assert_eq!(
            requests[0].header("x-amz-server-side-encryption-aws-kms-key-id"),
            Some("key-123")
        );
        assert_eq!(requests[0].header("x-amz-tagging"), Some("tier=critical"));
        assert_eq!(requests[0].header("if-none-match"), Some("*"));

        // An if-match write sends its header as well.
        let mut options = UploadFileOptions {
            if_match: Some("\"etag-1\"".to_string()),
            ..UploadFileOptions::default()
        };
        let dates = validate_upload_options(&mut options).unwrap();
        let request = client.client.put_object().bucket("bucket").key("doc.txt");
        let request = apply_put_object_options(request, &options, dates);
        request.send().await.unwrap();
        let requests = endpoint.requests();
        assert_eq!(requests[1].header("if-match"), Some("\"etag-1\""));
    }
}

#[cfg(test)]
mod data_path_tests {
    use super::*;
    use crate::s3_client::S3Client;
    use crate::s3_client::fake_s3::{Answer, FakeS3, OK};

    /// The base64-encoded 32-byte key `01234567890123456789012345678901`.
    const SSE_KEY: &str = "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MEA=";
    /// Its MD5, base64-encoded.
    const SSE_KEY_MD5: &str = "V3TvT/tj7W6+pjtmO2Hfkw==";

    #[test]
    fn test_sse_c_key_md5_is_computed_and_combinations_are_refused() {
        let mut options = UploadFileOptions {
            sse_customer_algorithm: Some("AES256".to_string()),
            sse_customer_key: Some(SSE_KEY.to_string()),
            ..UploadFileOptions::default()
        };
        validate_upload_options(&mut options).unwrap();
        assert_eq!(options.sse_customer_key_md5.as_deref(), Some(SSE_KEY_MD5));

        let mut key_only = UploadFileOptions {
            sse_customer_key: Some(SSE_KEY.to_string()),
            ..UploadFileOptions::default()
        };
        assert!(validate_upload_options(&mut key_only).is_err());

        let mut algorithm_only = UploadFileOptions {
            sse_customer_algorithm: Some("AES256".to_string()),
            ..UploadFileOptions::default()
        };
        assert!(validate_upload_options(&mut algorithm_only).is_err());

        let mut wrong_algorithm = UploadFileOptions {
            sse_customer_algorithm: Some("aws:kms".to_string()),
            sse_customer_key: Some(SSE_KEY.to_string()),
            ..UploadFileOptions::default()
        };
        assert!(validate_upload_options(&mut wrong_algorithm).is_err());

        let mut short_key = UploadFileOptions {
            sse_customer_algorithm: Some("AES256".to_string()),
            sse_customer_key: Some("c2hvcnQ=".to_string()),
            ..UploadFileOptions::default()
        };
        let error = validate_upload_options(&mut short_key)
            .unwrap_err()
            .to_string();
        assert!(error.contains("32 bytes"), "{error}");

        let mut bad_checksum = UploadFileOptions {
            checksum_algorithm: Some("SHA512".to_string()),
            ..UploadFileOptions::default()
        };
        assert!(validate_upload_options(&mut bad_checksum).is_err());

        let mut mode_without_date = UploadFileOptions {
            object_lock_mode: Some("COMPLIANCE".to_string()),
            ..UploadFileOptions::default()
        };
        assert!(validate_upload_options(&mut mode_without_date).is_err());

        let mut bad_hold = UploadFileOptions {
            object_lock_legal_hold_status: Some("on".to_string()),
            ..UploadFileOptions::default()
        };
        assert!(validate_upload_options(&mut bad_hold).is_err());

        let mut valid_lock = UploadFileOptions {
            object_lock_mode: Some("GOVERNANCE".to_string()),
            object_lock_retain_until_date: Some("2030-01-01T00:00:00Z".to_string()),
            ..UploadFileOptions::default()
        };
        assert!(validate_upload_options(&mut valid_lock).is_ok());
    }

    /// The message the validation refuses `options` with, causes included,
    /// the way the tools print an error.
    fn refusal(options: &UploadFileOptions) -> String {
        let error =
            validate_upload_options(&mut options.clone()).expect_err("the options are refused");
        format!("{error:#}")
    }

    #[test]
    fn test_encryption_kinds_and_a_lone_digest_do_not_mix() {
        // The server-managed algorithms, by their exact spelling.
        for encryption in ["AES256", "aws:kms", "aws:kms:dsse"] {
            let mut options = UploadFileOptions {
                server_side_encryption: Some(encryption.to_string()),
                ..Default::default()
            };
            assert!(
                validate_upload_options(&mut options).is_ok(),
                "{encryption}"
            );
        }
        for encryption in ["aes256", "AES-256", "sse", "banana"] {
            let options = UploadFileOptions {
                server_side_encryption: Some(encryption.to_string()),
                ..Default::default()
            };
            let error = refusal(&options);
            assert!(
                error.contains(&format!("Invalid server_side_encryption '{encryption}'")),
                "{error}"
            );
        }

        // Server-managed encryption and a customer key never travel together.
        let mixed = UploadFileOptions {
            server_side_encryption: Some("AES256".to_string()),
            sse_customer_algorithm: Some("AES256".to_string()),
            sse_customer_key: Some(SSE_KEY.to_string()),
            ..Default::default()
        };
        assert!(refusal(&mixed).contains("not both"), "{}", refusal(&mixed));
        let mixed_kms = UploadFileOptions {
            server_side_encryption: Some("aws:kms".to_string()),
            ssekms_key_id: Some("key-123".to_string()),
            sse_customer_key: Some(SSE_KEY.to_string()),
            sse_customer_algorithm: Some("AES256".to_string()),
            ..Default::default()
        };
        assert!(refusal(&mixed_kms).contains("not both"));

        // A key MD5 on its own is no encryption: the digest is derived from
        // the key, on writes as on reads.
        let lone_digest = UploadFileOptions {
            sse_customer_key_md5: Some(SSE_KEY_MD5.to_string()),
            ..Default::default()
        };
        let error = refusal(&lone_digest);
        assert!(
            error.contains("sse_customer_key_md5 is the MD5 of sse_customer_key"),
            "{error}"
        );
        assert!(validate_sse_customer_pair(None, None, Some(SSE_KEY_MD5)).is_err());
        assert!(
            validate_sse_customer_pair(None, None, None)
                .unwrap()
                .is_none()
        );
    }

    /// A tag set is refused by naming what is wrong with it, since the
    /// backends answer an empty key or a broken escape without naming the
    /// field, and store a bare key as a tag with an empty value.
    #[test]
    fn test_tagging_is_refused_by_naming_what_is_wrong_with_it() {
        for (tagging, reason) in [
            ("", "it is empty"),
            ("&", "it has no tag pairs"),
            ("&&&", "it has no tag pairs"),
            ("tier", "'tier' has no '='"),
            ("tier=critical&env", "'env' has no '='"),
            ("=critical", "'=critical' has an empty key"),
            ("a=b%2", "'%' is not followed by two hex digits"),
            ("a=%ZZ=b", "'%' is not followed by two hex digits"),
        ] {
            let error = format!("{:#}", validate_tagging(tagging).unwrap_err());
            assert!(
                error.starts_with(&format!("Invalid tagging '{tagging}': {reason};")),
                "{tagging:?}: {error}"
            );
        }

        // What the backends store: encoded pairs, empty values, a value
        // that carries '=' (RustFS reads `a` as `b=c`), and an empty pair
        // between two '&' is skipped.
        for tagging in [
            "tier=critical",
            "tier=critical%20data&env=prod&note=",
            "filter=a=b&where=x%3Dy",
            "a=b&&c=d&",
        ] {
            assert!(validate_tagging(tagging).is_ok(), "{tagging}");
        }
    }

    #[test]
    fn test_dates_parse_in_their_three_spellings_or_refuse_the_options() {
        for date in [
            "2030-01-01T00:00:00Z",
            "2030-01-01T08:00:00+08:00",
            "Sat, 05 Jan 2030 00:00:00 GMT",
        ] {
            assert!(parse_amz_date(date).is_ok(), "{date}");
            let mut options = UploadFileOptions {
                expires: Some(date.to_string()),
                object_lock_mode: Some("GOVERNANCE".to_string()),
                object_lock_retain_until_date: Some(date.to_string()),
                ..Default::default()
            };
            assert!(validate_upload_options(&mut options).is_ok(), "{date}");
        }

        // No date at all, a timezone-less one, and a misspelled HTTP date.
        for date in [
            "tomorrow",
            "2030-01-01T00:00:00",
            "2030-01-01",
            "Sat, 05 Jan 2030",
        ] {
            let options = UploadFileOptions {
                expires: Some(date.to_string()),
                ..Default::default()
            };
            let error = refusal(&options);
            assert!(error.contains("Invalid expires"), "{date}: {error}");
            assert!(error.contains("invalid date"), "{date}: {error}");
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_data_path_options_travel_as_headers() {
        let endpoint = FakeS3::start(|_| OK);
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let mut options = UploadFileOptions {
            checksum_algorithm: Some("SHA256".to_string()),
            sse_customer_algorithm: Some("AES256".to_string()),
            sse_customer_key: Some(SSE_KEY.to_string()),
            object_lock_mode: Some("GOVERNANCE".to_string()),
            object_lock_retain_until_date: Some("2030-01-01T00:00:00Z".to_string()),
            object_lock_legal_hold_status: Some("ON".to_string()),
            website_redirect_location: Some("/another-key".to_string()),
            expires: Some("Sat, 05 Jan 2030 00:00:00 GMT".to_string()),
            ..UploadFileOptions::default()
        };
        let dates = validate_upload_options(&mut options).unwrap();

        let request = client.client.put_object().bucket("bucket").key("doc.txt");
        let request = apply_put_object_options(request, &options, dates);
        request.send().await.unwrap();

        let headers = &endpoint.requests()[0];
        assert!(headers.header("x-amz-checksum-sha256").is_some());
        assert_eq!(
            headers.header("x-amz-server-side-encryption-customer-algorithm"),
            Some("AES256")
        );
        assert_eq!(
            headers.header("x-amz-server-side-encryption-customer-key"),
            Some(SSE_KEY)
        );
        assert_eq!(
            headers.header("x-amz-server-side-encryption-customer-key-md5"),
            Some(SSE_KEY_MD5)
        );
        assert_eq!(headers.header("x-amz-object-lock-mode"), Some("GOVERNANCE"));
        assert!(
            headers
                .header("x-amz-object-lock-retain-until-date")
                .is_some()
        );
        assert_eq!(headers.header("x-amz-object-lock-legal-hold"), Some("ON"));
        assert_eq!(
            headers.header("x-amz-website-redirect-location"),
            Some("/another-key")
        );
        assert!(headers.header("expires").is_some());
        let _ = Answer::ok("");
    }

    #[test]
    fn test_validate_sse_customer_pair_rejects_mismatched_key_md5() {
        const KEY: &str = "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MEA=";
        const GOOD_MD5: &str = "V3TvT/tj7W6+pjtmO2Hfkw==";
        const BAD_MD5: &str = "AAAAAAAAAAAAAAAAAAAAAA==";

        assert_eq!(
            validate_sse_customer_pair(Some("AES256"), Some(KEY), Some(GOOD_MD5)).unwrap(),
            Some(GOOD_MD5.to_string())
        );
        let err = validate_sse_customer_pair(Some("AES256"), Some(KEY), Some(BAD_MD5))
            .unwrap_err()
            .to_string();
        assert!(err.contains("does not match"), "{err}");
        assert!(!err.contains(KEY), "{err}");
        assert!(!err.contains(GOOD_MD5), "{err}");
    }
}
