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

/// Request payload naming one KMS key by its ID or ARN.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminKmsKeyIdRequest {
    #[schemars(
        description = "ID or ARN of the KMS key, e.g. as admin_list_kms_keys or admin_kms_create_key reported it"
    )]
    pub key_id: String,
}

/// Request payload for reading one KMS key's metadata.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminKmsGetKeyRequest {
    #[schemars(description = "ID or ARN of the KMS key")]
    pub key_id: String,
    #[serde(default)]
    #[schemars(
        description = "Also collect the configuration that still points at the key (bucket default encryption settings, service default key) so the blast radius of a deletion can be read off (default: false)"
    )]
    pub include_impact: Option<bool>,
}

/// Request payload for listing KMS keys.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminKmsListKeysRequest {
    #[serde(default)]
    #[schemars(
        description = "Optional page size; the backend applies its own default and cap when omitted"
    )]
    pub limit: Option<u32>,
    #[serde(default)]
    #[schemars(
        description = "Optional marker to resume a listing from the next_marker of a truncated page"
    )]
    pub marker: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional status filter: Active, Disabled, PendingDeletion, or Deleted"
    )]
    pub status: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional usage filter: EncryptDecrypt or SignVerify")]
    pub usage: Option<String>,
}

/// Request payload for creating a KMS key.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminKmsCreateKeyRequest {
    #[serde(default)]
    #[schemars(
        description = "Optional name for the key, stored as its reserved `name` tag; a random ID is generated when omitted"
    )]
    pub name: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "What the key may be used for: EncryptDecrypt (default) or SignVerify"
    )]
    pub key_usage: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional description of the key")]
    pub description: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional tags as a JSON object of key/value pairs; a `name` entry must agree with `name`"
    )]
    pub tags: Option<std::collections::BTreeMap<String, String>>,
}

/// Request payload for deriving a data encryption key from a KMS key.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminKmsGenerateDataKeyRequest {
    #[schemars(description = "ID or ARN of the KMS key to derive the data key from")]
    pub key_id: String,
    #[schemars(
        description = "Data key specification: Aes256 (32 bytes), Aes128 (16 bytes), or ChaCha20 (32 bytes)"
    )]
    pub key_spec: String,
    #[serde(default)]
    #[schemars(
        description = "Optional encryption context as a JSON object of key/value pairs, cryptographically bound to the ciphertext"
    )]
    pub encryption_context: Option<std::collections::BTreeMap<String, String>>,
}

/// Request payload for deleting (scheduling the deletion of) a KMS key.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminKmsDeleteKeyRequest {
    #[schemars(description = "ID or ARN of the KMS key to delete")]
    pub key_id: String,
    #[serde(default)]
    #[schemars(
        description = "Optional waiting window in days before the key material is destroyed (the backend applies its default when omitted)"
    )]
    pub pending_window_in_days: Option<u32>,
    #[serde(default)]
    #[schemars(
        description = "Permanently destroy a key already pending deletion. Requires RUSTFS_KMS_ALLOW_IMMEDIATE_DELETION=true on the server, no remaining configuration references, and confirm_key_id matching key_id exactly"
    )]
    pub force_immediate: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Echo of key_id, required when force_immediate is true; the backend refuses an immediate deletion whose echo does not match"
    )]
    pub confirm_key_id: Option<String>,
}

/// Request payload for replacing a KMS key's description.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminKmsUpdateKeyDescriptionRequest {
    #[schemars(description = "ID or ARN of the KMS key")]
    pub key_id: String,
    #[schemars(description = "New description; an empty string clears the stored one")]
    pub description: String,
}

/// Request payload for adding or overwriting KMS key tags.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminKmsTagKeyRequest {
    #[schemars(description = "ID or ARN of the KMS key")]
    pub key_id: String,
    #[schemars(
        description = "Tags to add or overwrite as a JSON object of key/value pairs; tags outside it are left untouched, and the reserved `name` tag cannot be rewritten"
    )]
    pub tags: std::collections::BTreeMap<String, String>,
}

/// Request payload for removing KMS key tags.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminKmsUntagKeyRequest {
    #[schemars(description = "ID or ARN of the KMS key")]
    pub key_id: String,
    #[schemars(
        description = "Tag keys to remove; keys that are not set are ignored, and the reserved `name` tag cannot be removed"
    )]
    pub tag_keys: Vec<String>,
}

/// Request payload for configuring or reconfiguring the KMS service backend.
#[derive(Serialize, Deserialize, JsonSchema, Clone)]
pub struct AdminKmsConfigureRequest {
    #[schemars(
        description = "KMS backend type: Local, VaultKV2 (aliases: vault, vault-kv2), VaultTransit (alias: vault-transit), or AWS (aliases: aws, aws-kms). Static KMS must be configured via server environment variables rather than this endpoint"
    )]
    pub backend_type: String,
    #[serde(default)]
    #[schemars(description = "Directory to store key files (required for Local backend)")]
    pub key_dir: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional master key for encrypting stored Local KMS keys; never echoed back"
    )]
    pub master_key: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional octal file permissions for Local KMS key files, e.g. 384 for 0o600"
    )]
    pub file_permissions: Option<u32>,
    #[serde(default)]
    #[schemars(
        description = "Vault server URL, e.g. https://vault.example.com:8200 (required for VaultKV2 and VaultTransit)"
    )]
    pub address: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Vault authentication method: token (default for Vault), approle, kubernetes, or token-file"
    )]
    pub auth_method_type: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Vault token when auth_method_type is token; leave empty on reconfigure to reuse existing stored Vault credentials"
    )]
    pub vault_token: Option<String>,
    #[serde(default)]
    #[schemars(description = "Vault AppRole role_id (required when auth_method_type is approle)")]
    pub vault_role_id: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Inline Vault AppRole secret_id (when auth_method_type is approle and vault_secret_id_file is unset); never echoed back"
    )]
    pub vault_secret_id: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Server-local file path holding the Vault AppRole secret_id (optional for approle; takes precedence over vault_secret_id)"
    )]
    pub vault_secret_id_file: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Vault auth engine mount path for approle (default: approle) or kubernetes (default: kubernetes)"
    )]
    pub vault_auth_mount: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Vault Kubernetes role name (required when auth_method_type is kubernetes)"
    )]
    pub vault_kubernetes_role: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Server-local path to the projected Kubernetes ServiceAccount JWT (optional for kubernetes)"
    )]
    pub vault_kubernetes_jwt_path: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Server-local path to the Vault agent token file (required when auth_method_type is token-file)"
    )]
    pub vault_token_file_path: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Seconds between Vault token-file re-reads (optional for token-file; default 30)"
    )]
    pub vault_token_poll_interval_secs: Option<u64>,
    #[serde(default)]
    #[schemars(
        description = "Fail-closed token refresh safety window in seconds (optional for approle, kubernetes, or token-file)"
    )]
    pub vault_refresh_safety_window_secs: Option<u64>,
    #[serde(default)]
    #[schemars(description = "Optional Vault Enterprise namespace")]
    pub namespace: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Vault Transit engine mount path (default: transit; optional legacy field on VaultKV2)"
    )]
    pub mount_path: Option<String>,
    #[serde(default)]
    #[schemars(description = "Vault KV v2 engine mount path (VaultKV2 only; default: secret)")]
    pub kv_mount: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Path prefix for keys inside the Vault KV v2 store (VaultKV2 only; default: rustfs/kms/keys)"
    )]
    pub key_path_prefix: Option<String>,
    #[serde(default)]
    #[schemars(description = "Skip TLS certificate verification for Vault (development only)")]
    pub skip_tls_verify: Option<bool>,
    #[serde(default)]
    #[schemars(description = "Server-local path to a PEM CA bundle for Vault TLS")]
    pub ca_cert_path: Option<String>,
    #[serde(default)]
    #[schemars(description = "Server-local path to a PEM client certificate for Vault mTLS")]
    pub client_cert_path: Option<String>,
    #[serde(default)]
    #[schemars(description = "Server-local path to a PEM client private key for Vault mTLS")]
    pub client_key_path: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "AWS region hosting the KMS keys, e.g. us-east-1 (required for AWS backend)"
    )]
    pub region: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional AWS KMS endpoint URL override for local emulators or private endpoints (AWS backend only)"
    )]
    pub endpoint_url: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional default master key ID or ARN for automatic encryption")]
    pub default_key_id: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional KMS backend operation timeout in seconds (default: 30)")]
    pub timeout_seconds: Option<u64>,
    #[serde(default)]
    #[schemars(description = "Optional number of backend retry attempts (default: 3)")]
    pub retry_attempts: Option<u32>,
    #[serde(default)]
    #[schemars(description = "Whether to enable KMS metadata caching (default: true)")]
    pub enable_cache: Option<bool>,
    #[serde(default)]
    #[schemars(description = "Optional maximum number of keys to keep in cache")]
    pub max_cached_keys: Option<usize>,
    #[serde(default)]
    #[schemars(description = "Optional cache entry TTL in seconds")]
    pub cache_ttl_seconds: Option<u64>,
    #[serde(default)]
    #[schemars(
        description = "Allow development-only insecure defaults such as plaintext Local KMS or HTTP Vault (default: false)"
    )]
    pub allow_insecure_dev_defaults: Option<bool>,
}

impl std::fmt::Debug for AdminKmsConfigureRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdminKmsConfigureRequest")
            .field("backend_type", &self.backend_type)
            .field("key_dir", &self.key_dir)
            .field(
                "master_key",
                &self.master_key.as_ref().map(|_| "[REDACTED]"),
            )
            .field("file_permissions", &self.file_permissions)
            .field("address", &self.address)
            .field("auth_method_type", &self.auth_method_type)
            .field(
                "vault_token",
                &self.vault_token.as_ref().map(|_| "[REDACTED]"),
            )
            .field("vault_role_id", &self.vault_role_id)
            .field(
                "vault_secret_id",
                &self.vault_secret_id.as_ref().map(|_| "[REDACTED]"),
            )
            .field("vault_secret_id_file", &self.vault_secret_id_file)
            .field("vault_auth_mount", &self.vault_auth_mount)
            .field("vault_kubernetes_role", &self.vault_kubernetes_role)
            .field("vault_kubernetes_jwt_path", &self.vault_kubernetes_jwt_path)
            .field("vault_token_file_path", &self.vault_token_file_path)
            .field(
                "vault_token_poll_interval_secs",
                &self.vault_token_poll_interval_secs,
            )
            .field(
                "vault_refresh_safety_window_secs",
                &self.vault_refresh_safety_window_secs,
            )
            .field("namespace", &self.namespace)
            .field("mount_path", &self.mount_path)
            .field("kv_mount", &self.kv_mount)
            .field("key_path_prefix", &self.key_path_prefix)
            .field("skip_tls_verify", &self.skip_tls_verify)
            .field("ca_cert_path", &self.ca_cert_path)
            .field("client_cert_path", &self.client_cert_path)
            .field("client_key_path", &self.client_key_path)
            .field("region", &self.region)
            .field("endpoint_url", &self.endpoint_url)
            .field("default_key_id", &self.default_key_id)
            .field("timeout_seconds", &self.timeout_seconds)
            .field("retry_attempts", &self.retry_attempts)
            .field("enable_cache", &self.enable_cache)
            .field("max_cached_keys", &self.max_cached_keys)
            .field("cache_ttl_seconds", &self.cache_ttl_seconds)
            .field(
                "allow_insecure_dev_defaults",
                &self.allow_insecure_dev_defaults,
            )
            .finish()
    }
}

/// Request payload for starting or restarting the KMS service.
#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct AdminKmsStartRequest {
    #[serde(default)]
    #[schemars(
        description = "Force restart the KMS service if it is already running (default: false)"
    )]
    pub force: Option<bool>,
}

/// Request payload for starting a bulk DEK rekey sweep.
#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct AdminKmsRekeyStartRequest {
    #[serde(default)]
    #[schemars(
        description = "Optional list of bucket names to sweep; sweeps every bucket when omitted or empty"
    )]
    pub buckets: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(description = "Optional object key prefix to restrict the rekey sweep to")]
    pub prefix: Option<String>,
}

/// The default preserves V5 archive clients. Never infer local access from an invalid upload ID.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum KmsBackupMode {
    #[default]
    Archive,
    Local,
}

impl KmsBackupMode {
    pub(crate) fn tool(self, action: &str) -> String {
        match self {
            Self::Archive => format!("tool:kms/{action}"),
            Self::Local => format!("tool:kms/local/{action}"),
        }
    }
}

/// Request payload for inspecting backup readiness.
#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminKmsBackupStatusRequest {
    #[serde(default)]
    #[schemars(
        description = "archive (default) for archive readiness, local for the configured server directory and KEK status."
    )]
    pub mode: KmsBackupMode,
}

/// Request payload for creating a sealed server-side KMS backup bundle.
#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminKmsBackupCreateRequest {
    #[serde(default)]
    #[schemars(
        description = "archive (default) for transferable archives, local for bundles in the server backup directory. No automatic fallback."
    )]
    pub mode: KmsBackupMode,
    #[serde(default)]
    #[schemars(
        description = "Optional lowercase UUIDv4 for this write. Reuse only for the identical request. Generated when omitted."
    )]
    pub request_id: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional bundle name under the server's RUSTFS_KMS_BACKUP_DIR (single path component of [A-Za-z0-9._-], not starting with '.'); generated automatically when omitted"
    )]
    pub backup_id: Option<String>,
}

/// Request payload for running a zero-write KMS restore dry-run.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminKmsRestoreDryRunRequest {
    #[serde(default)]
    #[schemars(
        description = "archive (default) for transferable archives, local for bundles in the server backup directory. No automatic fallback."
    )]
    pub mode: KmsBackupMode,
    #[schemars(
        description = "Archive mode requires the sealed upload ID kms-restore-UUID. Local mode requires one bundle name under RUSTFS_KMS_BACKUP_DIR."
    )]
    pub bundle: String,
    #[serde(default)]
    #[schemars(
        description = "Optional highest snapshot generation the target has already observed; a bundle older than this is reported as a generation regression"
    )]
    pub observed_generation: Option<u64>,
}

/// Request payload for executing a KMS restore from a sealed server-side bundle.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminKmsRestoreRequest {
    #[serde(default)]
    #[schemars(
        description = "archive (default) for transferable archives, local for bundles in the server backup directory. No automatic fallback."
    )]
    pub mode: KmsBackupMode,
    #[serde(default)]
    #[schemars(
        description = "Optional lowercase UUIDv4 for this write. Reuse only for the identical request. Generated when omitted."
    )]
    pub request_id: Option<String>,
    #[schemars(description = "Exact planId from a successful dry run in the same mode.")]
    pub plan_id: String,
    #[schemars(
        description = "Use the same sealed upload ID (archive mode) or server bundle name (local mode) as in the dry run."
    )]
    pub bundle: String,
    #[serde(default)]
    #[schemars(
        description = "Use the dry-run observed generation. Required for archives. In local mode omit only if omitted during preflight."
    )]
    pub observed_generation: Option<u64>,
    #[schemars(
        description = "First confirmation: the exact backup_id reported by admin_kms_restore_dry_run for this bundle"
    )]
    pub confirm_backup_id: String,
    #[schemars(
        description = "Second confirmation: use restore-into-empty-target explicitly. No other policy permits writes."
    )]
    pub confirm_conflict_policy: String,
}

/// Request payload for aborting an interrupted KMS restore.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminKmsRestoreAbortRequest {
    #[serde(default)]
    #[schemars(
        description = "archive (default) for transferable archives, local for bundles in the server backup directory. No automatic fallback."
    )]
    pub mode: KmsBackupMode,
    #[serde(default)]
    #[schemars(
        description = "Optional lowercase UUIDv4 for this write. Reuse only for the identical request. Generated when omitted."
    )]
    pub request_id: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Required only in archive mode. Copy restore_id from the PARTIAL restore result. Omit for local rollback."
    )]
    pub restore_id: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Required only in archive mode. Copy etag from the PARTIAL restore result, including its quotes. Omit for local rollback."
    )]
    pub etag: Option<String>,
    #[schemars(
        description = "Confirmation: the exact target_key_dir reported by admin_kms_backup_status in local mode for the interrupted restore"
    )]
    pub confirm_target_key_dir: String,
}
