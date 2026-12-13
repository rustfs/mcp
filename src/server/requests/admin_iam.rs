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

/// Request payload naming one IAM identity by its access key.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminAccessKeyRequest {
    #[schemars(description = "Access key of the IAM user or service account")]
    pub access_key: String,
}

/// Request payload for creating or updating an IAM user.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminAddUserRequest {
    #[schemars(description = "Access key (name) of the IAM user to create or update")]
    pub user_name: String,
    #[schemars(
        description = "Secret key for the user (at least 8 characters); shown in this call only"
    )]
    pub secret_key: String,
    #[serde(default)]
    #[schemars(description = "User status: enabled (default) or disabled")]
    pub status: Option<String>,
}

/// Request payload for attaching a canned policy to a user or group.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSetUserPolicyRequest {
    #[schemars(description = "Name of the canned policy to attach")]
    pub policy_name: String,
    #[schemars(description = "Name of the user or group the policy is attached to")]
    pub user_or_group: String,
    #[serde(default)]
    #[schemars(description = "Set true when user_or_group names a group (default: false)")]
    pub is_group: bool,
}

/// Request payload naming one IAM group.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminGroupRequest {
    #[schemars(description = "Name of the IAM group")]
    pub group: String,
}

/// Request payload naming one canned policy.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminPolicyNameRequest {
    #[schemars(description = "Name of the canned policy")]
    pub name: String,
}

/// Request payload for storing a canned policy document.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminAddPolicyRequest {
    #[schemars(description = "Name of the canned policy to create or replace")]
    pub name: String,
    #[schemars(
        description = "The policy document as a JSON object (Version + Statement), e.g. {\"Version\":\"2012-10-17\",\"Statement\":[...]}"
    )]
    pub policy: std::collections::BTreeMap<String, serde_json::Value>,
}

/// Request payload for creating a service account.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminAddServiceAccountRequest {
    #[serde(default)]
    #[schemars(
        description = "User the service account is created for (default: the calling admin)"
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
        description = "Optional inline session policy as a JSON object that narrows the account below the target user's permissions"
    )]
    pub policy: Option<std::collections::BTreeMap<String, serde_json::Value>>,
}

/// Request payload listing service accounts.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminListServiceAccountsRequest {
    #[serde(default)]
    #[schemars(description = "User whose service accounts are listed (default: all)")]
    pub user: Option<String>,
}

/// Request payload for enabling or disabling an IAM user.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSetUserStatusRequest {
    #[schemars(description = "Access key of the IAM user whose status is set")]
    pub access_key: String,
    #[schemars(description = "New status: enabled or disabled")]
    pub status: String,
}

/// Request payload for replacing an IAM user's secret key.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSetUserSecretKeyRequest {
    #[schemars(description = "Access key of the IAM user whose secret key is replaced")]
    pub access_key: String,
    #[schemars(description = "New secret key (at least 8 characters); shown in this call only")]
    pub secret_key: String,
}

/// Request payload for updating a service account.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminUpdateServiceAccountRequest {
    #[schemars(description = "Access key of the service account to update")]
    pub access_key: String,
    #[serde(default)]
    #[schemars(description = "New secret key (at least 8 characters); shown in this call only")]
    pub new_secret_key: Option<String>,
    #[serde(default)]
    #[schemars(description = "New status: enabled or disabled")]
    pub new_status: Option<String>,
    #[serde(default)]
    #[schemars(description = "New display name of the service account")]
    pub new_name: Option<String>,
    #[serde(default)]
    #[schemars(description = "New description of the service account")]
    pub new_description: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "New inline session policy as a JSON object (Version + Statement) that replaces the previous one"
    )]
    pub new_policy: Option<std::collections::BTreeMap<String, serde_json::Value>>,
}

/// Request payload for the bulk access key listing.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
pub struct AdminListAccessKeysBulkRequest {
    #[serde(default)]
    #[schemars(
        description = "Users whose access keys are listed (default: the calling identity only)"
    )]
    pub users: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(description = "List the access keys of every user; cannot be combined with users")]
    pub all: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Which keys to include: all (default), users-only (IAM users), sts-only (temporary credentials), or svcacc-only (service accounts)"
    )]
    pub list_type: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "`ldap` or `openid` to query that provider's bulk route instead of the provider-agnostic one; the caller needs the users-listing permission when `all` is set"
    )]
    pub provider: Option<String>,
}

/// Request payload for adding or removing IAM group members.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminUpdateGroupMembersRequest {
    #[schemars(description = "Name of the IAM group (it is created by the first member add)")]
    pub group: String,
    #[schemars(description = "Users to add to, or remove from, the group")]
    pub members: Vec<String>,
    #[serde(default)]
    #[schemars(
        description = "Set true to remove the members from the group (default: false, add them)"
    )]
    pub remove: bool,
}

/// Request payload for enabling or disabling an IAM group.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSetGroupStatusRequest {
    #[schemars(description = "Name of the IAM group")]
    pub group: String,
    #[schemars(description = "New group status: enabled or disabled")]
    pub status: String,
}

/// Request payload naming the local file an IAM export archive is saved to.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminExportIamRequest {
    #[schemars(description = "Local path the iam-assets.zip archive is written to")]
    pub file_path: String,
}

/// Request payload naming the local IAM archive to import.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminImportIamRequest {
    #[schemars(
        description = "Local path of the iam-assets.zip archive to import (as admin_export_iam saves it)"
    )]
    pub file_path: String,
}

/// Copy source facts for an `s3:PutObject` permission check.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AdminPermissionCopySource {
    #[schemars(description = "Source bucket name for a planned copy operation")]
    pub bucket: String,
    #[schemars(description = "Source object key for a planned copy operation")]
    pub object: String,
    #[serde(default)]
    #[schemars(description = "Optional source object version ID")]
    pub version_id: Option<String>,
}

/// One permission check evaluated by `admin_evaluate_account_permissions`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AdminPermissionCheck {
    #[schemars(
        description = "Unique non-empty caller-chosen identifier for this check (1 to 128 characters)"
    )]
    pub id: String,
    #[schemars(
        description = "Concrete S3, Admin, or KMS action to evaluate (e.g., s3:GetObject, s3:PutObject, admin:ServerInfo, kms:ListKeys); wildcards are not allowed"
    )]
    pub action: String,
    #[serde(default)]
    #[schemars(description = "Target bucket name, when applicable")]
    pub bucket: Option<String>,
    #[serde(default)]
    #[schemars(description = "Target object key (or table/namespace target), when applicable")]
    pub object: Option<String>,
    #[serde(default)]
    #[schemars(description = "Target object version ID (only for version-specific S3 actions)")]
    pub version_id: Option<String>,
    #[serde(default)]
    #[schemars(description = "Target KMS key ID (only for KMS actions)")]
    pub key_id: Option<String>,
    #[serde(default)]
    #[schemars(description = "List prefix for s3:ListBucket or s3:ListBucketVersions")]
    pub prefix: Option<String>,
    #[serde(default)]
    #[schemars(description = "Planned RFC 3339 retention date for s3:PutObjectRetention")]
    pub retain_until_date: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Planned retention mode for s3:PutObjectRetention: GOVERNANCE or COMPLIANCE"
    )]
    pub retention_mode: Option<String>,
    #[serde(default)]
    #[schemars(description = "Planned legal hold status for s3:PutObjectLegalHold: ON or OFF")]
    pub legal_hold_status: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Planned object tags for s3:PutObject, s3:PutObjectTagging, or s3:PutObjectVersionTagging (at most 10 tags)"
    )]
    pub request_tags: Option<std::collections::BTreeMap<String, String>>,
    #[serde(default)]
    #[schemars(description = "Planned S3 authentication type: REST-HEADER or REST-QUERY-STRING")]
    pub auth_type: Option<String>,
    #[serde(
        default,
        deserialize_with = "deserialize_permission_fact",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(
        description = "Planned copy source for s3:PutObject. Omit when unknown or pass null to state it will be absent"
    )]
    pub copy_source: Option<Option<AdminPermissionCopySource>>,
    #[serde(
        default,
        deserialize_with = "deserialize_permission_fact",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(
        description = "Planned If-Match header for supported S3 object actions. Omit when unknown or pass null to state it will be absent"
    )]
    pub if_match: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "deserialize_permission_fact",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(
        description = "Planned If-None-Match header for supported S3 object actions. Omit when unknown or pass null to state it will be absent"
    )]
    pub if_none_match: Option<Option<String>>,
    #[serde(default)]
    #[schemars(
        description = "Planned S3 operation shape for s3:PutObject: PutObject, CopyObject, CreateMultipartUpload, UploadPart, UploadPartCopy, or CompleteMultipartUpload"
    )]
    pub operation: Option<String>,
}

// Preserve explicitly absent request facts for the advisory permission evaluator.
fn deserialize_permission_fact<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

/// Request payload for evaluating effective permissions of the calling account.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AdminEvaluateAccountPermissionsRequest {
    #[schemars(
        description = "List of 1 to 128 permission checks with unique IDs to evaluate for the authenticated caller"
    )]
    pub checks: Vec<AdminPermissionCheck>,
}

/// Request payload for rotating the calling account's own secret key (password).
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminChangeOwnPasswordRequest {
    #[schemars(
        description = "Current secret key (password) of the authenticated account as proof of possession"
    )]
    pub current_secret_key: String,
    #[schemars(
        description = "New secret key (at least 8 characters and different from the current secret key); shown in this call only"
    )]
    pub new_secret_key: String,
}

impl std::fmt::Debug for AdminChangeOwnPasswordRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdminChangeOwnPasswordRequest")
            .field("current_secret_key", &"[redacted]")
            .field("new_secret_key", &"[redacted]")
            .finish()
    }
}
