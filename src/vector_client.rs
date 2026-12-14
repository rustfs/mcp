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

//! A thin wrapper around the official [`aws_sdk_s3vectors`] client. RustFS
//! serves the S3 Vectors protocol on the same endpoint as S3: the SDK signs
//! with the `s3vectors` service name on its own, and the endpoint from the
//! configuration — when one is set — replaces the AWS default. Everything
//! the tools share lives here too: the local limits of the protocol, the
//! selector checks that refuse ambiguous addressing before a request is
//! signed, the JSON-to-Document conversions for vector metadata, and the
//! error rendering that turns the protocol's `{"__type", "message"}`
//! envelopes into receipt lines.

use anyhow::Result;
use aws_sdk_s3vectors::config::timeout::TimeoutConfig;
use aws_sdk_s3vectors::config::{BehaviorVersion, Credentials, Region};
use aws_smithy_http_client::Builder as SmithyHttpClientBuilder;
use aws_smithy_runtime_api::client::orchestrator::HttpResponse;
use aws_smithy_runtime_api::client::result::SdkError;
use aws_smithy_types::Document;
use aws_smithy_types::error::metadata::ProvideErrorMetadata;
use std::collections::{BTreeMap, HashMap};
use tracing::{debug, info};

use crate::config::{Config, redact_endpoint_url};
use crate::s3_client::{S3_CONNECT_TIMEOUT, S3_READ_TIMEOUT, is_plain_http_endpoint};

/// How one request addresses a vector bucket: by name or by ARN, never by
/// both — the protocol treats that as ambiguous and so do we, before a
/// request is signed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BucketSelector {
    Name(String),
    Arn(String),
}

impl BucketSelector {
    /// The name as sent, for the receipts.
    pub(crate) fn display(&self) -> &str {
        match self {
            BucketSelector::Name(name) => name,
            BucketSelector::Arn(arn) => arn,
        }
    }
}

/// How one request addresses a vector index: by ARN alone, or by the
/// vector bucket name together with the index name — the index operations
/// take exactly these two shapes, and anything else is ambiguous.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum IndexSelector {
    Arn(String),
    Name {
        vector_bucket_name: String,
        index_name: String,
    },
}

impl IndexSelector {
    /// The name as sent, for the receipts.
    pub(crate) fn display(&self) -> String {
        match self {
            IndexSelector::Arn(arn) => arn.clone(),
            IndexSelector::Name {
                vector_bucket_name,
                index_name,
            } => format!("{vector_bucket_name}/{index_name}"),
        }
    }
}

/// Read the bucket selector of a request: exactly one of `vector_bucket_name`
/// and `vector_bucket_arn`, with the name checked against the protocol's
/// naming rules.
pub(crate) fn bucket_selector(
    vector_bucket_name: Option<&str>,
    vector_bucket_arn: Option<&str>,
) -> std::result::Result<BucketSelector, String> {
    let name = non_empty(vector_bucket_name);
    let arn = non_empty(vector_bucket_arn);
    match (name, arn) {
        (Some(name), None) => {
            validate_vector_bucket_name(name)?;
            Ok(BucketSelector::Name(name.to_string()))
        }
        (None, Some(arn)) => Ok(BucketSelector::Arn(arn.to_string())),
        (Some(_), Some(_)) => Err(
            "pass either vector_bucket_name or vector_bucket_arn, not both: the two address \
             the same vector bucket and the protocol refuses the ambiguity"
                .to_string(),
        ),
        (None, None) => {
            Err("pass exactly one of vector_bucket_name or vector_bucket_arn".to_string())
        }
    }
}

/// Read the index selector of a request: `index_arn` alone, or
/// `vector_bucket_name` together with `index_name` — the shape the index
/// operations take on the wire.
pub(crate) fn index_selector(
    index_arn: Option<&str>,
    vector_bucket_name: Option<&str>,
    index_name: Option<&str>,
) -> std::result::Result<IndexSelector, String> {
    let arn = non_empty(index_arn);
    let bucket_name = non_empty(vector_bucket_name);
    let index = non_empty(index_name);
    match (arn, bucket_name, index) {
        (Some(arn), None, None) => Ok(IndexSelector::Arn(arn.to_string())),
        (None, Some(bucket_name), Some(index_name)) => {
            validate_vector_bucket_name(bucket_name)?;
            Ok(IndexSelector::Name {
                vector_bucket_name: bucket_name.to_string(),
                index_name: validate_index_name(index_name)?.to_string(),
            })
        }
        (Some(_), _, _) => Err(
            "when index_arn is given, pass neither vector_bucket_name nor index_name: the ARN \
             already names the full index"
                .to_string(),
        ),
        _ => {
            Err("pass either index_arn, or vector_bucket_name together with index_name".to_string())
        }
    }
}

fn non_empty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

/// Vector bucket names follow the S3 bucket spelling: 3-63 characters of
/// lowercase letters, digits, and hyphens. Dots are not among them.
pub(crate) fn validate_vector_bucket_name(name: &str) -> std::result::Result<&str, String> {
    validate_name(name, "vector bucket name", false)
}

/// Index names share the 3-63 length and character set of bucket names, but
/// may carry dots.
pub(crate) fn validate_index_name(name: &str) -> std::result::Result<&str, String> {
    validate_name(name, "index name", true)
}

fn validate_name<'a>(
    name: &'a str,
    kind: &'static str,
    dots_allowed: bool,
) -> std::result::Result<&'a str, String> {
    if !(3..=63).contains(&name.len()) {
        return Err(format!(
            "{kind} must be 3-63 characters long, got {}",
            name.len()
        ));
    }
    if name.contains('.')
        && (!dots_allowed || name.contains("..") || name.starts_with('.') || name.ends_with('.'))
    {
        return Err(format!(
            "{kind} must not carry dots{}: '{name}'",
            if dots_allowed {
                " (except as separators between alphanumerics)"
            } else {
                ""
            }
        ));
    }
    if !name
        .chars()
        .all(|character| matches!(character, 'a'..='z' | '0'..='9' | '-' | '.'))
    {
        return Err(format!(
            "{kind} allows lowercase letters, digits, hyphens{} only: '{name}'",
            if dots_allowed { ", and dots" } else { "" }
        ));
    }
    Ok(name)
}

/// The tag limits of the protocol: 1-50 tags on one resource, with keys of
/// up to 128 and values of up to 256 characters. An empty map is refused:
/// drop the tags field instead of sending an empty tag set.
pub(crate) fn validate_tags(tags: &BTreeMap<String, String>) -> std::result::Result<(), String> {
    if tags.is_empty() {
        return Err(
            "tags must carry at least one pair; drop the tags field to omit them".to_string(),
        );
    }
    if tags.len() > 50 {
        return Err(format!(
            "a resource carries at most 50 tags, got {}",
            tags.len()
        ));
    }
    for (key, value) in tags {
        if key.is_empty() {
            return Err("tag keys must not be empty".to_string());
        }
        // The limits name characters, not bytes: a multi-byte key or value
        // within its character cap is valid and must not be rejected for
        // its UTF-8 width.
        let key_characters = key.chars().count();
        if key_characters > 128 {
            return Err(format!(
                "tag keys are at most 128 characters, got {key_characters}: '{key}'"
            ));
        }
        let value_characters = value.chars().count();
        if value_characters > 256 {
            return Err(format!(
                "tag values are at most 256 characters, got {value_characters} (key '{key}')"
            ));
        }
    }
    Ok(())
}

/// The same limits for `untag_vector_resource`, which names the keys to drop.
pub(crate) fn validate_tag_keys(keys: &[String]) -> std::result::Result<(), String> {
    if keys.is_empty() {
        return Err("name at least one tag key to remove".to_string());
    }
    if keys.len() > 50 {
        return Err(format!(
            "at most 50 tag keys can be removed per call, got {}",
            keys.len()
        ));
    }
    for key in keys {
        if key.is_empty() {
            return Err("tag keys must not be empty".to_string());
        }
        let key_characters = key.chars().count();
        if key_characters > 128 {
            return Err(format!(
                "tag keys are at most 128 characters, got {key_characters}: '{key}'"
            ));
        }
    }
    Ok(())
}

/// Build the encryption configuration of a create call: `sse_type` accepts
/// `AES256` and `aws:kms`, and `kms_key_arn` pairs with `aws:kms` only.
pub(crate) fn parse_encryption_configuration(
    sse_type: &str,
    kms_key_arn: Option<&str>,
) -> std::result::Result<aws_sdk_s3vectors::types::EncryptionConfiguration, String> {
    let sse_type = match sse_type.trim().to_ascii_uppercase().as_str() {
        "AES256" => aws_sdk_s3vectors::types::SseType::Aes256,
        "AWS:KMS" => aws_sdk_s3vectors::types::SseType::AwsKms,
        other => {
            return Err(format!(
                "sse_type accepts 'AES256' or 'aws:kms' only, got '{other}'"
            ));
        }
    };
    let mut configuration =
        aws_sdk_s3vectors::types::EncryptionConfiguration::builder().sse_type(sse_type.clone());
    match (sse_type, non_empty(kms_key_arn)) {
        (aws_sdk_s3vectors::types::SseType::AwsKms, Some(kms_key_arn)) => {
            configuration = configuration.kms_key_arn(kms_key_arn);
        }
        (aws_sdk_s3vectors::types::SseType::AwsKms, None) => {
            return Err("sse_type 'aws:kms' requires kms_key_arn".to_string());
        }
        (aws_sdk_s3vectors::types::SseType::Aes256, Some(_)) => {
            return Err(
                "kms_key_arn pairs with sse_type 'aws:kms' only: drop it for 'AES256'".to_string(),
            );
        }
        (aws_sdk_s3vectors::types::SseType::Aes256, None) => {}
        _ => unreachable!("the sse type was built from the two known variants"),
    }
    Ok(configuration.build())
}

/// The vector data of a put or query call: `{"float32": [...]}`, with a
/// dimension of 1-4096 and values that are all finite.
pub(crate) fn validate_vector_data(values: &[f32]) -> std::result::Result<(), String> {
    if values.is_empty() || values.len() > 4096 {
        return Err(format!(
            "vector dimension must be 1-4096, got {}",
            values.len()
        ));
    }
    if let Some(index) = values.iter().position(|value| !value.is_finite()) {
        return Err(format!(
            "vector values must all be finite (element {index} is infinite or not a number)"
        ));
    }
    Ok(())
}

/// Render one query distance, keeping the protocol's spelling of the
/// non-finite values the server may answer: `NaN`, `Infinity`, `-Infinity`.
pub(crate) fn format_distance(distance: f32) -> String {
    if distance.is_nan() {
        "NaN".to_string()
    } else if distance == f32::INFINITY {
        "Infinity".to_string()
    } else if distance == f32::NEG_INFINITY {
        "-Infinity".to_string()
    } else {
        format!("{distance}")
    }
}

/// Convert a JSON value into the SDK's `Document` representation, for
/// vector metadata and query filters.
pub(crate) fn json_to_document(value: &serde_json::Value) -> Result<Document> {
    Ok(match value {
        serde_json::Value::Object(map) => {
            let mut entries = HashMap::with_capacity(map.len());
            for (key, member) in map {
                entries.insert(key.clone(), json_to_document(member)?);
            }
            Document::Object(entries)
        }
        serde_json::Value::Array(items) => Document::Array(
            items
                .iter()
                .map(json_to_document)
                .collect::<Result<Vec<_>>>()?,
        ),
        serde_json::Value::String(text) => Document::String(text.clone()),
        serde_json::Value::Bool(flag) => Document::Bool(*flag),
        serde_json::Value::Number(number) => {
            Document::Number(
                // Match serde_json's exact integer handling before falling back
                // to the float representation.
                if let Some(unsigned) = serde_json::Number::as_u64(number) {
                    aws_smithy_types::Number::PosInt(unsigned)
                } else if let Some(signed) = serde_json::Number::as_i64(number) {
                    aws_smithy_types::Number::NegInt(signed)
                } else {
                    aws_smithy_types::Number::Float(serde_json::Number::as_f64(number).ok_or_else(
                        || anyhow::anyhow!("the number {number} has no representation"),
                    )?)
                },
            )
        }
        serde_json::Value::Null => Document::Null,
    })
}

/// The way back: render an SDK `Document` (vector metadata in the answers)
/// as JSON for the receipts.
pub(crate) fn document_to_json(document: &Document) -> serde_json::Value {
    match document {
        Document::Object(map) => serde_json::Value::Object(
            map.iter()
                .map(|(key, value)| (key.clone(), document_to_json(value)))
                .collect(),
        ),
        Document::Array(items) => {
            serde_json::Value::Array(items.iter().map(document_to_json).collect())
        }
        Document::String(text) => serde_json::Value::String(text.clone()),
        Document::Bool(flag) => serde_json::Value::Bool(*flag),
        Document::Number(number) => match number {
            aws_smithy_types::Number::PosInt(unsigned) => serde_json::json!(unsigned),
            aws_smithy_types::Number::NegInt(signed) => serde_json::json!(signed),
            aws_smithy_types::Number::Float(float) => {
                // A float that JSON cannot carry (it only arrives here as a
                // NaN or infinity the server spelled as a string) falls back
                // to the protocol's own spelling.
                serde_json::Number::from_f64(*float)
                    .map(serde_json::Value::Number)
                    .unwrap_or(serde_json::Value::String(format_distance(*float as f32)))
            }
        },
        Document::Null => serde_json::Value::Null,
    }
}

/// Whether an error rejects the continuation token of a query. The server
/// binds the opaque token to the whole first-page request and answers every
/// rejection - a changed argument, an unknown token, an expired snapshot -
/// with the same code, so the error can say the token is unusable, never
/// why.
pub(crate) fn is_query_token_error(code: &str, message: &str) -> bool {
    code == "InvalidNextTokenException"
        || (code == "ValidationException" && message.to_ascii_lowercase().contains("token"))
}

/// Render one failed SDK call for the tool receipts. The protocol answers
/// `{"__type": code, "message": ...}` envelopes; the summary names what the
/// common ones mean before the raw code and message follow.
pub(crate) fn vector_error<E>(resource: &str, error: &SdkError<E, HttpResponse>) -> String
where
    E: std::fmt::Debug + ProvideErrorMetadata,
{
    let status = error
        .raw_response()
        .map(|response| response.status().as_u16());
    let meta = error.meta();
    let code = meta.code().unwrap_or_default().trim().to_string();
    let message = meta.message().unwrap_or_default().trim().to_string();

    let summary = match (status, code.as_str()) {
        (Some(404), _) | (_, "NotFoundException") => format!("{resource} was not found"),
        (Some(402), _) | (_, "ServiceQuotaExceededException") => {
            format!("{resource} exceeded a service quota")
        }
        (Some(503), _) | (_, "ServiceUnavailableException") => {
            format!("{resource} is temporarily unavailable")
        }
        (Some(403), _) | (_, "AccessDeniedException") => format!("access to {resource} was denied"),
        (Some(409), _) | (_, "ConflictException") => {
            format!("{resource} conflicts with an existing resource")
        }
        (Some(429), _) | (_, "TooManyRequestsException") => {
            format!("{resource} is throttled: too many requests")
        }
        (Some(400), _) | (_, "ValidationException") => {
            format!("the request for {resource} was rejected as invalid")
        }
        _ => format!("the request for {resource} failed"),
    };

    let detail = match (code.is_empty(), message.is_empty()) {
        (true, true) => {
            // No service code or message: name the safe category instead of
            // returning a bare summary. An HTTP status is safe to name
            // (a plain-text or non-JSON body carries nothing structured);
            // a transport failure names only its class - timeout or
            // unreachable endpoint - never headers, URLs, or credentials.
            if let Some(status) = status {
                return format!("{summary} (HTTP {status})");
            }
            // The transport detail lives down the source chain (the SDK's
            // top-level display only says "dispatch failure"); walk it for
            // the safe category markers.
            fn walk_category(
                mut source: Option<&(dyn std::error::Error + 'static)>,
            ) -> &'static str {
                while let Some(err) = source {
                    let display = err.to_string().to_ascii_lowercase();
                    if display.contains("timeout") || display.contains("timed out") {
                        return "the call timed out";
                    }
                    if display.contains("connect")
                        || display.contains("refused")
                        || display.contains("channel")
                        || display.contains("dns")
                    {
                        return "the endpoint could not be reached";
                    }
                    source = err.source();
                }
                "the call failed before the backend answered"
            }
            // Only the no-response variants can reach here: a service
            // error always carries an HTTP status. The dispatch context
            // names its own class; anything else falls to the connector's
            // own error chain.
            let category = match error {
                SdkError::TimeoutError(_) => "the call timed out",
                SdkError::DispatchFailure(failure) if failure.is_timeout() => "the call timed out",
                SdkError::DispatchFailure(failure) if failure.is_io() => {
                    "the endpoint could not be reached"
                }
                SdkError::DispatchFailure(failure) => {
                    walk_category(failure.as_connector_error().map(|e| e as _))
                }
                _ => "the call failed before the backend answered",
            };
            return format!("{summary} ({category})");
        }
        (false, true) => code,
        (true, false) => message,
        (false, false) => format!("{code}: {message}"),
    };
    format!("{summary} ({detail})")
}

/// Render one failed `query_vectors` call. A rejected continuation token
/// gets the wording the server's answer supports: the token is invalid or
/// expired. The answer names neither the cause nor whether the arguments
/// changed, so the receipt offers the one retry that tells a changed
/// argument apart - the original arguments again - and otherwise starts
/// over, without saying why the token was rejected.
pub(crate) fn query_vector_error<E>(error: &SdkError<E, HttpResponse>) -> String
where
    E: std::fmt::Debug + ProvideErrorMetadata,
{
    let meta = error.meta();
    let code = meta.code().unwrap_or_default().trim();
    let message = meta.message().unwrap_or_default().trim();
    if is_query_token_error(code, message) {
        format!(
            "The next_token is invalid or expired; the server does not say which. Retry \
             with the original arguments and the token: the same index, query vector, \
             top_k, filter and return flags as the first page, because a changed \
             argument is rejected the same way. If it is still rejected, start a fresh \
             query from the first page ({code}: {message})"
        )
    } else {
        vector_error("the query", error)
    }
}

/// What a receipt says about a rejected token beyond the one neutral
/// phrase. The server's answer names no cause, so a receipt that mentions
/// expiry or elapsed time anywhere else is diagnosing what it cannot know.
#[cfg(test)]
pub(crate) fn expiry_claims(text: &str) -> Vec<&'static str> {
    let remainder = text.to_ascii_lowercase().replace("invalid or expired", "");
    ["expir", "ran out of time", "elapsed", "lifetime"]
        .into_iter()
        .filter(|claim| remainder.contains(claim))
        .collect()
}

#[derive(Debug, Clone)]
pub struct VectorClient {
    client: aws_sdk_s3vectors::Client,
}

impl VectorClient {
    /// Create the S3 Vectors client from validated configuration: the
    /// endpoint only when one is configured, the AWS default chain
    /// otherwise. The SDK signs with the `s3vectors` service name on its own.
    pub fn new(config: &Config) -> Result<Self> {
        config.validate()?;

        debug!("Using AWS region for S3 Vectors: {}", config.region);
        if let Some(ref endpoint) = config.endpoint_url {
            debug!(
                "Using S3 Vectors endpoint: {}",
                redact_endpoint_url(endpoint)
            );
        }

        let credentials = Credentials::new(
            config.access_key_id(),
            config.secret_access_key(),
            config.normalized_session_token().map(str::to_string),
            None,
            "rustfs-mcp-server",
        );

        let timeout_config = TimeoutConfig::builder()
            .connect_timeout(S3_CONNECT_TIMEOUT)
            .read_timeout(S3_READ_TIMEOUT)
            .build();

        let mut config_builder = aws_sdk_s3vectors::Config::builder()
            .credentials_provider(credentials)
            .region(Region::new(config.region.clone()))
            .timeout_config(timeout_config)
            .behavior_version(BehaviorVersion::latest());

        if is_plain_http_endpoint(config.endpoint_url.as_deref()) {
            config_builder =
                config_builder.http_client(SmithyHttpClientBuilder::new().build_http());
        }

        // The JSON protocol posts to one path on the endpoint: unlike the S3
        // client there is no path-style addressing to force.
        if let Some(endpoint) = &config.endpoint_url {
            config_builder = config_builder.endpoint_url(endpoint);
        }

        let client = aws_sdk_s3vectors::Client::from_conf(config_builder.build());

        info!("S3 Vectors client initialized successfully");

        Ok(Self { client })
    }

    /// The underlying client, for the tool calls.
    pub(crate) fn client(&self) -> &aws_sdk_s3vectors::Client {
        &self.client
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::VectorFloat32Data;

    #[test]
    fn test_bucket_selector_refuses_ambiguity_and_bad_names() {
        let selector = bucket_selector(Some("vec-prod"), None).unwrap();
        assert_eq!(selector, BucketSelector::Name("vec-prod".to_string()));
        let selector =
            bucket_selector(None, Some("arn:aws:s3vectors:us-east-1:1:bucket/vec-prod")).unwrap();
        assert_eq!(
            selector,
            BucketSelector::Arn("arn:aws:s3vectors:us-east-1:1:bucket/vec-prod".to_string())
        );
        // Whitespace-only entries read as omitted.
        assert_eq!(
            bucket_selector(Some("  "), Some("arn:x")).unwrap(),
            BucketSelector::Arn("arn:x".to_string())
        );

        for (name, arn, fragment) in [
            (Some("a"), Some("arn:x"), "not both"),
            (None, None, "exactly one"),
            (Some("ab_cd"), None, "lowercase"),
            (Some("with.dots"), None, "must not carry dots"),
            (Some("sh"), None, "3-63"),
        ] {
            let error = bucket_selector(name, arn).unwrap_err();
            assert!(error.contains(fragment), "{error}");
        }
    }

    #[test]
    fn test_index_selector_shapes() {
        let by_arn =
            index_selector(Some("arn:aws:s3vectors:us-east-1:1:index/b/i"), None, None).unwrap();
        assert_eq!(
            by_arn,
            IndexSelector::Arn("arn:aws:s3vectors:us-east-1:1:index/b/i".to_string())
        );
        let by_name = index_selector(None, Some("vec-prod"), Some("docs.index")).unwrap();
        assert_eq!(
            by_name,
            IndexSelector::Name {
                vector_bucket_name: "vec-prod".to_string(),
                index_name: "docs.index".to_string(),
            }
        );
        // Index names may carry dots; bucket names may not.
        assert!(bucket_selector(Some("docs.index"), None).is_err());
        assert!(validate_index_name("docs..index").is_err());

        for (arn, bucket, index, fragment) in [
            (
                Some("arn:x"),
                Some("b"),
                None,
                "pass neither vector_bucket_name nor index_name",
            ),
            (
                Some("arn:x"),
                Some("b"),
                Some("i"),
                "pass neither vector_bucket_name nor index_name",
            ),
            (None, Some("b"), None, "pass either index_arn"),
            (None, None, Some("i"), "pass either index_arn"),
            (None, None, None, "pass either index_arn"),
        ] {
            let error = index_selector(arn, bucket, index).unwrap_err();
            assert!(error.contains(fragment), "{error}");
        }
    }

    #[test]
    fn test_name_and_tag_limits() {
        assert!(validate_vector_bucket_name("vec-prod").is_ok());
        assert!(validate_index_name("docs.index-2").is_ok());
        for name in ["ab", "", "UPPER", "under_score", "spa ce", &"a".repeat(64)] {
            assert!(validate_vector_bucket_name(name).is_err(), "{name}");
        }

        let mut tags = BTreeMap::new();
        // An empty tag set names nothing to store: drop the field instead.
        assert!(validate_tags(&tags).is_err());
        tags.insert("team".to_string(), "storage".to_string());
        assert!(validate_tags(&tags).is_ok());
        tags.insert("k".repeat(129), "v".to_string());
        assert!(validate_tags(&tags).is_err());
        let many: BTreeMap<String, String> = (0..51)
            .map(|index| (format!("key-{index}"), "v".to_string()))
            .collect();
        assert!(validate_tags(&many).is_err(), "51 tags");
        let keys: Vec<String> = (0..51).map(|index| format!("key-{index}")).collect();
        assert!(validate_tag_keys(&keys).is_err(), "51 keys");
        assert!(validate_tag_keys(&["team".to_string()]).is_ok());
        assert!(validate_tag_keys(&[String::new()]).is_err());
    }

    #[test]
    fn test_encryption_configuration_pairs_sse_type_and_kms_key() {
        let plain = parse_encryption_configuration("AES256", None).unwrap();
        assert_eq!(plain.sse_type(), &aws_sdk_s3vectors::types::SseType::Aes256);
        assert!(plain.kms_key_arn().is_none());
        let with_kms =
            parse_encryption_configuration("aws:kms", Some("arn:aws:kms:us-east-1:1:key/abc"))
                .unwrap();
        assert_eq!(
            with_kms.sse_type(),
            &aws_sdk_s3vectors::types::SseType::AwsKms
        );
        assert_eq!(
            with_kms.kms_key_arn(),
            Some("arn:aws:kms:us-east-1:1:key/abc")
        );
        let error = parse_encryption_configuration("aws:kms", None).unwrap_err();
        assert!(error.contains("requires kms_key_arn"), "{error}");
        let error =
            parse_encryption_configuration("AES256", Some("arn:aws:kms:us-east-1:1:key/abc"))
                .unwrap_err();
        assert!(error.contains("pairs with"), "{error}");
        let error = parse_encryption_configuration("aws:kms:dsse", None).unwrap_err();
        assert!(error.contains("accepts"), "{error}");
    }

    #[test]
    fn test_vector_data_limits() {
        assert!(validate_vector_data(&[0.25, -1.5]).is_ok());
        assert!(validate_vector_data(&[]).unwrap_err().contains("1-4096"));
        assert!(
            validate_vector_data(&vec![0.0; 4097])
                .unwrap_err()
                .contains("1-4096")
        );
        // A JSON number too large for f32 arrives as an infinity.
        let overflow: VectorFloat32Data = serde_json::from_str(r#"{"float32": [1e48]}"#).unwrap();
        assert!(
            validate_vector_data(&overflow.float32)
                .unwrap_err()
                .contains("finite")
        );
        // The parse itself refuses the non-numbers JSON cannot carry.
        assert!(serde_json::from_str::<VectorFloat32Data>(r#"{"float32": [NaN]}"#).is_err());
    }

    #[test]
    fn test_document_round_trip_and_distance_spelling() {
        let json: serde_json::Value = serde_json::from_str(
            r#"{"team":"storage","count":3,"ratio":0.5,"nested":{"flag":true},"list":[1,"two"]}"#,
        )
        .unwrap();
        let document = json_to_document(&json).unwrap();
        assert_eq!(document_to_json(&document), json);

        // A NaN distance keeps the protocol's spelling on the way back out.
        assert_eq!(format_distance(f32::NAN), "NaN");
        assert_eq!(format_distance(f32::INFINITY), "Infinity");
        assert_eq!(format_distance(f32::NEG_INFINITY), "-Infinity");
        assert_eq!(format_distance(0.75), "0.75");

        let nan_document = Document::Number(aws_smithy_types::Number::Float(f64::NAN));
        assert_eq!(document_to_json(&nan_document), serde_json::json!("NaN"));
    }

    #[test]
    fn test_vector_error_rendering() {
        use aws_sdk_s3vectors::operation::get_vector_bucket::GetVectorBucketError;
        use aws_smithy_runtime_api::client::result::{SdkError, ServiceError};
        use aws_smithy_runtime_api::http::{Response as RawResponse, StatusCode};
        use aws_smithy_types::body::SdkBody;

        fn raw(status: u16) -> RawResponse<SdkBody> {
            RawResponse::new(StatusCode::try_from(status).unwrap(), SdkBody::empty())
        }

        // A typed 404 answers the not-found summary with code and message.
        let not_found = GetVectorBucketError::NotFoundException(
            aws_sdk_s3vectors::types::error::NotFoundException::builder()
                .message("The specified vector bucket could not be found")
                .meta(
                    aws_smithy_types::error::ErrorMetadata::builder()
                        .code("NotFoundException")
                        .message("The specified vector bucket could not be found")
                        .build(),
                )
                .build()
                .expect("message is set"),
        );
        let error = SdkError::ServiceError(
            ServiceError::<GetVectorBucketError, _>::builder()
                .source(not_found)
                .raw(raw(404))
                .build(),
        );
        let rendered = vector_error("vector bucket 'vec-prod'", &error);
        assert!(
            rendered.contains("vector bucket 'vec-prod' was not found"),
            "{rendered}"
        );
        assert!(rendered.contains("NotFoundException"), "{rendered}");

        // Without service metadata the summary names the HTTP status it
        // got: the status is the one structured fact the answer carries.
        let unhandled = SdkError::ServiceError(
            ServiceError::<GetVectorBucketError, _>::builder()
                .source(GetVectorBucketError::unhandled("connection reset"))
                .raw(raw(500))
                .build(),
        );
        assert_eq!(
            vector_error("vector bucket 'x'", &unhandled),
            "the request for vector bucket 'x' failed (HTTP 500)"
        );
    }

    #[test]
    fn test_query_token_error_detection() {
        assert!(is_query_token_error(
            "InvalidNextTokenException",
            "bad token"
        ));
        // A message that only names the member is a token rejection too.
        assert!(is_query_token_error(
            "ValidationException",
            "nextToken is not valid for this request"
        ));
        // The one envelope RustFS answers every rejected token with.
        assert!(is_query_token_error(
            "ValidationException",
            "invalid or expired pagination token"
        ));
        assert!(!is_query_token_error(
            "ValidationException",
            "topK must be positive"
        ));
        assert!(!is_query_token_error("NotFoundException", "index gone"));
    }

    #[test]
    fn test_rejected_query_token_receipt_names_no_cause() {
        use aws_sdk_s3vectors::operation::query_vectors::QueryVectorsError;
        use aws_smithy_runtime_api::client::result::{SdkError, ServiceError};
        use aws_smithy_runtime_api::http::{Response as RawResponse, StatusCode};
        use aws_smithy_types::body::SdkBody;

        // The envelope RustFS answers every rejected continuation token
        // with, a changed argument and an expired snapshot alike.
        let rejected = QueryVectorsError::ValidationException(
            aws_sdk_s3vectors::types::error::ValidationException::builder()
                .message("invalid or expired pagination token")
                .meta(
                    aws_smithy_types::error::ErrorMetadata::builder()
                        .code("ValidationException")
                        .message("invalid or expired pagination token")
                        .build(),
                )
                .build()
                .expect("message is set"),
        );
        let error = SdkError::ServiceError(
            ServiceError::<QueryVectorsError, _>::builder()
                .source(rejected)
                .raw(RawResponse::new(
                    StatusCode::try_from(400).expect("400 is a valid status"),
                    SdkBody::empty(),
                ))
                .build(),
        );

        let rendered = query_vector_error(&error);
        assert!(rendered.contains("invalid or expired"), "{rendered}");
        assert!(
            rendered.contains("same index, query vector, top_k, filter and return flags"),
            "{rendered}"
        );
        assert!(rendered.contains("start a fresh query"), "{rendered}");
        // The server's answer does not say why, so nothing else in the
        // receipt may: an unknown token gets the same answer as an expired
        // one, and naming expiry would misdiagnose it.
        assert!(expiry_claims(&rendered).is_empty(), "{rendered}");
    }
}
