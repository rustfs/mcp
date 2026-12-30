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

//! SigV4-signed JSON requests to the configured management listener
//! (`/rustfs/admin/...`, the plain-JSON prefix; the
//! `/minio/admin` compatibility alias encrypts payloads and is not used).
//!
//! The admin routes answer admin-IAM-authorized JSON after the signature
//! check, so the caller needs admin-grade credentials — which is why the
//! admin tools behind this client are gated by `--enable-admin`.
//!
//! The transport is the AWS SDK's HTTP client, the one the S3 and STS
//! clients of this crate use as well: it speaks plain HTTP and HTTPS (the
//! system trust store, or the PEM bundle the `SSL_CERT_FILE` variable
//! names), decodes chunked answers, and keeps connections alive between
//! calls.

use anyhow::{Context, Result};
use aws_credential_types::Credentials;
use aws_sigv4::http_request::{
    PayloadChecksumKind, PercentEncodingMode, SignableBody, SignableRequest, SigningSettings,
    UriPathNormalizationMode, sign,
};
use aws_sigv4::sign::v4;
use aws_smithy_http_client::Connector;
use aws_smithy_http_client::tls;
use aws_smithy_runtime_api::client::http::{HttpConnector, HttpConnectorSettings};
use aws_smithy_runtime_api::client::identity::Identity;
use aws_smithy_runtime_api::client::orchestrator::HttpRequest;
use aws_smithy_types::body::SdkBody;
use aws_smithy_types::byte_stream::ByteStream;
use http::header::{ACCEPT, CONTENT_TYPE, HOST, HeaderValue};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tokio::io::{AsyncWrite, AsyncWriteExt as _};
use tokio::time::{Instant, timeout_at};
use tracing::{debug, info};

use crate::config::Config;

mod v5;

/// How long one admin call may take, connecting and reading included.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);
/// How long the transport waits for the TCP connection.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// How quiet a connection may go before the connector gives up on it.
/// Regular calls are bounded by their own [`REQUEST_TIMEOUT`] deadline long
/// before this fires, but the realtime-metrics stream ticks per interval
/// (up to 30 s each) inside a collection window of up to a minute, so the
/// connector must outwait the longest quiet stretch a stream can have.
const CONNECTOR_QUIET_TIMEOUT: Duration = Duration::from_secs(90);
/// How long a discovered `STRICT_PATH_SEGMENTS` capability stays cached on a
/// long-lived [`AdminClient`] before it is refreshed from `GET /rustfs/admin/v5/apiCapabilities`.
/// The cache is also invalidated immediately if an escaped-slash request receives
/// `403 Forbidden` or a transport error (e.g. during a rolling upgrade or rollback).
const CAPABILITIES_CACHE_TTL: Duration = Duration::from_secs(300);

/// The biggest admin answer buffered in memory (JSON, text, and error bodies).
const MAX_BODY: usize = 8 * 1024 * 1024;

/// The inspect archive the admin routes answer is a bounded binary
/// stream (the server caps it well below this).
pub(crate) const MAX_ARCHIVE_BODY: u64 = 17 * 1024 * 1024;
/// Upper bound for streamed IAM export ZIP archives.
pub(crate) const MAX_IAM_EXPORT_ARCHIVE_BODY: u64 = 256 * 1024 * 1024;
/// Upper bound for streamed bucket-metadata export ZIP archives.
pub(crate) const MAX_BUCKET_META_EXPORT_ARCHIVE_BODY: u64 = 512 * 1024 * 1024;
/// Upper bound for streamed object ZIP downloads.
pub(crate) const MAX_OBJECT_ZIP_ARCHIVE_BODY: u64 = 1024 * 1024 * 1024;
/// The inspect-data route refuses to stream more object bytes than this.
pub(crate) const MAX_INSPECT_DATA_BODY: u64 = 64 * 1024 * 1024;
/// Upper bound for an Iceberg catalog backup artifact, sent or received:
/// the server accepts at most 64 MiB on the export and import routes.
pub(crate) const MAX_CATALOG_BACKUP_BODY: u64 = 64 * 1024 * 1024;
/// Bound the reservation made from a response length before reading any bytes.
const MAX_INITIAL_BODY_CAPACITY: usize = 64 * 1024;
/// The internal ceiling of one streamed NDJSON collection (realtime metrics
/// and trace): the per-call byte cap still applies, but it can never lift
/// the read above this generous bound.
const MAX_STREAM_LINES_BYTES: u64 = 8 * 1024 * 1024;

/// An opened admin archive HTTP response whose status and headers have already
/// been validated, ready to stream into a staged local file.
pub(crate) struct AdminArchiveStream {
    body: SdkBody,
    deadline: Instant,
    max_bytes: u64,
    expected: Option<(u64, String)>,
}

impl AdminArchiveStream {
    /// Stream the validated response into `writer`, enforcing the transport
    /// deadline, byte limit, and optional ZIP magic-byte prefix.
    pub(crate) async fn write_to(
        self,
        writer: &mut (impl AsyncWrite + Unpin),
        require_zip_magic: bool,
    ) -> Result<u64> {
        timeout_at(self.deadline, async {
            let mut stream = ByteStream::new(self.body);
            let mut bytes_written = 0u64;
            let mut digest = Sha256::new();
            let mut header = [0u8; 4];
            let mut header_len = 0usize;
            while let Some(chunk) = stream.next().await {
                let chunk = chunk.context("Failed to read the admin archive")?;
                anyhow::ensure!(
                    chunk.len() as u64 <= self.max_bytes - bytes_written,
                    "The admin archive exceeds {} bytes",
                    self.max_bytes
                );
                if require_zip_magic && header_len < header.len() {
                    let take = (header.len() - header_len).min(chunk.len());
                    header[header_len..header_len + take].copy_from_slice(&chunk[..take]);
                    header_len += take;
                    if header_len == header.len() {
                        anyhow::ensure!(
                            is_zip_magic(&header),
                            "The admin archive response is not a valid ZIP archive"
                        );
                    }
                }
                if self.expected.is_some() {
                    digest.update(&chunk);
                }
                writer
                    .write_all(&chunk)
                    .await
                    .context("Failed to write the admin archive")?;
                bytes_written += chunk.len() as u64;
            }
            if require_zip_magic {
                anyhow::ensure!(
                    header_len == header.len() && is_zip_magic(&header),
                    "The admin archive response is not a valid ZIP archive"
                );
            }
            if let Some((size, hash)) = self.expected {
                anyhow::ensure!(
                    size == bytes_written && digest_hex(&digest.finalize()) == hash,
                    "Admin archive size or digest mismatch"
                );
            }
            writer
                .flush()
                .await
                .context("Failed to flush the admin archive")?;
            Ok(bytes_written)
        })
        .await
        .context("Timed out streaming the admin archive")?
    }
}

fn digest_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut hex = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut hex, "{byte:02x}").expect("writing to string");
    }
    hex
}

fn is_zip_magic(header: &[u8; 4]) -> bool {
    matches!(header, b"PK\x03\x04" | b"PK\x05\x06" | b"PK\x07\x08")
}

// Admin V5 signs the path after decoding it once and applying S3 path encoding.
// Keep encoded separators on the wire so a key name still occupies one segment.
fn admin_v5_signing_target(uri: &http::Uri, strict: bool) -> String {
    let path = uri.path();
    let query_len = uri.query().map_or(0, |q| q.len() + 1);
    let mut target = String::with_capacity(path.len() + query_len + 16);
    if strict {
        for (idx, part) in path.split('/').enumerate() {
            if idx > 0 {
                target.push('/');
            }
            let decoded = urlencoding::decode_binary(part.as_bytes());
            target.push_str(&urlencoding::encode_binary(&decoded));
        }
    } else {
        let decoded = urlencoding::decode_binary(path.as_bytes());
        let encoded = urlencoding::encode_binary(&decoded);
        let mut rest = encoded.as_ref();
        while let Some(pos) = rest.find("%2F") {
            target.push_str(&rest[..pos]);
            target.push('/');
            rest = &rest[pos + 3..];
        }
        target.push_str(rest);
    }
    if let Some(query) = uri.query() {
        target.push('?');
        target.push_str(query);
    }
    target
}

/// The whole lines one bounded NDJSON collection gathered, plus why the read
/// stopped early when it did: a cap or the deadline cutting the stream off
/// while lines had already arrived. A stream that ends by itself (the
/// realtime route closes after its last frame) stops the loop without a
/// reason even when it served fewer lines than asked for.
pub(crate) struct BoundedLines {
    pub lines: Vec<String>,
    /// `Some` only when a cap or the deadline stopped the collection early
    /// with lines in hand: the exact cap that fired, so callers can name it
    /// instead of guessing between them.
    pub stop_reason: Option<&'static str>,
}

impl BoundedLines {
    /// Why the collection stopped, for the tool answers: `None` renders as
    /// "the stream ended by itself", a reason renders as the cap that fired.
    pub fn truncation(&self) -> String {
        match self.stop_reason {
            None => "no (the server ended the stream)".to_string(),
            Some(reason) => format!("yes ({reason})"),
        }
    }
}

struct RequestTarget {
    uri: http::Uri,
    admin_signing_path: Option<String>,
}

/// A SigV4-signed JSON client for the RustFS admin API.
#[derive(Debug, Clone)]
pub struct AdminClient {
    /// Endpoint origin and optional proxy path prefix, without a trailing slash.
    base_url: String,
    /// The `host` every request is signed and sent with.
    host: HeaderValue,
    connector: Arc<Connector>,
    identity: Identity,
    region: String,
    /// TTL-cached `STRICT_PATH_SEGMENTS` capability discovered from
    /// `GET /rustfs/admin/v5/apiCapabilities`. Errors are never cached, and
    /// `403 Forbidden` or transport failures on escaped-slash requests
    /// invalidate the cache so long-lived clients adapt to rolling upgrades.
    strict_path_segments: Arc<std::sync::RwLock<Option<(bool, Instant)>>>,
}

impl AdminClient {
    /// Build the client from validated configuration, holding it to the
    /// admin surface's transport rule: the admin routes carry deployment
    /// management, so they refuse plain HTTP to a non-loopback endpoint.
    pub fn new(config: &Config) -> Result<Self> {
        Self::build(config, true)
    }

    /// Build the client for the S3-shaped extension tools only (the
    /// replication metrics, reset, and check subresources and the bucket
    /// event listener). These sign ordinary S3 requests against the same
    /// listener that serves S3, so any `--endpoint-url` the S3 API itself
    /// accepts works here — no admin-grade HTTPS/loopback requirement.
    pub fn new_s3_signed(config: &Config) -> Result<Self> {
        Self::build(config, false)
    }

    /// Build the client; `admin_surface` decides whether the endpoint has
    /// to satisfy the admin API's HTTPS-or-loopback transport rule.
    fn build(config: &Config, admin_surface: bool) -> Result<Self> {
        info!("Initializing the admin API client");

        let endpoint = if admin_surface {
            config
                .admin_endpoint_url
                .as_deref()
                .context("The admin tools require --admin-endpoint-url")?
        } else {
            config
                .endpoint_url
                .as_deref()
                .context("Signed S3 requests require --endpoint-url")?
        };
        let uri: http::Uri = endpoint
            .parse()
            .context("Invalid --endpoint-url for the admin API tools")?;
        let scheme = match uri.scheme_str() {
            Some(scheme) if scheme.eq_ignore_ascii_case("http") => "http",
            Some(scheme) if scheme.eq_ignore_ascii_case("https") => "https",
            _ => anyhow::bail!("The admin API tools need an http:// or https:// endpoint URL"),
        };
        let authority = uri
            .authority()
            .context("The admin endpoint URL names no host")?
            .as_str();
        if uri.query().is_some() || endpoint.contains('#') || authority.contains('@') {
            anyhow::bail!(
                "The admin endpoint URL cannot contain a query, fragment, or user information"
            );
        }

        if admin_surface {
            anyhow::ensure!(
                crate::s3_client::https_or_loopback_uri_allowed(&uri),
                "The admin API requires HTTPS or a loopback IP for local HTTP"
            );
        }

        let builder = Connector::builder().connector_settings(
            HttpConnectorSettings::builder()
                .connect_timeout(CONNECT_TIMEOUT)
                .read_timeout(CONNECTOR_QUIET_TIMEOUT)
                .build(),
        );
        let connector = if scheme == "https" {
            builder
                .tls_provider(tls::Provider::Rustls(
                    tls::rustls_provider::CryptoMode::AwsLc,
                ))
                .build()
        } else {
            builder.build_http()
        };

        Ok(Self {
            base_url: format!("{scheme}://{authority}{}", uri.path().trim_end_matches('/')),
            host: HeaderValue::from_str(authority)
                .context("The endpoint URL has characters a host header cannot carry")?,
            connector: Arc::new(connector),
            identity: Credentials::new(
                config.access_key_id(),
                config.secret_access_key(),
                config.normalized_session_token().map(str::to_string),
                None,
                "rustfs-mcp-admin",
            )
            .into(),
            region: config.region.clone(),
            strict_path_segments: Arc::new(std::sync::RwLock::new(None)),
        })
    }

    fn request_target(&self, path_and_query: &str) -> Result<RequestTarget> {
        anyhow::ensure!(
            path_and_query.starts_with('/'),
            "The admin request path must start with '/'"
        );
        anyhow::ensure!(
            !path_and_query.contains('#'),
            "The admin request path cannot contain a URL fragment"
        );
        // This signer also serves the independent Iceberg catalog and S3 bucket APIs.
        let admin_v5 = path_and_query.starts_with("/rustfs/admin/v5/")
            || path_and_query.starts_with("/rustfs/admin/media/v5/");
        anyhow::ensure!(
            !["/rustfs/admin/", "/minio/admin/", "/admin/"]
                .iter()
                .any(|prefix| path_and_query.starts_with(prefix))
                || admin_v5,
            "Only Admin V5 requests can be signed. No request was sent."
        );
        let uri: http::Uri = format!("{}{path_and_query}", self.base_url)
            .parse()
            .context("Invalid URI for the admin request")?;
        anyhow::ensure!(
            !uri.path()
                .split('/')
                .any(|segment| matches!(segment, "." | "..")),
            "The admin request path cannot contain dot segments ('.' or '..')"
        );
        Ok(RequestTarget {
            admin_signing_path: admin_v5.then(|| admin_v5_signing_target(&uri, false)),
            uri,
        })
    }

    fn invalidate_capabilities(&self) {
        if let Ok(mut guard) = self.strict_path_segments.write() {
            *guard = None;
        }
    }

    // Only an escaped slash distinguishes the two Admin V5 path modes. Discover
    // the listener's mode before dispatch, under the original request deadline,
    // caching the verified boolean for `CAPABILITIES_CACHE_TTL`.
    async fn prepare_target(&self, path: &str, deadline: Instant) -> Result<RequestTarget> {
        let mut target = self.request_target(path)?;
        let route = path.split_once('?').map_or(path, |(route, _)| route);
        if target.admin_signing_path.is_none()
            || !route
                .as_bytes()
                .windows(3)
                .any(|part| part.eq_ignore_ascii_case(b"%2F"))
        {
            return Ok(target);
        }
        let cached = self
            .strict_path_segments
            .read()
            .ok()
            .and_then(|g| *g)
            .filter(|(_, fetched_at)| fetched_at.elapsed() < CAPABILITIES_CACHE_TTL)
            .map(|(strict, _)| strict);
        let strict = if let Some(strict) = cached {
            strict
        } else {
            let discovery = self.request_target("/rustfs/admin/v5/apiCapabilities")?;
            let (parts, body) = self
                .send_signed_response(
                    "GET",
                    discovery,
                    "application/json",
                    &[],
                    Vec::new(),
                    deadline,
                )
                .await?;
            let body = Self::read_body(body, deadline).await?;
            if parts.status != http::StatusCode::OK {
                return Err(Self::status_error(&parts, &body));
            }
            let offer = Self::parse_json_answer(&parts, &body)?;
            let unique_strings = |value: &Value| {
                value.as_array().is_some_and(|items| {
                    let mut seen = std::collections::HashSet::new();
                    items.iter().all(|item| {
                        item.as_str()
                            .is_some_and(|s| !s.is_empty() && s.trim() == s && seen.insert(s))
                    })
                })
            };
            anyhow::ensure!(
                offer["name"] == "apiCapabilities"
                    && offer["apiVersion"] == "v5"
                    && unique_strings(&offer["methods"])
                    && offer.get("features").is_none_or(unique_strings),
                "Invalid Admin V5 capabilities. The requested operation was not sent."
            );
            let discovered = offer["features"]
                .as_array()
                .is_some_and(|features| features.iter().any(|name| name == "STRICT_PATH_SEGMENTS"));
            if let Ok(mut guard) = self.strict_path_segments.write() {
                *guard = Some((discovered, Instant::now()));
            }
            discovered
        };
        if strict {
            target.admin_signing_path = Some(admin_v5_signing_target(&target.uri, true));
        }
        Ok(target)
    }

    /// Sign and send one request, leaving its response body unread.
    /// The caller uses the same deadline when consuming the body.
    /// Every admin route is signed with the `s3` credential-scope service
    /// name: RustFS's gateway dispatches its routes on the path, not on the
    /// signing scope.
    #[allow(clippy::too_many_arguments)]
    async fn send_signed_response(
        &self,
        method: &str,
        target: RequestTarget,
        content_type: &str,
        extra_headers: &[(&str, &str)],
        payload: Vec<u8>,
        deadline: Instant,
    ) -> Result<(http::response::Parts, SdkBody)> {
        let RequestTarget {
            uri,
            admin_signing_path,
        } = target;
        // Some admin requests carry short-lived credentials in their query.
        debug!("Admin request: {} {}", method, uri.path());
        let mut settings = SigningSettings::default();
        let request_target = if let Some(path) = admin_signing_path.as_deref() {
            settings.percent_encoding_mode = PercentEncodingMode::Single;
            settings.uri_path_normalization_mode = UriPathNormalizationMode::Disabled;
            path
        } else {
            uri.path_and_query()
                .context("The admin request has no path")?
                .as_str()
        };

        let host = self.host.to_str()?;
        let signable_headers = std::iter::once(("host", host)).chain(extra_headers.iter().copied());
        let signable = SignableRequest::new(
            method,
            request_target,
            signable_headers,
            SignableBody::Bytes(&payload),
        )
        .context("Failed to prepare the admin request for signing")?;

        // SigV4 computes one digest for the canonical request and this S3 header.
        // The signer also adds and signs the session token from the identity.
        settings.payload_checksum_kind = PayloadChecksumKind::XAmzSha256;
        let params = v4::SigningParams::builder()
            .identity(&self.identity)
            .region(&self.region)
            .name("s3")
            .time(SystemTime::now())
            .settings(settings)
            .build()
            .context("Failed to prepare the admin signing parameters")?;
        // The AWS signer can trace the raw query and request body. Signing is
        // synchronous, so silence its tracing only for this call.
        let signed = tracing::dispatcher::with_default(&tracing::Dispatch::none(), || {
            sign(signable, &params.into())
        })
        .context("Failed to sign the admin request")?;
        let (instructions, _signature) = signed.into_parts();

        let mut builder = http::Request::builder()
            .method(method)
            .uri(uri)
            .header(HOST, self.host.clone())
            .header(ACCEPT, "application/json")
            .header(CONTENT_TYPE, content_type);
        for &(name, value) in extra_headers {
            builder = builder.header(name, value);
        }
        let mut request = builder
            .body(SdkBody::from(payload))
            .context("Failed to build the admin request")?;
        let (headers, _) = instructions.into_parts();
        for header in headers {
            let mut value = HeaderValue::from_str(header.value())
                .context("The signer produced a header value HTTP cannot carry")?;
            value.set_sensitive(header.sensitive());
            request.headers_mut().insert(header.name(), value);
        }
        let request = HttpRequest::try_from(request)
            .context("Failed to prepare the admin request for the transport")?;
        self.send(request, deadline).await
    }

    async fn send_signed(
        &self,
        method: &str,
        path_and_query: &str,
        content_type: &str,
        extra_headers: &[(&str, &str)],
        payload: Vec<u8>,
    ) -> Result<(http::response::Parts, Vec<u8>)> {
        let deadline = Instant::now() + REQUEST_TIMEOUT;
        let failure = |error: anyhow::Error| {
            if method != "GET" && path_and_query.starts_with("/rustfs/admin/") {
                error.context("The write outcome is unknown. Check the resource before retrying.")
            } else {
                error
            }
        };
        let has_escaped_slash = path_and_query
            .split_once('?')
            .map_or(path_and_query, |(route, _)| route)
            .as_bytes()
            .windows(3)
            .any(|part| part.eq_ignore_ascii_case(b"%2F"));
        let (parts, body) = self
            .send_signed_response(
                method,
                self.prepare_target(path_and_query, deadline).await?,
                content_type,
                extra_headers,
                payload,
                deadline,
            )
            .await
            .map_err(|err| {
                if has_escaped_slash {
                    self.invalidate_capabilities();
                }
                failure(err)
            })?;
        let body = Self::read_body(body, deadline).await.map_err(failure)?;
        if !parts.status.is_success() {
            if has_escaped_slash && parts.status == http::StatusCode::FORBIDDEN {
                self.invalidate_capabilities();
            }
            if path_and_query.starts_with("/iceberg/v1/") && !parts.status.is_redirection() {
                let excerpt = String::from_utf8_lossy(&body)
                    .chars()
                    .take(400)
                    .collect::<String>();
                anyhow::bail!("The admin API answered {}: {excerpt}", parts.status);
            }
            if method != "GET" && parts.status.is_server_error() {
                anyhow::bail!(
                    "The admin API answered {}. The write outcome is unknown. Check the resource before retrying.",
                    parts.status
                );
            }
            return Err(Self::status_error(&parts, &body));
        }
        Ok((parts, body))
    }

    fn status_error(parts: &http::response::Parts, _body: &[u8]) -> anyhow::Error {
        let status = parts.status;
        if status.is_redirection() {
            anyhow::anyhow!(
                "The admin API answered {status}. Redirect refused. Check --admin-endpoint-url and ingress routing."
            )
        } else {
            anyhow::anyhow!("The admin API answered {status}")
        }
    }

    /// Issue one signed admin request and parse the JSON answer.
    async fn request(&self, method: &str, path_and_query: &str, payload: Vec<u8>) -> Result<Value> {
        self.request_with_content_type(method, path_and_query, "application/json", payload)
            .await
    }

    /// Wait for the response headers under the caller's transport deadline.
    async fn send(
        &self,
        request: HttpRequest,
        deadline: Instant,
    ) -> Result<(http::response::Parts, SdkBody)> {
        let response = timeout_at(deadline, self.connector.call(request))
            .await
            .context("Timed out waiting for the admin endpoint")?
            .map_err(anyhow::Error::new)
            .with_context(|| {
                if self.base_url.starts_with("https://") {
                    "The admin endpoint could not be reached (a server certificate from a private \
                     CA is trusted once SSL_CERT_FILE names the CA's PEM bundle)"
                } else {
                    "The admin endpoint could not be reached"
                }
            })?;
        let (parts, body) = response
            .try_into_http1x()
            .context("The admin answer is not a valid HTTP response")?
            .into_parts();
        Ok((parts, body))
    }

    async fn read_body(body: SdkBody, deadline: Instant) -> Result<Vec<u8>> {
        timeout_at(deadline, read_capped(body, MAX_BODY))
            .await
            .context("Timed out reading the admin answer body")?
    }

    /// GET an admin path and parse the JSON answer.
    pub async fn get_json(&self, path_and_query: &str) -> Result<Value> {
        self.request("GET", path_and_query, Vec::new()).await
    }

    /// Open a signed archive export response and validate status, media type,
    /// and declared content length before the caller stages a local file.
    pub(crate) async fn open_archive_stream(
        &self,
        path_and_query: &str,
        request: Option<&Value>,
        expected_media_type: Option<&str>,
        max_bytes: u64,
    ) -> Result<AdminArchiveStream> {
        let download = if v5::is_tool(path_and_query) {
            Some(self.download(path_and_query, request).await?)
        } else {
            None
        };
        let (path_and_query, request, expected_media_type) = match &download {
            Some(d) => (d.path.as_str(), None, Some(d.media_type)),
            None => (path_and_query, request, expected_media_type),
        };
        let (method, payload) = match request {
            Some(body) => (
                "POST",
                serde_json::to_vec(body).context("Failed to encode the admin request body")?,
            ),
            None => ("GET", Vec::new()),
        };
        let deadline = Instant::now() + REQUEST_TIMEOUT;
        let (parts, body) = self
            .send_signed_response(
                method,
                self.prepare_target(path_and_query, deadline).await?,
                "application/json",
                &[],
                payload,
                deadline,
            )
            .await?;
        if !parts.status.is_success() {
            let body = Self::read_body(body, deadline).await?;
            return Err(Self::status_error(&parts, &body));
        }

        if let Some(expected) = expected_media_type {
            let actual = parts
                .headers
                .get(CONTENT_TYPE)
                .and_then(|header| header.to_str().ok())
                .and_then(|header| header.split(';').next())
                .map(str::trim);
            anyhow::ensure!(
                actual.is_some_and(|actual| actual.eq_ignore_ascii_case(expected)),
                "The admin archive response did not have content type {expected}"
            );
        }
        anyhow::ensure!(
            body.content_length().unwrap_or_default() <= max_bytes,
            "The admin archive exceeds {max_bytes} bytes"
        );
        Ok(AdminArchiveStream {
            body,
            deadline,
            max_bytes,
            expected: download.and_then(|d| d.expected),
        })
    }

    /// GET a streaming NDJSON admin route (the realtime metrics and trace
    /// observability endpoints) and collect whole lines under three bounds:
    /// the wall-clock `read_for` deadline, `max_lines` lines, and `max_bytes`
    /// bytes (internally capped at [`MAX_STREAM_LINES_BYTES`]). The trace
    /// route is an infinite stream that only the caller can bound, and it
    /// interleaves `" \n"` keepalive lines; blank and whitespace-only lines
    /// are skipped, everything else is pushed as the raw text it arrived as
    /// (a trailing line without its newline included). `stop_reason` names
    /// the exact cap or deadline that stopped the collection early — a
    /// deadline stop is reported whether or not any line had arrived, so a
    /// zero-record timeout is never rendered as a clean end of stream; a
    /// body that ends by itself first stops it without a reason, even when
    /// it served fewer lines than asked for.
    pub(crate) async fn get_lines_bounded(
        &self,
        path_and_query: &str,
        read_for: Duration,
        max_lines: usize,
        max_bytes: u64,
    ) -> Result<BoundedLines> {
        let media_path;
        let path_and_query = if let Some(params) = path_and_query.strip_prefix("tool:realtime?") {
            media_path = format!("/rustfs/admin/media/v5/realtime?{params}");
            &media_path
        } else if v5::is_tool(path_and_query) {
            return self
                .observations(path_and_query, read_for, max_lines, max_bytes)
                .await;
        } else {
            path_and_query
        };
        let deadline = Instant::now() + read_for;
        let (parts, body) = match self
            .send_signed_response(
                "GET",
                self.prepare_target(path_and_query, deadline).await?,
                "application/json",
                &[],
                Vec::new(),
                deadline,
            )
            .await
        {
            Ok(answer) => answer,
            Err(e) => {
                // A deadline that fires before the first byte is a
                // zero-record timeout, not a transport failure: report it
                // as the stop reason it is, so the answer says the stream
                // was cut off instead of blaming the connection.
                let timed_out = e
                    .chain()
                    .any(|cause| cause.to_string().contains("Timed out waiting for"));
                if timed_out {
                    return Ok(BoundedLines {
                        lines: Vec::new(),
                        stop_reason: Some(
                            "the collection deadline stopped it before any record arrived",
                        ),
                    });
                }
                return Err(e);
            }
        };
        if !parts.status.is_success() {
            let body = Self::read_body(body, deadline).await?;
            return Err(Self::status_error(&parts, &body));
        }

        let max_bytes = max_bytes.min(MAX_STREAM_LINES_BYTES);
        let mut stream = ByteStream::new(body);
        let mut lines = Vec::new();
        let mut stop_reason: Option<&'static str> = None;
        let mut line = Vec::new();
        let mut consumed = 0u64;
        loop {
            if lines.len() >= max_lines {
                stop_reason = Some("the record cap stopped the collection");
                break;
            }
            if consumed >= max_bytes {
                stop_reason = Some("the byte cap stopped the collection");
                break;
            }
            if Instant::now() >= deadline {
                // A deadline stop is never rendered as a clean EOF: the
                // answer names it whether or not lines had arrived.
                stop_reason = Some(if lines.is_empty() {
                    "the collection deadline stopped it before any record arrived"
                } else {
                    "the collection deadline stopped it"
                });
                break;
            }
            let chunk = match timeout_at(deadline, stream.next()).await {
                Err(_) => {
                    stop_reason = Some(if lines.is_empty() {
                        "the collection deadline stopped it before any record arrived"
                    } else {
                        "the collection deadline stopped it"
                    });
                    break;
                }
                Ok(None) => {
                    // The body ended. A trailing line without its newline is
                    // still a line the server wrote: keep it.
                    let text = String::from_utf8_lossy(&line).trim_end().to_string();
                    if !text.trim().is_empty() {
                        lines.push(text);
                    }
                    break;
                }
                Ok(Some(chunk)) => chunk.context("Failed to read the admin answer stream")?,
            };
            let mut stop: Option<&'static str> = None;
            for byte in chunk.iter() {
                if consumed >= max_bytes {
                    stop = Some("the byte cap stopped the collection");
                    break;
                }
                consumed += 1;
                if *byte == b'\n' {
                    let text = String::from_utf8_lossy(&line).trim_end().to_string();
                    line.clear();
                    if !text.trim().is_empty() {
                        lines.push(text);
                        if lines.len() >= max_lines {
                            stop = Some("the record cap stopped the collection");
                            break;
                        }
                    }
                } else {
                    line.push(*byte);
                }
            }
            if let Some(reason) = stop {
                stop_reason = Some(reason);
                break;
            }
        }
        Ok(BoundedLines { lines, stop_reason })
    }

    /// Upload archive bytes and parse the JSON import response.
    pub(crate) async fn put_archive(&self, path: &str, archive: Vec<u8>) -> Result<Value> {
        if v5::is_tool(path) {
            return self.import_archive(path, archive).await;
        }
        self.request_with_content_type("PUT", path, "application/zip", archive)
            .await
    }

    /// POST raw artifact bytes to an admin path and parse the JSON answer:
    /// the Iceberg catalog-backup import route reads the artifact as the
    /// request body, byte for byte, not as a JSON request value.
    pub(crate) async fn post_archive(&self, path: &str, archive: Vec<u8>) -> Result<Value> {
        self.request_with_content_type("POST", path, "application/octet-stream", archive)
            .await
    }

    /// POST a JSON body to an admin path and parse the JSON answer.
    pub async fn post_json(&self, path: &str, body: &Value) -> Result<Value> {
        let payload =
            serde_json::to_vec(body).context("Failed to encode the admin request body")?;
        self.request("POST", path, payload).await
    }

    /// POST JSON with additional SigV4-signed request headers.
    pub(crate) async fn post_json_with_headers(
        &self,
        path: &str,
        body: &Value,
        extra_headers: &[(&str, &str)],
    ) -> Result<Value> {
        let payload =
            serde_json::to_vec(body).context("Failed to encode the admin request body")?;
        self.request_with_content_type_and_headers(
            "POST",
            path,
            "application/json",
            extra_headers,
            payload,
        )
        .await
    }

    /// PUT a JSON body to an admin path and parse the JSON answer.
    pub async fn put_json(&self, path_and_query: &str, body: &Value) -> Result<Value> {
        let payload =
            serde_json::to_vec(body).context("Failed to encode the admin request body")?;
        self.request("PUT", path_and_query, payload).await
    }

    /// PUT a JSON body with additional SigV4-signed headers (such as `if-match`
    /// on conditional updates) and parse the JSON answer.
    pub async fn put_json_with_headers(
        &self,
        path_and_query: &str,
        body: &Value,
        extra_headers: &[(&str, &str)],
    ) -> Result<Value> {
        let payload =
            serde_json::to_vec(body).context("Failed to encode the admin request body")?;
        self.request_with_content_type_and_headers(
            "PUT",
            path_and_query,
            "application/json",
            extra_headers,
            payload,
        )
        .await
    }

    /// PUT to an admin path without a body and parse the JSON answer.
    pub async fn put_empty(&self, path_and_query: &str) -> Result<Value> {
        self.request("PUT", path_and_query, Vec::new()).await
    }

    /// DELETE an admin path and parse the JSON answer.
    pub async fn delete_json(&self, path_and_query: &str) -> Result<Value> {
        self.request("DELETE", path_and_query, Vec::new()).await
    }

    /// POST an admin path with no body and parse the JSON answer.
    pub async fn post_empty(&self, path_and_query: &str) -> Result<Value> {
        self.request("POST", path_and_query, Vec::new()).await
    }

    /// POST a plain-text body to an admin path and parse the JSON answer:
    /// the batch-job route reads the definition as raw text, not as a JSON
    /// value, so a multi-line YAML definition has to travel byte for byte.
    pub async fn post_text(&self, path_and_query: &str, body: &str) -> Result<Value> {
        self.request_with_content_type(
            "POST",
            path_and_query,
            "text/plain; charset=utf-8",
            body.as_bytes().to_vec(),
        )
        .await
    }

    /// DELETE an admin path with a JSON body and parse the JSON answer.
    ///
    /// The KMS key-deletion route carries its whole request in the body: an
    /// immediate deletion asked for in a URL would end up in shell history
    /// and proxy logs, which is exactly why the route moved it out of the
    /// query string.
    pub async fn delete_json_with_body(&self, path_and_query: &str, body: &Value) -> Result<Value> {
        let payload =
            serde_json::to_vec(body).context("Failed to encode the admin request body")?;
        self.request("DELETE", path_and_query, payload).await
    }

    /// GET an admin path and decode the answer as UTF-8 text: the config
    /// routes answer `text/plain` directive lines rather than JSON.
    pub async fn get_text(&self, path_and_query: &str) -> Result<String> {
        if v5::is_tool(path_and_query) {
            return self.get_json(path_and_query).await?["directives"]
                .as_str()
                .map(str::to_owned)
                .context("Missing configuration directives");
        }
        let (_, body) = self
            .send_signed(
                "GET",
                path_and_query,
                "text/plain; charset=utf-8",
                &[],
                Vec::new(),
            )
            .await?;
        String::from_utf8(body).map_err(|error| {
            anyhow::Error::new(error).context("The admin answer is not valid UTF-8 text")
        })
    }

    /// PUT a plain-text body (the config directive lines) to an admin path
    /// and parse the JSON answer, which a successful write leaves empty.
    pub async fn put_text(&self, path_and_query: &str, body: &str) -> Result<Value> {
        self.request_with_content_type(
            "PUT",
            path_and_query,
            "text/plain; charset=utf-8",
            body.as_bytes().to_vec(),
        )
        .await
    }

    /// DELETE an admin path with a plain-text body (the config directive
    /// lines naming what to remove) and parse the JSON answer.
    pub async fn delete_with_text_body(&self, path_and_query: &str, body: &str) -> Result<Value> {
        self.request_with_content_type(
            "DELETE",
            path_and_query,
            "text/plain; charset=utf-8",
            body.as_bytes().to_vec(),
        )
        .await
    }

    /// Issue one signed admin request with an explicit request content
    /// type and parse the JSON answer.
    async fn request_with_content_type(
        &self,
        method: &str,
        path_and_query: &str,
        content_type: &str,
        payload: Vec<u8>,
    ) -> Result<Value> {
        self.request_with_content_type_and_headers(
            method,
            path_and_query,
            content_type,
            &[],
            payload,
        )
        .await
    }

    /// Issue one signed admin request with an explicit request content
    /// type, extra signed headers, and parse the JSON answer.
    async fn request_with_content_type_and_headers(
        &self,
        method: &str,
        path_and_query: &str,
        content_type: &str,
        extra_headers: &[(&str, &str)],
        payload: Vec<u8>,
    ) -> Result<Value> {
        if v5::is_tool(path_and_query) {
            return self
                .v5_tool(method, path_and_query, content_type, extra_headers, payload)
                .await;
        }
        let (parts, body) = self
            .send_signed(method, path_and_query, content_type, extra_headers, payload)
            .await?;
        Self::parse_json_answer(&parts, &body)
    }

    /// Parse one successful admin answer body as JSON. Several admin writes
    /// answer `200` with an empty body; a successful call with nothing to
    /// say comes back as JSON null.
    fn parse_json_answer(parts: &http::response::Parts, body: &[u8]) -> Result<Value> {
        if body.is_empty() {
            return Ok(Value::Null);
        }
        let status = parts.status;
        serde_json::from_slice(body).with_context(|| {
            let content_type = parts
                .headers
                .get(CONTENT_TYPE)
                .and_then(|value| value.to_str().ok())
                .unwrap_or("none");
            format!(
                "The admin answer is not valid JSON (status {status}, content type {content_type})"
            )
        })
    }
}

/// Read an answer body up to `max` bytes, whatever framing the server used.
async fn read_capped(body: SdkBody, max: usize) -> Result<Vec<u8>> {
    let length = body.content_length().unwrap_or_default();
    anyhow::ensure!(length <= max as u64, "The admin answer exceeds {max} bytes");
    let mut stream = ByteStream::new(body);
    let mut buffer = Vec::with_capacity(length.min(MAX_INITIAL_BODY_CAPACITY as u64) as usize);
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.context("Failed to read the admin answer")?;
        if chunk.len() > max - buffer.len() {
            anyhow::bail!("The admin answer exceeds {max} bytes");
        }
        buffer.extend_from_slice(&chunk);
    }
    Ok(buffer)
}

/// Whether `bucket` is a name the storage accepts for a bucket, and so a
/// name the admin routes can address: 3 to 63 lowercase letters, digits,
/// hyphens, and dots, starting and ending with a letter or digit, with no
/// two punctuation marks next to each other.
pub fn is_valid_bucket_name(bucket: &str) -> bool {
    let bytes = bucket.as_bytes();
    if !(3..=63).contains(&bytes.len()) {
        return false;
    }
    if !bytes[0].is_ascii_lowercase() && !bytes[0].is_ascii_digit()
        || !bytes[bytes.len() - 1].is_ascii_lowercase() && !bytes[bytes.len() - 1].is_ascii_digit()
    {
        return false;
    }
    bytes.iter().all(|byte| {
        byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-' || *byte == b'.'
    }) && !bucket.contains("..")
        && !bucket.contains(".-")
        && !bucket.contains("-.")
}

/// Whether `value` is the textual form of a UUID (8-4-4-4-12 hex digits)
/// and not the nil UUID: the admin routes that take a UUID — a job id or
/// an expected bucket incarnation — refuse everything else, so a caller
/// hears the real complaint before a request is signed.
pub fn is_uuid_string(value: &str) -> bool {
    let groups = value.split('-').collect::<Vec<_>>();
    if groups.len() != 5
        || !(groups[0].len() == 8
            && groups[1].len() == 4
            && groups[2].len() == 4
            && groups[3].len() == 4
            && groups[4].len() == 12)
    {
        return false;
    }
    let hex = groups.concat();
    hex.chars().all(|c| c.is_ascii_hexdigit()) && hex.chars().any(|c| c != '0')
}

/// Whether `value` is a canonical 64-character lowercase hexadecimal SHA-256
/// digest: scanner recovery intent IDs, ILM recovery control IDs, export IDs,
/// and recovery checksums use this format and reject anything else (including
/// uppercase hex, empty strings, or path-traversal segments).
pub fn is_lowercase_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::s3_client::fake_s3::{Answer, FakeS3, OK};

    const X_AMZ_CONTENT_SHA256: &str = "x-amz-content-sha256";
    const X_AMZ_SECURITY_TOKEN: &str = "x-amz-security-token";

    fn client(endpoint: &str, session_token: Option<&str>) -> AdminClient {
        let config = Config {
            access_key_id: Some("AKIDEXAMPLE".to_string()),
            secret_access_key: Some("wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY".to_string()),
            session_token: session_token.map(str::to_string),
            admin_endpoint_url: Some(endpoint.to_string()),
            force_path_style: true,
            ..Config::default()
        };
        AdminClient::new(&config).expect("the admin client builds")
    }

    /// The header names the `authorization` header says were signed.
    fn signed_header_names(request: &crate::s3_client::fake_s3::RecordedRequest) -> Vec<String> {
        let authorization = request
            .header("authorization")
            .expect("the request is signed");
        let signed = authorization
            .split(", ")
            .find_map(|part| part.strip_prefix("SignedHeaders="))
            .expect("the authorization names its signed headers");
        signed.split(';').map(str::to_string).collect()
    }

    fn sha256_hex(payload: &[u8]) -> String {
        use sha2::Digest;
        sha2::Sha256::digest(payload)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_get_signs_the_request_and_sends_every_signed_header() {
        let endpoint = FakeS3::start(|request| {
            if request.target == "/rustfs/admin/v5/apiCapabilities" {
                Answer::ok(r#"{"name":"apiCapabilities","apiVersion":"v5","methods":[]}"#)
            } else {
                Answer::ok(r#"{"mode":"distributed"}"#)
            }
        });
        let client = client(endpoint.endpoint(), None);

        let value = client
            .get_json("/rustfs/admin/v5/cluster")
            .await
            .expect("the admin answer parses");

        assert_eq!(value["mode"], "distributed");
        let requests = endpoint.requests();
        assert_eq!(requests.len(), 1);
        let request = &requests[0];
        assert_eq!(request.method, "GET");
        // The encoded path reaches the server untouched.
        assert_eq!(request.target, "/rustfs/admin/v5/cluster");
        assert_eq!(request.header("host"), Some(endpoint.address()));
        assert!(request.body.is_empty());

        // Every header the signature covers is on the wire, and no other
        // x-amz header is: the server would refuse the signature otherwise.
        let signed = signed_header_names(request);
        for name in ["host", "x-amz-content-sha256", "x-amz-date"] {
            assert!(signed.iter().any(|header| header == name), "{signed:?}");
            assert!(request.header(name).is_some(), "{name}");
        }
        assert!(!signed.iter().any(|header| header == "x-amz-security-token"));
        // The payload digest is the one of the empty body, sent exactly once.
        assert_eq!(
            request.header("x-amz-content-sha256"),
            Some(sha256_hex(b"").as_str())
        );
        assert_eq!(
            request
                .headers
                .iter()
                .filter(|(name, _)| name == "x-amz-content-sha256")
                .count(),
            1
        );
        let authorization = request.header("authorization").expect("signed");
        // The credential scope names the signing key, the region, and the S3 service.
        assert!(
            authorization.starts_with("AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/"),
            "{authorization}"
        );
        assert!(
            authorization.contains("/us-east-1/s3/aws4_request, SignedHeaders="),
            "{authorization}"
        );

        // A path that is already encoded reaches the server as it is: the
        // transport does not encode again.
        client
            .get_json("/rustfs/admin/v5/buckets/a%2Fb?prefix=a%20b")
            .await
            .expect("the admin answer parses");
        assert_eq!(
            endpoint.requests()[2].target,
            "/rustfs/admin/v5/buckets/a%2Fb?prefix=a%20b"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_request_sends_and_signs_the_endpoint_path_prefix() {
        let endpoint = FakeS3::start(|_| Answer::ok("null"));
        let client = client(
            &format!("{}/storage/", endpoint.endpoint()),
            Some("test-session-token"),
        );

        client
            .get_json("/rustfs/admin/v5/cluster?prefix=a%20b")
            .await
            .expect("the admin answer parses");

        let requests = endpoint.requests();
        let request = &requests[0];
        assert_eq!(
            request.target,
            "/storage/rustfs/admin/v5/cluster?prefix=a%20b"
        );

        assert_request_signed_for(
            &client,
            request,
            &request.target,
            SigningSettings::default(),
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_v5_signs_encoded_kms_names_once_without_changing_the_wire_path() {
        let endpoint = FakeS3::start(|request| {
            if request.target == "/storage/rustfs/admin/v5/apiCapabilities" {
                Answer::ok(r#"{"name":"apiCapabilities","apiVersion":"v5","methods":[]}"#)
            } else {
                Answer::ok("null")
            }
        });
        let client = client(
            &format!("{}/storage/", endpoint.endpoint()),
            Some("test-session-token"),
        );
        let suffix = "key%2Fa%252Fb%20%2B%25%20%E7%94%B2?prefix=a%2Fb%20c";
        for path in [
            "/rustfs/admin/v5/kmsKeys/",
            "/rustfs/admin/media/v5/archives/",
            "/iceberg/v1/",
        ] {
            let wire = format!("{path}{suffix}");
            client.get_json(&wire).await.unwrap();
            let requests = endpoint.requests();
            let request = requests.last().unwrap();
            assert_eq!(request.target, format!("/storage{wire}"));

            let mut settings = SigningSettings::default();
            if path.starts_with("/iceberg/") {
                assert_request_signed_for(&client, request, &request.target, settings);
            } else {
                settings.percent_encoding_mode = PercentEncodingMode::Single;
                settings.uri_path_normalization_mode = UriPathNormalizationMode::Disabled;
                let expected =
                    format!("/storage{path}key/a%252Fb%20%2B%25%20%E7%94%B2?prefix=a%2Fb%20c");
                assert_request_signed_for(&client, request, &expected, settings);
            }
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_path_discovery_signs_strict_segments_before_the_only_write() {
        let endpoint = FakeS3::start(|request| match request.target.as_str() {
            "/storage/rustfs/admin/v5/apiCapabilities" => Answer::ok(
                r#"{"name":"apiCapabilities","apiVersion":"v5","methods":["DisableKmsKey"],"features":["STRICT_PATH_SEGMENTS"]}"#,
            ),
            _ => Answer::ok("null"),
        });
        let client = client(
            &format!("{}/storage", endpoint.endpoint()),
            Some("test-session-token"),
        );
        let path = "/rustfs/admin/v5/kmsKeys/doc%2Fa%252Fb%20%2B%E7%94%B2:disable?x=a%2Fb";
        client
            .send_signed("POST", path, "application/json", &[], b"{}".to_vec())
            .await
            .unwrap();
        let requests = endpoint.requests();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].method, "GET");
        assert_eq!(
            requests[0].target,
            "/storage/rustfs/admin/v5/apiCapabilities"
        );
        assert!(requests[0].body.is_empty());
        assert_request_signed_for(
            &client,
            &requests[0],
            &requests[0].target,
            SigningSettings::default(),
        );
        assert_eq!(requests[1].method, "POST");
        assert_eq!(requests[1].target, format!("/storage{path}"));
        let mut settings = SigningSettings::default();
        settings.percent_encoding_mode = PercentEncodingMode::Single;
        settings.uri_path_normalization_mode = UriPathNormalizationMode::Disabled;
        assert_request_signed_for(
            &client,
            &requests[1],
            "/storage/rustfs/admin/v5/kmsKeys/doc%2Fa%252Fb%20%2B%E7%94%B2%3Adisable?x=a%2Fb",
            settings,
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_path_discovery_failure_stops_before_writes() {
        const VALID: &str = r#"{"name":"apiCapabilities","apiVersion":"v5","methods":[]}"#;
        let mut dispatched = Vec::new();
        for (status, body) in [
            (503, "UNEXPECTED DETAIL"),
            (202, VALID),
            (206, VALID),
            (200, "null"),
            (
                200,
                r#"{"name":"apiCapabilities","apiVersion":"v4","methods":[]}"#,
            ),
            (
                200,
                r#"{"name":"apiCapabilities","apiVersion":"v5","methods":[""]}"#,
            ),
            (
                200,
                r#"{"name":"apiCapabilities","apiVersion":"v5","methods":["M","M"]}"#,
            ),
            (
                200,
                r#"{"name":"apiCapabilities","apiVersion":"v5","methods":[" DisableKmsKey"]}"#,
            ),
            (
                200,
                r#"{"name":"apiCapabilities","apiVersion":"v5","methods":[],"features":null}"#,
            ),
            (
                200,
                r#"{"name":"apiCapabilities","apiVersion":"v5","methods":[],"features":[42]}"#,
            ),
            (
                200,
                r#"{"name":"apiCapabilities","apiVersion":"v5","methods":[],"features":[" "]}"#,
            ),
            (
                200,
                r#"{"name":"apiCapabilities","apiVersion":"v5","methods":[],"features":["A","A"]}"#,
            ),
            (
                200,
                r#"{"name":"apiCapabilities","apiVersion":"v5","methods":[],"features":["STRICT_PATH_SEGMENTS "]}"#,
            ),
        ] {
            let endpoint = FakeS3::start(move |_| Answer::chunked(status, body));
            let client = client(endpoint.endpoint(), None);
            let result = client
                .send_signed(
                    "POST",
                    "/rustfs/admin/v5/kmsKeys/x%2fy:disable",
                    "application/json",
                    &[],
                    b"{}".to_vec(),
                )
                .await;
            if endpoint.requests().len() != 1 {
                dispatched.push((status, body));
                continue;
            }
            let error = result.unwrap_err();
            assert!(!format!("{error:#}").contains("UNEXPECTED DETAIL"));
            assert!(!error.to_string().contains("outcome is unknown"));
            let requests = endpoint.requests();
            assert_eq!(requests.len(), 1);
            assert_eq!(requests[0].method, "GET");
            assert_eq!(requests[0].target, "/rustfs/admin/v5/apiCapabilities");
        }
        assert!(
            dispatched.is_empty(),
            "sent requests after invalid discovery: {dispatched:?}"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_path_discovery_ignores_an_encoded_proxy_prefix() {
        let endpoint = FakeS3::start(|_| Answer::ok("null"));
        let client = client(&format!("{}/proxy%2Fprefix", endpoint.endpoint()), None);
        client.get_json("/rustfs/admin/v5/cluster").await.unwrap();
        let requests = endpoint.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(
            requests[0].target,
            "/proxy%2Fprefix/rustfs/admin/v5/cluster"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_path_discovery_ignores_query_and_literal_escape() {
        let endpoint = FakeS3::start(|_| Answer::ok("null"));
        let client = client(endpoint.endpoint(), None);
        client
            .get_json("/rustfs/admin/v5/kmsKeys/x%252Fy?prefix=a%2Fb")
            .await
            .unwrap();
        assert_eq!(endpoint.requests().len(), 1);
    }

    fn assert_request_signed_for(
        client: &AdminClient,
        request: &crate::s3_client::fake_s3::RecordedRequest,
        target: &str,
        settings: SigningSettings,
    ) {
        use aws_smithy_types::date_time::{DateTime, Format};

        let date = request.header("x-amz-date").expect("the signing timestamp");
        let timestamp = format!(
            "{}-{}-{}T{}:{}:{}Z",
            &date[..4],
            &date[4..6],
            &date[6..8],
            &date[9..11],
            &date[11..13],
            &date[13..15]
        );
        let time = DateTime::from_str(&timestamp, Format::DateTime)
            .unwrap()
            .try_into()
            .unwrap();
        let params = v4::SigningParams::builder()
            .identity(&client.identity)
            .region(&client.region)
            .name("s3")
            .time(time)
            .settings(settings)
            .build()
            .unwrap();
        let headers = ["host", X_AMZ_CONTENT_SHA256, X_AMZ_SECURITY_TOKEN]
            .map(|name| (name, request.header(name).expect("a signed header")));
        let received = SignableRequest::new(
            &request.method,
            target,
            headers.into_iter(),
            SignableBody::Bytes(&request.body),
        )
        .unwrap();
        let expected = sign(received, &params.into()).unwrap();
        let (expected, _) = expected.into_parts();
        assert_eq!(
            request.header("authorization"),
            expected
                .headers()
                .find_map(|(name, value)| (name == "authorization").then_some(value))
        );
    }

    #[test]
    fn test_plain_http_ignores_a_missing_ca_bundle() {
        let test_binary = std::env::current_exe().unwrap();
        let output = std::process::Command::new(&test_binary)
            .env("SSL_CERT_FILE", test_binary.join("absent-ca.pem"))
            .env_remove("SSL_CERT_DIR")
            .args([
                "--exact",
                "admin_client::tests::test_request_sends_and_signs_the_endpoint_path_prefix",
            ])
            .output()
            .expect(
                "run the HTTP request in a separate process with its own trust-store environment",
            );
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && stdout.contains("1 passed"),
            "{stdout}\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[tokio::test]
    async fn test_transport_deadline_covers_reading_the_body() {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let client = client(&endpoint, None);
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let mut stream = BufReader::new(stream);
            let mut line = String::new();
            loop {
                line.clear();
                assert_ne!(stream.read_line(&mut line).await.unwrap(), 0);
                if line == "\r\n" {
                    break;
                }
            }
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\n")
                .await
                .unwrap();
            // The body is still being produced while the caller's deadline elapses.
            let _ = stream.read_line(&mut line).await;
        });
        let request = http::Request::get(format!("{endpoint}/rustfs/admin/v5/cluster"))
            .body(SdkBody::empty())
            .unwrap()
            .try_into()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(1);
        let result = timeout_at(deadline + Duration::from_secs(2), async {
            let (_, body) = client.send(request, deadline).await?;
            AdminClient::read_body(body, deadline).await
        })
        .await;
        server.abort();
        let error = result
            .expect("the transport enforced its own deadline")
            .unwrap_err();
        assert_eq!(error.to_string(), "Timed out reading the admin answer body");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_put_signs_and_sends_the_json_body() {
        let endpoint = FakeS3::start(|_| OK);
        let client = client(endpoint.endpoint(), None);

        let body = serde_json::json!({ "quota": 1024, "quotatype": "hard" });
        let value = client
            .put_json("/rustfs/admin/v5/buckets/bucket-a", &body)
            .await
            .expect("the empty answer is null");

        assert!(value.is_null());
        let requests = endpoint.requests();
        assert_eq!(requests.len(), 1);
        let request = &requests[0];
        assert_eq!(request.method, "PUT");
        assert_eq!(request.target, "/rustfs/admin/v5/buckets/bucket-a");
        assert_eq!(request.body_text(), body.to_string());
        // The signed digest is the digest of the body that was sent.
        assert_eq!(
            request.header("x-amz-content-sha256"),
            Some(sha256_hex(body.to_string().as_bytes()).as_str())
        );
        assert_eq!(request.header("content-type"), Some("application/json"));
        assert_eq!(request.header("accept"), Some("application/json"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_post_json_sends_the_compatibility_request() {
        let endpoint = FakeS3::start(|_| Answer::ok(r#"{"ok":true}"#));
        let client = client(endpoint.endpoint(), None);
        let body = serde_json::json!({ "example": 1 });

        let value = client
            .post_json("/rustfs/admin/v5/example", &body)
            .await
            .expect("the POST answer parses");

        assert_eq!(value, serde_json::json!({ "ok": true }));
        let requests = endpoint.requests();
        assert_eq!(requests[0].method, "POST");
        assert_eq!(requests[0].target, "/rustfs/admin/v5/example");
        assert_eq!(requests[0].body_text(), body.to_string());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_delete_with_body_sends_and_signs_the_body() {
        let endpoint = FakeS3::start(|_| Answer::ok(r#"{"success":true}"#));
        let client = client(endpoint.endpoint(), None);
        let body = serde_json::json!({ "key_id": "key-a", "force_immediate": true, "confirm_key_id": "key-a" });

        let value = client
            .delete_json_with_body("/rustfs/admin/v5/kms/keys/delete", &body)
            .await
            .expect("the DELETE answer parses");

        assert_eq!(value["success"], true);
        let requests = endpoint.requests();
        assert_eq!(requests.len(), 1);
        let request = &requests[0];
        assert_eq!(request.method, "DELETE");
        assert_eq!(request.target, "/rustfs/admin/v5/kms/keys/delete");
        assert_eq!(request.body_text(), body.to_string());
        // The signature covers the body that was sent.
        assert_eq!(
            request.header("x-amz-content-sha256"),
            Some(sha256_hex(body.to_string().as_bytes()).as_str())
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_put_bytes_sends_raw_bytes_and_parses_the_answer() {
        let endpoint = FakeS3::start(|_| Answer::ok(r#"{"added":{"policies":["p1"]}}"#));
        let client = client(endpoint.endpoint(), None);
        let archive: Vec<u8> = [b'P', b'K', 5, 6].into_iter().collect();

        let value = client
            .put_archive("/rustfs/admin/v5/import-iam", archive.clone())
            .await
            .expect("the import report parses");

        assert_eq!(value["added"]["policies"][0], "p1");
        let request = &endpoint.requests()[0];
        assert_eq!(request.method, "PUT");
        assert_eq!(request.target, "/rustfs/admin/v5/import-iam");
        assert_eq!(request.body, archive);
        assert_eq!(request.header("content-type"), Some("application/zip"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_get_text_reads_the_plain_text_config_answer() {
        // The config routes answer text/plain directive lines.
        let endpoint = FakeS3::start(|_| {
            Answer::with_headers(
                200,
                "notify_webhook:primary endpoint=\"http://events.local/rustfs\" enable=off",
                [("Content-Type", "text/plain; charset=utf-8")],
            )
        });
        let client = client(endpoint.endpoint(), None);

        let text = client
            .get_text("/rustfs/admin/v5/get-config-kv?key=notify_webhook%3Aprimary")
            .await
            .expect("the text answer decodes");

        assert_eq!(
            text,
            "notify_webhook:primary endpoint=\"http://events.local/rustfs\" enable=off"
        );
        let request = &endpoint.requests()[0];
        assert_eq!(request.method, "GET");
        assert_eq!(
            request.target,
            "/rustfs/admin/v5/get-config-kv?key=notify_webhook%3Aprimary"
        );
        assert_eq!(request.query("key"), Some("notify_webhook:primary"));
        assert!(request.body.is_empty());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_get_text_refuses_an_answer_that_is_not_utf_8() {
        let endpoint = FakeS3::start(|_| Answer::binary(vec![0xff, 0xfe, b'a']));
        let client = client(endpoint.endpoint(), None);

        let error = client
            .get_text("/rustfs/admin/v5/config")
            .await
            .expect_err("bytes no text decodes are an error")
            .to_string();

        assert!(error.contains("not valid UTF-8"), "{error}");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_put_text_signs_and_sends_the_directive_body() {
        let endpoint = FakeS3::start(|_| OK);
        let client = client(endpoint.endpoint(), None);
        let directives = "notify_webhook:primary endpoint=\"http://events.local/rustfs\" enable=on";

        let value = client
            .put_text("/rustfs/admin/v5/set-config-kv", directives)
            .await
            .expect("the empty answer is null");

        assert!(value.is_null());
        let request = &endpoint.requests()[0];
        assert_eq!(request.method, "PUT");
        assert_eq!(request.target, "/rustfs/admin/v5/set-config-kv");
        assert_eq!(request.body_text(), directives);
        // The signed digest is the digest of the text body that was sent.
        assert_eq!(
            request.header("x-amz-content-sha256"),
            Some(sha256_hex(directives.as_bytes()).as_str())
        );
        assert_eq!(
            request.header("content-type"),
            Some("text/plain; charset=utf-8")
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_delete_with_text_body_sends_the_directive_body() {
        let endpoint = FakeS3::start(|_| OK);
        let client = client(endpoint.endpoint(), None);

        let value = client
            .delete_with_text_body("/rustfs/admin/v5/del-config-kv", "notify_webhook endpoint")
            .await
            .expect("the empty answer is null");

        assert!(value.is_null());
        let request = &endpoint.requests()[0];
        assert_eq!(request.method, "DELETE");
        assert_eq!(request.target, "/rustfs/admin/v5/del-config-kv");
        assert_eq!(request.body_text(), "notify_webhook endpoint");
        assert_eq!(
            request.header("content-type"),
            Some("text/plain; charset=utf-8")
        );
    }

    #[test]
    fn test_uuid_strings_the_admin_routes_accept() {
        for value in [
            "7b2e1c5a-9f3d-4a8b-b6c1-2e9f0a7d8e4c",
            "00000000-0000-0000-0000-000000000001",
            "7B2E1C5A-9F3D-4A8B-B6C1-2E9F0A7D8E4C",
        ] {
            assert!(is_uuid_string(value), "{value}");
        }
        for value in [
            "",
            "not-a-uuid",
            "7b2e1c5a9f3d4a8bb6c12e9f0a7d8e4c",
            "7b2e1c5a-9f3d-4a8b-b6c1",
            "7b2e1c5a-9f3d-4a8b-b6c1-2e9f0a7d8e4c0",
            "7b2e1c5a_9f3d-4a8b-b6c1-2e9f0a7d8e4c",
            "00000000-0000-0000-0000-000000000000",
        ] {
            assert!(!is_uuid_string(value), "{value}");
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_chunked_answer_is_decoded() {
        // Several chunks, cut where a multibyte character is split too.
        let endpoint = FakeS3::start(|_| {
            Answer::chunked(200, r#"{"buckets": {"文": {"size": 12}}, "ok": true}"#)
        });
        let client = client(endpoint.endpoint(), None);

        let value = client
            .get_json("/rustfs/admin/v5/datausageinfo")
            .await
            .expect("the chunked answer parses");

        assert_eq!(value["buckets"]["文"]["size"], 12);
        assert_eq!(value["ok"], true);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_failed_answer_reports_status_without_echoing_the_body() {
        let long_message = "Access Denied. ".repeat(60);
        let endpoint = FakeS3::start(move |_| {
            Answer::with_headers(
                403,
                format!(r#"{{"code":403,"message":"{long_message}"}}"#),
                [("Content-Type", "application/json")],
            )
        });
        let client = client(endpoint.endpoint(), None);

        let error = client
            .get_json("/rustfs/admin/v5/cluster")
            .await
            .expect_err("a failed answer is an error")
            .to_string();

        assert_eq!(error, "The admin API answered 403 Forbidden");
        assert!(!error.contains("Access Denied."));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_redirect_does_not_echo_untrusted_locations() {
        let endpoint = FakeS3::start(|_| {
            Answer::with_headers(
                307,
                "",
                [(
                    "Location",
                    "https://rustfs.internal:9000/rustfs/admin/v5/cluster",
                )],
            )
        });
        let client = client(endpoint.endpoint(), None);

        let error = client
            .get_json("/rustfs/admin/v5/cluster")
            .await
            .expect_err("a redirect is not an admin answer")
            .to_string();

        assert!(error.contains("307"), "{error}");
        assert!(
            !error.contains("rustfs.internal") && error.contains("Redirect refused"),
            "{error}"
        );
        assert!(error.contains("--admin-endpoint-url"), "{error}");
        assert_eq!(endpoint.requests().len(), 1);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_non_json_answer_names_status_and_content_type() {
        let endpoint = FakeS3::start(|_| {
            Answer::with_headers(200, "<html>console</html>", [("Content-Type", "text/html")])
        });
        let client = client(endpoint.endpoint(), None);

        let error = client
            .get_json("/rustfs/admin/v5/cluster")
            .await
            .expect_err("HTML is not an admin answer")
            .to_string();

        assert!(
            error.contains("not valid JSON (status 200 OK, content type text/html)"),
            "{error}"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_session_token_is_signed_and_sent() {
        let endpoint = FakeS3::start(|_| Answer::ok("null"));
        let client = client(endpoint.endpoint(), Some("the-session-token"));

        client
            .get_json("/rustfs/admin/v5/cluster")
            .await
            .expect("the admin answer parses");

        let requests = endpoint.requests();
        let request = &requests[0];
        assert_eq!(
            request.header("x-amz-security-token"),
            Some("the-session-token")
        );
        assert!(
            signed_header_names(request)
                .iter()
                .any(|header| header == "x-amz-security-token"),
            "the token header takes part in the signature"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_unreachable_endpoint_is_named() {
        // A port nothing listens on: the connect attempt is refused at once.
        let client = client("http://127.0.0.1:9", None);

        let error = client
            .get_json("/rustfs/admin/v5/cluster")
            .await
            .expect_err("nothing answers on the discard port")
            .to_string();

        assert!(
            error.contains("The admin endpoint could not be reached"),
            "{error}"
        );
    }

    #[test]
    fn test_new_needs_an_http_endpoint() {
        let missing = Config {
            access_key_id: Some("key".to_string()),
            secret_access_key: Some("secret".to_string()),
            ..Config::default()
        };
        let error = AdminClient::new(&missing)
            .expect_err("the admin tools need the management listener")
            .to_string();
        assert!(error.contains("--admin-endpoint-url"), "{error}");

        let other_scheme = Config {
            admin_endpoint_url: Some("ftp://127.0.0.1:9000".to_string()),
            ..missing.clone()
        };
        let error = AdminClient::new(&other_scheme)
            .expect_err("only HTTP and HTTPS are spoken")
            .to_string();
        assert!(error.contains("http:// or https://"), "{error}");

        for endpoint in [
            "https://rustfs.example.com/storage?region=local",
            "https://rustfs.example.com/storage#fragment",
            "https://user@rustfs.example.com",
        ] {
            let config = Config {
                admin_endpoint_url: Some(endpoint.to_string()),
                ..missing.clone()
            };
            let error = AdminClient::new(&config).expect_err("ambiguous endpoint must be rejected");
            assert!(
                error
                    .to_string()
                    .contains("The admin endpoint URL cannot contain"),
                "{error}"
            );
        }

        let remote_http = Config {
            admin_endpoint_url: Some("http://storage.example.com:9000".to_string()),
            ..missing.clone()
        };
        let error =
            AdminClient::new(&remote_http).expect_err("remote administrative traffic must use TLS");
        assert!(
            error
                .to_string()
                .contains("requires HTTPS or a loopback IP"),
            "{error}"
        );

        // Both HTTP and HTTPS endpoints build a client, IPv6 literals too.
        for endpoint in [
            "http://127.0.0.1:9000",
            "https://rustfs.example.com",
            "http://[::1]:9000",
            "https://[::1]:9000/",
        ] {
            let config = Config {
                admin_endpoint_url: Some(endpoint.to_string()),
                ..missing.clone()
            };
            let client = AdminClient::new(&config)
                .unwrap_or_else(|error| panic!("{endpoint} builds a client: {error:#}"));
            assert_eq!(
                client.host.to_str().unwrap(),
                endpoint.trim_end_matches('/').rsplit("://").next().unwrap()
            );
            assert!(
                client.base_url.starts_with(endpoint.trim_end_matches('/')),
                "{}",
                client.base_url
            );
        }
    }

    #[test]
    fn test_bucket_names_the_admin_routes_accept() {
        // What the storage answers to CreateBucket, probed on RustFS.
        for bucket in ["abc", "a.b", "my-bucket-1", "prod.data-2024"] {
            assert!(is_valid_bucket_name(bucket), "{bucket}");
        }
        let too_long = "a".repeat(64);
        for bucket in [
            "",
            "ab",
            too_long.as_str(),
            "A.b",
            "a_b",
            "-ab",
            "ab-",
            "a..b",
            "a.-b",
            "a-.b",
            "a/b",
            "a b",
            "../info",
            "a?b",
        ] {
            assert!(!is_valid_bucket_name(bucket), "{bucket}");
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_read_capped_refuses_an_oversized_body() {
        let body = read_capped(SdkBody::from(vec![7; 64]), 64)
            .await
            .expect("a body at the cap is read");
        assert_eq!(body.len(), 64);

        let error = read_capped(SdkBody::from(vec![7; 65]), 64)
            .await
            .expect_err("a body over the cap is refused")
            .to_string();
        assert_eq!(error, "The admin answer exceeds 64 bytes");
    }

    #[tokio::test]
    async fn test_read_capped_enforces_the_limit_without_a_declared_length() {
        let endpoint = FakeS3::start(|_| Answer::chunked(200, "1234567890"));
        let client = client(endpoint.endpoint(), None);
        let request = http::Request::get(endpoint.endpoint())
            .body(SdkBody::empty())
            .unwrap()
            .try_into()
            .unwrap();
        let response = client.connector.call(request).await.unwrap();
        let body = response.try_into_http1x().unwrap().into_body();
        assert_eq!(body.content_length(), None);
        let error = read_capped(body, 8).await.unwrap_err();
        assert_eq!(error.to_string(), "The admin answer exceeds 8 bytes");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_put_json_with_headers_signs_extra_headers() {
        let endpoint = FakeS3::start(|_| Answer::ok(r#"{"version":1,"rules":[]}"#));
        let client = client(endpoint.endpoint(), None);

        let body = serde_json::json!({"version": 1, "rules": []});
        let revision = "\"11111111-1111-1111-1111-111111111111\"";
        let value = client
            .put_json_with_headers(
                "/rustfs/admin/v5/buckets/cache/lifecycle/hourly",
                &body,
                &[("if-match", revision)],
            )
            .await
            .expect("conditional PUT succeeds");

        assert_eq!(value["version"], 1);
        let requests = endpoint.requests();
        assert_eq!(requests.len(), 1);
        let request = &requests[0];
        assert_eq!(request.method, "PUT");
        assert_eq!(
            request.target,
            "/rustfs/admin/v5/buckets/cache/lifecycle/hourly"
        );
        assert_eq!(request.header("if-match"), Some(revision));
        let signed = signed_header_names(request);
        assert!(
            signed.iter().any(|h| h == "if-match"),
            "if-match must be signed: {signed:?}"
        );
        assert!(
            signed.iter().any(|h| h == "x-amz-content-sha256"),
            "x-amz-content-sha256 must be signed: {signed:?}"
        );
    }

    #[test]
    fn test_is_lowercase_sha256_accepts_canonical_digests_only() {
        assert!(is_lowercase_sha256(&"0".repeat(64)));
        assert!(is_lowercase_sha256(&"ab".repeat(32)));
        assert!(is_lowercase_sha256(
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
        ));
        for invalid in [
            "",
            "abc",
            &"0".repeat(63),
            &"0".repeat(65),
            &"AB".repeat(32),
            &format!("{}g", "0".repeat(63)),
            "../info",
            &format!("{}/{}", "a".repeat(31), "b".repeat(32)),
        ] {
            assert!(!is_lowercase_sha256(invalid), "{invalid}");
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_client_rejects_dot_segments_and_fragments() {
        let endpoint = FakeS3::start(|_| Answer::ok("{}"));
        let client = client(endpoint.endpoint(), None);

        for bad_path in [
            "/rustfs/admin/v5/heal/prod-data/..",
            "/rustfs/admin/v5/target/../info",
            "/rustfs/admin/v5/kms/keys/.",
            "/rustfs/admin/v5/cluster#fragment",
        ] {
            let err = client
                .get_json(bad_path)
                .await
                .expect_err("traversal or fragment path must be rejected")
                .to_string();
            assert!(
                err.contains("dot segments") || err.contains("fragment"),
                "{bad_path}: {err}"
            );
        }
        assert!(
            endpoint.requests().is_empty(),
            "rejected paths must never leave the process"
        );
    }

    #[test]
    fn test_admin_client_accepts_uppercase_schemes() {
        let base = Config {
            access_key_id: Some("key".to_string()),
            secret_access_key: Some("secret".to_string()),
            ..Config::default()
        };
        for endpoint in ["HTTPS://rustfs.example.com", "HTTP://127.0.0.1:9000"] {
            let config = Config {
                admin_endpoint_url: Some(endpoint.to_string()),
                ..base.clone()
            };
            assert!(AdminClient::new(&config).is_ok(), "{endpoint}");
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_open_archive_stream_enforces_max_bytes_and_zip_magic() {
        let html_endpoint = FakeS3::start(|_| Answer::ok("<html>not a zip</html>"));
        let client = client(html_endpoint.endpoint(), None);
        let stream = client
            .open_archive_stream("/rustfs/admin/v5/export-iam", None, None, 1024)
            .await
            .unwrap();
        let mut sink = Vec::new();
        let err = stream
            .write_to(&mut sink, true)
            .await
            .expect_err("non-ZIP body must be refused")
            .to_string();
        assert!(err.contains("not a valid ZIP archive"), "{err}");

        let large_endpoint = FakeS3::start(|_| {
            let mut body = vec![0u8; 32];
            body[..4].copy_from_slice(b"PK\x03\x04");
            Answer::binary(body)
        });
        let client = super::tests::client(large_endpoint.endpoint(), None);
        let err = client
            .open_archive_stream("/rustfs/admin/v5/export-iam", None, None, 16)
            .await
            .err()
            .expect("oversized archive must be refused")
            .to_string();
        assert!(err.contains("exceeds 16 bytes"), "{err}");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_get_lines_bounded_keeps_the_trailing_line_and_names_the_stop() {
        // A body that ends without its final newline still carries that
        // line; the record cap and the byte cap are named for what they are.
        let endpoint = FakeS3::start(|req| match req.target.as_str() {
            "/lines/trailing" => Answer::ok("first\nsecond"),
            "/lines/cap" => Answer::ok("one\ntwo\nthree\nfour\n"),
            "/lines/bytes" => Answer::ok("aaaaaaaaaa\nbbbbbbbbbb\ncccccccccc\n"),
            _ => Answer::with_headers(404, "unexpected route", []),
        });
        let client = client(endpoint.endpoint(), None);

        let collected = client
            .get_lines_bounded("/lines/trailing", Duration::from_secs(5), 10, 64 * 1024)
            .await
            .unwrap();
        assert_eq!(collected.lines, ["first", "second"]);
        assert!(collected.stop_reason.is_none());
        assert_eq!(collected.truncation(), "no (the server ended the stream)");

        let collected = client
            .get_lines_bounded("/lines/cap", Duration::from_secs(5), 3, 64 * 1024)
            .await
            .unwrap();
        assert_eq!(collected.lines, ["one", "two", "three"]);
        assert_eq!(
            collected.stop_reason,
            Some("the record cap stopped the collection")
        );

        let collected = client
            .get_lines_bounded("/lines/bytes", Duration::from_secs(5), 100, 15)
            .await
            .unwrap();
        assert!(collected.lines.len() < 3, "{:?}", collected.lines);
        assert_eq!(
            collected.stop_reason,
            Some("the byte cap stopped the collection")
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_get_lines_bounded_names_a_zero_record_deadline_stop() {
        // A stalling stream hits the local deadline with nothing in hand;
        // that timeout is reported as such and never rendered as a clean
        // end of the stream.
        // The fake holds the answer back for longer than the read window:
        // the deadline fires with nothing in hand, which is the stall this
        // reason exists to name.
        let endpoint = FakeS3::start(|req| match req.target.as_str() {
            "/lines/stalled" => {
                std::thread::sleep(Duration::from_secs(2));
                Answer::with_headers(200, "", [("Content-Type", "application/x-ndjson")])
            }
            _ => Answer::with_headers(404, "unexpected route", []),
        });
        let stalled_client = client(endpoint.endpoint(), None);

        let collected = stalled_client
            .get_lines_bounded("/lines/stalled", Duration::from_millis(300), 10, 64 * 1024)
            .await
            .unwrap();
        assert!(collected.lines.is_empty(), "{:?}", collected.lines);
        assert_eq!(
            collected.stop_reason,
            Some("the collection deadline stopped it before any record arrived")
        );
        assert_eq!(
            collected.truncation(),
            "yes (the collection deadline stopped it before any record arrived)"
        );

        // Against a body that ends by itself, the same empty result is a
        // clean end of stream — the distinction the reason exists for.
        let clean = FakeS3::start(|_| Answer::ok(""));
        let clean_client = client(clean.endpoint(), None);
        let collected = clean_client
            .get_lines_bounded("/lines/empty", Duration::from_secs(5), 10, 64 * 1024)
            .await
            .unwrap();
        assert!(collected.lines.is_empty());
        assert!(collected.stop_reason.is_none());
        assert_eq!(collected.truncation(), "no (the server ended the stream)");
    }
}
