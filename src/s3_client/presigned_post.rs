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

//! Presigned POST policies for browser form uploads.
//!
//! The AWS SDK for Rust signs queries and headers but has no API for the
//! presigned POST flow, so this module builds the policy document and its
//! signature by hand: a JSON object (base64-encoded) that names the
//! bucket, constrains the destination key, and lists the SigV4 fields the
//! client must send, signed with the SigV4 key derivation. The derivation
//! itself comes from `aws_sigv4`'s public `sign::v4` helpers — the same
//! functions the SDK signs every request with. Everything happens
//! locally: no request leaves the process, so the tool works offline and
//! cannot touch the storage.

use anyhow::{Context, Result};
use aws_sigv4::sign::v4::{calculate_signature, generate_signing_key};
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use std::time::{Duration, SystemTime};
use tracing::{debug, info};

use crate::config::Config;

/// What the browser substitutes for `${filename}` in the form's `key`
/// field when the policy constrains keys with a prefix instead of an
/// exact destination.
const FILENAME_PLACEHOLDER: &str = "${filename}";

/// A generated presigned POST: the form action and the fields a browser
/// sends with it.
#[derive(Clone, Serialize, Deserialize)]
pub struct PresignedPostResult {
    /// URL the multipart form posts to.
    pub url: String,
    pub bucket: String,
    /// The value the form's `key` field carries: the exact destination
    /// key, or the prefix followed by `${filename}` in prefix mode.
    pub key: String,
    /// The key prefix in prefix mode; `None` pins one exact key.
    pub key_prefix: Option<String>,
    /// The form fields in the order they belong in, `file` excepted.
    pub fields: Vec<(String, String)>,
    /// The base64-encoded policy document the `policy` field carries.
    pub policy: String,
    /// ISO 8601 UTC moment the policy expires at.
    pub expiration: String,
    pub expires_in_secs: u64,
}

impl std::fmt::Debug for PresignedPostResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let redacted_fields: Vec<(&str, &str)> = self
            .fields
            .iter()
            .map(|(name, value)| {
                let sensitive = name.eq_ignore_ascii_case("policy")
                    || name.eq_ignore_ascii_case("x-amz-signature")
                    || name.eq_ignore_ascii_case("x-amz-security-token");
                (
                    name.as_str(),
                    if sensitive {
                        "[redacted]"
                    } else {
                        value.as_str()
                    },
                )
            })
            .collect();
        f.debug_struct("PresignedPostResult")
            .field("url", &self.url)
            .field("bucket", &self.bucket)
            .field("key", &self.key)
            .field("key_prefix", &self.key_prefix)
            .field("fields", &redacted_fields)
            .field("policy", &"[redacted]")
            .field("expiration", &self.expiration)
            .field("expires_in_secs", &self.expires_in_secs)
            .finish()
    }
}

/// Generate a presigned POST policy for browser form uploads.
///
/// Exactly one of `key` (an exact destination) and `key_prefix` (any key
/// under a prefix) must be given; `content_type` binds the form to one
/// type; `content_length_min` and `content_length_max` bound the upload
/// size and must be given together; `expires_in_secs` is validated
/// against the SigV4 7-day maximum.
#[allow(clippy::too_many_arguments)]
pub fn presigned_post(
    config: &Config,
    bucket_name: &str,
    key: Option<&str>,
    key_prefix: Option<&str>,
    content_type: Option<&str>,
    content_length_min: Option<i64>,
    content_length_max: Option<i64>,
    expires_in_secs: u64,
) -> Result<PresignedPostResult> {
    presigned_post_at(
        config,
        bucket_name,
        key,
        key_prefix,
        content_type,
        content_length_min,
        content_length_max,
        expires_in_secs,
        SystemTime::now(),
    )
}

/// [`presigned_post`] with the signing moment pinned, for golden-value
/// tests.
#[allow(clippy::too_many_arguments)]
fn presigned_post_at(
    config: &Config,
    bucket_name: &str,
    key: Option<&str>,
    key_prefix: Option<&str>,
    content_type: Option<&str>,
    content_length_min: Option<i64>,
    content_length_max: Option<i64>,
    expires_in_secs: u64,
    now: SystemTime,
) -> Result<PresignedPostResult> {
    config.validate()?;

    info!(
        "Generating presigned POST policy for s3://{} (expires in {}s)",
        bucket_name, expires_in_secs
    );

    if !(1..=604800).contains(&expires_in_secs) {
        anyhow::bail!(
            "expires_in_secs must be between 1 and 604800 seconds (7 days), got {expires_in_secs}"
        );
    }

    match (key, key_prefix) {
        (Some(_), Some(_)) => anyhow::bail!(
            "key and key_prefix are mutually exclusive: give one exact destination (key) or \
             one destination prefix (key_prefix), not both"
        ),
        (None, None) => anyhow::bail!(
            "one destination is required: give key (an exact object key) or key_prefix \
             (any key under a prefix)"
        ),
        (Some(""), _) => anyhow::bail!("key must not be empty"),
        (_, Some("")) => anyhow::bail!("key_prefix must not be empty"),
        (Some(k), _) if k.contains(FILENAME_PLACEHOLDER) => anyhow::bail!(
            "key must not contain {FILENAME_PLACEHOLDER}; use key_prefix for browser-supplied filenames"
        ),
        (_, Some(p)) if p.contains(FILENAME_PLACEHOLDER) => anyhow::bail!(
            "key_prefix must not contain {FILENAME_PLACEHOLDER}; it is appended automatically"
        ),
        _ => {}
    }

    match (content_length_min, content_length_max) {
        (Some(_), None) | (None, Some(_)) => anyhow::bail!(
            "content_length_min and content_length_max must be provided together: the \
             policy's content-length-range needs both bounds"
        ),
        (Some(min), Some(max)) => {
            if min < 0 {
                anyhow::bail!("content_length_min must not be negative, got {min}");
            }
            if min > max {
                anyhow::bail!(
                    "content_length_min ({min}) must not exceed content_length_max ({max})"
                );
            }
        }
        (None, None) => {}
    }

    anyhow::ensure!(
        crate::admin_client::is_valid_bucket_name(bucket_name),
        "The presigned POST bucket must be a valid bucket name"
    );
    let url = form_action(config, bucket_name)?;
    let amz_date = format_amz_date(now)?;
    let scope_date = &amz_date[..8];
    let credential = format!(
        "{}/{}/{}/s3/aws4_request",
        config.access_key_id(),
        scope_date,
        config.region
    );

    let expiration_time = now
        .checked_add(Duration::from_secs(expires_in_secs))
        .context("The policy expiration overflows the system clock range")?;
    let expiration = format_iso8601(expiration_time)?;

    // The policy document is plain JSON, base64-encoded exactly as sent.
    // Array-form conditions keep the document free of JSON objects, whose
    // key order serde_json does not guarantee.
    let key_condition = match (key, key_prefix) {
        (Some(key), _) => PostCondition::Text("eq", "$key", key),
        (_, Some(prefix)) => PostCondition::Text("starts-with", "$key", prefix),
        _ => unreachable!("one destination was validated above"),
    };
    let mut conditions = Vec::with_capacity(8);
    conditions.push(PostCondition::Text("eq", "$bucket", bucket_name));
    conditions.push(key_condition);
    if let Some(content_type) = content_type {
        conditions.push(PostCondition::Text("eq", "$Content-Type", content_type));
    }
    if let (Some(min), Some(max)) = (content_length_min, content_length_max) {
        conditions.push(PostCondition::Length("content-length-range", min, max));
    }
    conditions.push(PostCondition::Text(
        "eq",
        "$x-amz-algorithm",
        "AWS4-HMAC-SHA256",
    ));
    conditions.push(PostCondition::Text("eq", "$x-amz-credential", &credential));
    conditions.push(PostCondition::Text("eq", "$x-amz-date", &amz_date));
    // The policy must bind the token too: a form signed for one session
    // must not be replayable with another's.
    let session_token = config.normalized_session_token();
    if let Some(token) = session_token {
        conditions.push(PostCondition::Text("eq", "$x-amz-security-token", token));
    }

    let policy_document = serde_json::to_vec(&PostPolicy {
        expiration: &expiration,
        conditions,
    })
    .context("Failed to render the POST policy document")?;
    let policy = base64::engine::general_purpose::STANDARD.encode(&policy_document);

    let signing_key = generate_signing_key(config.secret_access_key(), now, &config.region, "s3");
    let signature = calculate_signature(&signing_key, policy.as_bytes());

    // The form's key field: the exact destination, or the prefix the
    // browser completes with the uploaded file's name.
    let form_key = match key_prefix {
        Some(prefix) => format!("{prefix}{FILENAME_PLACEHOLDER}"),
        None => key
            .expect("one destination was validated above")
            .to_string(),
    };

    let mut fields = Vec::with_capacity(8);
    fields.push(("key".to_string(), form_key));
    if let Some(content_type) = content_type {
        fields.push(("Content-Type".to_string(), content_type.to_string()));
    }
    fields.push(("policy".to_string(), policy.clone()));
    fields.push((
        "x-amz-algorithm".to_string(),
        "AWS4-HMAC-SHA256".to_string(),
    ));
    fields.push(("x-amz-credential".to_string(), credential));
    fields.push(("x-amz-date".to_string(), amz_date));
    if let Some(token) = session_token {
        fields.push(("x-amz-security-token".to_string(), token.to_string()));
    }
    fields.push(("x-amz-signature".to_string(), signature));

    let result = PresignedPostResult {
        url,
        bucket: bucket_name.to_string(),
        key: fields[0].1.clone(),
        key_prefix: key_prefix.map(str::to_string),
        fields,
        policy,
        expiration,
        expires_in_secs,
    };

    // The policy is a credential grant, so the log never quotes it: the
    // info line above carries the location, nothing else.
    debug!("Presigned POST policy generated for s3://{bucket_name}");

    Ok(result)
}

/// The POST policy document: base64-encoded and signed as rendered.
///
/// The explicit struct (rather than a `serde_json::Value` map) keeps the
/// document byte-for-byte stable: struct fields serialize in declaration
/// order.
#[derive(Serialize)]
struct PostPolicy<'a> {
    expiration: &'a str,
    conditions: Vec<PostCondition<'a>>,
}

/// SigV4 POST conditions are arrays. Borrow values from the request and
/// signing state so the JSON encoder can write them directly.
#[derive(Serialize)]
#[serde(untagged)]
enum PostCondition<'a> {
    Text(&'static str, &'static str, &'a str),
    Length(&'static str, i64, i64),
}

/// The URL the browser posts the form to, addressed the same way the S3
/// client addresses its requests: buckets on custom endpoints ride on the
/// path (the client forces path style for them), while the AWS default
/// uses virtual-hosted style unless `--force-path-style` asks for the
/// path.
fn form_action(config: &Config, bucket_name: &str) -> Result<String> {
    let region = &config.region;
    anyhow::ensure!(
        !region.is_empty()
            && region
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-'),
        "Invalid region for the presigned POST credential scope"
    );

    if let Some(endpoint) = &config.endpoint_url {
        let uri: http::Uri = endpoint
            .parse()
            .context("Invalid presigned POST endpoint URL")?;
        anyhow::ensure!(
            super::https_or_loopback_uri_allowed(&uri),
            "Presigned POST requires HTTPS or a loopback IP for local HTTP"
        );
        anyhow::ensure!(
            uri.query().is_none()
                && !endpoint.contains('#')
                && uri
                    .authority()
                    .is_some_and(|authority| !authority.as_str().contains('@')),
            "The presigned POST endpoint cannot contain a query, fragment, or user information"
        );
        return Ok(format!("{}/{bucket_name}", endpoint.trim_end_matches('/')));
    }

    // A dotted bucket is outside the wildcard certificate's single-label scope.
    if config.force_path_style || bucket_name.contains('.') {
        Ok(format!("https://s3.{region}.amazonaws.com/{bucket_name}"))
    } else {
        Ok(format!("https://{bucket_name}.s3.{region}.amazonaws.com"))
    }
}

/// Split a moment into UTC calendar parts, without pulling in a date-time
/// crate: `civil_from_days` is Hinnant's day-count algorithm.
fn utc_parts(time: SystemTime) -> Result<(i64, u32, u32, u32, u32, u32)> {
    let secs = time
        .duration_since(SystemTime::UNIX_EPOCH)
        .context("The system clock is before the Unix epoch")?
        .as_secs();
    let days = (secs / 86_400) as i64;
    let rest = secs % 86_400;

    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_index + 2) / 5 + 1) as u32;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    } as u32;
    if month <= 2 {
        year += 1;
    }

    Ok((
        year,
        month,
        day,
        (rest / 3_600) as u32,
        (rest % 3_600 / 60) as u32,
        (rest % 60) as u32,
    ))
}

/// Render a moment as `YYYYMMDD'T'HHMMSS'Z'`, the `x-amz-date` form.
fn format_amz_date(time: SystemTime) -> Result<String> {
    let (year, month, day, hour, minute, second) = utc_parts(time)?;
    Ok(format!(
        "{year:04}{month:02}{day:02}T{hour:02}{minute:02}{second:02}Z"
    ))
}

/// Render a moment as ISO 8601 UTC, the policy `expiration` form.
fn format_iso8601(time: SystemTime) -> Result<String> {
    let (year, month, day, hour, minute, second) = utc_parts(time)?;
    Ok(format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The moment the golden values below were computed at:
    /// 2026-01-02T03:04:05Z.
    fn golden_now() -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_767_323_045)
    }

    fn golden_config() -> Config {
        Config {
            access_key_id: Some("AKIAIOSFODNN7EXAMPLE".to_string()),
            secret_access_key: Some("wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY".to_string()),
            region: "us-east-1".to_string(),
            ..Config::default()
        }
    }

    /// The SigV4 key derivation, checked against the AWS documentation
    /// test vector (secret and scope of the "Example: GET Object" walk
    /// through): the HMAC chain secret → date → region → service →
    /// `aws4_request`.
    #[test]
    fn test_signing_key_matches_the_aws_documented_vector() {
        let time = SystemTime::UNIX_EPOCH + Duration::from_secs(1_369_353_600); // 20130524T000000Z
        let key = generate_signing_key(
            "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
            time,
            "us-east-1",
            "s3",
        );
        let hex: String = key
            .as_ref()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        assert_eq!(
            hex,
            "dbb893acc010964918f1fd433add87c70e8b0db6be30c1fbeafefa5ec6ba8378"
        );
    }

    /// The full policy for an exact key, computed independently (Python's
    /// `hmac` over the same inputs): policy document, its base64 form,
    /// and the signature.
    #[test]
    fn test_presigned_post_exact_key_golden_values() {
        let result = presigned_post_at(
            &golden_config(),
            "test-bucket",
            Some("docs/report.pdf"),
            None,
            Some("application/pdf"),
            Some(1),
            Some(100),
            3600,
            golden_now(),
        )
        .unwrap();

        assert_eq!(result.expiration, "2026-01-02T04:04:05Z");
        assert_eq!(result.expires_in_secs, 3600);
        assert_eq!(result.url, "https://test-bucket.s3.us-east-1.amazonaws.com");
        assert_eq!(
            result.policy,
            "eyJleHBpcmF0aW9uIjoiMjAyNi0wMS0wMlQwNDowNDowNVoiLCJjb25kaXRpb25zIjpbWyJlcSIsIiRidWNrZXQiLCJ0ZXN0LWJ1Y2tldCJdLFsiZXEiLCIka2V5IiwiZG9jcy9yZXBvcnQucGRmIl0sWyJlcSIsIiRDb250ZW50LVR5cGUiLCJhcHBsaWNhdGlvbi9wZGYiXSxbImNvbnRlbnQtbGVuZ3RoLXJhbmdlIiwxLDEwMF0sWyJlcSIsIiR4LWFtei1hbGdvcml0aG0iLCJBV1M0LUhNQUMtU0hBMjU2Il0sWyJlcSIsIiR4LWFtei1jcmVkZW50aWFsIiwiQUtJQUlPU0ZPRE5ON0VYQU1QTEUvMjAyNjAxMDIvdXMtZWFzdC0xL3MzL2F3czRfcmVxdWVzdCJdLFsiZXEiLCIkeC1hbXotZGF0ZSIsIjIwMjYwMTAyVDAzMDQwNVoiXV19"
        );
        assert_eq!(
            result.fields,
            vec![
                ("key".to_string(), "docs/report.pdf".to_string()),
                ("Content-Type".to_string(), "application/pdf".to_string()),
                ("policy".to_string(), result.policy.clone()),
                (
                    "x-amz-algorithm".to_string(),
                    "AWS4-HMAC-SHA256".to_string()
                ),
                (
                    "x-amz-credential".to_string(),
                    "AKIAIOSFODNN7EXAMPLE/20260102/us-east-1/s3/aws4_request".to_string()
                ),
                ("x-amz-date".to_string(), "20260102T030405Z".to_string()),
                (
                    "x-amz-signature".to_string(),
                    "74ef92d2605524acfe001354351a931d113cc080d9621d9daf4190377f7fa7cd".to_string()
                ),
            ]
        );
    }

    /// Prefix mode puts `${filename}` into the form's key field, the
    /// session token enters the policy (and is signed), and a custom
    /// endpoint addresses the bucket on the path.
    #[test]
    fn test_presigned_post_prefix_and_session_token_golden_values() {
        let config = Config {
            access_key_id: Some("AKIAIOSFODNN7EXAMPLE".to_string()),
            secret_access_key: Some("wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY".to_string()),
            session_token: Some("FwoGZXIvYXdzE...".to_string()),
            endpoint_url: Some("http://127.0.0.1:9000/".to_string()),
            force_path_style: true,
            ..Config::default()
        };
        let result = presigned_post_at(
            &config,
            "test-bucket",
            None,
            Some("uploads/"),
            None,
            None,
            None,
            3600,
            golden_now(),
        )
        .unwrap();

        assert_eq!(result.url, "http://127.0.0.1:9000/test-bucket");
        assert_eq!(result.key_prefix.as_deref(), Some("uploads/"));
        assert_eq!(result.key, "uploads/${filename}");
        assert_eq!(
            result.policy,
            "eyJleHBpcmF0aW9uIjoiMjAyNi0wMS0wMlQwNDowNDowNVoiLCJjb25kaXRpb25zIjpbWyJlcSIsIiRidWNrZXQiLCJ0ZXN0LWJ1Y2tldCJdLFsic3RhcnRzLXdpdGgiLCIka2V5IiwidXBsb2Fkcy8iXSxbImVxIiwiJHgtYW16LWFsZ29yaXRobSIsIkFXUzQtSE1BQy1TSEEyNTYiXSxbImVxIiwiJHgtYW16LWNyZWRlbnRpYWwiLCJBS0lBSU9TRk9ETk43RVhBTVBMRS8yMDI2MDEwMi91cy1lYXN0LTEvczMvYXdzNF9yZXF1ZXN0Il0sWyJlcSIsIiR4LWFtei1kYXRlIiwiMjAyNjAxMDJUMDMwNDA1WiJdLFsiZXEiLCIkeC1hbXotc2VjdXJpdHktdG9rZW4iLCJGd29HWlhJdllYZHpFLi4uIl1dfQ=="
        );
        assert_eq!(
            result.fields[5],
            (
                "x-amz-security-token".to_string(),
                "FwoGZXIvYXdzE...".to_string()
            )
        );
        assert_eq!(
            result.fields[6],
            (
                "x-amz-signature".to_string(),
                "f96993b560472aaec6227aaffed824c0dbb43d87096c76ac9487e04720ce74ed".to_string()
            )
        );

        // The golden signature above verifies only with the token inside
        // the signed policy: decoding shows the condition is there.
        let decoded: serde_json::Value = serde_json::from_slice(
            &base64::engine::general_purpose::STANDARD
                .decode(result.policy.as_bytes())
                .unwrap(),
        )
        .unwrap();
        assert_eq!(
            decoded["conditions"][5],
            serde_json::json!(["eq", "$x-amz-security-token", "FwoGZXIvYXdzE..."])
        );
    }

    /// Without an endpoint, `--force-path-style` decides between the
    /// path-style and virtual-hosted AWS forms.
    #[test]
    fn test_form_action_addressing() {
        let mut config = golden_config();

        config.force_path_style = true;
        assert_eq!(
            form_action(&config, "b").unwrap(),
            "https://s3.us-east-1.amazonaws.com/b"
        );

        config.force_path_style = false;
        assert_eq!(
            form_action(&config, "b").unwrap(),
            "https://b.s3.us-east-1.amazonaws.com"
        );

        // Custom endpoints always ride on the path, and a trailing slash
        // does not double up.
        config.endpoint_url = Some("http://127.0.0.1:9000".to_string());
        config.force_path_style = false;
        assert_eq!(
            form_action(&config, "b").unwrap(),
            "http://127.0.0.1:9000/b"
        );
        config.endpoint_url = Some("http://127.0.0.1:9000/".to_string());
        assert_eq!(
            form_action(&config, "b").unwrap(),
            "http://127.0.0.1:9000/b"
        );
    }

    #[test]
    fn test_presigned_post_validates_the_form_destination() {
        let mut config = golden_config();
        let call = |config: &Config, bucket| {
            presigned_post_at(
                config,
                bucket,
                Some("file.txt"),
                None,
                None,
                None,
                None,
                3600,
                SystemTime::UNIX_EPOCH,
            )
        };
        for bucket in ["", "Invalid Bucket", "bucket/name"] {
            let error = call(&config, bucket).expect_err("an invalid bucket cannot form a grant");
            assert!(error.to_string().contains("valid bucket name"), "{error}");
        }
        let dotted = call(&config, "bucket.data").unwrap();
        assert_eq!(dotted.url, "https://s3.us-east-1.amazonaws.com/bucket.data");
        config.region = "bad-region.invalid".to_string();
        let error = call(&config, "bucket-data").expect_err("region must form a DNS label");
        assert!(error.to_string().contains("Invalid region"), "{error}");
        config.region = "us-east-1".to_string();

        for endpoint in [
            "http://storage.example.com",
            "https://user@storage.example.com",
            "https://storage.example.com/rustfs?token=example",
            "https://storage.example.com/rustfs#fragment",
        ] {
            config.endpoint_url = Some(endpoint.to_string());
            assert!(call(&config, "bucket-data").is_err(), "{endpoint}");
        }
        config.endpoint_url = Some("https://storage.example.com/rustfs/".to_string());
        assert_eq!(
            call(&config, "bucket-data").unwrap().url,
            "https://storage.example.com/rustfs/bucket-data"
        );
    }

    /// The local validations: one destination exactly, the expiry range,
    /// and the paired size bounds.
    #[test]
    fn test_presigned_post_rejects_invalid_requests() {
        let config = golden_config();
        let call = |key: Option<&str>,
                    prefix: Option<&str>,
                    min: Option<i64>,
                    max: Option<i64>,
                    expires: u64| {
            presigned_post_at(
                &config,
                "bucket",
                key,
                prefix,
                None,
                min,
                max,
                expires,
                golden_now(),
            )
            .map(|_| ())
        };

        for (key, prefix, min, max, expires, reason) in [
            (Some("a"), Some("b/"), None, None, 3600, "not both"),
            (None, None, None, None, 3600, "one destination is required"),
            (Some(""), None, None, None, 3600, "key must not be empty"),
            (
                None,
                Some(""),
                None,
                None,
                3600,
                "key_prefix must not be empty",
            ),
            (
                Some("a"),
                None,
                None,
                None,
                0,
                "expires_in_secs must be between 1 and 604800",
            ),
            (
                Some("a"),
                None,
                None,
                None,
                604_801,
                "expires_in_secs must be between 1 and 604800",
            ),
            (
                Some("a"),
                None,
                Some(1),
                None,
                3600,
                "must be provided together",
            ),
            (
                Some("a"),
                None,
                None,
                Some(10),
                3600,
                "must be provided together",
            ),
            (
                Some("a"),
                None,
                Some(-1),
                Some(10),
                3600,
                "content_length_min must not be negative",
            ),
            (
                Some("a"),
                None,
                Some(20),
                Some(10),
                3600,
                "must not exceed content_length_max",
            ),
        ] {
            let error = format!(
                "{:#}",
                call(key, prefix, min, max, expires).expect_err("the request is refused")
            );
            assert!(error.contains(reason), "{reason}: {error}");
        }

        // The boundary values are accepted.
        call(Some("a"), None, None, None, 1).unwrap();
        call(Some("a"), None, None, None, 604_800).unwrap();
        call(Some("a"), None, Some(0), Some(0), 3600).unwrap();
    }

    /// The time rendering shared by `x-amz-date` and the expiration,
    /// checked against epoch multiples and a leap year.
    #[test]
    fn test_utc_timestamp_formats() {
        let epoch = SystemTime::UNIX_EPOCH;
        assert_eq!(format_amz_date(epoch).unwrap(), "19700101T000000Z");
        assert_eq!(format_iso8601(epoch).unwrap(), "1970-01-01T00:00:00Z");

        let golden = golden_now();
        assert_eq!(format_amz_date(golden).unwrap(), "20260102T030405Z");
        assert_eq!(format_iso8601(golden).unwrap(), "2026-01-02T03:04:05Z");

        // 2024-02-29T23:59:59Z, a leap day the day-count arithmetic must
        // place correctly.
        let leap = SystemTime::UNIX_EPOCH + Duration::from_secs(1_709_251_199);
        assert_eq!(format_iso8601(leap).unwrap(), "2024-02-29T23:59:59Z");
    }

    #[test]
    fn test_presigned_post_result_serialization() {
        let result = presigned_post_at(
            &golden_config(),
            "test-bucket",
            Some("a.txt"),
            None,
            None,
            None,
            None,
            3600,
            golden_now(),
        )
        .unwrap();

        let json = serde_json::to_string(&result).unwrap();
        let deserialized: PresignedPostResult = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.bucket, "test-bucket");
        assert_eq!(deserialized.key, "a.txt");
        assert_eq!(deserialized.expiration, result.expiration);
        assert_eq!(deserialized.fields, result.fields);
        assert_eq!(deserialized.policy, result.policy);
        assert_eq!(deserialized.url, result.url);
    }

    #[test]
    fn test_presigned_post_redacts_debug_and_validates_filename_region_and_config() {
        let valid_config = Config {
            access_key_id: Some("AKIDEXAMPLE".into()),
            secret_access_key: Some("secret-key".into()),
            session_token: Some("secret-session-token".into()),
            endpoint_url: Some("https://storage.example.com".into()),
            ..Config::default()
        };

        let result = presigned_post(
            &valid_config,
            "my-bucket",
            Some("uploads/doc.txt"),
            None,
            None,
            None,
            None,
            60,
        )
        .unwrap();
        let debug = format!("{result:?}");
        assert!(!debug.contains(&result.policy), "{debug}");
        assert!(!debug.contains("secret-session-token"), "{debug}");
        let sig = result
            .fields
            .iter()
            .find(|(k, _)| k == "x-amz-signature")
            .map(|(_, v)| v.as_str())
            .unwrap();
        assert!(!debug.contains(sig), "{debug}");

        // Reject `${filename}` inside exact key or key_prefix.
        let err = presigned_post(
            &valid_config,
            "my-bucket",
            Some("uploads/${filename}"),
            None,
            None,
            None,
            None,
            60,
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("${filename}"), "{err}");

        // Reject invalid region even when endpoint_url is set.
        let bad_region = Config {
            region: "us/east/1".into(),
            ..valid_config.clone()
        };
        let err = presigned_post(
            &bad_region,
            "my-bucket",
            Some("uploads/doc.txt"),
            None,
            None,
            None,
            None,
            60,
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("Invalid region"), "{err}");

        // Unvalidated config returns Err rather than panicking.
        let missing_creds = Config::default();
        assert!(
            presigned_post(
                &missing_creds,
                "my-bucket",
                Some("uploads/doc.txt"),
                None,
                None,
                None,
                None,
                60,
            )
            .is_err()
        );
    }
}
