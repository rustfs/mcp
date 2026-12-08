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

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Request payload for minting temporary STS credentials.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AssumeRoleRequest {
    #[serde(default = "default_sts_duration")]
    #[schemars(
        description = "Validity of the credentials in seconds, 900-43200 (default: 3600); a value outside this window is refused"
    )]
    pub duration_seconds: i32,
    #[serde(default)]
    #[schemars(
        description = "Role ARN to assume, e.g. arn:aws:iam::123456789012:role/probe (required by the AWS STS shape; RustFS derives the role from the calling user and ignores it)"
    )]
    pub role_arn: Option<String>,
    #[serde(default)]
    #[schemars(description = "Session name to attach to the credentials (default: rustfs-mcp)")]
    pub role_session_name: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Inline session policy as a JSON object that narrows the credentials below the caller's own permissions: Version \"2012-10-17\" (the only one RustFS takes) and a Statement array - a single statement object is accepted and sent as an array - of at most 2048 characters as sent; a policy without a statement, with an empty Version, or with an unknown top-level key is refused"
    )]
    pub policy: Option<std::collections::BTreeMap<String, serde_json::Value>>,
}

fn default_sts_duration() -> i32 {
    3600
}

/// Request payload for minting temporary STS credentials from a web
/// identity token.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AssumeRoleWithWebIdentityRequest {
    #[schemars(
        description = "OIDC web identity token (a JWT) whose identity the credentials carry; RustFS verifies it against its configured OIDC provider"
    )]
    pub web_identity_token: String,
    #[serde(default = "default_sts_duration")]
    #[schemars(
        description = "Validity of the credentials in seconds, 900-43200 (default: 3600); a value outside this window is refused"
    )]
    pub duration_seconds: i32,
    #[serde(default)]
    #[schemars(
        description = "Role ARN to assume, e.g. arn:aws:iam::123456789012:role/probe (sent for the AWS STS shape; RustFS derives the identity from the token)"
    )]
    pub role_arn: Option<String>,
    #[serde(default)]
    #[schemars(description = "Session name to attach to the credentials (default: rustfs-mcp)")]
    pub role_session_name: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Inline session policy as a JSON object that narrows the credentials below the identity's own permissions: Version \"2012-10-17\" (the only one RustFS takes) and a Statement array - a single statement object is accepted and sent as an array - of at most 2048 characters as sent; a policy without a statement, with an empty Version, or with an unknown top-level key is refused"
    )]
    pub policy: Option<std::collections::BTreeMap<String, serde_json::Value>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_assume_role_with_web_identity_request_deserialization() {
        let json = r#"{
            "web_identity_token": "eyJhbGciOiJSUzI1NiJ9.payload",
            "duration_seconds": 1800,
            "role_arn": "arn:aws:iam::123456789012:role/probe",
            "role_session_name": "web-session",
            "policy": {"Version": "2012-10-17", "Statement": {"Effect": "Allow", "Action": "s3:ListBucket", "Resource": "*"}}
        }"#;
        let request: AssumeRoleWithWebIdentityRequest = serde_json::from_str(json).unwrap();
        assert_eq!(request.web_identity_token, "eyJhbGciOiJSUzI1NiJ9.payload");
        assert_eq!(request.duration_seconds, 1800);
        assert_eq!(
            request.role_arn.as_deref(),
            Some("arn:aws:iam::123456789012:role/probe")
        );
        assert_eq!(request.role_session_name.as_deref(), Some("web-session"));
        assert!(request.policy.is_some());

        // Only the token is required: the AWS shape fields and the policy
        // are optional, and the duration defaults to an hour.
        let minimal: AssumeRoleWithWebIdentityRequest =
            serde_json::from_str(r#"{"web_identity_token": "the-token"}"#).unwrap();
        assert_eq!(minimal.web_identity_token, "the-token");
        assert_eq!(minimal.duration_seconds, 3600);
        assert!(minimal.role_arn.is_none());
        assert!(minimal.role_session_name.is_none());
        assert!(minimal.policy.is_none());

        // The token is the authentication: without it the request does not
        // parse.
        assert!(serde_json::from_str::<AssumeRoleWithWebIdentityRequest>(r#"{}"#).is_err());
    }
}
