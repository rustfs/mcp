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

//! Temporary credentials through STS `AssumeRole` and
//! `AssumeRoleWithWebIdentity`.
//!
//! RustFS serves the STS query API as a form POST on the root of its S3
//! endpoint and answers the pinned AWS `AssumeRoleResponse` and
//! `AssumeRoleWithWebIdentityResponse` XML, so the AWS STS client talks to
//! it with `endpoint_url` pointed at the same endpoint the S3 client uses.
//! For `AssumeRole` the role identity is derived from the calling user;
//! the role ARN and session name travel for AWS compatibility but RustFS
//! ignores them. For `AssumeRoleWithWebIdentity` the web identity token is
//! the authentication and the identity it proves.

use anyhow::{Context, Result};
use aws_sdk_sts::config::timeout::TimeoutConfig;
use aws_sdk_sts::config::{BehaviorVersion, Credentials, Region};
use aws_smithy_http_client::Builder as SmithyHttpClientBuilder;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use tracing::{debug, info};

use crate::config::Config;

/// The window of durations the STS backends accept (RustFS clamps into it).
pub const MIN_DURATION_SECONDS: i32 = 900;
pub const MAX_DURATION_SECONDS: i32 = 43200;

/// The longest session policy a backend takes, in characters of the JSON
/// document: AWS STS caps its `Policy` parameter at 2048, and RustFS
/// answers a longer one with "policy too large".
pub const MAX_SESSION_POLICY_CHARS: usize = 2048;

/// The role ARN sent when the caller does not name one: the S3 default
/// shape. RustFS derives the role from the calling user and ignores it.
pub const DEFAULT_ROLE_ARN: &str = "arn:aws:iam::123456789012:role/rustfs-mcp";

/// The session name sent when the caller does not name one.
pub const DEFAULT_SESSION_NAME: &str = "rustfs-mcp";

/// The temporary credentials an STS `AssumeRole` minted.
#[derive(Clone, Serialize, Deserialize)]
pub struct StsCredentials {
    pub access_key_id: String,
    pub secret_access_key: String,
    pub session_token: String,
    /// ISO 8601 moment the credentials expire at.
    pub expiration: Option<String>,
}

/// The access key names the credentials; the secret and the token are
/// what makes them credentials, so a log line showing them shows nothing
/// that could be used.
impl std::fmt::Debug for StsCredentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StsCredentials")
            .field("access_key_id", &self.access_key_id)
            .field("secret_access_key", &"[redacted]")
            .field("session_token", &"[redacted]")
            .field("expiration", &self.expiration)
            .finish()
    }
}

/// Validate an inline session policy and render the JSON document the
/// request carries.
///
/// The check covers what every backend requires — a `Version`, a
/// `Statement`, and nothing else at the top level — because the backends
/// that refuse a broken policy often name no field ("invalid policy"), and
/// because RustFS *accepts* a policy without any statement: it mints
/// credentials that can do nothing. A single statement written as an
/// object is sent as a one-element array; AWS STS reads both spellings,
/// RustFS only the array.
pub fn session_policy_document(policy: &BTreeMap<String, Value>) -> Result<String> {
    let unknown: Vec<&str> = policy
        .keys()
        .map(String::as_str)
        .filter(|key| !matches!(*key, "Version" | "Id" | "ID" | "Statement"))
        .collect();
    if !unknown.is_empty() {
        anyhow::bail!(
            "Invalid policy: unknown top-level key '{}' (a session policy carries Version, \
             Statement, and optionally Id)",
            unknown.join("', '")
        );
    }

    let version = policy
        .get("Version")
        .and_then(Value::as_str)
        .filter(|version| !version.is_empty());
    if version.is_none() {
        anyhow::bail!("Invalid policy: 'Version' must be a non-empty string, e.g. \"2012-10-17\"");
    }

    let statements = match policy.get("Statement") {
        Some(Value::Array(statements)) if !statements.is_empty() => statements.clone(),
        Some(statement @ Value::Object(_)) => vec![statement.clone()],
        Some(Value::Array(_)) | None => anyhow::bail!(
            "Invalid policy: it carries no statement, which RustFS accepts by minting \
             credentials that can do nothing"
        ),
        Some(_) => {
            anyhow::bail!("Invalid policy: 'Statement' must be an object or an array of objects")
        }
    };
    if let Some(statement) = statements.iter().find(|statement| !statement.is_object()) {
        anyhow::bail!(
            "Invalid policy: every element of 'Statement' must be an object, not {statement}"
        );
    }

    let mut document = policy.clone();
    document.insert("Statement".to_string(), Value::Array(statements));
    let document =
        serde_json::to_string(&document).context("Failed to render the session policy")?;
    if document.chars().count() > MAX_SESSION_POLICY_CHARS {
        anyhow::bail!(
            "Invalid policy: it is {} characters long as sent, and the limit is \
             {MAX_SESSION_POLICY_CHARS}",
            document.chars().count()
        );
    }
    Ok(document)
}

/// The STS client, pointed at the endpoint the S3 client talks to when one
/// is configured. Without an endpoint the requests go to AWS STS; a
/// backend that serves the STS query API on its own endpoint, as RustFS
/// does, is addressed through it.
fn sts_client(config: &Config, with_credentials: bool) -> aws_sdk_sts::Client {
    let timeout_config = TimeoutConfig::builder()
        .connect_timeout(super::S3_CONNECT_TIMEOUT)
        .read_timeout(super::S3_READ_TIMEOUT)
        .build();

    let mut builder = aws_sdk_sts::Config::builder()
        .region(Region::new(config.region.clone()))
        .timeout_config(timeout_config)
        .behavior_version(BehaviorVersion::latest());

    if with_credentials
        && let (Some(access_key_id), Some(secret_access_key)) = (
            config.access_key_id.as_deref(),
            config.secret_access_key.as_deref(),
        )
    {
        builder = builder.credentials_provider(Credentials::new(
            access_key_id,
            secret_access_key,
            config.normalized_session_token().map(str::to_string),
            None,
            "rustfs-mcp-sts",
        ));
    }

    if super::is_plain_http_endpoint(config.endpoint_url.as_deref()) {
        builder = builder.http_client(SmithyHttpClientBuilder::new().build_http());
    }
    if let Some(endpoint) = &config.endpoint_url {
        builder = builder.endpoint_url(endpoint);
    }

    aws_sdk_sts::Client::from_conf(builder.build())
}

/// The credentials an STS answer carried, with the expiration the backend
/// reported. Shared by the `AssumeRole` and `AssumeRoleWithWebIdentity`
/// answers, whose credential shape is the same.
fn reported_credentials(credentials: &aws_sdk_sts::types::Credentials) -> StsCredentials {
    StsCredentials {
        access_key_id: credentials.access_key_id().to_string(),
        secret_access_key: credentials.secret_access_key().to_string(),
        session_token: credentials.session_token().to_string(),
        expiration: reported_expiration(credentials),
    }
}

/// Mint temporary credentials with STS `AssumeRole`.
///
/// `duration_seconds` is clamped locally into the window every backend
/// accepts; `policy` is an inline session policy document as
/// [`session_policy_document`] renders it, narrowing the credentials
/// below the caller's own permissions.
pub async fn assume_role(
    config: &Config,
    duration_seconds: i32,
    role_arn: &str,
    role_session_name: &str,
    policy: Option<&str>,
) -> Result<StsCredentials> {
    config.validate()?;
    anyhow::ensure!(
        super::https_or_loopback_endpoint_allowed(config.endpoint_url.as_deref()),
        "assume_role returns temporary credentials in the response body, so it requires an \
         HTTPS endpoint or a loopback address for local HTTP"
    );

    let duration_seconds = duration_seconds.clamp(MIN_DURATION_SECONDS, MAX_DURATION_SECONDS);
    info!(
        "Assuming an STS role for {} second(s) as '{}'",
        duration_seconds, role_session_name
    );

    let mut request = sts_client(config, true)
        .assume_role()
        .role_arn(role_arn)
        .role_session_name(role_session_name)
        .duration_seconds(duration_seconds);
    if let Some(policy) = policy {
        request = request.policy(policy);
    }

    debug!("Executing the STS AssumeRole request");
    let output = request.send().await.context("Failed to assume the role")?;

    let credentials = output
        .credentials()
        .context("The STS answer carried no credentials")?;

    let sts = reported_credentials(credentials);

    info!("Temporary credentials minted (valid for {duration_seconds}s)");
    Ok(sts)
}

/// Mint temporary credentials with STS `AssumeRoleWithWebIdentity`.
///
/// The web identity token (an OIDC JWT) is the authentication: it proves
/// the identity the credentials carry, and a backend verifies it against
/// its configured OIDC provider. `duration_seconds` is clamped locally
/// into the window every backend accepts; `policy` is an inline session
/// policy document as [`session_policy_document`] renders it, narrowing
/// the credentials below the identity's own permissions. The role ARN and
/// session name travel for the AWS shape; RustFS derives the identity from
/// the token and ignores them.
pub async fn assume_role_with_web_identity(
    config: &Config,
    web_identity_token: &str,
    duration_seconds: i32,
    role_arn: &str,
    role_session_name: &str,
    policy: Option<&str>,
) -> Result<StsCredentials> {
    // The token is a bearer credential that travels as the request body:
    // over plain HTTP to a non-loopback endpoint a network observer could
    // capture and replay it to mint credentials, so the transport has to
    // be HTTPS, or loopback HTTP for a local setup. The same rule the
    // SSE-C requests live by.
    anyhow::ensure!(
        super::https_or_loopback_endpoint_allowed(config.endpoint_url.as_deref()),
        "assume_role_with_web_identity sends the web identity token as the request body, \
         so it requires an HTTPS endpoint or a loopback address for local HTTP: over plain \
         HTTP to a non-loopback endpoint the token could be captured and replayed"
    );

    let duration_seconds = duration_seconds.clamp(MIN_DURATION_SECONDS, MAX_DURATION_SECONDS);
    info!(
        "Assuming a role with a web identity token for {} second(s) as '{}'",
        duration_seconds, role_session_name
    );

    let mut request = sts_client(config, false)
        .assume_role_with_web_identity()
        .web_identity_token(web_identity_token)
        .role_arn(role_arn)
        .role_session_name(role_session_name)
        .duration_seconds(duration_seconds);
    if let Some(policy) = policy {
        request = request.policy(policy);
    }

    debug!("Executing the STS AssumeRoleWithWebIdentity request");
    let output = request
        .send()
        .await
        .context("Failed to assume the role with the web identity token")?;

    let credentials = output
        .credentials()
        .context("The STS answer carried no credentials")?;

    let sts = reported_credentials(credentials);

    info!("Temporary credentials minted (valid for {duration_seconds}s)");
    Ok(sts)
}

/// The expiration the backend reported, as text. The SDK takes the
/// expiration for always present and fills in the epoch when the answer
/// carries none: that is "not reported", not a moment in 1970.
fn reported_expiration(credentials: &aws_sdk_sts::types::Credentials) -> Option<String> {
    let expiration = credentials.expiration();
    (expiration.secs() > 0 || expiration.subsec_nanos() > 0)
        .then(|| {
            expiration
                .fmt(aws_sdk_sts::primitives::DateTimeFormat::DateTime)
                .ok()
        })
        .flatten()
}

#[cfg(test)]
mod backend_tests {
    use super::*;
    use crate::s3_client::fake_s3::{Answer, FakeS3};

    /// The pinned answer shape RustFS sends, exercised through the real
    /// STS client against the in-process endpoint.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_assume_role_parses_the_pinned_answer() {
        let endpoint = FakeS3::start(|request| {
            assert_eq!(request.method, "POST");
            assert_eq!(request.key, "");
            Answer::ok(
                "<AssumeRoleResponse xmlns=\"https://sts.amazonaws.com/doc/2011-06-15/\">\
                 <AssumeRoleResult><Credentials>\
                 <AccessKeyId>ASIAEXAMPLE</AccessKeyId>\
                 <SecretAccessKey>secret</SecretAccessKey>\
                 <SessionToken>token</SessionToken>\
                 <Expiration>2030-01-01T00:00:00Z</Expiration>\
                 </Credentials></AssumeRoleResult></AssumeRoleResponse>",
            )
        });

        let config = Config {
            access_key_id: Some("key".to_string()),
            secret_access_key: Some("secret".to_string()),
            endpoint_url: Some(endpoint.endpoint().to_string()),
            force_path_style: true,
            ..Config::default()
        };

        let credentials = assume_role(&config, 3600, DEFAULT_ROLE_ARN, DEFAULT_SESSION_NAME, None)
            .await
            .unwrap();
        assert_eq!(credentials.access_key_id, "ASIAEXAMPLE");
        assert_eq!(credentials.secret_access_key, "secret");
        assert_eq!(credentials.session_token, "token");
        assert_eq!(
            credentials.expiration.as_deref(),
            Some("2030-01-01T00:00:00Z")
        );
        assert!(credentials.expiration.is_some());

        let body = endpoint.requests()[0].body_text();
        assert!(body.contains("Action=AssumeRole"), "{body}");
        assert!(body.contains("DurationSeconds=3600"), "{body}");
        assert!(body.contains("RoleSessionName=rustfs-mcp"), "{body}");
    }

    /// The clamping happens before the request, so a caller asking for
    /// 60 seconds gets the backend's minimum instead of an error. The
    /// request goes to the in-process endpoint: this test used to call
    /// the real AWS STS with the default endpoint.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_duration_clamps_into_the_accepted_window() {
        for (requested, sent) in [(60, 900), (43201, 43200), (3600, 3600)] {
            let endpoint = FakeS3::start(|_| {
                Answer::ok(
                    "<AssumeRoleResponse xmlns=\"https://sts.amazonaws.com/doc/2011-06-15/\">\
                     <AssumeRoleResult><Credentials>\
                     <AccessKeyId>ASIAEXAMPLE</AccessKeyId>\
                     <SecretAccessKey>secret</SecretAccessKey>\
                     <SessionToken>token</SessionToken>\
                     </Credentials></AssumeRoleResult></AssumeRoleResponse>",
                )
            });
            let config = Config {
                access_key_id: Some("key".to_string()),
                secret_access_key: Some("secret".to_string()),
                endpoint_url: Some(endpoint.endpoint().to_string()),
                force_path_style: true,
                ..Config::default()
            };

            let credentials = assume_role(
                &config,
                requested,
                DEFAULT_ROLE_ARN,
                DEFAULT_SESSION_NAME,
                None,
            )
            .await
            .unwrap();
            // No expiration in the answer is no expiration, not an empty one.
            assert_eq!(credentials.expiration, None);

            let body = endpoint.requests()[0].body_text();
            assert!(body.contains(&format!("DurationSeconds={sent}")), "{body}");
        }
    }

    /// The credentials do not show their secret or their token to a log.
    #[test]
    fn test_credentials_are_redacted_in_debug_output() {
        let credentials = StsCredentials {
            access_key_id: "ASIAEXAMPLE".to_string(),
            secret_access_key: "the-secret-key".to_string(),
            session_token: "the-session-token".to_string(),
            expiration: Some("2030-01-01T00:00:00Z".to_string()),
        };

        let shown = format!("{credentials:?} {credentials:#?}");
        assert!(shown.contains("ASIAEXAMPLE"), "{shown}");
        assert!(shown.contains("2030-01-01T00:00:00Z"), "{shown}");
        assert!(shown.contains("[redacted]"), "{shown}");
        assert!(!shown.contains("the-secret-key"), "{shown}");
        assert!(!shown.contains("the-session-token"), "{shown}");
    }

    /// A web identity token travels as a request body, so a non-loopback
    /// plain-HTTP endpoint is refused before anything is sent; the loopback
    /// endpoint the other tests use, and an HTTPS one, go through.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_web_identity_token_refuses_plain_http_to_a_non_loopback_endpoint() {
        let config = Config {
            access_key_id: Some("key".to_string()),
            secret_access_key: Some("secret".to_string()),
            endpoint_url: Some("http://203.0.113.10:9000".to_string()),
            force_path_style: true,
            ..Config::default()
        };

        let error = assume_role_with_web_identity(
            &config,
            "not-a-real-token",
            3600,
            DEFAULT_ROLE_ARN,
            DEFAULT_SESSION_NAME,
            None,
        )
        .await
        .expect_err("plain HTTP to a non-loopback endpoint must not carry the token")
        .to_string();
        assert!(
            error.contains("requires an HTTPS endpoint or a loopback address"),
            "{error}"
        );
        assert!(error.contains("captured and replayed"), "{error}");
    }

    fn policy(json: serde_json::Value) -> BTreeMap<String, Value> {
        serde_json::from_value(json).expect("a policy object")
    }

    /// A session policy is rendered as the document every backend takes,
    /// and one that would not narrow anything is refused.
    #[test]
    fn test_session_policy_is_rendered_and_its_gaps_are_refused() {
        let statement = serde_json::json!({
            "Effect": "Allow",
            "Action": "s3:ListBucket",
            "Resource": "arn:aws:s3:::reports"
        });

        // An array of statements goes out as it came, compact.
        let document = session_policy_document(&policy(serde_json::json!({
            "Version": "2012-10-17",
            "Statement": [statement]
        })))
        .unwrap();
        assert_eq!(
            document,
            "{\"Statement\":[{\"Action\":\"s3:ListBucket\",\"Effect\":\"Allow\",\
             \"Resource\":\"arn:aws:s3:::reports\"}],\"Version\":\"2012-10-17\"}"
        );

        // A single statement written as an object is sent as an array: AWS
        // STS reads both spellings, RustFS only the array.
        let document = session_policy_document(&policy(serde_json::json!({
            "Version": "2012-10-17",
            "Id": "narrow-to-listing",
            "Statement": statement
        })))
        .unwrap();
        assert!(
            document.starts_with("{\"Id\":\"narrow-to-listing\",\"Statement\":[{"),
            "{document}"
        );

        for (json, reason) in [
            (
                serde_json::json!({"Version": "2012-10-17"}),
                "it carries no statement",
            ),
            (
                serde_json::json!({"Version": "2012-10-17", "Statement": []}),
                "it carries no statement",
            ),
            (
                serde_json::json!({"Statement": [statement]}),
                "'Version' must be a non-empty string",
            ),
            (
                serde_json::json!({"Version": "", "Statement": [statement]}),
                "'Version' must be a non-empty string",
            ),
            (
                serde_json::json!({"Version": 2012, "Statement": [statement]}),
                "'Version' must be a non-empty string",
            ),
            (
                serde_json::json!({"Version": "2012-10-17", "Statement": "allow"}),
                "'Statement' must be an object or an array of objects",
            ),
            (
                serde_json::json!({"Version": "2012-10-17", "Statement": [statement, "allow"]}),
                "every element of 'Statement' must be an object, not \"allow\"",
            ),
            (
                serde_json::json!({"Version": "2012-10-17", "Statement": [statement], "Effect": "Allow"}),
                "unknown top-level key 'Effect'",
            ),
        ] {
            let error = format!(
                "{:#}",
                session_policy_document(&policy(json)).expect_err("the policy is refused")
            );
            assert!(
                error.contains(&format!("Invalid policy: {reason}")),
                "{error}"
            );
        }

        // The limit counts the characters of the document as it is sent.
        let long = serde_json::json!({
            "Version": "2012-10-17",
            "Statement": [statement, {"Effect": "Allow", "Action": "s3:GetObject",
                                      "Resource": "x".repeat(MAX_SESSION_POLICY_CHARS)}]
        });
        let error = format!(
            "{:#}",
            session_policy_document(&policy(long)).expect_err("the policy is refused")
        );
        assert!(
            error.contains(&format!("the limit is {MAX_SESSION_POLICY_CHARS}")),
            "{error}"
        );
        let fits = serde_json::json!({
            "Version": "2012-10-17",
            "Statement": [statement, {"Effect": "Allow", "Action": "s3:GetObject",
                                      "Resource": "x".repeat(MAX_SESSION_POLICY_CHARS - 200)}]
        });
        assert!(session_policy_document(&policy(fits)).is_ok());
    }

    /// The session policy travels with the request, as the document the
    /// validation rendered.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_session_policy_travels_with_the_request() {
        let endpoint = FakeS3::start(|_| {
            Answer::ok(
                "<AssumeRoleResponse xmlns=\"https://sts.amazonaws.com/doc/2011-06-15/\">\
                 <AssumeRoleResult><Credentials>\
                 <AccessKeyId>ASIAEXAMPLE</AccessKeyId>\
                 <SecretAccessKey>secret</SecretAccessKey>\
                 <SessionToken>token</SessionToken>\
                 </Credentials></AssumeRoleResult></AssumeRoleResponse>",
            )
        });
        let config = Config {
            access_key_id: Some("key".to_string()),
            secret_access_key: Some("secret".to_string()),
            endpoint_url: Some(endpoint.endpoint().to_string()),
            force_path_style: true,
            ..Config::default()
        };
        let document = session_policy_document(&policy(
            serde_json::json!({"Version": "2012-10-17", "Statement": statement()}),
        ))
        .unwrap();

        assume_role(
            &config,
            3600,
            DEFAULT_ROLE_ARN,
            DEFAULT_SESSION_NAME,
            Some(&document),
        )
        .await
        .unwrap();

        let body = endpoint.requests()[0].body_text();
        assert!(
            body.contains(&format!(
                "Policy={}",
                urlencoding::encode("{\"Statement\":[{\"Action\":\"s3:ListBucket\"")
            )),
            "{body}"
        );
    }

    fn statement() -> serde_json::Value {
        serde_json::json!({"Effect": "Allow", "Action": "s3:ListBucket", "Resource": "*"})
    }

    /// The pinned answer shape RustFS sends for a web identity assumption,
    /// exercised through the real STS client against the in-process
    /// endpoint. The token travels, and so do the AWS-shape fields.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_assume_role_with_web_identity_parses_the_pinned_answer() {
        let endpoint = FakeS3::start(|request| {
            assert_eq!(request.method, "POST");
            assert_eq!(request.key, "");
            Answer::ok(
                "<AssumeRoleWithWebIdentityResponse xmlns=\"https://sts.amazonaws.com/doc/2011-06-15/\">\
                 <AssumeRoleWithWebIdentityResult>\
                 <Credentials>\
                 <AccessKeyId>ASIAWEBIDENTITY</AccessKeyId>\
                 <SecretAccessKey>secret</SecretAccessKey>\
                 <SessionToken>token</SessionToken>\
                 <Expiration>2030-01-01T00:00:00Z</Expiration>\
                 </Credentials>\
                 <SubjectFromWebIdentityToken>user@example.com</SubjectFromWebIdentityToken>\
                 </AssumeRoleWithWebIdentityResult></AssumeRoleWithWebIdentityResponse>",
            )
        });

        let config = Config {
            access_key_id: Some("key".to_string()),
            secret_access_key: Some("secret".to_string()),
            endpoint_url: Some(endpoint.endpoint().to_string()),
            force_path_style: true,
            ..Config::default()
        };

        let credentials = assume_role_with_web_identity(
            &config,
            "eyJhbGciOiJSUzI1NiJ9.payload",
            3600,
            DEFAULT_ROLE_ARN,
            DEFAULT_SESSION_NAME,
            None,
        )
        .await
        .unwrap();
        assert_eq!(credentials.access_key_id, "ASIAWEBIDENTITY");
        assert_eq!(credentials.secret_access_key, "secret");
        assert_eq!(credentials.session_token, "token");
        assert_eq!(
            credentials.expiration.as_deref(),
            Some("2030-01-01T00:00:00Z")
        );

        let body = endpoint.requests()[0].body_text();
        assert!(body.contains("Action=AssumeRoleWithWebIdentity"), "{body}");
        // The query protocol pins the API version, which the backend reads.
        assert!(body.contains("Version=2011-06-15"), "{body}");
        assert!(
            body.contains(&format!(
                "WebIdentityToken={}",
                urlencoding::encode("eyJhbGciOiJSUzI1NiJ9.payload")
            )),
            "{body}"
        );
        assert!(body.contains("RoleSessionName=rustfs-mcp"), "{body}");
    }

    /// The session policy travels with a web identity request, as the
    /// document the validation rendered.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_web_identity_session_policy_travels_with_the_request() {
        let endpoint = FakeS3::start(|_| {
            Answer::ok(
                "<AssumeRoleWithWebIdentityResponse xmlns=\"https://sts.amazonaws.com/doc/2011-06-15/\">\
                 <AssumeRoleWithWebIdentityResult><Credentials>\
                 <AccessKeyId>ASIAWEBIDENTITY</AccessKeyId>\
                 <SecretAccessKey>secret</SecretAccessKey>\
                 <SessionToken>token</SessionToken>\
                 </Credentials></AssumeRoleWithWebIdentityResult>\
                 </AssumeRoleWithWebIdentityResponse>",
            )
        });
        let config = Config {
            access_key_id: Some("key".to_string()),
            secret_access_key: Some("secret".to_string()),
            endpoint_url: Some(endpoint.endpoint().to_string()),
            force_path_style: true,
            ..Config::default()
        };
        let document = session_policy_document(&policy(
            serde_json::json!({"Version": "2012-10-17", "Statement": statement()}),
        ))
        .unwrap();

        assume_role_with_web_identity(
            &config,
            "the-token",
            3600,
            DEFAULT_ROLE_ARN,
            DEFAULT_SESSION_NAME,
            Some(&document),
        )
        .await
        .unwrap();

        let body = endpoint.requests()[0].body_text();
        assert!(
            body.contains(&format!(
                "Policy={}",
                urlencoding::encode("{\"Statement\":[{\"Action\":\"s3:ListBucket\"")
            )),
            "{body}"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_assume_role_rejects_non_loopback_http_and_unvalidated_config() {
        let insecure = Config {
            access_key_id: Some("AKID".into()),
            secret_access_key: Some("SECRET".into()),
            endpoint_url: Some("http://203.0.113.10:9000".into()),
            ..Config::default()
        };
        let err = assume_role(&insecure, 900, DEFAULT_ROLE_ARN, DEFAULT_SESSION_NAME, None)
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("HTTPS endpoint or a loopback"), "{err}");

        let missing_creds = Config {
            endpoint_url: Some("https://sts.example.com".into()),
            ..Config::default()
        };
        assert!(
            assume_role(
                &missing_creds,
                900,
                DEFAULT_ROLE_ARN,
                DEFAULT_SESSION_NAME,
                None
            )
            .await
            .is_err()
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_assume_role_with_web_identity_works_without_static_credentials() {
        let endpoint = FakeS3::start(|_| {
            Answer::ok(
                "<AssumeRoleWithWebIdentityResponse xmlns=\"https://sts.amazonaws.com/doc/2011-06-15/\">\
                 <AssumeRoleWithWebIdentityResult>\
                   <Credentials>\
                     <AccessKeyId>ASIAWEBID</AccessKeyId>\
                     <SecretAccessKey>secret-webid</SecretAccessKey>\
                     <SessionToken>token-webid</SessionToken>\
                     <Expiration>2030-01-01T00:00:00Z</Expiration>\
                   </Credentials>\
                 </AssumeRoleWithWebIdentityResult>\
                 </AssumeRoleWithWebIdentityResponse>",
            )
        });
        let config = Config {
            endpoint_url: Some(endpoint.endpoint().to_string()),
            ..Config::default()
        };
        let creds = assume_role_with_web_identity(
            &config,
            "eyJ.oidc.jwt",
            900,
            DEFAULT_ROLE_ARN,
            DEFAULT_SESSION_NAME,
            None,
        )
        .await
        .expect("OIDC STS call should not require static AWS credentials");
        assert_eq!(creds.access_key_id, "ASIAWEBID");
    }
}
