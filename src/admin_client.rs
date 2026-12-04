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

//! The admin API client: SigV4-signed JSON requests to the same listener
//! that serves S3 (`/rustfs/admin/...`, the plain-JSON prefix; the
//! `/minio/admin` compatibility alias encrypts payloads and is not used).
//!
//! The admin routes answer admin-IAM-authorized JSON after the signature
//! check, so the caller needs admin-grade credentials — which is why the
//! admin tools behind this client are gated by `--enable-admin`.
//!
//! The transport is a minimal HTTP/1.1 writer over a plain TCP connection:
//! the admin surface is a RustFS-only capability, and the tool set asks
//! for a plain-HTTP endpoint explicitly.

use anyhow::{Context, Result};
use aws_credential_types::Credentials;
use aws_sigv4::http_request::{
    SignableBody, SignableRequest, SignatureLocation, SigningSettings, sign,
};
use aws_sigv4::sign::v4;
use serde_json::Value;
use std::time::{Duration, SystemTime};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tracing::{debug, info};

use crate::config::Config;

/// How long the admin calls wait for their answer.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// The biggest admin answer this client reads.
const MAX_BODY: usize = 8 * 1024 * 1024;

/// A SigV4-signed JSON client for the RustFS admin API.
#[derive(Debug, Clone)]
pub struct AdminClient {
    host_header: String,
    address: (String, u16),
    credentials: Credentials,
    region: String,
}

impl AdminClient {
    /// Build the client from validated configuration.
    pub fn new(config: &Config) -> Result<Self> {
        info!("Initializing the admin API client");

        let base_url = config
            .endpoint_url
            .clone()
            .context("The admin API tools need --endpoint-url: they talk to the same listener that serves S3")?
            .trim_end_matches('/')
            .to_string();
        if !base_url.starts_with("http://") {
            anyhow::bail!(
                "The admin API tools need a plain-HTTP endpoint (--endpoint-url http://...); \
                 the transport does not speak TLS yet"
            );
        }
        let authority = base_url.trim_start_matches("http://");
        let (host, port) = match authority.rsplit_once(':') {
            Some((host, port)) => (
                host.to_string(),
                port.parse::<u16>()
                    .context("The endpoint URL has an invalid port")?,
            ),
            None => (authority.to_string(), 80),
        };

        Ok(Self {
            host_header: authority.to_string(),
            address: (host, port),
            credentials: Credentials::new(
                config.access_key_id(),
                config.secret_access_key(),
                config.normalized_session_token().map(str::to_string),
                None,
                "rustfs-mcp-admin",
            ),
            region: config.region.clone(),
        })
    }

    /// Issue one signed admin request and parse the JSON answer.
    ///
    /// `path_and_query` is the already-encoded path with optional query,
    /// e.g. `/rustfs/admin/v3/info`.
    async fn request(&self, method: &str, path_and_query: &str, payload: &[u8]) -> Result<Value> {
        debug!("Admin request: {} {}", method, path_and_query);

        let payload_sha256 = {
            use sha2::Digest;
            let digest = sha2::Sha256::digest(payload);
            digest
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        };

        // The signature covers the host, the payload digest, and whatever
        // the signer adds (x-amz-date and the authorization itself).
        let headers = [
            ("host", self.host_header.as_str()),
            ("x-amz-content-sha256", payload_sha256.as_str()),
        ];
        let signable = SignableRequest::new(
            method,
            path_and_query,
            headers.into_iter(),
            SignableBody::Bytes(payload),
        )
        .context("Failed to prepare the admin request for signing")?;

        let identity = self.credentials.clone().into();
        let mut settings = SigningSettings::default();
        settings.signature_location = SignatureLocation::Headers;
        let params = v4::SigningParams::builder()
            .identity(&identity)
            .region(&self.region)
            .name("s3")
            .time(SystemTime::now())
            .settings(settings)
            .build()
            .context("Failed to prepare the admin signing parameters")?;
        let signed = sign(signable, &params.into()).context("Failed to sign the admin request")?;

        let mut request = format!(
            "{method} {path_and_query} HTTP/1.1\r\nhost: {}\r\nx-amz-content-sha256: {payload_sha256}\r\n",
            self.host_header
        );
        let (instructions, _signature) = signed.into_parts();
        for (name, value) in instructions.headers() {
            request.push_str(&format!("{name}: {value}\r\n"));
        }
        request.push_str("accept: application/json\r\ncontent-type: application/json\r\n");
        request.push_str(&format!("content-length: {}\r\n\r\n", payload.len()));

        let connect = tokio::time::timeout(REQUEST_TIMEOUT, TcpStream::connect(&self.address));
        let mut stream = connect
            .await
            .context("Timed out connecting to the admin endpoint")?
            .context("Failed to connect to the admin endpoint")?;
        let write = stream.write_all(request.as_bytes());
        tokio::time::timeout(REQUEST_TIMEOUT, write)
            .await
            .context("Timed out writing the admin request")?
            .context("Failed to write the admin request")?;
        // The body bytes follow the headers: the Content-Length the request
        // names is a promise the server waits on.
        let write = stream.write_all(payload);
        tokio::time::timeout(REQUEST_TIMEOUT, write)
            .await
            .context("Timed out writing the admin request body")?
            .context("Failed to write the admin request body")?;

        let mut buffer = Vec::new();
        loop {
            let mut chunk = [0u8; 8192];
            let read = tokio::time::timeout(REQUEST_TIMEOUT, stream.read(&mut chunk))
                .await
                .context("Timed out reading the admin answer")?
                .context("Failed to read the admin answer")?;
            if read == 0 {
                break;
            }
            buffer.extend_from_slice(&chunk[..read]);
            if buffer.len() > MAX_BODY {
                anyhow::bail!("The admin answer exceeds {} bytes", MAX_BODY);
            }
            // The answer is complete once the body reaches its
            // Content-Length (the backends answer no chunked encoding).
            // Several admin writes answer headers-only on the kept-alive
            // connection: without a Content-Length the headers are the
            // whole answer, so reading past them would hang until the
            // timeout.
            if let Some(header_end) = find_header_end(&buffer) {
                match content_length(&buffer[..header_end]) {
                    Some(length) => {
                        if buffer.len() >= header_end + length {
                            break;
                        }
                    }
                    None => break,
                }
            }
        }

        let (status_line, body_offset) = split_answer(&buffer)?;
        let body = &buffer[body_offset..];
        let status = status_line
            .split_whitespace()
            .nth(1)
            .and_then(|code| code.parse::<u16>().ok())
            .unwrap_or(0);
        if !(200..300).contains(&status) {
            let excerpt: String = String::from_utf8_lossy(body).chars().take(400).collect();
            anyhow::bail!(
                "The admin API answered {}: {}",
                status,
                if excerpt.is_empty() {
                    "(no body)".to_string()
                } else {
                    excerpt
                }
            );
        }

        // Several admin writes answer `200` with an empty body; a
        // successful call with nothing to say comes back as JSON null.
        if body.is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_slice(body).context("The admin answer is not valid JSON")
    }

    /// GET an admin path and parse the JSON answer.
    pub async fn get_json(&self, path_and_query: &str) -> Result<Value> {
        self.request("GET", path_and_query, b"").await
    }

    /// POST a JSON body to an admin path and parse the JSON answer.
    pub async fn post_json(&self, path: &str, body: &Value) -> Result<Value> {
        self.request("POST", path, body.to_string().as_bytes())
            .await
    }

    /// PUT a JSON body to an admin path and parse the JSON answer.
    pub async fn put_json(&self, path_and_query: &str, body: &Value) -> Result<Value> {
        self.request("PUT", path_and_query, body.to_string().as_bytes())
            .await
    }

    /// PUT to an admin path without a body and parse the JSON answer.
    pub async fn put_empty(&self, path_and_query: &str) -> Result<Value> {
        self.request("PUT", path_and_query, b"").await
    }

    /// DELETE an admin path and parse the JSON answer.
    pub async fn delete_json(&self, path_and_query: &str) -> Result<Value> {
        self.request("DELETE", path_and_query, b"").await
    }
}

/// Find the `\r\n\r\n` boundary between the answer's headers and body.
fn find_header_end(buffer: &[u8]) -> Option<usize> {
    buffer.windows(4).position(|window| window == b"\r\n\r\n")
}

/// Read the `content-length` header out of the raw header block.
fn content_length(headers: &[u8]) -> Option<usize> {
    let text = String::from_utf8_lossy(headers);
    for line in text.lines() {
        if let Some((name, value)) = line.split_once(':')
            && name.trim().eq_ignore_ascii_case("content-length")
        {
            return value.trim().parse().ok();
        }
    }
    None
}

/// Split the raw answer into its status line and the body offset.
fn split_answer(buffer: &[u8]) -> Result<(String, usize)> {
    let header_end = find_header_end(buffer).context("The admin answer has no header boundary")?;
    let status_line = String::from_utf8_lossy(&buffer[..header_end])
        .lines()
        .next()
        .unwrap_or_default()
        .to_string();
    Ok((status_line, header_end + 4))
}
