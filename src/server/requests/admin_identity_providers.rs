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

/// Request payload for creating or updating an OIDC provider configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminPutOidcConfigRequest {
    #[schemars(
        description = "Identifier of the OIDC provider (ASCII letters, digits, underscores, or hyphens, e.g. 'default' or 'okta')"
    )]
    pub provider_id: String,
    #[schemars(
        description = "OpenID Connect discovery URL (absolute https:// URL, or http:// for loopback), e.g. https://idp.example.com/.well-known/openid-configuration"
    )]
    pub config_url: String,
    #[schemars(description = "OAuth2 / OIDC client ID registered with the identity provider")]
    pub client_id: String,
    #[serde(default)]
    #[schemars(
        description = "Optional OAuth2 / OIDC client secret; when omitted on an update, the server preserves any previously persisted secret"
    )]
    pub client_secret: Option<String>,
    #[serde(default)]
    #[schemars(description = "Whether the provider is enabled (server default: true)")]
    pub enabled: Option<bool>,
    #[serde(default)]
    #[schemars(description = "Display name shown on the login page")]
    pub display_name: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional expected OIDC issuer URL override")]
    pub issuer: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "OAuth2 scopes to request (must include 'openid'; server default: ['openid', 'profile', 'email'])"
    )]
    pub scopes: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(description = "Additional accepted JWT audience values")]
    pub other_audiences: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(
        description = "Explicit callback redirect URI (required when redirect_uri_dynamic is false)"
    )]
    pub redirect_uri: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Whether to derive the callback redirect URI dynamically from incoming request headers (server default: true)"
    )]
    pub redirect_uri_dynamic: Option<bool>,
    #[serde(default)]
    #[schemars(description = "JWT claim carrying policy names (server default: 'policy')")]
    pub claim_name: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional prefix prepended to claim-derived policy names")]
    pub claim_prefix: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Comma-separated IAM policies. A non-empty value overrides both policy-claim and group-derived policies"
    )]
    pub role_policy: Option<String>,
    #[serde(default)]
    #[schemars(description = "JWT claim carrying group memberships (server default: 'groups')")]
    pub groups_claim: Option<String>,
    #[serde(default)]
    #[schemars(description = "JWT claim carrying roles (server default: 'roles')")]
    pub roles_claim: Option<String>,
    #[serde(default)]
    #[schemars(description = "JWT claim carrying user email (server default: 'email')")]
    pub email_claim: Option<String>,
    #[serde(default)]
    #[schemars(description = "JWT claim carrying username (server default: 'preferred_username')")]
    pub username_claim: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Hide this provider from the public login UI (server default: false)"
    )]
    pub hide_from_ui: Option<bool>,
}

/// Request payload naming one OIDC provider ID.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminOidcProviderIdRequest {
    #[schemars(
        description = "Identifier of the OIDC provider (ASCII letters, digits, underscores, or hyphens, e.g. 'default' or 'okta')"
    )]
    pub provider_id: String,
}

/// Request payload for validating a candidate OIDC provider configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminValidateOidcConfigRequest {
    #[serde(default)]
    #[schemars(
        description = "Optional OIDC provider ID to validate under (ASCII letters, digits, underscores, or hyphens; server default: 'default')"
    )]
    pub provider_id: Option<String>,
    #[schemars(
        description = "OpenID Connect discovery URL (absolute https:// URL, or http:// for loopback)"
    )]
    pub config_url: String,
    #[schemars(description = "OAuth2 / OIDC client ID registered with the identity provider")]
    pub client_id: String,
    #[serde(default)]
    #[schemars(description = "Optional OAuth2 / OIDC client secret")]
    pub client_secret: Option<String>,
    #[serde(default)]
    #[schemars(description = "Whether the provider is enabled (server default: true)")]
    pub enabled: Option<bool>,
    #[serde(default)]
    #[schemars(description = "Display name shown on the login page")]
    pub display_name: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional expected OIDC issuer URL override")]
    pub issuer: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "OAuth2 scopes to request (must include 'openid'; server default: ['openid', 'profile', 'email'])"
    )]
    pub scopes: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(description = "Additional accepted JWT audience values")]
    pub other_audiences: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(
        description = "Explicit callback redirect URI (required when redirect_uri_dynamic is false)"
    )]
    pub redirect_uri: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Whether to derive the callback redirect URI dynamically (server default: true)"
    )]
    pub redirect_uri_dynamic: Option<bool>,
    #[serde(default)]
    #[schemars(description = "JWT claim carrying policy names (server default: 'policy')")]
    pub claim_name: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional prefix prepended to claim-derived policy names")]
    pub claim_prefix: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Comma-separated IAM policies. A non-empty value overrides both policy-claim and group-derived policies"
    )]
    pub role_policy: Option<String>,
    #[serde(default)]
    #[schemars(description = "JWT claim carrying group memberships (server default: 'groups')")]
    pub groups_claim: Option<String>,
    #[serde(default)]
    #[schemars(description = "JWT claim carrying roles (server default: 'roles')")]
    pub roles_claim: Option<String>,
    #[serde(default)]
    #[schemars(description = "JWT claim carrying user email (server default: 'email')")]
    pub email_claim: Option<String>,
    #[serde(default)]
    #[schemars(description = "JWT claim carrying username (server default: 'preferred_username')")]
    pub username_claim: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Hide this provider from the public login UI (server default: false)"
    )]
    pub hide_from_ui: Option<bool>,
}

/// Request payload listing external IDP configurations of one type.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIdpTypeRequest {
    #[schemars(description = "Identity provider type: 'openid' or 'ldap'")]
    pub idp_type: String,
}

/// Request payload naming one external IDP configuration by type and instance name.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIdpConfigNameRequest {
    #[schemars(description = "Identity provider type: 'openid' or 'ldap'")]
    pub idp_type: String,
    #[schemars(description = "Provider configuration name (e.g. 'default', '_', or 'okta')")]
    pub name: String,
}

/// Request payload for creating or updating a generic external IDP configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminPutIdpConfigRequest {
    #[schemars(description = "Identity provider type: 'openid' or 'ldap'")]
    pub idp_type: String,
    #[schemars(description = "Provider configuration name (e.g. 'default', '_', or 'okta')")]
    pub name: String,
    #[serde(default)]
    #[schemars(description = "Optional JSON configuration payload to send with the PUT request")]
    pub config: Option<std::collections::BTreeMap<String, serde_json::Value>>,
}

/// Request payload for revoking STS / temporary credentials for a user under a provider.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminRevokeTokensRequest {
    #[serde(default)]
    #[schemars(
        description = "Required on V5. Exact OpenID provider ID, without the oidc: prefix."
    )]
    pub provider_id: Option<String>,
    #[serde(default)]
    #[schemars(description = "Required on V5. Reason for revoking the scoped OpenID sessions.")]
    pub reason: Option<String>,
    #[schemars(
        description = "Identity provider of the tokens to revoke: 'builtin', 'ldap', or 'openid'"
    )]
    pub user_provider: String,
    #[serde(default)]
    #[schemars(
        description = "Target parent user whose STS tokens are revoked (default: the calling identity; revoking another user's tokens requires admin ListUsers permission)"
    )]
    pub user: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional MinIO-compatible tokenRevokeType filter (note: RustFS does not persist tokenRevokeType claims, so a non-empty value revokes nothing unless full_revoke is true)"
    )]
    pub token_revoke_type: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Set true to revoke all matching STS credentials for the user under the provider even when token_revoke_type is set"
    )]
    pub full_revoke: Option<bool>,
}

/// Request payload for creating a service account under an LDAP user DN.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIdpLdapAddServiceAccountRequest {
    #[serde(default)]
    #[schemars(
        description = "LDAP user DN the service account is created for, e.g. uid=alice,ou=people,dc=example,dc=com (default: the calling admin)"
    )]
    pub target_user: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional display name of the service account")]
    pub name: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional description of the service account")]
    pub description: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional inline session policy as a JSON object that narrows the account below the parent user's permissions"
    )]
    pub policy: Option<std::collections::BTreeMap<String, serde_json::Value>>,
}

/// Request payload for listing LDAP service-account and STS access keys for one user DN.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIdpLdapListAccessKeysRequest {
    #[serde(default)]
    #[schemars(
        description = "LDAP user DN whose access keys are listed, e.g. uid=alice,ou=people,dc=example,dc=com (default: the calling identity)"
    )]
    pub user_dn: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Which keys to include: 'all' (default), 'sts-only', 'svcacc-only', or 'users-only'"
    )]
    pub list_type: Option<String>,
}

/// Request payload for listing LDAP / builtin policy entity mappings.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIdpLdapListPolicyEntitiesRequest {
    #[serde(default)]
    #[schemars(description = "Optional user names or LDAP DNs to query policy mappings for")]
    pub users: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(
        description = "Optional group names or LDAP group DNs to query policy mappings for"
    )]
    pub groups: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(description = "Optional policy names to filter the returned policy mappings by")]
    pub policies: Option<Vec<String>>,
}

/// Request payload for listing builtin IDP policy entity mappings.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminListBuiltinPolicyEntitiesRequest {
    #[serde(default)]
    #[schemars(description = "Optional builtin IAM user names to query policy mappings for")]
    pub users: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(description = "Optional builtin IAM group names to query policy mappings for")]
    pub groups: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(description = "Optional policy names to filter the returned policy mappings by")]
    pub policies: Option<Vec<String>>,
}

/// Request payload for attaching or detaching policies on an LDAP user or group.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIdpLdapPolicyActionRequest {
    #[schemars(description = "Policy operation to perform: 'attach' or 'detach'")]
    pub operation: String,
    #[schemars(description = "Non-empty list of canned policy names to attach or detach")]
    pub policies: Vec<String>,
    #[serde(default)]
    #[schemars(description = "Target LDAP user DN (give either 'user' or 'group', not both)")]
    pub user: Option<String>,
    #[serde(default)]
    #[schemars(description = "Target LDAP group DN (give either 'user' or 'group', not both)")]
    pub group: Option<String>,
}

/// Request payload for attaching or detaching builtin canned policies on a user or group.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminBuiltinPolicyAssociationRequest {
    #[schemars(description = "Non-empty list of canned policy names to attach or detach")]
    pub policies: Vec<String>,
    #[serde(default)]
    #[schemars(
        description = "Target IAM user access key (give either 'user' or 'group', not both)"
    )]
    pub user: Option<String>,
    #[serde(default)]
    #[schemars(description = "Target IAM group name (give either 'user' or 'group', not both)")]
    pub group: Option<String>,
}
