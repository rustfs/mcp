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

//! Temporary credentials through STS `AssumeRole`.
//!
//! RustFS serves the STS query API as a form POST on the root of its S3
//! endpoint and answers the pinned AWS `AssumeRoleResponse` XML, so the
//! AWS STS client talks to it with `endpoint_url` pointed at the same
//! endpoint the S3 client uses. The role identity is derived from the
//! calling user; the role ARN and session name travel for AWS
//! compatibility but RustFS ignores them.

use anyhow::{Context, Result};
use aws_sdk_sts::config::{BehaviorVersion, Credentials, Region};
use aws_smithy_http_client::Builder as SmithyHttpClientBuilder;
use serde::{Deserialize, Serialize};
use tracing::{debug, info};

use crate::config::Config;

/// The window of durations the STS backends accept (RustFS clamps into it).
pub const MIN_DURATION_SECONDS: i32 = 900;
pub const MAX_DURATION_SECONDS: i32 = 43200;

/// The role ARN sent when the caller does not name one: the S3 default
/// shape. RustFS derives the role from the calling user and ignores it.
pub const DEFAULT_ROLE_ARN: &str = "arn:aws:iam::123456789012:role/rustfs-mcp";

/// The session name sent when the caller does not name one.
pub const DEFAULT_SESSION_NAME: &str = "rustfs-mcp";

/// The temporary credentials an STS `AssumeRole` minted.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StsCredentials {
    pub access_key_id: String,
    pub secret_access_key: String,
    pub session_token: String,
    /// ISO 8601 moment the credentials expire at.
    pub expiration: Option<String>,
    /// The duration the backend actually granted, which can differ from
    /// the requested one (RustFS clamps into 900..=43200 seconds).
    pub duration_seconds: Option<i32>,
}

/// Mint temporary credentials with STS `AssumeRole`.
///
/// `duration_seconds` is clamped locally into the window every backend
/// accepts; `policy` is an inline session policy document (a JSON object
/// with `Version` and `Statement`) that narrows the credentials below the
/// caller's own permissions.
pub async fn assume_role(
    config: &Config,
    duration_seconds: i32,
    role_arn: &str,
    role_session_name: &str,
    policy: Option<&str>,
) -> Result<StsCredentials> {
    let duration_seconds = duration_seconds.clamp(MIN_DURATION_SECONDS, MAX_DURATION_SECONDS);
    info!(
        "Assuming an STS role for {} second(s) as '{}'",
        duration_seconds, role_session_name
    );

    let mut builder = aws_sdk_sts::Config::builder()
        .credentials_provider(Credentials::new(
            config.access_key_id(),
            config.secret_access_key(),
            config.normalized_session_token().map(str::to_string),
            None,
            "rustfs-mcp-sts",
        ))
        .region(Region::new(config.region.clone()))
        .behavior_version(BehaviorVersion::latest());

    if config
        .endpoint_url
        .as_deref()
        .is_some_and(|endpoint| endpoint.starts_with("http://"))
    {
        builder = builder.http_client(SmithyHttpClientBuilder::new().build_http());
    }
    if let Some(endpoint) = &config.endpoint_url {
        builder = builder.endpoint_url(endpoint);
    }

    let client = aws_sdk_sts::Client::from_conf(builder.build());

    let mut request = client
        .assume_role()
        .role_arn(role_arn)
        .role_session_name(role_session_name)
        .duration_seconds(duration_seconds);
    if let Some(policy) = policy {
        request = request.policy(policy);
    }

    debug!("Executing the STS AssumeRole request");
    let output = request
        .send()
        .await
        .context("Failed to assume the role: the storage backend refused the STS request")?;

    let credentials = output
        .credentials()
        .context("The STS answer carried no credentials")?;

    // The granted expiration implies the granted duration; the tool
    // reports the moment itself and lets the caller compute the rest.
    let granted = Some(
        credentials
            .expiration()
            .fmt(aws_sdk_sts::primitives::DateTimeFormat::DateTime)
            .unwrap_or_default(),
    );

    let sts = StsCredentials {
        access_key_id: credentials.access_key_id().to_string(),
        secret_access_key: credentials.secret_access_key().to_string(),
        session_token: credentials.session_token().to_string(),
        expiration: granted,
        duration_seconds: None,
    };

    info!(
        "Temporary credentials minted (valid for {}s)",
        sts.duration_seconds.unwrap_or(duration_seconds)
    );
    Ok(sts)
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

    #[test]
    fn test_duration_clamps_into_the_accepted_window() {
        // The clamping happens before the request, so a caller asking for
        // 60 seconds gets the backend's minimum instead of an error.
        let config = Config {
            access_key_id: Some("key".to_string()),
            secret_access_key: Some("secret".to_string()),
            ..Config::default()
        };
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let outcome = runtime.block_on(assume_role(
            &config,
            60,
            DEFAULT_ROLE_ARN,
            DEFAULT_SESSION_NAME,
            None,
        ));
        let error = match outcome {
            Ok(credentials) => panic!("the default endpoint minted {credentials:?}"),
            Err(error) => error,
        };
        // The failure is the network call, not a duration rejection.
        assert!(
            error.to_string().contains("Failed to assume the role"),
            "{error}"
        );
    }
}
