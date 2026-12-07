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

mod accelerate;
mod download_mode;
mod format_error;
mod guard;
mod lifecycle;
mod object_lock;
mod ownership_controls;
mod policy_status;
mod public_access_block;
mod read_mode;
mod replication;
mod request_payment;
mod requests;
mod restore;
mod select_content;
mod shell_quote;

// Re-export the request types so external paths (`rustfs_mcp::server::*`)
// stay stable across the split.
pub use requests::*;

use anyhow::{Context as _, Result};
use rmcp::{
    ErrorData, RoleServer, ServerHandler,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{Implementation, ProtocolVersion, ServerCapabilities, ServerConfig},
    service::{NotificationContext, RequestContext},
    tool, tool_handler, tool_router,
};
use serde::{Serialize, Serializer};
use std::{fmt::Write as _, io};
use tracing::{debug, error, info};

use crate::config::Config;
use crate::s3_client::{
    CopyObjectOptions, HeadObjectOptions, ListBucketsOptions, ListObjectsOptions,
    ListObjectsV1Options, PresignMethod, S3Client, UploadFileOptions, UploadPartOptions,
    UploadResult,
};
use shell_quote::shell_single_quote;

#[derive(Debug, Clone)]
pub struct RustfsMcpServer {
    s3_client: S3Client,
    _config: Config,
    admin_client: Option<crate::admin_client::AdminClient>,
    tool_router: ToolRouter<Self>,
    guard: guard::ToolGuard,
}

fn append_upload_checksums(receipt: &mut String, result: &UploadResult) {
    if result.checksums.is_empty() && result.checksum_type.is_none() {
        return;
    }
    receipt.push_str("**Checksums:**\n");
    for checksum in &result.checksums {
        let _ = writeln!(receipt, "• {}: `{}`", checksum.algorithm, checksum.value);
    }
    if let Some(ref kind) = result.checksum_type {
        let _ = writeln!(receipt, "• Type: {kind}");
    }
}

/// How much of the backend's raw answer (JSON or the config routes'
/// plain text) one admin answer appends.
const MAX_ADMIN_RAW_JSON_BYTES: usize = 64 * 1024;

/// Present enough of each string for the preview without scanning a large
/// string in full. JSON escaping can only increase its serialized length.
struct AdminJsonPreview<'a>(&'a serde_json::Value);

impl AdminJsonPreview<'_> {
    fn string(value: &str) -> &str {
        // Round down to a UTF-8 boundary with up to three extra bytes so
        // a clipped string still fills the writer's entire budget.
        &value[..value.floor_char_boundary(MAX_ADMIN_RAW_JSON_BYTES + 3)]
    }
}

impl Serialize for AdminJsonPreview<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            serde_json::Value::String(value) => serializer.serialize_str(Self::string(value)),
            serde_json::Value::Array(items) => serializer.collect_seq(items.iter().map(Self)),
            serde_json::Value::Object(entries) => serializer.collect_map(
                entries
                    .iter()
                    .map(|(key, value)| (Self::string(key), Self(value))),
            ),
            scalar => scalar.serialize(serializer),
        }
    }
}

/// Stop pretty-printing once the output reaches the admin preview limit.
struct AdminJsonPrefix(Vec<u8>);

impl io::Write for AdminJsonPrefix {
    #[inline]
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let count = bytes.len().min(MAX_ADMIN_RAW_JSON_BYTES - self.0.len());
        self.0.extend_from_slice(&bytes[..count]);
        Ok(count)
    }

    #[inline]
    fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
        if bytes.len() <= MAX_ADMIN_RAW_JSON_BYTES - self.0.len() {
            self.0.extend_from_slice(bytes);
            return Ok(());
        }
        self.write(bytes)?;
        Err(io::ErrorKind::WriteZero.into())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl RustfsMcpServer {
    /// The configuration the server was built with, for the tools that
    /// mint credentials with the caller's own identity.
    pub(crate) fn config(&self) -> &Config {
        &self._config
    }
}

#[tool_router(router = tool_router)]
impl RustfsMcpServer {
    /// Build a server instance from validated configuration.
    pub async fn new(config: Config) -> Result<Self> {
        info!("Creating RustFS MCP Server");

        let allowed_buckets = config.normalized_allowed_buckets();
        let denied_tools = config.normalized_denied_tools();
        if config.read_only {
            info!("Server runs in read-only mode");
        }
        if !allowed_buckets.is_empty() {
            info!(
                "Server is restricted to buckets: {}",
                allowed_buckets.join(", ")
            );
        }
        if !denied_tools.is_empty() {
            info!("Server denies tools: {}", denied_tools.join(", "));
        }

        let s3_client = S3Client::new(&config).await?;

        let admin_client = if config.enable_admin {
            Some(crate::admin_client::AdminClient::new(&config)?)
        } else {
            None
        };

        let guard = guard::ToolGuard::new(
            config.read_only,
            config.enable_admin,
            allowed_buckets,
            denied_tools,
        );

        Ok(Self {
            s3_client,
            _config: config,
            admin_client,
            tool_router: Self::tool_router(),
            guard,
        })
    }

    #[tool(
        description = "Create a new S3 bucket with the specified name, optionally with Object Lock enabled (which also turns on versioning)",
        // Destructive because the call is not guaranteed to target a new
        // bucket: in us-east-1 S3 answers CreateBucket for an existing
        // bucket owned by the caller with success and resets its ACLs.
        annotations(destructive_hint = true)
    )]
    pub async fn create_bucket(&self, Parameters(req): Parameters<CreateBucketRequest>) -> String {
        info!(
            "Executing create_bucket tool for bucket: {}",
            req.bucket_name
        );

        // Object Lock can only be enabled when the bucket is created, so
        // the choice has to be made here and not by a later configuration
        // call.
        let object_lock_enabled = req.object_lock_enabled == Some(true);
        let result = if object_lock_enabled {
            self.s3_client
                .create_bucket_with_object_lock(&req.bucket_name)
                .await
        } else {
            self.s3_client.create_bucket(&req.bucket_name).await
        };

        match result {
            Ok(_) => {
                let mut result_text = format!("Successfully created bucket: {}", req.bucket_name);
                if object_lock_enabled {
                    result_text.push_str(
                        "\n\nℹ️ **Note:** The bucket was created with Object Lock enabled and versioning turned on. Object Lock cannot be turned off for this bucket: set a default retention with put_bucket_lock_configuration, or retain individual object versions with put_object_retention.",
                    );
                }
                result_text
            }
            Err(e) => {
                format!("Failed to create bucket '{}': {:?}", req.bucket_name, e)
            }
        }
    }

    #[tool(
        description = "Get the default server-side encryption configuration of an S3 bucket: the SSE algorithm (AES256, aws:kms, or aws:kms:dsse), the KMS key, and the Bucket Key setting of each rule",
        annotations(read_only_hint = true)
    )]
    pub async fn get_bucket_encryption(
        &self,
        Parameters(req): Parameters<GetBucketEncryptionRequest>,
    ) -> String {
        info!(
            "Executing get_bucket_encryption tool for bucket: {}",
            req.bucket_name
        );

        match self.s3_client.get_bucket_encryption(&req.bucket_name).await {
            Ok(result) => {
                debug!(
                    "Bucket '{}' has {} default encryption rule(s)",
                    result.bucket,
                    result.rules.len()
                );

                let mut result_text = format!(
                    "✅ **Bucket encryption retrieved!**\n\n\
                     **Bucket:** {}\n",
                    result.bucket
                );

                if result.rules.is_empty() {
                    result_text.push_str(
                        "\nℹ️ **Note:** No default encryption is configured for this bucket.",
                    );
                }

                for (index, rule) in result.rules.iter().enumerate() {
                    result_text.push_str(&format!(
                        "\n**Rule {}:**\n{}",
                        index + 1,
                        Self::format_encryption_rule(rule)
                    ));
                }

                info!("get_bucket_encryption tool executed successfully");
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to get encryption configuration for bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to get the encryption configuration of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permissions to read the bucket configuration\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Set the default server-side encryption of an S3 bucket by replacing its configuration with one rule: AES256 (SSE-S3), aws:kms (SSE-KMS), or aws:kms:dsse (dual-layer), with an optional KMS key and Bucket Key setting. Applies to new objects only; existing objects are not re-encrypted",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn put_bucket_encryption(
        &self,
        Parameters(req): Parameters<PutBucketEncryptionRequest>,
    ) -> String {
        info!(
            "Executing put_bucket_encryption tool for bucket '{}': {}",
            req.bucket_name, req.sse_algorithm
        );

        let rule = crate::s3_client::ServerSideEncryptionRule {
            apply_server_side_encryption_by_default:
                crate::s3_client::ServerSideEncryptionByDefault {
                    sse_algorithm: req.sse_algorithm.clone(),
                    kms_key_id: req.kms_key_id.clone(),
                },
            bucket_key_enabled: req.bucket_key_enabled,
        };

        // Rendered up front because the data layer takes ownership of the rule.
        let rule_text = Self::format_encryption_rule(&rule);

        match self
            .s3_client
            .put_bucket_encryption(&req.bucket_name, rule)
            .await
        {
            Ok(()) => {
                info!(
                    "put_bucket_encryption tool executed successfully for bucket '{}'",
                    req.bucket_name
                );
                format!(
                    "✅ **Bucket encryption updated!**\n\n\
                     **Bucket:** {}\n\n\
                     {}\n\
                     ℹ️ **Note:** The rule applies to new objects only; existing objects are not re-encrypted.",
                    req.bucket_name, rule_text
                )
            }
            Err(e) => {
                error!(
                    "Failed to set encryption for bucket '{}' to {}: {:?}",
                    req.bucket_name, req.sse_algorithm, e
                );

                format!(
                    "❌ **Failed to update the encryption configuration of S3 bucket '{}'**\n\n\
                     **Requested SSE Algorithm:** {}\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • SSE-KMS was requested but the storage backend has no KMS key configured\n\
                     • The SSE algorithm is not exactly 'AES256', 'aws:kms', or 'aws:kms:dsse', or a Bucket Key was combined with an algorithm that does not support it ('AES256' or 'aws:kms:dsse')\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permissions to change the bucket configuration\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Spell the SSE algorithm exactly: 'AES256', 'aws:kms', or 'aws:kms:dsse' (case-sensitive)\n\
                     3. Use a Bucket Key only together with 'aws:kms'\n\
                     4. For 'aws:kms' and 'aws:kms:dsse', confirm the storage backend has KMS configured and the KMS key exists\n\
                     5. Check your AWS credentials and permissions",
                    req.bucket_name, req.sse_algorithm, e
                )
            }
        }
    }

    #[tool(
        description = "Remove the default server-side encryption configuration of an S3 bucket; subsequent writes then follow the storage backend's default encryption behavior (on Amazon S3 the default resets to SSE-S3)",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn delete_bucket_encryption(
        &self,
        Parameters(req): Parameters<DeleteBucketEncryptionRequest>,
    ) -> String {
        info!(
            "Executing delete_bucket_encryption tool for bucket: {}",
            req.bucket_name
        );

        match self
            .s3_client
            .delete_bucket_encryption(&req.bucket_name)
            .await
        {
            Ok(()) => {
                info!(
                    "delete_bucket_encryption tool executed successfully for bucket '{}'",
                    req.bucket_name
                );
                format!(
                    "✅ **Bucket encryption removed!**\n\n\
                     **Bucket:** {}\n\n\
                     ℹ️ **Note:** The configured default rule was removed, and new objects are encrypted \
                     according to the backend's default encryption behavior — on Amazon S3, removing the \
                     configuration resets the default to SSE-S3. \
                     Existing objects keep the encryption they were stored with.",
                    req.bucket_name
                )
            }
            Err(e) => {
                error!(
                    "Failed to delete encryption configuration for bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to remove the encryption configuration of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permissions to change the bucket configuration\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    /// The lines describing one encryption rule; the get and put tools print
    /// a rule the same way.
    fn format_encryption_rule(rule: &crate::s3_client::ServerSideEncryptionRule) -> String {
        let default = &rule.apply_server_side_encryption_by_default;
        let mut text = format!("**SSE Algorithm:** {}\n", default.sse_algorithm);
        if let Some(ref kms_key_id) = default.kms_key_id {
            text.push_str(&format!("**KMS Key ID:** {kms_key_id}\n"));
        }
        text.push_str(&format!("**Bucket Key:** {}\n", rule.bucket_key_label()));
        text
    }

    #[tool(
        description = "Delete an existing S3 bucket with the specified name",
        annotations(destructive_hint = true)
    )]
    pub async fn delete_bucket(&self, Parameters(req): Parameters<DeleteBucketRequest>) -> String {
        info!(
            "Executing delete_bucket tool for bucket: {}",
            req.bucket_name
        );

        // check if bucket is empty, if not, can not delete bucket directly.
        let object_result = match self
            .s3_client
            .list_objects_v2(&req.bucket_name, ListObjectsOptions::default())
            .await
        {
            Ok(result) => result,
            Err(e) => {
                error!(
                    "Failed to list objects in bucket '{}': {:?}",
                    req.bucket_name, e
                );
                return format!(
                    "Failed to list objects in bucket '{}': {:?}",
                    req.bucket_name, e
                );
            }
        };

        if !object_result.objects.is_empty() {
            error!("Bucket '{}' is not empty", req.bucket_name);
            return format!(
                "Failed to delete bucket '{}': bucket is not empty",
                req.bucket_name
            );
        }

        // delete the bucket.
        match self.s3_client.delete_bucket(&req.bucket_name).await {
            Ok(_) => {
                format!("Successfully deleted bucket: {}", req.bucket_name)
            }
            Err(e) => {
                format!("Failed to delete bucket '{}': {:?}", req.bucket_name, e)
            }
        }
    }

    #[tool(
        description = "Check that an S3 bucket exists and is accessible with the configured credentials, and report its region when the storage backend provides it",
        annotations(read_only_hint = true)
    )]
    pub async fn head_bucket(&self, Parameters(req): Parameters<HeadBucketRequest>) -> String {
        info!("Executing head_bucket tool for bucket: {}", req.bucket_name);

        match self.s3_client.head_bucket(&req.bucket_name).await {
            Ok(result) => {
                let mut result_text = format!(
                    "✅ **Bucket found!**\n\n\
                     **Bucket:** {}\n",
                    result.bucket
                );

                if let Some(ref region) = result.region {
                    result_text.push_str(&format!("**Region:** {region}\n"));
                }

                info!("head_bucket tool executed successfully");
                result_text
            }
            Err(e) => {
                error!("Bucket check failed for '{}': {:?}", req.bucket_name, e);

                format!(
                    "❌ **Bucket check failed**\n\n\
                     **Bucket:** {}\n\
                     **Error:** {:#}\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket name against list_buckets\n\
                     2. Check that your AWS credentials may access the bucket\n\
                     3. Verify the endpoint and region configuration",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Get the region an S3 bucket lives in (buckets created outside us-east-1 must be addressed through their own region)",
        annotations(read_only_hint = true)
    )]
    pub async fn get_bucket_location(
        &self,
        Parameters(req): Parameters<GetBucketLocationRequest>,
    ) -> String {
        info!(
            "Executing get_bucket_location tool for bucket: {}",
            req.bucket_name
        );

        match self.s3_client.get_bucket_location(&req.bucket_name).await {
            Ok(result) => {
                info!("get_bucket_location tool executed successfully");
                format!(
                    "✅ **Bucket location retrieved!**\n\n\
                     **Bucket:** {}\n\
                     **Region:** {}",
                    result.bucket, result.region
                )
            }
            Err(e) => {
                error!(
                    "Failed to get location for bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to get the location of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permission to read the bucket configuration\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Get the resource policy of an S3 bucket as a JSON document (who may access the bucket and its objects)",
        annotations(read_only_hint = true)
    )]
    pub async fn get_bucket_policy(
        &self,
        Parameters(req): Parameters<GetBucketPolicyRequest>,
    ) -> String {
        info!(
            "Executing get_bucket_policy tool for bucket: {}",
            req.bucket_name
        );

        match self.s3_client.get_bucket_policy(&req.bucket_name).await {
            Ok(result) => {
                let mut result_text = format!(
                    "✅ **Bucket policy retrieved!**\n\n\
                     **Bucket:** {}\n",
                    result.bucket
                );

                match result.policy {
                    Some(policy) => {
                        // Policies round-trip through S3 as JSON text; pretty-
                        // print them unless the document is not valid JSON.
                        let pretty = serde_json::from_str::<serde_json::Value>(&policy)
                            .ok()
                            .and_then(|value| serde_json::to_string_pretty(&value).ok())
                            .unwrap_or(policy);
                        result_text.push_str(&format!(
                            "\n**Policy:**\n```json\n{pretty}\n```\n"
                        ));
                    }
                    None => result_text.push_str(
                        "\nℹ️ **Note:** No bucket policy is set for this bucket; access is governed by the credentials and any remaining access controls such as bucket or object ACLs.\n",
                    ),
                }

                info!("get_bucket_policy tool executed successfully");
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to get policy for bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to get the policy of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permission to read the bucket configuration\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Set the resource policy of an S3 bucket from a JSON policy document (Version + Statement array), replacing the current policy. A policy can expose a bucket or its objects to other accounts or to everyone - review it before applying",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn put_bucket_policy(
        &self,
        Parameters(req): Parameters<PutBucketPolicyRequest>,
    ) -> String {
        info!(
            "Executing put_bucket_policy tool for bucket: {}",
            req.bucket_name
        );

        // The policy arrives as a JSON object so callers do not have to
        // escape a JSON document into a string; S3 takes it as JSON text.
        let statements = match req.policy.get("Statement") {
            Some(serde_json::Value::Array(statements)) => statements.len().to_string(),
            Some(_) => "1".to_string(),
            None => "none".to_string(),
        };
        let policy = match serde_json::to_string(&req.policy) {
            Ok(policy) => policy,
            Err(e) => {
                error!("Failed to serialize the bucket policy: {:?}", e);
                return format!(
                    "❌ **Failed to serialize the bucket policy**\n\n\
                     **Error:** {e:#}"
                );
            }
        };

        match self
            .s3_client
            .put_bucket_policy(&req.bucket_name, &policy)
            .await
        {
            Ok(()) => {
                info!("put_bucket_policy tool executed successfully");
                format!(
                    "✅ **Bucket policy updated!**\n\n\
                     **Bucket:** {}\n\
                     **Statements:** {}\n\n\
                     ⚠️ **Note:** The policy takes effect immediately. Statements with a wildcard \
                     principal (\"*\") make the bucket or its objects public — use get_bucket_policy to review it.",
                    req.bucket_name, statements
                )
            }
            Err(e) => {
                error!(
                    "Failed to set policy for bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to set the policy of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • The policy is malformed, or its resources do not name this bucket\n\
                     • AWS credentials lack permission to write bucket policies\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check that \"Resource\" entries use this bucket's ARN\n\
                     3. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Remove the resource policy from an S3 bucket; access then falls back to the bucket's remaining access controls such as bucket or object ACLs",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn delete_bucket_policy(
        &self,
        Parameters(req): Parameters<DeleteBucketPolicyRequest>,
    ) -> String {
        info!(
            "Executing delete_bucket_policy tool for bucket: {}",
            req.bucket_name
        );

        match self.s3_client.delete_bucket_policy(&req.bucket_name).await {
            Ok(()) => {
                info!("delete_bucket_policy tool executed successfully");
                format!(
                    "✅ **Bucket policy removed!**\n\n\
                     **Bucket:** {}\n\n\
                     ℹ️ **Note:** Access to this bucket is now governed by its remaining access \
                     controls such as bucket or object ACLs; public ACL grants are not revoked.",
                    req.bucket_name
                )
            }
            Err(e) => {
                error!(
                    "Failed to remove policy for bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to remove the policy of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permission to write bucket policies\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Get whether an S3 bucket's policy grants public access. A bucket without a policy is reported as not public with a note that ACLs are a separate way to share a bucket",
        annotations(read_only_hint = true)
    )]
    pub async fn get_bucket_policy_status(
        &self,
        Parameters(req): Parameters<GetBucketPolicyStatusRequest>,
    ) -> String {
        info!(
            "Executing get_bucket_policy_status tool for bucket: {}",
            req.bucket_name
        );

        match self
            .s3_client
            .get_bucket_policy_status(&req.bucket_name)
            .await
        {
            Ok(result) => {
                info!("get_bucket_policy_status tool executed successfully");
                format!(
                    "✅ **Bucket policy status retrieved!**\n\n\
                     **Bucket:** {}\n\
                     **Policy set:** {}\n\
                     **Is public:** {}\n\n\
                     ℹ️ **Note:** {}",
                    result.bucket,
                    result.policy_set,
                    result.is_public,
                    policy_status::status_note(result.is_public, result.policy_set)
                )
            }
            Err(e) => {
                error!(
                    "Failed to get policy status for bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to get the policy status of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • The storage backend does not implement the policy status operation\n\
                     • AWS credentials lack permission to read the bucket configuration\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Read the policy itself with get_bucket_policy\n\
                     3. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Get the public access block configuration of an S3 bucket: the four settings that keep public ACLs and public policies out. A bucket without a configuration is reported as such; the note says which backends enforce each setting",
        annotations(read_only_hint = true)
    )]
    pub async fn get_public_access_block(
        &self,
        Parameters(req): Parameters<GetPublicAccessBlockRequest>,
    ) -> String {
        info!(
            "Executing get_public_access_block tool for bucket: {}",
            req.bucket_name
        );

        match self
            .s3_client
            .get_public_access_block(&req.bucket_name)
            .await
        {
            Ok(result) => {
                info!("get_public_access_block tool executed successfully");
                match &result.settings {
                    Some(settings) => {
                        let active = settings.active_settings();
                        let summary = if active.is_empty() {
                            "configuration set with all four settings off".to_string()
                        } else {
                            active.join(", ")
                        };
                        format!(
                            "✅ **Bucket public access block retrieved!**\n\n\
                             **Bucket:** {}\n\
                             **Settings:** {}\n\
                             • BlockPublicACLs: {}\n\
                             • IgnorePublicACLs: {}\n\
                             • BlockPublicPolicy: {}\n\
                             • RestrictPublicBuckets: {}\n\n\
                             ℹ️ **Note:** {}",
                            result.bucket,
                            summary,
                            settings.block_public_acls,
                            settings.ignore_public_acls,
                            settings.block_public_policy,
                            settings.restrict_public_buckets,
                            public_access_block::settings_note(settings)
                        )
                    }
                    None => format!(
                        "✅ **Bucket public access block retrieved!**\n\n\
                         **Bucket:** {}\n\
                         **Settings:** not configured\n\n\
                         ℹ️ **Note:** {}",
                        result.bucket,
                        public_access_block::unset_note()
                    ),
                }
            }
            Err(e) => {
                error!(
                    "Failed to get public access block configuration for bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to get the public access block configuration of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permission to read the bucket configuration\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Set the public access block configuration of an S3 bucket, replacing the current one: BlockPublicACLs, IgnorePublicACLs, BlockPublicPolicy, and RestrictPublicBuckets. BlockPublicPolicy and RestrictPublicBuckets are enforced on AWS S3 and RustFS; the ACL-side settings are enforced on AWS S3 and only stored on RustFS",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn put_public_access_block(
        &self,
        Parameters(req): Parameters<PutPublicAccessBlockRequest>,
    ) -> String {
        let settings = crate::s3_client::PublicAccessBlockSettings {
            block_public_acls: req.block_public_acls.unwrap_or(false),
            ignore_public_acls: req.ignore_public_acls.unwrap_or(false),
            block_public_policy: req.block_public_policy.unwrap_or(false),
            restrict_public_buckets: req.restrict_public_buckets.unwrap_or(false),
        };

        info!(
            "Executing put_public_access_block tool for bucket '{}': settings {:?}",
            req.bucket_name, settings
        );

        match self
            .s3_client
            .put_public_access_block(&req.bucket_name, settings)
            .await
        {
            Ok(()) => {
                info!("put_public_access_block tool executed successfully");
                format!(
                    "✅ **Bucket public access block updated!**\n\n\
                     **Bucket:** {}\n\
                     • BlockPublicACLs: {}\n\
                     • IgnorePublicACLs: {}\n\
                     • BlockPublicPolicy: {}\n\
                     • RestrictPublicBuckets: {}\n\n\
                     ℹ️ **Note:** {}",
                    req.bucket_name,
                    settings.block_public_acls,
                    settings.ignore_public_acls,
                    settings.block_public_policy,
                    settings.restrict_public_buckets,
                    public_access_block::settings_note(&settings)
                )
            }
            Err(e) => {
                error!(
                    "Failed to set public access block configuration for bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to set the public access block configuration of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permission to change the bucket configuration\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Read the current configuration with get_public_access_block\n\
                     3. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Remove the public access block configuration of an S3 bucket, so public access is again whatever the bucket's ACLs and policy grant",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn delete_public_access_block(
        &self,
        Parameters(req): Parameters<DeletePublicAccessBlockRequest>,
    ) -> String {
        info!(
            "Executing delete_public_access_block tool for bucket: {}",
            req.bucket_name
        );

        match self
            .s3_client
            .delete_public_access_block(&req.bucket_name)
            .await
        {
            Ok(()) => {
                info!("delete_public_access_block tool executed successfully");
                format!(
                    "✅ **Bucket public access block removed!**\n\n\
                     **Bucket:** {}\n\n\
                     ℹ️ **Note:** {}",
                    req.bucket_name,
                    public_access_block::delete_note()
                )
            }
            Err(e) => {
                error!(
                    "Failed to delete public access block configuration for bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to delete the public access block configuration of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permission to change the bucket configuration\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Read the current configuration with get_public_access_block\n\
                     3. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Get the ownership controls of an S3 bucket: who owns the objects uploaded to it (BucketOwnerPreferred, ObjectWriter, or BucketOwnerEnforced, which is where ACLs are off). A bucket without controls is reported as such; the note says which backends enforce the setting",
        annotations(read_only_hint = true)
    )]
    pub async fn get_bucket_ownership_controls(
        &self,
        Parameters(req): Parameters<GetBucketOwnershipControlsRequest>,
    ) -> String {
        info!(
            "Executing get_bucket_ownership_controls tool for bucket: {}",
            req.bucket_name
        );

        match self
            .s3_client
            .get_bucket_ownership_controls(&req.bucket_name)
            .await
        {
            Ok(result) => {
                info!("get_bucket_ownership_controls tool executed successfully");
                match &result {
                    Some(controls) => format!(
                        "✅ **Bucket ownership controls retrieved!**\n\n\
                         **Bucket:** {}\n\
                         **Object ownership:** {}\n\
                         **ACLs enabled:** {}\n\n\
                         ℹ️ **Note:** {}",
                        controls.bucket,
                        controls.object_ownership.as_str(),
                        controls.object_ownership.acls_enabled(),
                        ownership_controls::ownership_note(controls.object_ownership)
                    ),
                    None => format!(
                        "✅ **Bucket ownership controls retrieved!**\n\n\
                         **Bucket:** {}\n\
                         **Object ownership:** not configured\n\n\
                         ℹ️ **Note:** {}",
                        req.bucket_name,
                        ownership_controls::unset_note()
                    ),
                }
            }
            Err(e) => {
                error!(
                    "Failed to get ownership controls for bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to get the ownership controls of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • The storage backend does not implement ownership controls: MinIO does not and answers NotImplemented\n\
                     • AWS credentials lack permission to read the bucket configuration\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Set the ownership controls of an S3 bucket: who owns the objects uploaded to it. BucketOwnerEnforced turns ACLs off for the bucket (the default of new AWS S3 buckets); the ACL tools then have no effect there. Only AWS S3 enforces the setting; MinIO and RustFS answer NotImplemented",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn put_bucket_ownership_controls(
        &self,
        Parameters(req): Parameters<PutBucketOwnershipControlsRequest>,
    ) -> String {
        info!(
            "Executing put_bucket_ownership_controls tool for bucket '{}': {}",
            req.bucket_name,
            req.object_ownership.as_str()
        );

        match self
            .s3_client
            .put_bucket_ownership_controls(&req.bucket_name, req.object_ownership)
            .await
        {
            Ok(()) => {
                info!("put_bucket_ownership_controls tool executed successfully");
                format!(
                    "✅ **Bucket ownership controls updated!**\n\n\
                     **Bucket:** {}\n\
                     **Object ownership:** {}\n\
                     **ACLs enabled:** {}\n\n\
                     ℹ️ **Note:** {}",
                    req.bucket_name,
                    req.object_ownership.as_str(),
                    req.object_ownership.acls_enabled(),
                    ownership_controls::ownership_note(req.object_ownership)
                )
            }
            Err(e) => {
                error!(
                    "Failed to set ownership controls for bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to set the ownership controls of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • The storage backend does not implement ownership controls: MinIO does not and answers NotImplemented\n\
                     • AWS credentials lack permission to change the bucket configuration\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Read the current setting with get_bucket_ownership_controls\n\
                     3. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Remove the ownership controls of an S3 bucket, so the bucket falls back to the ownership behavior its creation defaulted to. Only AWS S3 enforces the setting; MinIO and RustFS answer NotImplemented",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn delete_bucket_ownership_controls(
        &self,
        Parameters(req): Parameters<DeleteBucketOwnershipControlsRequest>,
    ) -> String {
        info!(
            "Executing delete_bucket_ownership_controls tool for bucket: {}",
            req.bucket_name
        );

        match self
            .s3_client
            .delete_bucket_ownership_controls(&req.bucket_name)
            .await
        {
            Ok(()) => {
                info!("delete_bucket_ownership_controls tool executed successfully");
                format!(
                    "✅ **Bucket ownership controls removed!**\n\n\
                     **Bucket:** {}\n\n\
                     ℹ️ **Note:** The bucket falls back to the ownership behavior its creation defaulted to; read the setting back with get_bucket_ownership_controls and check the bucket's ACLs before relying on who owns what.",
                    req.bucket_name
                )
            }
            Err(e) => {
                error!(
                    "Failed to delete ownership controls for bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to delete the ownership controls of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • The storage backend does not implement ownership controls: MinIO does not and answers NotImplemented\n\
                     • AWS credentials lack permission to change the bucket configuration\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Read the current setting with get_bucket_ownership_controls\n\
                     3. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Get who pays for the requests to an S3 bucket: the bucket owner (the S3 default) or the requester. Only AWS S3 enforces requester pays; the note says when the storage backend only stores the setting",
        annotations(read_only_hint = true)
    )]
    pub async fn get_bucket_request_payment(
        &self,
        Parameters(req): Parameters<GetBucketRequestPaymentRequest>,
    ) -> String {
        info!(
            "Executing get_bucket_request_payment tool for bucket: {}",
            req.bucket_name
        );

        match self
            .s3_client
            .get_bucket_request_payment(&req.bucket_name)
            .await
        {
            Ok(result) => {
                info!("get_bucket_request_payment tool executed successfully");
                format!(
                    "✅ **Bucket request payment retrieved!**\n\n\
                     **Bucket:** {}\n\
                     **Payer:** {}\n\n\
                     ℹ️ **Note:** {}",
                    result.bucket,
                    result.payer.as_str(),
                    request_payment::payer_note(result.payer)
                )
            }
            Err(e) => {
                error!(
                    "Failed to get request payment configuration for bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to get the request payment configuration of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • The storage backend does not implement the requester pays configuration: MinIO does not and answers NotImplemented\n\
                     • AWS credentials lack permission to read the bucket configuration\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Set who pays for the requests to an S3 bucket: the bucket owner (the S3 default), or the requester. Only AWS S3 enforces requester pays, where callers then must authenticate and cover the request and data-transfer costs and anonymous access is disabled; RustFS stores the setting without enforcing it, so it does not restrict access there",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn put_bucket_request_payment(
        &self,
        Parameters(req): Parameters<PutBucketRequestPaymentRequest>,
    ) -> String {
        info!(
            "Executing put_bucket_request_payment tool for bucket '{}': payer {}",
            req.bucket_name,
            req.payer.label()
        );

        match self
            .s3_client
            .put_bucket_request_payment(&req.bucket_name, req.payer)
            .await
        {
            Ok(()) => {
                info!("put_bucket_request_payment tool executed successfully");
                format!(
                    "✅ **Bucket request payment updated!**\n\n\
                     **Bucket:** {}\n\
                     **Payer:** {}\n\n\
                     ℹ️ **Note:** {}",
                    req.bucket_name,
                    req.payer.as_str(),
                    request_payment::payer_note(req.payer)
                )
            }
            Err(e) => {
                error!(
                    "Failed to set request payment configuration for bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to set the request payment configuration of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • The storage backend does not implement the requester pays configuration: MinIO does not and answers NotImplemented\n\
                     • AWS credentials lack permission to change the bucket configuration\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Read the current setting with get_bucket_request_payment\n\
                     3. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Get the transfer acceleration configuration of an S3 bucket: whether requests can use the acceleration endpoints. A bucket that never had a configuration is reported as such. Only AWS S3 serves acceleration endpoints; the note says when the storage backend only stores the setting",
        annotations(read_only_hint = true)
    )]
    pub async fn get_bucket_accelerate_configuration(
        &self,
        Parameters(req): Parameters<GetBucketAccelerateConfigurationRequest>,
    ) -> String {
        info!(
            "Executing get_bucket_accelerate_configuration tool for bucket: {}",
            req.bucket_name
        );

        match self
            .s3_client
            .get_bucket_accelerate_configuration(&req.bucket_name)
            .await
        {
            Ok(result) => {
                info!("get_bucket_accelerate_configuration tool executed successfully");
                let (status_line, note) = match result.status {
                    Some(status) => (status.as_str().to_string(), accelerate::status_note(status)),
                    None => ("not configured".to_string(), accelerate::unset_note()),
                };
                format!(
                    "✅ **Bucket accelerate configuration retrieved!**\n\n\
                     **Bucket:** {}\n\
                     **Status:** {}\n\n\
                     ℹ️ **Note:** {}",
                    result.bucket, status_line, note
                )
            }
            Err(e) => {
                error!(
                    "Failed to get accelerate configuration for bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to get the accelerate configuration of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • The storage backend does not implement reading transfer acceleration\n\
                     • AWS credentials lack permission to read the bucket configuration\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Set the transfer acceleration status of an S3 bucket: Enabled or Suspended. Enabling acceleration on AWS S3 routes transfers over the AWS edge network and bills accelerated data-transfer charges; RustFS stores the setting without serving acceleration endpoints, and MinIO answers NotImplemented",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn put_bucket_accelerate_configuration(
        &self,
        Parameters(req): Parameters<PutBucketAccelerateConfigurationRequest>,
    ) -> String {
        info!(
            "Executing put_bucket_accelerate_configuration tool for bucket '{}': status {}",
            req.bucket_name,
            req.status.as_str()
        );

        match self
            .s3_client
            .put_bucket_accelerate_configuration(&req.bucket_name, req.status)
            .await
        {
            Ok(()) => {
                info!("put_bucket_accelerate_configuration tool executed successfully");
                format!(
                    "✅ **Bucket accelerate configuration updated!**\n\n\
                     **Bucket:** {}\n\
                     **Status:** {}\n\n\
                     ℹ️ **Note:** {}",
                    req.bucket_name,
                    req.status.as_str(),
                    accelerate::status_note(req.status)
                )
            }
            Err(e) => {
                error!(
                    "Failed to set accelerate configuration for bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to set the accelerate configuration of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • The storage backend does not implement transfer acceleration: MinIO does not and answers NotImplemented\n\
                     • AWS credentials lack permission to change the bucket configuration\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Read the current setting with get_bucket_accelerate_configuration\n\
                     3. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "List all S3 buckets accessible with the configured credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn list_buckets(&self, Parameters(req): Parameters<ListBucketsRequest>) -> String {
        info!("Executing list_buckets tool");

        let options = ListBucketsOptions {
            prefix: req.prefix.clone(),
            max_buckets: req.max_buckets,
            continuation_token: req.continuation_token.clone(),
            bucket_region: req.bucket_region.clone(),
        };

        match self.s3_client.list_buckets(&options).await {
            Ok(mut page) => {
                if self.guard.allowed_buckets().is_some() {
                    page.buckets
                        .retain(|bucket| self.guard.is_bucket_allowed(&bucket.name));
                }

                debug!("Successfully retrieved {} buckets", page.buckets.len());

                if page.buckets.is_empty() && !page.is_truncated {
                    if let Some(allowed) = self.guard.allowed_buckets() {
                        return format!(
                            "No S3 buckets found matching the --allowed-buckets allowlist ({}).",
                            allowed.join(", ")
                        );
                    }
                    return "No S3 buckets found. The AWS credentials may not have access to any buckets, no buckets match the prefix, or no buckets exist in this account.".to_string();
                }

                let mut result_text = format!("Found {} S3 bucket(s):\n\n", page.buckets.len());

                for (index, bucket) in page.buckets.iter().enumerate() {
                    result_text.push_str(&format!("{}. **{}**", index + 1, bucket.name));

                    if let Some(ref creation_date) = bucket.creation_date {
                        result_text.push_str(&format!("\n   - Created: {creation_date}"));
                    }
                    result_text.push_str("\n\n");
                }

                result_text.push_str("---\n");
                result_text.push_str(&format!(
                    "Total buckets on this page: {}\n",
                    page.buckets.len()
                ));
                if page.is_truncated {
                    result_text.push_str(
                        "The listing was truncated: pass the next_continuation_token below as continuation_token to fetch the next page.\n",
                    );
                    if let Some(ref token) = page.next_continuation_token {
                        result_text.push_str(&format!("**next_continuation_token:** {token}\n"));
                    }
                }
                if let Some(allowed) = self.guard.allowed_buckets() {
                    result_text.push_str(&format!(
                        "Note: Filtered by --allowed-buckets ({}).\n",
                        allowed.join(", ")
                    ));
                }
                result_text.push_str(
                    "Note: Only buckets accessible with the current AWS credentials are shown.",
                );

                info!("list_buckets tool executed successfully");
                result_text
            }
            Err(e) => {
                error!("Failed to list buckets: {:?}", e);

                format!(
                    "Failed to list S3 buckets: {e:#}\n\nPossible causes:\n\
                     • AWS credentials are not set or invalid\n\
                     • Network connectivity issues\n\
                     • AWS region is not set correctly\n\
                     • Insufficient permissions to list buckets\n\
                     • Custom endpoint is misconfigured\n\n\
                     Please verify your AWS configuration and try again."
                )
            }
        }
    }

    #[tool(
        description = "Get the lifecycle rules of an S3 bucket: when objects expire, move to another storage class, or get cleaned up. Returns a readable summary plus the rules as JSON, which can be edited and sent back through put_bucket_lifecycle",
        annotations(read_only_hint = true)
    )]
    pub async fn get_bucket_lifecycle(
        &self,
        Parameters(req): Parameters<GetBucketLifecycleRequest>,
    ) -> String {
        info!(
            "Executing get_bucket_lifecycle tool for bucket: {}",
            req.bucket_name
        );

        match self.s3_client.get_bucket_lifecycle(&req.bucket_name).await {
            Ok(result) => {
                info!("get_bucket_lifecycle tool executed successfully");

                if result.rules.is_empty() {
                    return format!(
                        "✅ **Bucket lifecycle retrieved!**\n\n\
                         **Bucket:** {}\n\n\
                         ℹ️ **Note:** No lifecycle configuration is set for this bucket; objects are kept until they are deleted by hand.",
                        result.bucket
                    );
                }

                let rules_json = match serde_json::to_string_pretty(&result.rules) {
                    Ok(json) => json,
                    Err(e) => {
                        error!(
                            "Failed to render the lifecycle rules of bucket '{}': {:?}",
                            req.bucket_name, e
                        );
                        return format!(
                            "❌ **Failed to render the lifecycle rules as JSON**\n\n\
                                 **Error:** {e:#}"
                        );
                    }
                };

                format!(
                    "✅ **Bucket lifecycle retrieved!**\n\n\
                     **Bucket:** {}\n\
                     **Rules:** {}\n\n{}\n\
                     **Rules as JSON** (edit them and pass the result to put_bucket_lifecycle):\n```json\n{}\n```\n",
                    result.bucket,
                    result.rules.len(),
                    lifecycle::summarize_rules(&result.rules),
                    rules_json
                )
            }
            Err(e) => {
                error!(
                    "Failed to get lifecycle configuration for bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to get the lifecycle configuration of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permission to read the bucket configuration\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Set the lifecycle rules of an S3 bucket from a list of rules, replacing the current configuration. Rules can expire objects, move them to another storage class, expire or transition noncurrent versions, and discard incomplete multipart uploads. Expiration permanently deletes data",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn put_bucket_lifecycle(
        &self,
        Parameters(req): Parameters<PutBucketLifecycleRequest>,
    ) -> String {
        info!(
            "Executing put_bucket_lifecycle tool for bucket '{}': {} rule(s)",
            req.bucket_name,
            req.rules.len()
        );

        match self
            .s3_client
            .put_bucket_lifecycle(&req.bucket_name, &req.rules)
            .await
        {
            Ok(()) => {
                info!("put_bucket_lifecycle tool executed successfully");
                format!(
                    "✅ **Bucket lifecycle updated!**\n\n\
                     **Bucket:** {}\n\
                     **Rules:** {}\n\n{}\n\
                     ⚠️ **Note:** The rules take effect immediately. Expiration actions permanently \
                     delete objects and cannot be undone.",
                    req.bucket_name,
                    req.rules.len(),
                    lifecycle::summarize_rules(&req.rules)
                )
            }
            Err(e) => {
                error!(
                    "Failed to set lifecycle configuration for bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to set the lifecycle configuration of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • A rule is malformed, e.g. an expiration with both days and date\n\
                     • A transition names a storage class the storage backend does not offer\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permission to change the bucket configuration\n\n\
                     **Troubleshooting steps:**\n\
                     1. Read the current rules with get_bucket_lifecycle and compare them\n\
                     2. Check your AWS credentials and permissions\n\
                     3. Ensure the bucket name is correct",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Remove every lifecycle rule from an S3 bucket; objects are then kept until they are deleted by hand",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn delete_bucket_lifecycle(
        &self,
        Parameters(req): Parameters<DeleteBucketLifecycleRequest>,
    ) -> String {
        info!(
            "Executing delete_bucket_lifecycle tool for bucket: {}",
            req.bucket_name
        );

        match self
            .s3_client
            .delete_bucket_lifecycle(&req.bucket_name)
            .await
        {
            Ok(()) => {
                info!("delete_bucket_lifecycle tool executed successfully");
                format!(
                    "✅ **Bucket lifecycle removed!**\n\n\
                     **Bucket:** {}\n\n\
                     ℹ️ **Note:** Objects in this bucket are now kept until they are deleted by hand.",
                    req.bucket_name
                )
            }
            Err(e) => {
                error!(
                    "Failed to remove lifecycle configuration for bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to remove the lifecycle configuration of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permission to change the bucket configuration\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Get the replication configuration of an S3 bucket: the role used for copying (an IAM role on AWS S3; the ARN of a replication target configured on the server on MinIO and RustFS), and the rules deciding which object versions are copied to which destination bucket. Returns a readable summary plus the rules as JSON, which can be edited and sent back through put_bucket_replication",
        annotations(read_only_hint = true)
    )]
    pub async fn get_bucket_replication(
        &self,
        Parameters(req): Parameters<GetBucketReplicationRequest>,
    ) -> String {
        info!(
            "Executing get_bucket_replication tool for bucket: {}",
            req.bucket_name
        );

        match self
            .s3_client
            .get_bucket_replication(&req.bucket_name)
            .await
        {
            Ok(result) => {
                info!("get_bucket_replication tool executed successfully");

                if result.rules.is_empty() {
                    return format!(
                        "✅ **Bucket replication retrieved!**\n\n\
                         **Bucket:** {}\n\n\
                         ℹ️ **Note:** No replication configuration is set for this bucket; object versions stay in this bucket only.",
                        result.bucket
                    );
                }

                let rules_json = match serde_json::to_string_pretty(&result.rules) {
                    Ok(json) => json,
                    Err(e) => {
                        error!(
                            "Failed to render the replication rules of bucket '{}': {:?}",
                            req.bucket_name, e
                        );
                        return format!(
                            "❌ **Failed to render the replication rules as JSON**\n\n\
                                 **Error:** {e:#}"
                        );
                    }
                };

                format!(
                    "✅ **Bucket replication retrieved!**\n\n\
                     **Bucket:** {}\n\
                     **Role:** {}\n\
                     **Rules:** {}\n\n{}\n{}\
                     **Rules as JSON** (edit them and pass the result to put_bucket_replication):\n```json\n{}\n```\n",
                    result.bucket,
                    result.role.as_deref().unwrap_or("(none)"),
                    result.rules.len(),
                    replication::summarize_rules(&result.rules),
                    replication::unmodeled_settings_warning(&result.unmodeled_settings),
                    rules_json
                )
            }
            Err(e) => {
                error!(
                    "Failed to get replication configuration for bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to get the replication configuration of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permission to read the bucket configuration\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Set the replication configuration of an S3 bucket from a role and a list of rules, replacing the current configuration. Rules copy object versions to another bucket, selected by prefix and tags. On AWS S3 the role is an IAM role; on MinIO and RustFS it is the ARN of a replication target configured on the server. The source bucket needs versioning enabled (put_bucket_versioning), and rules only copy new object versions unless they enable existing_object_replication",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn put_bucket_replication(
        &self,
        Parameters(req): Parameters<PutBucketReplicationRequest>,
    ) -> String {
        info!(
            "Executing put_bucket_replication tool for bucket '{}': {} rule(s)",
            req.bucket_name,
            req.rules.len()
        );

        match self
            .s3_client
            .put_bucket_replication(&req.bucket_name, &req.role, &req.rules)
            .await
        {
            Ok(()) => {
                info!("put_bucket_replication tool executed successfully");
                format!(
                    "✅ **Bucket replication updated!**\n\n\
                     **Bucket:** {}\n\
                     **Role:** {}\n\
                     **Rules:** {}\n\n{}\n\
                     ⚠️ **Note:** Replication starts copying new object versions immediately. \
                     Versions that already exist are only copied by rules with existing_object_replication on, \
                     and the destination buckets keep growing until their lifecycle rules expire the copies.",
                    req.bucket_name,
                    req.role,
                    req.rules.len(),
                    replication::summarize_rules(&req.rules)
                )
            }
            Err(e) => {
                error!(
                    "Failed to set replication configuration for bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to set the replication configuration of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • A rule is malformed: a destination equal to the source bucket, a priority used twice (a rule without one counts as 0), or delete_marker_replication on a rule that selects by a single tag\n\
                     • The bucket does not have versioning enabled, which MinIO and RustFS require before replication can be configured\n\
                     • On MinIO and RustFS, the role does not name a replication target configured on the server (they answer InvalidRequest: stale target, or replication target configuration not found)\n\
                     • The configuration names a field or a storage class the storage backend does not support: RustFS keeps STANDARD copies only and refuses metrics, replication time control, access control translation, encryption configuration, and the destination account\n\
                     • The current configuration holds settings this tool does not model, so the bucket was refused\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permission to change the bucket configuration\n\n\
                     **Troubleshooting steps:**\n\
                     1. Read the current rules with get_bucket_replication and compare them\n\
                     2. Check the versioning state of the source bucket with get_bucket_versioning\n\
                     3. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Remove every replication rule written through S3 from a bucket, then read the configuration back to report what the storage backend kept: on RustFS, the rules a site replication manages stay in effect. Copies that already reached the destination buckets stay there",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn delete_bucket_replication(
        &self,
        Parameters(req): Parameters<DeleteBucketReplicationRequest>,
    ) -> String {
        info!(
            "Executing delete_bucket_replication tool for bucket: {}",
            req.bucket_name
        );

        match self
            .s3_client
            .delete_bucket_replication(&req.bucket_name)
            .await
        {
            Ok(removal) => {
                info!("delete_bucket_replication tool executed successfully");
                replication::removal_text(&removal, &req.bucket_name)
            }
            Err(e) => {
                error!(
                    "Failed to remove replication configuration for bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to remove the replication configuration of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permission to change the bucket configuration\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Get the server access logging configuration of an S3 bucket: the log target bucket requests are recorded to, and the key prefix they are stored under",
        annotations(read_only_hint = true)
    )]
    pub async fn get_bucket_logging(
        &self,
        Parameters(req): Parameters<GetBucketLoggingRequest>,
    ) -> String {
        info!(
            "Executing get_bucket_logging tool for bucket: {}",
            req.bucket_name
        );

        match self.s3_client.get_bucket_logging(&req.bucket_name).await {
            Ok(result) => {
                let Some(configuration) = result.configuration else {
                    info!(
                        "get_bucket_logging tool executed successfully: access logging is off for bucket '{}'",
                        req.bucket_name
                    );
                    return format!(
                        "✅ **Bucket logging configuration retrieved!**\n\n\
                         **Bucket:** {}\n\n\
                         ℹ️ **Note:** Access logging is not enabled for this bucket, so requests to it are not recorded. Enable it with put_bucket_logging.",
                        result.bucket
                    );
                };

                info!(
                    "get_bucket_logging tool executed successfully for bucket '{}'",
                    req.bucket_name
                );

                // Settings this tool does not model are named, so a caller
                // knows put_bucket_logging would drop them.
                let warning = if result.unshown_settings.is_empty() {
                    String::new()
                } else {
                    format!(
                        "\n⚠️ **Warning:** The configuration also holds settings this tool does not show: {}. put_bucket_logging replaces the whole configuration and would drop them.",
                        result.unshown_settings.join(", ")
                    )
                };

                format!(
                    "✅ **Bucket logging configuration retrieved!**\n\n\
                     **Bucket:** {}\n\
                     {}\n\
                     {}\
                     ℹ️ **Note:** Requests to this bucket are recorded as objects in the log target bucket. On AWS, the target bucket needs a bucket policy that lets the S3 logging service write to it (put_bucket_policy). Storage backends differ in whether they deliver the logs: RustFS 1.0.6 stores this configuration without writing log objects.",
                    result.bucket,
                    configuration.summary(),
                    warning
                )
            }
            Err(e) => {
                error!(
                    "Failed to get the logging configuration of bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to get the logging configuration of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permission to read the bucket configuration (s3:GetBucketLogging)\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Enable server access logging for an S3 bucket: its requests are then recorded as objects in a log target bucket, under an optional key prefix (storage backends differ in whether they deliver the logs; RustFS 1.0.6 stores the configuration without writing log objects)",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn put_bucket_logging(
        &self,
        Parameters(req): Parameters<PutBucketLoggingRequest>,
    ) -> String {
        info!(
            "Executing put_bucket_logging tool for bucket '{}' into bucket '{}'",
            req.bucket_name, req.target_bucket
        );

        let configuration = crate::s3_client::LoggingConfiguration {
            target_bucket: req.target_bucket,
            target_prefix: req.target_prefix,
        };

        match self
            .s3_client
            .put_bucket_logging(&req.bucket_name, &configuration)
            .await
        {
            Ok(()) => {
                info!(
                    "put_bucket_logging tool executed successfully for bucket '{}'",
                    req.bucket_name
                );
                format!(
                    "✅ **Bucket logging configuration updated!**\n\n\
                     **Bucket:** {}\n\
                     {}\n\
                     ℹ️ **Note:** Requests to this bucket are recorded as objects in the log target bucket, which keeps growing until the logs are removed or expired (put_bucket_lifecycle on the target bucket can expire them). On AWS, the target bucket needs a bucket policy that lets the S3 logging service write to it (put_bucket_policy). Storage backends differ in whether they deliver the logs: RustFS 1.0.6 stores this configuration without writing log objects.",
                    req.bucket_name,
                    configuration.summary()
                )
            }
            Err(e) => {
                error!(
                    "Failed to set the logging configuration of bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to update the logging configuration of S3 bucket '{}'**\n\n\
                     **Log Target Bucket:** {}\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • No log target bucket was given\n\
                     • The log target bucket does not exist, or lies in another region (on AWS it must be in the same region as the source bucket)\n\
                     • The log target bucket does not allow the logging service to write to it (on AWS through its bucket policy)\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permission to change the bucket configuration (s3:PutBucketLogging)\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket and the log target bucket exist using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, configuration.target_bucket, e
                )
            }
        }
    }

    #[tool(
        description = "Disable server access logging for an S3 bucket; requests to it are then no longer recorded. Logs that were already written stay in the log target bucket",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn delete_bucket_logging(
        &self,
        Parameters(req): Parameters<DeleteBucketLoggingRequest>,
    ) -> String {
        info!(
            "Executing delete_bucket_logging tool for bucket: {}",
            req.bucket_name
        );

        match self.s3_client.delete_bucket_logging(&req.bucket_name).await {
            Ok(removed) => {
                info!(
                    "delete_bucket_logging tool executed successfully for bucket '{}' (removed: {removed})",
                    req.bucket_name
                );
                if removed {
                    format!(
                        "✅ **Bucket logging configuration removed!**\n\n\
                         **Bucket:** {}\n\n\
                         ℹ️ **Note:** Requests to this bucket are no longer recorded. Logs that were already written stay in the log target bucket.",
                        req.bucket_name
                    )
                } else {
                    format!(
                        "✅ **Bucket logging is not configured!**\n\n\
                         **Bucket:** {}\n\n\
                         ℹ️ **Note:** No logging configuration was set on this bucket, so there was nothing to remove.",
                        req.bucket_name
                    )
                }
            }
            Err(e) => {
                error!(
                    "Failed to remove the logging configuration of bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to remove the logging configuration of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permission to change the bucket configuration (s3:PutBucketLogging)\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "List objects in a specific S3 bucket with optional prefix filtering, directory-style browsing (delimiter), and pagination (max_keys + continuation token)",
        annotations(read_only_hint = true)
    )]
    pub async fn list_objects(&self, Parameters(req): Parameters<ListObjectsRequest>) -> String {
        info!(
            "Executing list_objects tool for bucket: {}",
            req.bucket_name
        );

        // The S3 ListObjectsV2 API accepts at most 1000 keys per page.
        let max_keys = req.max_keys.map(|keys| keys.clamp(1, 1000));

        let options = ListObjectsOptions {
            prefix: req.prefix.clone(),
            delimiter: req.delimiter.clone(),
            max_keys,
            continuation_token: req.continuation_token.clone(),
            start_after: req.start_after.clone(),
            encoding_type: req.encoding_type.clone(),
            fetch_owner: req.fetch_owner,
        };

        match self
            .s3_client
            .list_objects_v2(&req.bucket_name, options)
            .await
        {
            Ok(result) => {
                debug!(
                    "Successfully retrieved {} objects and {} common prefixes from bucket '{}'",
                    result.objects.len(),
                    result.common_prefixes.len(),
                    req.bucket_name
                );

                if result.objects.is_empty() && result.common_prefixes.is_empty() {
                    let prefix_msg = req
                        .prefix
                        .as_ref()
                        .map(|p| format!(" with prefix '{p}'"))
                        .unwrap_or_default();
                    return format!(
                        "No objects found in bucket '{}'{prefix_msg}. The bucket may be empty or the prefix may not match any objects.",
                        req.bucket_name
                    );
                }

                let mut result_text = format!(
                    "Found {} object(s) in bucket **{}**",
                    result.key_count, req.bucket_name
                );

                if let Some(ref p) = req.prefix {
                    result_text.push_str(&format!(" with prefix '{p}'"));
                }
                result_text.push_str(":\n\n");

                if !result.common_prefixes.is_empty() {
                    result_text.push_str("**Directories:**\n");
                    for (index, prefix) in result.common_prefixes.iter().enumerate() {
                        result_text.push_str(&format!("{}. 📁 {prefix}\n", index + 1));
                    }
                    result_text.push('\n');
                }

                if !result.objects.is_empty() {
                    result_text.push_str("**Objects:**\n");
                    for (index, obj) in result.objects.iter().enumerate() {
                        result_text.push_str(&format!("{}. **{}**\n", index + 1, obj.key));

                        if let Some(size) = obj.size {
                            result_text.push_str(&format!("   - Size: {size} bytes\n"));
                        }

                        if let Some(ref last_modified) = obj.last_modified {
                            result_text.push_str(&format!("   - Last Modified: {last_modified}\n"));
                        }

                        if let Some(ref etag) = obj.etag {
                            result_text.push_str(&format!("   - ETag: {etag}\n"));
                        }

                        if let Some(ref storage_class) = obj.storage_class {
                            result_text.push_str(&format!("   - Storage Class: {storage_class}\n"));
                        }

                        if let Some(ref owner) = obj.owner {
                            result_text.push_str(&format!("   - Owner: {owner}\n"));
                        }

                        result_text.push('\n');
                    }
                }

                if result.is_truncated {
                    result_text.push_str("**Note:** Results are truncated. ");
                    if let Some(ref token) = result.next_continuation_token {
                        result_text.push_str(&format!(
                            "Call this tool again with continuation_token=\"{token}\" to fetch the next page.\n"
                        ));
                    }
                    result_text.push('\n');
                }

                result_text.push_str("---\n");
                result_text.push_str(&format!(
                    "Total: {} object(s), {} directory/ies",
                    result.objects.len(),
                    result.common_prefixes.len()
                ));

                if let Some(max_keys) = result.max_keys {
                    result_text.push_str(&format!(", Max keys: {max_keys}"));
                }

                info!(
                    "list_objects tool executed successfully for bucket '{}'",
                    req.bucket_name
                );
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to list objects in bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "Failed to list objects in S3 bucket '{}': {}\n\nPossible causes:\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permissions to list objects in this bucket\n\
                     • Network connectivity issues\n\
                     • Custom endpoint is misconfigured\n\
                     • Bucket name contains invalid characters\n\n\
                     Please verify the bucket name, your AWS configuration, and permissions.",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "List objects in a specific S3 bucket with the legacy ListObjects V1 API: optional prefix filtering, directory-style browsing (delimiter), and marker pagination (max_keys + marker). Prefer list_objects unless a client or a backend integration requires the V1 wire format",
        annotations(read_only_hint = true)
    )]
    pub async fn list_objects_v1(
        &self,
        Parameters(req): Parameters<ListObjectsV1Request>,
    ) -> String {
        info!(
            "Executing list_objects_v1 tool for bucket: {}",
            req.bucket_name
        );

        // The legacy listing pages at most 1000 keys per request, the way
        // its V2 successor does.
        let max_keys = req.max_keys.map(|keys| keys.clamp(1, 1000));

        let options = ListObjectsV1Options {
            prefix: req.prefix.clone(),
            delimiter: req.delimiter.clone(),
            max_keys,
            marker: req.marker.clone(),
            encoding_type: req.encoding_type.clone(),
        };

        match self
            .s3_client
            .list_objects_v1(&req.bucket_name, options)
            .await
        {
            Ok(result) => {
                debug!(
                    "Successfully retrieved {} objects and {} common prefixes from bucket '{}' (V1)",
                    result.objects.len(),
                    result.common_prefixes.len(),
                    req.bucket_name
                );

                if result.objects.is_empty() && result.common_prefixes.is_empty() {
                    let prefix_msg = req
                        .prefix
                        .as_ref()
                        .map(|p| format!(" with prefix '{p}'"))
                        .unwrap_or_default();
                    return format!(
                        "No objects found in bucket '{}'{prefix_msg}. The bucket may be empty or the prefix may not match any objects.",
                        req.bucket_name
                    );
                }

                let mut result_text = format!(
                    "Found {} object(s) in bucket **{}**",
                    result.objects.len(),
                    req.bucket_name
                );

                if let Some(ref p) = req.prefix {
                    result_text.push_str(&format!(" with prefix '{p}'"));
                }
                result_text.push_str(" (ListObjects V1):\n\n");

                if !result.common_prefixes.is_empty() {
                    result_text.push_str("**Directories:**\n");
                    for (index, prefix) in result.common_prefixes.iter().enumerate() {
                        result_text.push_str(&format!("{}. 📁 {prefix}\n", index + 1));
                    }
                    result_text.push('\n');
                }

                for (index, obj) in result.objects.iter().enumerate() {
                    result_text.push_str(&format!("{}. **{}**\n", index + 1, obj.key));

                    if let Some(size) = obj.size {
                        result_text.push_str(&format!("   - Size: {size} bytes\n"));
                    }

                    if let Some(ref last_modified) = obj.last_modified {
                        result_text.push_str(&format!("   - Last Modified: {last_modified}\n"));
                    }

                    if let Some(ref etag) = obj.etag {
                        result_text.push_str(&format!("   - ETag: {etag}\n"));
                    }

                    if let Some(ref storage_class) = obj.storage_class {
                        result_text.push_str(&format!("   - Storage Class: {storage_class}\n"));
                    }

                    if let Some(ref owner) = obj.owner {
                        result_text.push_str(&format!("   - Owner: {owner}\n"));
                    }

                    result_text.push('\n');
                }

                if result.is_truncated {
                    // A V1 page continues from a marker, not a token: the
                    // backend's NextMarker, or — when it sends none, which
                    // it only does with a delimiter — the lexicographically
                    // greatest returned key or prefix. The greatest one is
                    // the only entry a marker can resume after: a mixed
                    // page of `a.txt` and `b/` repeats `b/` if the fallback
                    // settled for `a.txt`.
                    let last_key = result.objects.last().map(|obj| obj.key.as_str());
                    let last_prefix = result.common_prefixes.last().map(String::as_str);
                    let fallback = [last_key, last_prefix]
                        .into_iter()
                        .flatten()
                        .max()
                        .map(str::to_string);
                    let next_marker = result.next_marker.clone().or(fallback);
                    result_text.push_str("**Note:** Results are truncated. ");
                    match next_marker {
                        Some(marker) => result_text.push_str(&format!(
                            "Call this tool again with marker=\"{marker}\" to fetch the next page.\n"
                        )),
                        None => result_text.push_str(
                            "Call this tool again with a later marker to fetch the next page.\n",
                        ),
                    }
                    result_text.push('\n');
                }

                result_text.push_str("---\n");
                result_text.push_str(&format!(
                    "Total: {} object(s), {} directory/ies",
                    result.objects.len(),
                    result.common_prefixes.len()
                ));

                if let Some(max_keys) = result.max_keys {
                    result_text.push_str(&format!(", Max keys: {max_keys}"));
                }

                info!(
                    "list_objects_v1 tool executed successfully for bucket '{}'",
                    req.bucket_name
                );
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to list objects (V1) in bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "Failed to list objects in S3 bucket '{}' (ListObjects V1): {}\n\nPossible causes:\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permissions to list objects in this bucket\n\
                     • Network connectivity issues\n\
                     • Custom endpoint is misconfigured\n\
                     • Bucket name contains invalid characters\n\n\
                     Please verify the bucket name, your AWS configuration, and permissions.",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Get the versioning configuration of an S3 bucket: enabled, suspended, or never enabled",
        annotations(read_only_hint = true)
    )]
    pub async fn get_bucket_versioning(
        &self,
        Parameters(req): Parameters<GetBucketVersioningRequest>,
    ) -> String {
        info!(
            "Executing get_bucket_versioning tool for bucket: {}",
            req.bucket_name
        );

        match self.s3_client.get_bucket_versioning(&req.bucket_name).await {
            Ok(result) => {
                let (status, explanation) = match result.status {
                    Some(status) => (status.label(), status.effect()),
                    None => (
                        "Never enabled",
                        "Only the latest copy of each object is kept; overwrites and deletes are permanent.",
                    ),
                };

                info!("get_bucket_versioning tool executed successfully");
                format!(
                    "✅ **Bucket versioning retrieved!**\n\n\
                     **Bucket:** {}\n\
                     **Versioning:** {status}\n\n\
                     ℹ️ **Note:** {explanation}",
                    result.bucket
                )
            }
            Err(e) => {
                error!(
                    "Failed to get versioning configuration for bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to get the versioning configuration of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permissions to read the bucket configuration\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Enable or suspend versioning for an S3 bucket: 'enabled' keeps every version of every object, 'suspended' stops creating new versions while keeping the existing ones",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn put_bucket_versioning(
        &self,
        Parameters(req): Parameters<PutBucketVersioningRequest>,
    ) -> String {
        info!(
            "Executing put_bucket_versioning tool for bucket '{}': {}",
            req.bucket_name,
            req.status.as_str()
        );

        match self
            .s3_client
            .put_bucket_versioning(&req.bucket_name, req.status)
            .await
        {
            Ok(()) => {
                info!("put_bucket_versioning tool executed successfully");
                format!(
                    "✅ **Bucket versioning updated!**\n\n\
                     **Bucket:** {}\n\
                     **Versioning:** {}\n\n\
                     ℹ️ **Note:** {}",
                    req.bucket_name,
                    req.status.label(),
                    req.status.effect()
                )
            }
            Err(e) => {
                error!(
                    "Failed to set versioning for bucket '{}' to {}: {:?}",
                    req.bucket_name,
                    req.status.as_str(),
                    e
                );

                format!(
                    "❌ **Failed to update versioning for S3 bucket '{}'**\n\n\
                     **Requested State:** {}\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permissions to change the bucket configuration\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name,
                    req.status.label(),
                    e
                )
            }
        }
    }

    #[tool(
        description = "List every version and delete marker of the objects in an S3 bucket, newest first per key, with optional prefix filtering, directory-style browsing (delimiter), and pagination (max_keys + key_marker / version_id_marker). Returns the version IDs used by get_object, copy_object, and delete_object_versions",
        annotations(read_only_hint = true)
    )]
    pub async fn list_object_versions(
        &self,
        Parameters(req): Parameters<ListObjectVersionsRequest>,
    ) -> String {
        info!(
            "Executing list_object_versions tool for bucket: {}",
            req.bucket_name
        );

        // The S3 ListObjectVersions API accepts at most 1000 entries per page.
        let max_keys = req.max_keys.map(|keys| keys.clamp(1, 1000));

        let options = crate::s3_client::ListObjectVersionsOptions {
            prefix: req.prefix.clone(),
            delimiter: req.delimiter.clone(),
            max_keys,
            key_marker: req.key_marker.clone(),
            version_id_marker: req.version_id_marker.clone(),
            encoding_type: req.encoding_type.clone(),
        };

        match self
            .s3_client
            .list_object_versions(&req.bucket_name, options)
            .await
        {
            Ok(result) => {
                debug!(
                    "Successfully retrieved {} versions/delete markers and {} common prefixes from bucket '{}'",
                    result.entries.len(),
                    result.common_prefixes.len(),
                    req.bucket_name
                );

                if result.entries.is_empty() && result.common_prefixes.is_empty() {
                    let prefix_msg = req
                        .prefix
                        .as_ref()
                        .map(|p| format!(" with prefix '{p}'"))
                        .unwrap_or_default();
                    return format!(
                        "No object versions found in bucket '{}'{prefix_msg}. The bucket may be empty or the prefix may not match any keys.",
                        req.bucket_name
                    );
                }

                let mut result_text = format!(
                    "Found {} version(s)/delete marker(s) in bucket **{}**",
                    result.entries.len(),
                    req.bucket_name
                );

                if let Some(ref p) = req.prefix {
                    result_text.push_str(&format!(" with prefix '{p}'"));
                }
                result_text.push_str(":\n\n");

                if !result.common_prefixes.is_empty() {
                    result_text.push_str("**Directories:**\n");
                    for (index, prefix) in result.common_prefixes.iter().enumerate() {
                        result_text.push_str(&format!("{}. 📁 {prefix}\n", index + 1));
                    }
                    result_text.push('\n');
                }

                for (index, entry) in result.entries.iter().enumerate() {
                    let kind = if entry.is_delete_marker {
                        "delete marker"
                    } else {
                        "version"
                    };
                    let latest = if entry.is_latest { " — latest" } else { "" };
                    result_text.push_str(&format!(
                        "{}. **{}** — {kind}{latest}\n",
                        index + 1,
                        entry.key
                    ));

                    if let Some(ref version_id) = entry.version_id {
                        result_text.push_str(&format!("   - Version ID: `{version_id}`\n"));
                    }
                    if let Some(ref last_modified) = entry.last_modified {
                        result_text.push_str(&format!("   - Last Modified: {last_modified}\n"));
                    }
                    if let Some(size) = entry.size {
                        result_text.push_str(&format!("   - Size: {size} bytes\n"));
                    }
                    if let Some(ref etag) = entry.etag {
                        result_text.push_str(&format!("   - ETag: {etag}\n"));
                    }
                    if let Some(ref storage_class) = entry.storage_class {
                        result_text.push_str(&format!("   - Storage Class: {storage_class}\n"));
                    }
                    result_text.push('\n');
                }

                if result.is_truncated {
                    result_text.push_str("**Note:** Results are truncated. ");
                    match (
                        result.next_key_marker.as_ref(),
                        result.next_version_id_marker.as_ref(),
                    ) {
                        (Some(key_marker), Some(version_id_marker))
                            if !version_id_marker.is_empty() =>
                        {
                            result_text.push_str(&format!(
                                "Call this tool again with key_marker=\"{key_marker}\" and version_id_marker=\"{version_id_marker}\" to fetch the next page.\n"
                            ));
                        }
                        (Some(key_marker), _) => {
                            // A truncated page that ends on a common prefix
                            // (delimiter listings) carries no usable version
                            // marker; the key marker alone continues the
                            // listing.
                            result_text.push_str(&format!(
                                "Call this tool again with key_marker=\"{key_marker}\" and no version_id_marker to fetch the next page.\n"
                            ));
                        }
                        _ => result_text.push_str(
                            "Call this tool again with a later key_marker to fetch the next page.\n",
                        ),
                    }
                }

                info!(
                    "list_object_versions tool executed successfully for bucket '{}'",
                    req.bucket_name
                );
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to list object versions in bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "Failed to list object versions in S3 bucket '{}': {}\n\nPossible causes:\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permissions to list object versions in this bucket\n\
                     • Network connectivity issues\n\
                     • Custom endpoint is misconfigured\n\n\
                     Please verify the bucket name, your AWS configuration, and permissions.",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Permanently delete specific object versions or delete markers (up to 1000) from an S3 bucket in a single batch request, reporting per-version failures. Collect the version IDs with list_object_versions. This operation cannot be undone",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn delete_object_versions(
        &self,
        Parameters(req): Parameters<DeleteObjectVersionsRequest>,
    ) -> String {
        info!(
            "Executing delete_object_versions tool for {} version(s) in bucket: {}",
            req.versions.len(),
            req.bucket_name
        );

        if req.versions.is_empty() {
            return "No object versions provided. Please specify at least one key + version ID pair to delete."
                .to_string();
        }

        if req.versions.len() > 1000 {
            return format!(
                "❌ Too many object versions ({}). The S3 DeleteObjects API allows at most \
                 1000 identifiers per request; split the list into smaller batches.",
                req.versions.len()
            );
        }

        match self
            .s3_client
            .delete_object_versions(
                &req.bucket_name,
                &req.versions,
                req.bypass_governance_retention.unwrap_or(false),
            )
            .await
        {
            Ok(result) => {
                let mut result_text = format!(
                    "✅ **Version delete completed!**\n\n\
                     **Bucket:** {}\n\
                     **Deleted:** {} version(s)\n\
                     **Failed:** {} version(s)\n",
                    result.bucket,
                    result.deleted.len(),
                    result.errors.len()
                );

                if !result.deleted.is_empty() {
                    result_text.push_str("\n**Deleted versions:**\n");
                    for deleted in &result.deleted {
                        match deleted.version_id {
                            // Not every S3 implementation flags a removed
                            // delete marker, so stay neutral when unflagged.
                            Some(ref version_id) if deleted.delete_marker => {
                                result_text.push_str(&format!(
                                    "• {} (delete marker `{version_id}`)\n",
                                    deleted.key
                                ));
                            }
                            Some(ref version_id) => {
                                result_text
                                    .push_str(&format!("• {} (`{version_id}`)\n", deleted.key));
                            }
                            None => result_text.push_str(&format!("• {}\n", deleted.key)),
                        }
                    }
                }

                if !result.errors.is_empty() {
                    result_text.push_str("\n**Failed versions:**\n");
                    for err in &result.errors {
                        match err.version_id {
                            Some(ref version_id) => result_text.push_str(&format!(
                                "• `{}` (version `{version_id}`): {}\n",
                                err.key, err.message
                            )),
                            None => {
                                result_text.push_str(&format!("• `{}`: {}\n", err.key, err.message))
                            }
                        }
                    }
                }

                result_text
                    .push_str("\n⚠️ **Note:** This operation is permanent and cannot be undone.");

                info!(
                    "delete_object_versions tool executed successfully: {} deleted, {} errors",
                    result.deleted.len(),
                    result.errors.len()
                );
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to batch delete object versions in bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to batch delete object versions from S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • One or more version IDs are invalid or were already deleted\n\
                     • AWS credentials lack permissions to delete these versions\n\
                     • Bucket does not exist or is not accessible\n\
                     • More than 1000 versions were supplied\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the version IDs using list_object_versions\n\
                     2. Check your AWS credentials and permissions\n\
                     3. Reduce the batch size to 1000 versions or fewer\n\
                     4. Retry — batch deletes are not atomic and partial failures are reported per version",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Get the Object Lock configuration of an S3 bucket: whether Object Lock is enabled and which retention period (GOVERNANCE or COMPLIANCE, in days or years) new object versions receive by default",
        annotations(read_only_hint = true)
    )]
    pub async fn get_bucket_lock_configuration(
        &self,
        Parameters(req): Parameters<GetBucketLockConfigurationRequest>,
    ) -> String {
        info!(
            "Executing get_bucket_lock_configuration tool for bucket: {}",
            req.bucket_name
        );

        match self
            .s3_client
            .get_bucket_lock_configuration(&req.bucket_name)
            .await
        {
            Ok(result) => {
                // `None` means S3 reported that the bucket has no Object
                // Lock configuration, not that the answer was unreadable.
                let Some(configuration) = result.configuration else {
                    info!(
                        "get_bucket_lock_configuration tool executed successfully: Object Lock is not enabled for bucket '{}'",
                        req.bucket_name
                    );
                    return format!(
                        "✅ **Bucket Object Lock configuration retrieved!**\n\n\
                         **Bucket:** {}\n\n\
                         ℹ️ **Note:** Object Lock is not enabled for this bucket. It can only be enabled when a bucket is created: create the bucket with object_lock_enabled set to true, which also turns on versioning.",
                        result.bucket
                    );
                };

                let mut result_text = format!(
                    "✅ **Bucket Object Lock configuration retrieved!**\n\n\
                     **Bucket:** {}\n\
                     **Object Lock:** {}\n",
                    result.bucket,
                    if configuration.object_lock_enabled {
                        "enabled"
                    } else {
                        "disabled"
                    }
                );

                match configuration.default_retention {
                    Some(retention) => {
                        result_text.push_str(&format!(
                            "**Default Retention:** {}\n\n",
                            retention.label()
                        ));
                        result_text.push_str(&format!(
                            "ℹ️ **Note:** Every new object version of this bucket is retained for {}. {} The retention belongs to each version separately: overwriting or deleting an object leaves the earlier versions locked until their retention expires.",
                            retention.period_label(),
                            retention.mode.effect()
                        ));
                    }
                    None => result_text.push_str(
                        "\nℹ️ **Note:** Object Lock is enabled, but new object versions are not retained by default. Retain a version with put_object_retention, set a default here with put_bucket_lock_configuration, or hold a version with put_object_legal_hold.",
                    ),
                }

                info!(
                    "get_bucket_lock_configuration tool executed successfully for bucket '{}'",
                    req.bucket_name
                );
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to get the Object Lock configuration of bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to get the Object Lock configuration of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permission to read the bucket configuration (s3:GetBucketObjectLockConfiguration)\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Set or remove the default retention period that every new object version of an S3 bucket receives. To set it, pass mode (GOVERNANCE: users with the s3:BypassGovernanceRetention permission can shorten it; COMPLIANCE: cannot be shortened or removed until it expires) together with exactly one of days or years; omit all three to remove the default retention. The bucket must have Object Lock enabled, which is verified before the update (create a bucket with object_lock_enabled to turn it on)",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn put_bucket_lock_configuration(
        &self,
        Parameters(req): Parameters<PutBucketLockConfigurationRequest>,
    ) -> String {
        info!(
            "Executing put_bucket_lock_configuration tool for bucket: {}",
            req.bucket_name
        );

        // Checked before anything is sent: the three fields either describe
        // one complete retention or ask to remove it.
        let outcome = match crate::s3_client::DefaultRetention::from_optional_fields(
            req.mode, req.days, req.years,
        ) {
            Err(e) => Err(e),
            Ok(default_retention) => self
                .s3_client
                .put_bucket_lock_configuration(&req.bucket_name, default_retention.as_ref())
                .await
                .map(|()| default_retention),
        };

        match outcome {
            Ok(Some(default_retention)) => {
                info!(
                    "put_bucket_lock_configuration tool executed successfully for bucket '{}'",
                    req.bucket_name
                );
                format!(
                    "✅ **Bucket Object Lock configuration updated!**\n\n\
                     **Bucket:** {}\n\
                     **Default Retention:** {}\n\n\
                     ⚠️ **Note:** Every object version written to this bucket from now on is retained for {}. {} Object Lock cannot be turned off for this bucket afterwards.",
                    req.bucket_name,
                    default_retention.label(),
                    default_retention.period_label(),
                    default_retention.mode.effect()
                )
            }
            Ok(None) => {
                info!(
                    "put_bucket_lock_configuration tool executed successfully for bucket '{}': default retention removed",
                    req.bucket_name
                );
                format!(
                    "✅ **Bucket default retention removed!**\n\n\
                     **Bucket:** {}\n\n\
                     ℹ️ **Note:** New object versions of this bucket are no longer retained by default. Object Lock stays enabled for the bucket, and versions that already carry a retention period keep it.",
                    req.bucket_name
                )
            }
            Err(e) => {
                error!(
                    "Failed to set the Object Lock configuration of bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to set the Object Lock configuration of S3 bucket '{}'**\n\n\
                     **Requested Default Retention:** {}\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • The fields do not describe one retention: pass mode together with exactly one of days or years, or omit all three\n\
                     • The bucket does not have Object Lock enabled (verified before the update: on AWS the request would irreversibly enable Object Lock and permanently enable versioning)\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permission to change the bucket configuration (s3:PutBucketObjectLockConfiguration)\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Read the current state with get_bucket_lock_configuration\n\
                     2. To set a retention, pass mode and exactly one of days or years, with a value of at least 1\n\
                     3. To remove the default retention, omit mode, days, and years\n\
                     4. To lock a bucket without Object Lock, create a new bucket with object_lock_enabled set to true\n\
                     5. Check your AWS credentials and permissions",
                    req.bucket_name,
                    crate::s3_client::DefaultRetention::from_optional_fields(
                        req.mode, req.days, req.years
                    )
                    .ok()
                    .flatten()
                    .map(|retention| retention.label())
                    .unwrap_or_else(|| "none".to_string()),
                    e
                )
            }
        }
    }

    #[tool(
        description = "Get the retention period of an S3 object version: the mode (GOVERNANCE or COMPLIANCE) and the moment until which the version cannot be deleted or overwritten",
        annotations(read_only_hint = true)
    )]
    pub async fn get_object_retention(
        &self,
        Parameters(req): Parameters<GetObjectRetentionRequest>,
    ) -> String {
        info!(
            "Executing get_object_retention tool: s3://{}/{}",
            req.bucket_name, req.object_key
        );

        match self
            .s3_client
            .get_object_retention(&req.bucket_name, &req.object_key, req.version_id.as_deref())
            .await
        {
            Ok(result) => {
                let mut result_text = format!(
                    "✅ **Object retention retrieved!**\n\n\
                     **S3 Location:** s3://{}/{}\n",
                    result.bucket, result.key
                );

                if let Some(ref version_id) = result.version_id {
                    result_text.push_str(&format!("**Version ID:** {version_id}\n"));
                }

                match result.retention {
                    Some(retention) => {
                        result_text.push_str(&format!(
                            "**Retention Mode:** {}\n\
                             **Retain Until:** {}\n",
                            retention.mode.as_str(),
                            retention.retain_until
                        ));

                        if retention.is_active() {
                            result_text.push_str(&format!(
                                "\nℹ️ **Note:** Until then this version cannot be deleted or overwritten. {}",
                                retention.mode.effect()
                            ));
                        } else {
                            result_text.push_str(
                                "\nℹ️ **Note:** The retention period has ended: this version can be deleted or overwritten unless a legal hold is still on (get_object_legal_hold).",
                            );
                        }
                    }
                    None => result_text.push_str(&format!(
                        "\nℹ️ **Note:** {}",
                        object_lock::unset_retention_note(
                            result
                                .unset_reason
                                .unwrap_or(crate::s3_client::UnsetLockReason::NotSet),
                            &result.bucket
                        )
                    )),
                }

                info!("get_object_retention tool executed successfully");
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to get the retention of s3://{}/{}: {:?}",
                    req.bucket_name, req.object_key, e
                );

                format!(
                    "❌ **Failed to get the retention of object s3://{}/{}**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Object (or the requested version) does not exist\n\
                     • The bucket does not have Object Lock enabled\n\
                     • AWS credentials lack permission to read object retention (s3:GetObjectRetention)\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the object exists using head_object\n\
                     2. Verify the bucket has Object Lock enabled using get_bucket_lock_configuration\n\
                     3. Check your AWS credentials and permissions",
                    req.bucket_name, req.object_key, e
                )
            }
        }
    }

    #[tool(
        description = "Set the retention period of an S3 object version until a given ISO 8601 moment: GOVERNANCE (users with the s3:BypassGovernanceRetention permission can shorten it) or COMPLIANCE (cannot be shortened or removed until it expires). Until then the version cannot be deleted or overwritten",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn put_object_retention(
        &self,
        Parameters(req): Parameters<PutObjectRetentionRequest>,
    ) -> String {
        info!(
            "Executing put_object_retention tool: {} on s3://{}/{}",
            req.mode.as_str(),
            req.bucket_name,
            req.object_key
        );

        let retention = crate::s3_client::ObjectRetention {
            mode: req.mode,
            retain_until: req.retain_until.clone(),
        };

        match self
            .s3_client
            .put_object_retention(
                &req.bucket_name,
                &req.object_key,
                req.version_id.as_deref(),
                &retention,
                req.bypass_governance_retention,
            )
            .await
        {
            Ok(()) => {
                let mut result_text = format!(
                    "✅ **Object retention updated!**\n\n\
                     **S3 Location:** s3://{}/{}\n",
                    req.bucket_name, req.object_key
                );

                if let Some(ref version_id) = req.version_id {
                    result_text.push_str(&format!("**Version ID:** {version_id}\n"));
                }
                result_text.push_str(&format!(
                    "**Retention Mode:** {}\n\
                     **Retain Until:** {}\n\n\
                     ⚠️ **Note:** Until then this version cannot be deleted or overwritten. {}",
                    retention.mode.as_str(),
                    retention.retain_until,
                    retention.mode.effect()
                ));

                if req.bypass_governance_retention {
                    result_text.push_str(
                        "\n💡 **Note:** The request was allowed to override an existing GOVERNANCE retention (bypass_governance_retention).",
                    );
                }

                info!("put_object_retention tool executed successfully");
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to set the retention of s3://{}/{}: {:?}",
                    req.bucket_name, req.object_key, e
                );

                format!(
                    "❌ **Failed to set the retention of object s3://{}/{}**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • retain_until is not an ISO 8601 timestamp (e.g. \"2030-01-01T00:00:00Z\") or does not lie in the future\n\
                     • Object (or the requested version) does not exist\n\
                     • The bucket does not have Object Lock enabled\n\
                     • The version already carries a retention that this call would shorten: a GOVERNANCE retention needs bypass_governance_retention, and a COMPLIANCE retention cannot be changed until it expires\n\
                     • AWS credentials lack permission to write object retention (s3:PutObjectRetention)\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Read the current retention with get_object_retention\n\
                     2. Pass retain_until as an ISO 8601 UTC timestamp that lies in the future\n\
                     3. Verify the bucket has Object Lock enabled using get_bucket_lock_configuration\n\
                     4. To shorten a GOVERNANCE retention, set bypass_governance_retention to true\n\
                     5. Check your AWS credentials and permissions",
                    req.bucket_name, req.object_key, e
                )
            }
        }
    }

    #[tool(
        description = "Get the legal hold status of an S3 object version: ON means the version cannot be deleted or overwritten until the hold is removed",
        annotations(read_only_hint = true)
    )]
    pub async fn get_object_legal_hold(
        &self,
        Parameters(req): Parameters<GetObjectLegalHoldRequest>,
    ) -> String {
        info!(
            "Executing get_object_legal_hold tool: s3://{}/{}",
            req.bucket_name, req.object_key
        );

        match self
            .s3_client
            .get_object_legal_hold(&req.bucket_name, &req.object_key, req.version_id.as_deref())
            .await
        {
            Ok(result) => {
                let mut result_text = format!(
                    "✅ **Object legal hold retrieved!**\n\n\
                     **S3 Location:** s3://{}/{}\n",
                    result.bucket, result.key
                );

                if let Some(ref version_id) = result.version_id {
                    result_text.push_str(&format!("**Version ID:** {version_id}\n"));
                }

                match result.status {
                    Some(status) => {
                        result_text.push_str(&format!("**Legal Hold:** {}\n", status.as_str()));
                        result_text.push_str(&format!("\nℹ️ **Note:** {}", status.effect()));
                    }
                    None => result_text.push_str(&format!(
                        "\n**Legal Hold:** OFF\n\nℹ️ **Note:** {}",
                        object_lock::unset_legal_hold_note(
                            result
                                .unset_reason
                                .unwrap_or(crate::s3_client::UnsetLockReason::NotSet),
                            &result.bucket
                        )
                    )),
                }

                info!("get_object_legal_hold tool executed successfully");
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to get the legal hold of s3://{}/{}: {:?}",
                    req.bucket_name, req.object_key, e
                );

                format!(
                    "❌ **Failed to get the legal hold of object s3://{}/{}**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Object (or the requested version) does not exist\n\
                     • The bucket does not have Object Lock enabled\n\
                     • AWS credentials lack permission to read legal holds (s3:GetObjectLegalHold)\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the object exists using head_object\n\
                     2. Verify the bucket has Object Lock enabled using get_bucket_lock_configuration\n\
                     3. Check your AWS credentials and permissions",
                    req.bucket_name, req.object_key, e
                )
            }
        }
    }

    #[tool(
        description = "Set the legal hold of an S3 object version: ON stops the version from being deleted or overwritten until the hold is removed, OFF removes the hold",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn put_object_legal_hold(
        &self,
        Parameters(req): Parameters<PutObjectLegalHoldRequest>,
    ) -> String {
        info!(
            "Executing put_object_legal_hold tool: {} on s3://{}/{}",
            req.status.as_str(),
            req.bucket_name,
            req.object_key
        );

        match self
            .s3_client
            .put_object_legal_hold(
                &req.bucket_name,
                &req.object_key,
                req.version_id.as_deref(),
                req.status,
            )
            .await
        {
            Ok(()) => {
                let mut result_text = format!(
                    "✅ **Object legal hold updated!**\n\n\
                     **S3 Location:** s3://{}/{}\n",
                    req.bucket_name, req.object_key
                );

                if let Some(ref version_id) = req.version_id {
                    result_text.push_str(&format!("**Version ID:** {version_id}\n"));
                }
                result_text.push_str(&format!("**Legal Hold:** {}\n", req.status.as_str()));

                if req.status == crate::s3_client::ObjectLockLegalHoldStatus::On {
                    result_text.push_str(
                        "\n⚠️ **Note:** While the legal hold is on, this version cannot be deleted or overwritten. Remove it by calling this tool with status OFF.",
                    );
                } else {
                    result_text.push_str(
                        "\nℹ️ **Note:** The legal hold was removed; this version can now be deleted or overwritten, unless a retention period still applies to it.",
                    );
                }

                info!("put_object_legal_hold tool executed successfully");
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to set the legal hold of s3://{}/{}: {:?}",
                    req.bucket_name, req.object_key, e
                );

                format!(
                    "❌ **Failed to set the legal hold of object s3://{}/{}**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Object (or the requested version) does not exist\n\
                     • The bucket does not have Object Lock enabled\n\
                     • AWS credentials lack permission to write legal holds (s3:PutObjectLegalHold)\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the object exists using head_object\n\
                     2. Verify the bucket has Object Lock enabled using get_bucket_lock_configuration\n\
                     3. Check your AWS credentials and permissions",
                    req.bucket_name, req.object_key, e
                )
            }
        }
    }

    #[tool(
        description = "Get/download an object from an S3 bucket - supports read mode for text files, download mode for all files, byte-range reads (range), and conditional reads (if_modified_since / if_unmodified_since)",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn get_object(&self, Parameters(req): Parameters<GetObjectRequest>) -> String {
        info!(
            "Executing get_object tool: s3://{}/{} (mode: {:?})",
            req.bucket_name, req.object_key, req.mode
        );

        match req.mode {
            GetObjectMode::Read => self.handle_read_mode(req).await,
            GetObjectMode::Download => self.handle_download_mode(req).await,
        }
    }

    #[tool(
        description = "Fetch the BitTorrent file of an S3 object (GetObjectTorrent) and write it to a local path. The torrent file lets a BitTorrent client fetch the object's data from the storage backend's seeders and peers; it contains no object data itself. Requires a backend that serves torrents. RustFS returns 404 NoSuchKey for torrent requests even when the object exists. Not read-only: the tool writes a local file and replaces an existing one, so a server started with --read-only refuses it",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn get_object_torrent(
        &self,
        Parameters(req): Parameters<GetObjectTorrentRequest>,
    ) -> String {
        info!(
            "Executing get_object_torrent tool: s3://{}/{} -> {}",
            req.bucket_name, req.object_key, req.local_path
        );

        match self
            .s3_client
            .get_object_torrent(
                &req.bucket_name,
                &req.object_key,
                req.version_id.as_deref(),
                &req.local_path,
            )
            .await
        {
            Ok((bytes, absolute_path)) => {
                info!(
                    "get_object_torrent tool executed successfully: {} bytes saved to {}",
                    bytes, absolute_path
                );

                let mut result_text = format!(
                    "✅ **Torrent file fetched successfully!**\n\n\
                     **S3 Location:** s3://{}/{}\n\
                     **Local Path (requested):** {}\n\
                     **Absolute Path:** {}\n\
                     **File Size:** {} bytes\n\n\
                     **✨ Torrent saved successfully!** A BitTorrent client can now use it to fetch \
                     the object's data:\n\
                     `{}`",
                    req.bucket_name,
                    req.object_key,
                    req.local_path,
                    absolute_path,
                    bytes,
                    absolute_path
                );
                if let Some(ref version_id) = req.version_id {
                    result_text.push_str(&format!(
                        "\n\n**Version:** the torrent of version `{version_id}`"
                    ));
                }
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to fetch the torrent of s3://{}/{}: {:?}",
                    req.bucket_name, req.object_key, e
                );

                format!(
                    "❌ **Failed to fetch the torrent file from S3**\n\n\
                     **S3 Location:** s3://{}/{}\n\
                     **Local Path:** {}\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • The object or its torrent is unavailable\n\
                     • The S3 credentials lack the s3:GetObjectTorrent permission\n\
                     • The storage backend does not serve GetObjectTorrent\n\
                     • Cannot write to the specified local path\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Check whether the backend serves torrents. RustFS returns 404 NoSuchKey even when the object exists. Use head_object to check object existence separately\n\
                     2. Check your S3 credentials and permissions\n\
                     3. Ensure the local directory exists and is writable",
                    req.bucket_name, req.object_key, req.local_path, e
                )
            }
        }
    }

    #[tool(
        description = "Upload a local file to an S3 bucket",
        annotations(destructive_hint = true)
    )]
    pub async fn upload_file(&self, Parameters(req): Parameters<UploadFileRequest>) -> String {
        info!(
            "Executing upload_file tool: '{}' -> s3://{}/{}",
            req.local_file_path, req.bucket_name, req.object_key
        );

        let options = UploadFileOptions {
            content_type: req.content_type.clone(),
            storage_class: req.storage_class.clone(),
            cache_control: req.cache_control.clone(),
            metadata: req.metadata.clone(),
            server_side_encryption: req.server_side_encryption.clone(),
            ssekms_key_id: req.kms_key_id.clone(),
            tagging: req.tagging.clone(),
            content_disposition: req.content_disposition.clone(),
            content_encoding: req.content_encoding.clone(),
            content_language: req.content_language.clone(),
            if_match: req.if_match.clone(),
            if_none_match: req.if_none_match.clone(),
            checksum_algorithm: req.checksum_algorithm.clone(),
            sse_customer_algorithm: req.sse_customer_algorithm.clone(),
            sse_customer_key: req.sse_customer_key.clone(),
            sse_customer_key_md5: None,
            object_lock_mode: req.object_lock_mode.clone(),
            object_lock_retain_until_date: req.object_lock_retain_until_date.clone(),
            object_lock_legal_hold_status: req.object_lock_legal_hold_status.clone(),
            website_redirect_location: req.website_redirect_location.clone(),
            expires: req.expires.clone(),
        };

        match self
            .s3_client
            .upload_file(
                &req.local_file_path,
                &req.bucket_name,
                &req.object_key,
                options,
            )
            .await
        {
            Ok(result) => {
                debug!(
                    "Successfully uploaded file '{}' to s3://{}/{} ({} bytes)",
                    req.local_file_path, req.bucket_name, req.object_key, result.file_size
                );

                let mut result_text = format!(
                    "✅ **File uploaded successfully!**\n\n\
                     **Local File:** {}\n\
                     **S3 Location:** s3://{}/{}\n\
                     **File Size:** {} bytes ({:.2} MB)\n\
                     **Content Type:** {}\n\
                     **ETag:** {}\n",
                    req.local_file_path,
                    result.bucket,
                    result.key,
                    result.file_size,
                    result.file_size as f64 / 1_048_576.0,
                    result.content_type,
                    result.etag
                );

                if let Some(ref version_id) = result.version_id {
                    result_text.push_str(&format!("**Version ID:** {version_id}\n"));
                }

                append_upload_checksums(&mut result_text, &result);

                result_text.push_str("\n---\n");
                result_text.push_str("**Upload Summary:**\n");
                result_text.push_str(&format!("• Source: {}\n", req.local_file_path));
                result_text.push_str(&format!("• Destination: {}\n", result.location));
                result_text.push_str(&format!("• Size: {} bytes\n", result.file_size));
                result_text.push_str(&format!("• Type: {}\n", result.content_type));

                if result.file_size > 5 * 1024 * 1024 {
                    result_text.push_str("\n💡 **Note:** Large file uploaded successfully. For files larger than 100MB, consider the multipart workflow instead: initiate_multipart_upload → upload_part → complete_multipart_upload.");
                }

                info!(
                    "upload_file tool executed successfully: {} bytes uploaded to s3://{}/{}",
                    result.file_size, req.bucket_name, req.object_key
                );
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to upload file '{}' to s3://{}/{}: {:?}",
                    req.local_file_path, req.bucket_name, req.object_key, e
                );

                format!(
                    "❌ **Failed to upload file '{}' to S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Local file does not exist or is not readable\n\
                     • AWS credentials lack permissions to upload to this bucket\n\
                     • S3 bucket does not exist or is not accessible\n\
                     • Network connectivity issues\n\
                     • File path contains invalid characters or is too long\n\
                     • Insufficient disk space or memory\n\
                     • Custom endpoint is misconfigured\n\
                     • File is locked by another process\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the local file exists and is readable\n\
                     2. Check your AWS credentials and permissions\n\
                     3. Ensure the bucket name is correct and accessible\n\
                     4. Try with a smaller file to test connectivity\n\
                     5. Check the file path for special characters\n\n\
                     **File:** {}\n\
                     **Bucket:** {}\n\
                     **Object Key:** {}",
                    req.local_file_path,
                    req.bucket_name,
                    e,
                    req.local_file_path,
                    req.bucket_name,
                    req.object_key
                )
            }
        }
    }

    #[tool(
        description = "Upload inline text content as an S3 object without a local file - creates or replaces the object; suited for notes, JSON, and code up to 5 MB (use upload_file for larger files or binary data)",
        annotations(destructive_hint = true)
    )]
    pub async fn upload_content(
        &self,
        Parameters(req): Parameters<UploadContentRequest>,
    ) -> String {
        info!(
            "Executing upload_content tool: {} bytes -> s3://{}/{}",
            req.content.len(),
            req.bucket_name,
            req.object_key
        );

        let options = UploadFileOptions {
            content_type: req.content_type.clone(),
            storage_class: req.storage_class.clone(),
            cache_control: req.cache_control.clone(),
            metadata: req.metadata.clone(),
            server_side_encryption: req.server_side_encryption.clone(),
            ssekms_key_id: req.kms_key_id.clone(),
            tagging: req.tagging.clone(),
            content_disposition: req.content_disposition.clone(),
            content_encoding: req.content_encoding.clone(),
            content_language: req.content_language.clone(),
            if_match: req.if_match.clone(),
            if_none_match: req.if_none_match.clone(),
            checksum_algorithm: req.checksum_algorithm.clone(),
            sse_customer_algorithm: req.sse_customer_algorithm.clone(),
            sse_customer_key: req.sse_customer_key.clone(),
            sse_customer_key_md5: None,
            object_lock_mode: req.object_lock_mode.clone(),
            object_lock_retain_until_date: req.object_lock_retain_until_date.clone(),
            object_lock_legal_hold_status: req.object_lock_legal_hold_status.clone(),
            website_redirect_location: req.website_redirect_location.clone(),
            expires: req.expires.clone(),
        };

        match self
            .s3_client
            .upload_content(&req.content, &req.bucket_name, &req.object_key, options)
            .await
        {
            Ok(result) => {
                debug!(
                    "Successfully uploaded {} bytes of content to s3://{}/{}",
                    result.file_size, result.bucket, result.key
                );

                let mut result_text = format!(
                    "✅ **Content uploaded successfully!**\n\n\
                     **S3 Location:** {}\n\
                     **Size:** {} bytes\n\
                     **Content Type:** {}\n\
                     **ETag:** {}\n",
                    result.location, result.file_size, result.content_type, result.etag
                );

                if let Some(ref version_id) = result.version_id {
                    result_text.push_str(&format!("**Version ID:** {version_id}\n"));
                }

                append_upload_checksums(&mut result_text, &result);

                result_text.push_str("\n---\n");
                result_text.push_str("**Upload Summary:**\n");
                result_text.push_str(&format!("• Destination: {}\n", result.location));
                result_text.push_str(&format!("• Size: {} bytes\n", result.file_size));
                result_text.push_str(&format!("• Type: {}\n", result.content_type));

                info!(
                    "upload_content tool executed successfully: {} bytes uploaded to s3://{}/{}",
                    result.file_size, req.bucket_name, req.object_key
                );
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to upload content to s3://{}/{}: {:?}",
                    req.bucket_name, req.object_key, e
                );

                format!(
                    "❌ **Failed to upload content to S3 bucket '{}'**\n\n\
                     **Object Key:** {}\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Content exceeds the 5 MB limit for inline uploads\n\
                     • AWS credentials lack permissions to upload to this bucket\n\
                     • S3 bucket does not exist or is not accessible\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. For content larger than 5 MB, write it to a local file and use upload_file\n\
                     2. Check your AWS credentials and permissions\n\
                     3. Ensure the bucket name is correct and accessible",
                    req.bucket_name, req.object_key, e
                )
            }
        }
    }

    #[tool(
        description = "Permanently delete a single object from an S3 bucket (optionally a specific version). This operation cannot be undone",
        annotations(destructive_hint = true)
    )]
    pub async fn delete_object(&self, Parameters(req): Parameters<DeleteObjectRequest>) -> String {
        info!(
            "Executing delete_object tool: s3://{}/{}",
            req.bucket_name, req.object_key
        );

        match self
            .s3_client
            .delete_object(
                &req.bucket_name,
                &req.object_key,
                req.version_id.as_deref(),
                req.bypass_governance_retention.unwrap_or(false),
            )
            .await
        {
            Ok(_) => {
                let mut result_text = format!(
                    "✅ **Object deleted successfully!**\n\n\
                     **S3 Location:** s3://{}/{}\n",
                    req.bucket_name, req.object_key
                );

                if let Some(ref version_id) = req.version_id {
                    result_text.push_str(&format!("**Version ID:** {version_id}\n"));
                }

                result_text
                    .push_str("\n⚠️ **Note:** This operation is permanent and cannot be undone.");

                info!("delete_object tool executed successfully");
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to delete object s3://{}/{}: {:?}",
                    req.bucket_name, req.object_key, e
                );

                format!(
                    "❌ **Failed to delete object from S3 bucket '{}'**\n\n\
                     **Object Key:** {}\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Object does not exist in the specified bucket\n\
                     • AWS credentials lack permissions to delete this object\n\
                     • Bucket does not exist or is not accessible\n\
                     • Version ID is invalid (for versioned objects)\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the object exists using list_objects or head_object\n\
                     2. Check your AWS credentials and permissions\n\
                     3. Ensure the bucket name and object key are correct\n\
                     4. Check if the bucket has versioning enabled",
                    req.bucket_name, req.object_key, e
                )
            }
        }
    }

    #[tool(
        description = "Permanently delete multiple objects (up to 1000) from an S3 bucket in a single batch request, reporting per-key failures. This operation cannot be undone",
        annotations(destructive_hint = true)
    )]
    pub async fn delete_objects(
        &self,
        Parameters(req): Parameters<DeleteObjectsRequest>,
    ) -> String {
        info!(
            "Executing delete_objects tool for {} object(s) in bucket: {}",
            req.object_keys.len(),
            req.bucket_name
        );

        if req.object_keys.is_empty() {
            return "No object keys provided. Please specify at least one object key to delete."
                .to_string();
        }

        if req.object_keys.len() > 1000 {
            return format!(
                "❌ Too many object keys ({}). The S3 DeleteObjects API allows at most \
                 1000 keys per request; split the list into smaller batches.",
                req.object_keys.len()
            );
        }

        match self
            .s3_client
            .delete_objects(
                &req.bucket_name,
                &req.object_keys,
                req.bypass_governance_retention.unwrap_or(false),
            )
            .await
        {
            Ok(result) => {
                let mut result_text = format!(
                    "✅ **Batch delete completed!**\n\n\
                     **Bucket:** {}\n\
                     **Deleted:** {} object(s)\n\
                     **Failed:** {} object(s)\n",
                    result.bucket,
                    result.deleted.len(),
                    result.errors.len()
                );

                if !result.deleted.is_empty() {
                    result_text.push_str("\n**Deleted objects:**\n");
                    for key in &result.deleted {
                        result_text.push_str(&format!("• {key}\n"));
                    }
                }

                if !result.errors.is_empty() {
                    result_text.push_str("\n**Failed objects:**\n");
                    for err in &result.errors {
                        result_text.push_str(&format!("• `{}`: {}\n", err.key, err.message));
                    }
                }

                result_text
                    .push_str("\n⚠️ **Note:** This operation is permanent and cannot be undone.");

                info!(
                    "delete_objects tool executed successfully: {} deleted, {} errors",
                    result.deleted.len(),
                    result.errors.len()
                );
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to batch delete objects in bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to batch delete objects from S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • AWS credentials lack permissions to delete these objects\n\
                     • Bucket does not exist or is not accessible\n\
                     • More than 1000 object keys were supplied\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the objects exist using list_objects\n\
                     2. Check your AWS credentials and permissions\n\
                     3. Reduce the batch size to 1000 keys or fewer\n\
                     4. Retry — batch deletes are not atomic and partial failures are reported per key",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Get the access control list (ACL) of an S3 bucket: its owner and the permissions granted to accounts, everyone, or authenticated users",
        annotations(read_only_hint = true)
    )]
    pub async fn get_bucket_acl(&self, Parameters(req): Parameters<GetBucketAclRequest>) -> String {
        info!(
            "Executing get_bucket_acl tool for bucket: {}",
            req.bucket_name
        );

        match self.s3_client.get_bucket_acl(&req.bucket_name).await {
            Ok(result) => {
                let mut result_text = format!(
                    "✅ **Bucket ACL retrieved!**\n\n\
                     **Bucket:** {}\n\
                     **Owner:** {}\n\
                     **Grants:**\n{}\n",
                    result.bucket,
                    acl_owner_line(&result.policy),
                    acl_grant_lines(&result.policy)
                );

                if !result.policy.grantees_are_identified() {
                    result_text.push_str(ACL_UNREPORTED_NOTE);
                }

                info!("get_bucket_acl tool executed successfully");
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to get the ACL of bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to get the ACL of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permission to read the bucket ACL (s3:GetBucketAcl)\n\
                     • The storage backend does not support ACLs\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Apply a canned ACL to an S3 bucket: 'private' (only the owner has access), 'public-read' (everyone may read), 'public-read-write' (everyone may read and write), or 'authenticated-read' (any authenticated account may read). Replaces the whole ACL and reads it back to confirm that the storage backend applied it",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn put_bucket_acl(&self, Parameters(req): Parameters<PutBucketAclRequest>) -> String {
        info!(
            "Executing put_bucket_acl tool for bucket '{}': {}",
            req.bucket_name,
            req.acl.as_str()
        );

        match self
            .s3_client
            .put_bucket_acl(&req.bucket_name, req.acl)
            .await
        {
            Ok(result) => acl_update_text(
                result,
                &format!("**Bucket:** {}", req.bucket_name),
                "put_bucket_policy",
            ),
            Err(e) => {
                error!(
                    "Failed to set the ACL of bucket '{}' to '{}': {:?}",
                    req.bucket_name,
                    req.acl.as_str(),
                    e
                );

                format!(
                    "❌ **Failed to set the ACL of S3 bucket '{}'**\n\n\
                     **Requested ACL:** {}\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • The ACL is not defined for buckets: bucket-owner-read and bucket-owner-full-control apply to objects only\n\
                     • The storage backend does not support ACLs (it answers NotImplemented)\n\
                     • Access to the bucket is managed by its bucket policy or public access block settings instead of ACLs\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permission to write the bucket ACL (s3:PutBucketAcl)\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. For access that a canned ACL cannot express, set a bucket policy with put_bucket_policy\n\
                     3. Check your AWS credentials and permissions",
                    req.bucket_name,
                    req.acl.as_str(),
                    e
                )
            }
        }
    }

    #[tool(
        description = "Get the access control list (ACL) of an S3 object version: its owner and the permissions granted to accounts, everyone, or authenticated users",
        annotations(read_only_hint = true)
    )]
    pub async fn get_object_acl(&self, Parameters(req): Parameters<GetObjectAclRequest>) -> String {
        info!(
            "Executing get_object_acl tool: s3://{}/{}",
            req.bucket_name, req.object_key
        );

        match self
            .s3_client
            .get_object_acl(&req.bucket_name, &req.object_key, req.version_id.as_deref())
            .await
        {
            Ok(result) => {
                let mut result_text = format!(
                    "✅ **Object ACL retrieved!**\n\n\
                     **S3 Location:** s3://{}/{}\n",
                    result.bucket, result.key
                );

                if let Some(ref version_id) = result.version_id {
                    result_text.push_str(&format!("**Version ID:** {version_id}\n"));
                }
                result_text.push_str(&format!(
                    "**Owner:** {}\n\
                     **Grants:**\n{}\n",
                    acl_owner_line(&result.policy),
                    acl_grant_lines(&result.policy)
                ));

                if !result.policy.grantees_are_identified() {
                    result_text.push_str(ACL_UNREPORTED_NOTE);
                }

                info!("get_object_acl tool executed successfully");
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to get the ACL of s3://{}/{}: {:?}",
                    req.bucket_name, req.object_key, e
                );

                format!(
                    "❌ **Failed to get the ACL of object s3://{}/{}**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Object (or the requested version) does not exist\n\
                     • AWS credentials lack permission to read the object ACL (s3:GetObjectAcl)\n\
                     • The storage backend does not support ACLs\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the object exists using head_object\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, req.object_key, e
                )
            }
        }
    }

    #[tool(
        description = "Apply a canned ACL to an S3 object version: 'private' (only the owner has access), 'public-read' (everyone may read), 'public-read-write' (everyone may read and write), 'authenticated-read' (any authenticated account may read), 'bucket-owner-read', or 'bucket-owner-full-control'. Replaces the whole ACL and reads it back to confirm that the storage backend applied it",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn put_object_acl(&self, Parameters(req): Parameters<PutObjectAclRequest>) -> String {
        info!(
            "Executing put_object_acl tool: {} on s3://{}/{}",
            req.acl.as_str(),
            req.bucket_name,
            req.object_key
        );

        let target = format!(
            "**S3 Location:** s3://{}/{}\n{}",
            req.bucket_name,
            req.object_key,
            req.version_id
                .as_ref()
                .map(|version_id| format!("**Version ID:** {version_id}\n"))
                .unwrap_or_default()
        );

        match self
            .s3_client
            .put_object_acl(
                &req.bucket_name,
                &req.object_key,
                req.version_id.as_deref(),
                req.acl,
            )
            .await
        {
            Ok(result) => acl_update_text(result, &target, "put_bucket_policy"),
            Err(e) => {
                error!(
                    "Failed to set the ACL of s3://{}/{} to '{}': {:?}",
                    req.bucket_name,
                    req.object_key,
                    req.acl.as_str(),
                    e
                );

                format!(
                    "❌ **Failed to set the ACL of object s3://{}/{}**\n\n\
                     **Requested ACL:** {}\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Object (or the requested version) does not exist\n\
                     • The storage backend does not support ACLs (it answers NotImplemented)\n\
                     • Access to the bucket is managed by its bucket policy or public access block settings instead of ACLs\n\
                     • AWS credentials lack permission to write the object ACL (s3:PutObjectAcl)\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the object exists using head_object\n\
                     2. For access that a canned ACL cannot express, set a bucket policy with put_bucket_policy\n\
                     3. Check your AWS credentials and permissions",
                    req.bucket_name,
                    req.object_key,
                    req.acl.as_str(),
                    e
                )
            }
        }
    }

    #[tool(
        description = "Copy an object server-side within the same bucket or across buckets. Content type and cache control overrides are applied on top of the source object's preserved headers and user metadata; storage class can be changed without affecting metadata",
        annotations(destructive_hint = true)
    )]
    pub async fn copy_object(&self, Parameters(req): Parameters<CopyObjectRequest>) -> String {
        info!(
            "Executing copy_object tool: s3://{}/{} -> s3://{}/{}",
            req.source_bucket, req.source_key, req.destination_bucket, req.destination_key
        );

        let options = CopyObjectOptions {
            content_type: req.content_type.clone(),
            checksum_algorithm: req.checksum_algorithm.clone(),
            storage_class: req.storage_class.clone(),
            cache_control: req.cache_control.clone(),
            source_version_id: req.source_version_id.clone(),
            metadata: req.metadata.clone(),
            content_disposition: req.content_disposition.clone(),
            content_encoding: req.content_encoding.clone(),
            content_language: req.content_language.clone(),
            copy_source_if_match: req.copy_source_if_match.clone(),
            copy_source_if_none_match: req.copy_source_if_none_match.clone(),
            copy_source_if_modified_since: req.copy_source_if_modified_since.clone(),
            copy_source_if_unmodified_since: req.copy_source_if_unmodified_since.clone(),
            server_side_encryption: req.server_side_encryption.clone(),
            kms_key_id: req.kms_key_id.clone(),
            tagging: req.tagging.clone(),
            tagging_directive: req.tagging_directive.clone(),
            sse_customer_algorithm: req.sse_customer_algorithm.clone(),
            sse_customer_key: req.sse_customer_key.clone(),
            copy_source_sse_customer_algorithm: req.copy_source_sse_customer_algorithm.clone(),
            copy_source_sse_customer_key: req.copy_source_sse_customer_key.clone(),
        };

        match self
            .s3_client
            .copy_object(
                &req.source_bucket,
                &req.source_key,
                &req.destination_bucket,
                &req.destination_key,
                options,
            )
            .await
        {
            Ok(result) => {
                let mut result_text = format!(
                    "✅ **Object copied successfully!**\n\n\
                     **Source:** s3://{}/{}\n\
                     **Destination:** s3://{}/{}\n",
                    result.source_bucket,
                    result.source_key,
                    result.destination_bucket,
                    result.destination_key
                );

                if let Some(ref version_id) = req.source_version_id {
                    result_text.push_str(&format!("**Source Version ID:** {version_id}\n"));
                }
                if let Some(ref etag) = result.etag {
                    result_text.push_str(&format!("**ETag:** {etag}\n"));
                }
                if let Some(ref version_id) = result.version_id {
                    result_text.push_str(&format!("**Version ID:** {version_id}\n"));
                }
                if !result.checksums.is_empty() || result.checksum_type.is_some() {
                    result_text.push_str("**Checksums:**\n");
                    for checksum in &result.checksums {
                        result_text
                            .push_str(&format!("• {}: `{}`\n", checksum.algorithm, checksum.value));
                    }
                    if let Some(ref kind) = result.checksum_type {
                        result_text.push_str(&format!("• Type: {kind}\n"));
                    }
                }
                if let Some(ref content_type) = result.content_type {
                    result_text.push_str(&format!("**Content Type:** {content_type}\n"));
                }
                if let Some(ref storage_class) = result.storage_class {
                    result_text.push_str(&format!("**Storage Class:** {storage_class}\n"));
                }
                if let Some(ref sse) = result.server_side_encryption {
                    result_text.push_str(&format!("**Server-Side Encryption:** {sse}\n"));
                }
                if let Some(ref tagging) = req.tagging {
                    result_text.push_str(&format!(
                        "**Tags:** {tagging} (applied with the REPLACE directive)\n"
                    ));
                }

                info!("copy_object tool executed successfully");
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to copy s3://{}/{} to s3://{}/{}: {:?}",
                    req.source_bucket,
                    req.source_key,
                    req.destination_bucket,
                    req.destination_key,
                    e
                );

                format!(
                    "❌ **Failed to copy object**\n\n\
                     **Source:** s3://{}/{}\n\
                     **Destination:** s3://{}/{}\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Source object (or the requested source version) does not exist\n\
                     • The source object is SSE-C-encrypted and the copy_source_sse_customer_algorithm / copy_source_sse_customer_key pair is missing\n\
                     • AWS credentials lack permissions to read the source or write the destination\n\
                     • Destination bucket does not exist or is not accessible\n\
                     • Source and destination are in different regions (not supported by the storage backend)\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the source object exists using head_object\n\
                     2. Check your AWS credentials and permissions for both buckets\n\
                     3. Ensure the destination bucket exists and is writable\n\
                     4. Verify the source and destination are served by the same region/endpoint",
                    req.source_bucket,
                    req.source_key,
                    req.destination_bucket,
                    req.destination_key,
                    e
                )
            }
        }
    }

    #[tool(
        description = "Retrieve metadata (size, ETag, content type, storage class, version, user metadata) for an S3 object without downloading its content",
        annotations(read_only_hint = true)
    )]
    pub async fn head_object(&self, Parameters(req): Parameters<HeadObjectRequest>) -> String {
        info!(
            "Executing head_object tool: s3://{}/{}",
            req.bucket_name, req.object_key
        );

        match self
            .s3_client
            .head_object_detailed(
                &req.bucket_name,
                &req.object_key,
                HeadObjectOptions {
                    version_id: req.version_id.clone(),
                    part_number: req.part_number,
                    checksum_mode: req.checksum_mode,
                    if_match: req.if_match.clone(),
                    if_none_match: req.if_none_match.clone(),
                    if_modified_since: req.if_modified_since.clone(),
                    if_unmodified_since: req.if_unmodified_since.clone(),
                    sse_customer_algorithm: req.sse_customer_algorithm.clone(),
                    sse_customer_key: req.sse_customer_key.clone(),
                },
            )
            .await
        {
            Ok(result) => {
                let mut result_text = format!(
                    "✅ **Object metadata retrieved!**\n\n\
                     **S3 Location:** s3://{}/{}\n",
                    result.bucket, result.key
                );

                if let Some(size) = result.size {
                    result_text.push_str(&format!(
                        "**Size:** {size} bytes ({:.2} MB)\n",
                        size as f64 / 1_048_576.0
                    ));
                }
                if let Some(ref last_modified) = result.last_modified {
                    result_text.push_str(&format!("**Last Modified:** {last_modified}\n"));
                }
                if let Some(ref etag) = result.etag {
                    result_text.push_str(&format!("**ETag:** {etag}\n"));
                }
                if let Some(ref content_type) = result.content_type {
                    result_text.push_str(&format!("**Content Type:** {content_type}\n"));
                }
                if let Some(ref cache_control) = result.cache_control {
                    result_text.push_str(&format!("**Cache Control:** {cache_control}\n"));
                }
                if let Some(ref content_encoding) = result.content_encoding {
                    result_text.push_str(&format!("**Content Encoding:** {content_encoding}\n"));
                }
                if let Some(ref content_disposition) = result.content_disposition {
                    result_text
                        .push_str(&format!("**Content Disposition:** {content_disposition}\n"));
                }
                if let Some(ref content_language) = result.content_language {
                    result_text.push_str(&format!("**Content Language:** {content_language}\n"));
                }
                if let Some(ref storage_class) = result.storage_class {
                    result_text.push_str(&format!("**Storage Class:** {storage_class}\n"));
                }
                if let Some(ref sse) = result.server_side_encryption {
                    result_text.push_str(&format!("**Server-Side Encryption:** {sse}\n"));
                }
                if let Some(ref algorithm) = result.sse_customer_algorithm {
                    result_text.push_str(&format!(
                        "**Server-Side Encryption:** {algorithm} (SSE-C, customer key MD5 {})\n",
                        result
                            .sse_customer_key_md5
                            .as_deref()
                            .unwrap_or("not reported")
                    ));
                }
                if let Some(parts_count) = result.parts_count {
                    result_text.push_str(&format!("**Parts Count:** {parts_count}\n"));
                }

                // The checksums only travel with a read that asked for them
                // (checksum_mode); every algorithm the version was stored
                // with is reported, with how part-level checksums combine.
                let checksums = [
                    ("CRC32", &result.checksum_crc32),
                    ("CRC32C", &result.checksum_crc32_c),
                    ("CRC64NVME", &result.checksum_crc64_nvme),
                    ("SHA1", &result.checksum_sha1),
                    ("SHA256", &result.checksum_sha256),
                    ("SHA512", &result.checksum_sha512),
                    ("MD5", &result.checksum_md5),
                    ("XXHASH3", &result.checksum_xxhash3),
                    ("XXHASH64", &result.checksum_xxhash64),
                    ("XXHASH128", &result.checksum_xxhash128),
                ];
                if checksums.iter().any(|(_, value)| value.is_some())
                    || result.checksum_type.is_some()
                {
                    result_text.push_str("\n**Checksums:**\n");
                    for (algorithm, value) in checksums.iter().filter(|(_, value)| value.is_some())
                    {
                        result_text.push_str(&format!(
                            "• {algorithm}: `{}`\n",
                            value.as_deref().unwrap_or_default()
                        ));
                    }
                    if let Some(ref checksum_type) = result.checksum_type {
                        result_text.push_str(&format!("• Type: {checksum_type}\n"));
                    }
                }

                if let Some(ref version_id) = result.version_id {
                    result_text.push_str(&format!("**Version ID:** {version_id}\n"));
                }

                // Object Lock settings belong to the version, so they are
                // only reported when the storage backend sent them along.
                if let Some(ref mode) = result.object_lock_mode {
                    result_text.push_str(&format!("**Object Lock Retention:** {}", mode.as_str()));
                    if let Some(ref retain_until) = result.object_lock_retain_until {
                        result_text.push_str(&format!(" until {retain_until}"));
                    }
                    result_text.push('\n');
                }
                if let Some(ref status) = result.object_lock_legal_hold {
                    result_text.push_str(&format!("**Legal Hold:** {}\n", status.as_str()));
                }

                // The restore state belongs to an archived version, so it is
                // only reported when the storage backend sent it along.
                if let Some(in_progress) = result.restore_in_progress {
                    result_text.push_str("**Restore:** ");
                    result_text.push_str(if in_progress {
                        "retrieving the archived copy"
                    } else {
                        "archived copy retrieved"
                    });
                    if let Some(ref expiry) = result.restore_expiry {
                        result_text.push_str(&format!(", available until {expiry}"));
                    }
                    result_text.push('\n');
                }

                if !result.user_metadata.is_empty() {
                    result_text.push_str("\n**User Metadata:**\n");
                    for (key, value) in &result.user_metadata {
                        result_text.push_str(&format!("• {key}: {value}\n"));
                    }
                }

                info!("head_object tool executed successfully");
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to fetch metadata for s3://{}/{}: {:?}",
                    req.bucket_name, req.object_key, e
                );

                format!(
                    "❌ **Failed to fetch object metadata from S3 bucket '{}'**\n\n\
                     **Object Key:** {}\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Object does not exist in the specified bucket\n\
                     • The object is SSE-C-encrypted: such an object answers 400 without sse_customer_algorithm and sse_customer_key\n\
                     • AWS credentials lack permissions to read this object's metadata\n\
                     • Bucket does not exist or is not accessible\n\
                     • Version ID is invalid (for versioned objects)\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the object exists using list_objects\n\
                     2. Check your AWS credentials and permissions\n\
                     3. Ensure the bucket name and object key are correct\n\
                     4. Check if the bucket has versioning enabled",
                    req.bucket_name, req.object_key, e
                )
            }
        }
    }

    #[tool(
        description = "Request the restore of an archived S3 object version: the storage backend retrieves the archived copy in the background and keeps it readable for the given number of days (at least 1). The retrieve bills per retrieved GiB on AWS S3; the tiers trade speed for cost. An object that was never archived answers InvalidObjectState",
        annotations(destructive_hint = false, idempotent_hint = true)
    )]
    pub async fn restore_object(
        &self,
        Parameters(req): Parameters<RestoreObjectRequest>,
    ) -> String {
        info!(
            "Executing restore_object tool: s3://{}/{} for {} days",
            req.bucket_name, req.object_key, req.days
        );

        match self
            .s3_client
            .restore_object(
                &req.bucket_name,
                &req.object_key,
                req.version_id.as_deref(),
                req.days,
                req.tier,
            )
            .await
        {
            Ok(result) => {
                info!("restore_object tool executed successfully");
                let mut result_text = format!(
                    "✅ **Object restore requested!**\n\n\
                     **S3 Location:** s3://{}/{}\n\
                     **Days:** {}\n\
                     **Tier:** {}\n",
                    result.bucket,
                    result.key,
                    result.days,
                    result.tier.as_str()
                );
                if let Some(ref version_id) = result.version_id {
                    result_text.push_str(&format!("**Version ID:** {version_id}\n"));
                }
                result_text.push_str(&format!(
                    "\nℹ️ **Note:** {}",
                    restore::restore_note(result.days, result.tier)
                ));
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to request the restore of s3://{}/{}: {:?}",
                    req.bucket_name, req.object_key, e
                );

                format!(
                    "❌ **Failed to request the restore of s3://{}/{}**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Object or version does not exist in the specified bucket\n\
                     • The object is not archived, so there is nothing to retrieve: the storage backend answers InvalidObjectState\n\
                     • A restore for this object is already in progress: the storage backend answers RestoreAlreadyInProgress\n\
                     • The retrieval tier is not valid for the object's storage class on AWS S3 (Expedited applies to S3 Glacier Flexible Retrieval and S3 Intelligent-Tiering Archive, not Glacier Deep Archive)\n\
                     • AWS credentials lack permission to restore objects\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the object exists using list_objects\n\
                     2. Read the restore state with head_object\n\
                     3. Check your AWS credentials and permissions",
                    req.bucket_name, req.object_key, e
                )
            }
        }
    }

    #[tool(
        description = "Run a SQL query against an S3 object on the storage backend, without downloading it: reads CSV, JSON, and Parquet objects (optionally gzip or bzip2 compressed) and returns the records the query produced, capped in size. RustFS and MinIO support S3 Select; AWS S3 has deprecated it for new customers",
        annotations(read_only_hint = true)
    )]
    pub async fn select_object_content(
        &self,
        Parameters(req): Parameters<SelectObjectContentRequest>,
    ) -> String {
        info!(
            "Executing select_object_content tool: s3://{}/{}",
            req.bucket_name, req.object_key
        );

        let scan_range = match (req.scan_range_start, req.scan_range_end) {
            (Some(start), Some(end)) => Some((start, end)),
            (None, None) => None,
            _ => {
                return format!(
                    "❌ **Failed to run the select query on s3://{}/{}**\n\n\
                     **Error:** Both scan_range_start and scan_range_end must be provided together to scan a byte range.",
                    req.bucket_name, req.object_key
                );
            }
        };

        let csv_options = req.csv_field_delimiter.is_some() || req.csv_file_header_info.is_some();
        let csv_options = if csv_options {
            Some(crate::s3_client::SelectCsvOptions {
                field_delimiter: req.csv_field_delimiter,
                file_header_info: req.csv_file_header_info,
            })
        } else {
            None
        };

        match self
            .s3_client
            .select_object_content_with_sse_customer_key(
                &req.bucket_name,
                &req.object_key,
                &req.expression,
                req.input_format,
                req.input_compression
                    .unwrap_or(crate::s3_client::SelectCompression::None),
                &csv_options,
                req.json_type,
                req.output_format,
                scan_range,
                req.max_output_bytes,
                req.sse_customer_algorithm.as_deref(),
                req.sse_customer_key.as_deref(),
            )
            .await
        {
            Ok(result) => {
                info!("select_object_content tool executed successfully");
                let cap = req
                    .max_output_bytes
                    .unwrap_or(crate::s3_client::SELECT_DEFAULT_OUTPUT_BYTES);
                let truncated_line = if result.truncated {
                    "**Truncated:** yes\n"
                } else {
                    "**Truncated:** no\n"
                };
                format!(
                    "✅ **Select query finished!**\n\n\
                     **S3 Location:** s3://{}/{}\n\
                     **Expression:** `{}`\n\
                     {}\
                     **Records ({} bytes):**\n\
                     ```\n{}\n```\n\n\
                     ℹ️ **Note:** {}",
                    result.bucket,
                    result.key,
                    result.expression,
                    truncated_line,
                    result.records.len(),
                    result.records,
                    select_content::result_note(&result, cap)
                )
            }
            Err(e) => {
                error!(
                    "Failed to run the select query on s3://{}/{}: {:?}",
                    req.bucket_name, req.object_key, e
                );

                format!(
                    "❌ **Failed to run the select query on s3://{}/{}**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Object does not exist in the specified bucket\n\
                     • The expression is not valid SQL for the object's format, or the object is not in the input_format the request named\n\
                     • The object uses SSE-C and requires its customer key\n\
                     • The storage backend does not support S3 Select or the requested format/compression\n\
                     • AWS credentials lack permission to read this object\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the object exists and its format with head_object\n\
                     2. Try a simpler expression, e.g. SELECT * FROM S3Object LIMIT 10\n\
                     3. Check your AWS credentials and permissions",
                    req.bucket_name, req.object_key, e
                )
            }
        }
    }

    #[tool(
        description = "Get the attributes of an S3 object version without downloading its content: ETag, the checksums it was stored with, the parts it was assembled from, storage class, and size",
        annotations(read_only_hint = true)
    )]
    pub async fn get_object_attributes(
        &self,
        Parameters(req): Parameters<GetObjectAttributesRequest>,
    ) -> String {
        info!(
            "Executing get_object_attributes tool: s3://{}/{}",
            req.bucket_name, req.object_key
        );

        match self
            .s3_client
            .get_object_attributes_with_sse_customer_key(
                &req.bucket_name,
                &req.object_key,
                req.version_id.as_deref(),
                req.sse_customer_algorithm.as_deref(),
                req.sse_customer_key.as_deref(),
            )
            .await
        {
            Ok(result) => {
                let mut result_text = format!(
                    "✅ **Object attributes retrieved!**\n\n\
                     **S3 Location:** s3://{}/{}\n",
                    result.bucket, result.key
                );

                if let Some(ref version_id) = result.version_id {
                    result_text.push_str(&format!("**Version ID:** {version_id}\n"));
                }
                if let Some(size) = result.size {
                    result_text.push_str(&format!(
                        "**Size:** {size} bytes ({:.2} MB)\n",
                        size as f64 / 1_048_576.0
                    ));
                }
                if let Some(ref last_modified) = result.last_modified {
                    result_text.push_str(&format!("**Last Modified:** {last_modified}\n"));
                }
                if let Some(ref etag) = result.etag {
                    result_text.push_str(&format!("**ETag:** {etag}\n"));
                }
                if let Some(ref storage_class) = result.storage_class {
                    result_text.push_str(&format!("**Storage Class:** {storage_class}\n"));
                }

                match result.checksums.as_slice() {
                    [] => {
                        result_text.push_str("**Checksum:** none recorded by the storage backend\n")
                    }
                    checksums => {
                        // A COMPOSITE checksum is one object-level value
                        // computed from the per-part checksums; a
                        // FULL_OBJECT checksum covers the object directly.
                        let scope = match result.checksum_type.as_deref() {
                            Some("COMPOSITE") => {
                                " (composite of the parts; validates the whole object)"
                            }
                            Some("FULL_OBJECT") => " (covers the whole object)",
                            _ => "",
                        };
                        result_text.push_str("**Checksums:**\n");
                        for checksum in checksums {
                            result_text.push_str(&format!(
                                "• {}: `{}`{scope}\n",
                                checksum.algorithm, checksum.value
                            ));
                        }
                    }
                }

                if result.parts.is_empty() {
                    // General-purpose S3 buckets report no parts for
                    // multipart objects without an additional checksum, so
                    // an empty list says nothing about the upload history.
                    result_text.push_str("**Parts:** none reported by the storage backend\n");
                } else {
                    result_text.push_str(&format!("**Parts:** {}", result.parts.len()));
                    if let Some(total) = result.total_parts_count {
                        result_text.push_str(&format!(" (total: {total})"));
                    }
                    result_text.push_str(":\n");
                    for part in &result.parts {
                        let number = part.part_number.map_or("-".to_string(), |n| n.to_string());
                        let size = part.size.map_or("size not reported".to_string(), |size| {
                            format!("{size} bytes")
                        });
                        result_text.push_str(&format!("• Part {number}: {size}\n"));
                        for checksum in &part.checksums {
                            // Some backends repeat the object's composite digest
                            // in each part's field. A suffixed digest is not a
                            // Base64 checksum of an individual part.
                            let note = if result.checksum_type.as_deref() == Some("COMPOSITE")
                                && checksum.value.rsplit_once('-').is_some_and(|(_, count)| {
                                    !count.is_empty() && count.bytes().all(|b| b.is_ascii_digit())
                                })
                                && result.checksums.contains(checksum)
                            {
                                " (backend repeated the object checksum; not a part checksum)"
                            } else {
                                ""
                            };
                            result_text.push_str(&format!(
                                "  - {}: `{}`{note}\n",
                                checksum.algorithm, checksum.value
                            ));
                        }
                    }
                }

                if result.delete_marker {
                    result_text.push_str(
                        "\nℹ️ **Note:** The current version of this key is a delete marker; pass a version_id to read the attributes of an earlier version.\n",
                    );
                }

                info!("get_object_attributes tool executed successfully");
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to get the attributes of s3://{}/{}: {:?}",
                    req.bucket_name, req.object_key, e
                );

                format!(
                    "❌ **Failed to get the attributes of object s3://{}/{}**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Object (or the requested version) does not exist\n\
                     • The object uses SSE-C and requires its customer key\n\
                     • The storage backend does not support reading object attributes\n\
                     • AWS credentials lack permission to read object attributes: without a version ID S3 requires s3:GetObject together with s3:GetObjectAttributes, and with a version ID it requires s3:GetObjectVersion together with s3:GetObjectVersionAttributes\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the object exists using head_object\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, req.object_key, e
                )
            }
        }
    }

    #[tool(
        description = "Get the tags (key-value pairs) of an S3 object, or of a specific version of it",
        annotations(read_only_hint = true)
    )]
    pub async fn get_object_tagging(
        &self,
        Parameters(req): Parameters<GetObjectTaggingRequest>,
    ) -> String {
        info!(
            "Executing get_object_tagging tool: s3://{}/{}",
            req.bucket_name, req.object_key
        );

        match self
            .s3_client
            .get_object_tagging(&req.bucket_name, &req.object_key, req.version_id.as_deref())
            .await
        {
            Ok(result) => {
                let mut result_text = format!(
                    "✅ **Object tags retrieved!**\n\n\
                     **S3 Location:** s3://{}/{}\n",
                    result.bucket, result.key
                );

                if let Some(ref version_id) = result.version_id {
                    result_text.push_str(&format!("**Version ID:** {version_id}\n"));
                }

                if result.tags.is_empty() {
                    result_text.push_str("\nℹ️ **Note:** This object has no tags.\n");
                } else {
                    result_text.push_str("\n**Tags:**\n");
                    for (key, value) in &result.tags {
                        result_text.push_str(&format!("• {key}: {value}\n"));
                    }
                }

                info!("get_object_tagging tool executed successfully");
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to get tags for s3://{}/{}: {:?}",
                    req.bucket_name, req.object_key, e
                );

                format!(
                    "❌ **Failed to get the tags of object s3://{}/{}**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Object (or the requested version) does not exist\n\
                     • AWS credentials lack permission to read object tags\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the object exists using head_object\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, req.object_key, e
                )
            }
        }
    }

    #[tool(
        description = "Set the tags (key-value pairs) of an S3 object, or of a specific version of it. The given tags replace every existing tag of that object version",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn put_object_tagging(
        &self,
        Parameters(req): Parameters<PutObjectTaggingRequest>,
    ) -> String {
        info!(
            "Executing put_object_tagging tool: {} tag(s) on s3://{}/{}",
            req.tags.len(),
            req.bucket_name,
            req.object_key
        );

        match self
            .s3_client
            .put_object_tagging(
                &req.bucket_name,
                &req.object_key,
                req.version_id.as_deref(),
                &req.tags,
            )
            .await
        {
            Ok(()) => {
                let mut result_text = format!(
                    "✅ **Object tags updated!**\n\n\
                     **S3 Location:** s3://{}/{}\n",
                    req.bucket_name, req.object_key
                );

                if let Some(ref version_id) = req.version_id {
                    result_text.push_str(&format!("**Version ID:** {version_id}\n"));
                }

                result_text.push_str("\n**Tags:**\n");
                for (key, value) in sorted_tags(&req.tags) {
                    result_text.push_str(&format!("• {key}: {value}\n"));
                }

                result_text.push_str(
                    "\n⚠️ **Note:** The previous tag set was replaced. Tags belong to a single object version; other versions keep their own tags.",
                );

                info!("put_object_tagging tool executed successfully");
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to set tags on s3://{}/{}: {:?}",
                    req.bucket_name, req.object_key, e
                );

                format!(
                    "❌ **Failed to set the tags of object s3://{}/{}**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Object (or the requested version) does not exist\n\
                     • AWS credentials lack permission to write object tags\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the object exists using head_object\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, req.object_key, e
                )
            }
        }
    }

    #[tool(
        description = "Remove every tag from an S3 object, or from a specific version of it",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn delete_object_tagging(
        &self,
        Parameters(req): Parameters<DeleteObjectTaggingRequest>,
    ) -> String {
        info!(
            "Executing delete_object_tagging tool: s3://{}/{}",
            req.bucket_name, req.object_key
        );

        match self
            .s3_client
            .delete_object_tagging(&req.bucket_name, &req.object_key, req.version_id.as_deref())
            .await
        {
            Ok(()) => {
                let mut result_text = format!(
                    "✅ **Object tags removed!**\n\n\
                     **S3 Location:** s3://{}/{}\n",
                    req.bucket_name, req.object_key
                );

                if let Some(ref version_id) = req.version_id {
                    result_text.push_str(&format!("**Version ID:** {version_id}\n"));
                }

                info!("delete_object_tagging tool executed successfully");
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to remove tags from s3://{}/{}: {:?}",
                    req.bucket_name, req.object_key, e
                );

                format!(
                    "❌ **Failed to remove the tags of object s3://{}/{}**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Object (or the requested version) does not exist\n\
                     • AWS credentials lack permission to write object tags\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the object exists using head_object\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, req.object_key, e
                )
            }
        }
    }

    #[tool(
        description = "Get the tags (key-value pairs) of an S3 bucket",
        annotations(read_only_hint = true)
    )]
    pub async fn get_bucket_tagging(
        &self,
        Parameters(req): Parameters<GetBucketTaggingRequest>,
    ) -> String {
        info!(
            "Executing get_bucket_tagging tool for bucket: {}",
            req.bucket_name
        );

        match self.s3_client.get_bucket_tagging(&req.bucket_name).await {
            Ok(result) => {
                let mut result_text = format!(
                    "✅ **Bucket tags retrieved!**\n\n\
                     **Bucket:** {}\n",
                    result.bucket
                );

                if result.tags.is_empty() {
                    result_text.push_str("\nℹ️ **Note:** This bucket has no tags.\n");
                } else {
                    result_text.push_str("\n**Tags:**\n");
                    for (key, value) in &result.tags {
                        result_text.push_str(&format!("• {key}: {value}\n"));
                    }
                }

                info!("get_bucket_tagging tool executed successfully");
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to get tags for bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to get the tags of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permission to read bucket tags\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Set the tags (key-value pairs) of an S3 bucket. The given tags replace every existing tag of the bucket",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn put_bucket_tagging(
        &self,
        Parameters(req): Parameters<PutBucketTaggingRequest>,
    ) -> String {
        info!(
            "Executing put_bucket_tagging tool: {} tag(s) on bucket '{}'",
            req.tags.len(),
            req.bucket_name
        );

        match self
            .s3_client
            .put_bucket_tagging(&req.bucket_name, &req.tags)
            .await
        {
            Ok(()) => {
                let mut result_text = format!(
                    "✅ **Bucket tags updated!**\n\n\
                     **Bucket:** {}\n",
                    req.bucket_name
                );

                result_text.push_str("\n**Tags:**\n");
                for (key, value) in sorted_tags(&req.tags) {
                    result_text.push_str(&format!("• {key}: {value}\n"));
                }

                result_text.push_str("\n⚠️ **Note:** The previous tag set was replaced.");

                info!("put_bucket_tagging tool executed successfully");
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to set tags on bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to set the tags of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permission to write bucket tags\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Remove every tag from an S3 bucket",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn delete_bucket_tagging(
        &self,
        Parameters(req): Parameters<DeleteBucketTaggingRequest>,
    ) -> String {
        info!(
            "Executing delete_bucket_tagging tool for bucket: {}",
            req.bucket_name
        );

        match self.s3_client.delete_bucket_tagging(&req.bucket_name).await {
            Ok(()) => {
                info!("delete_bucket_tagging tool executed successfully");
                format!(
                    "✅ **Bucket tags removed!**\n\n\
                     **Bucket:** {}\n\n\
                     ℹ️ **Note:** Every tag was removed from this bucket.",
                    req.bucket_name
                )
            }
            Err(e) => {
                error!(
                    "Failed to remove tags from bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to remove the tags of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permission to write bucket tags\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Mint temporary STS credentials (AssumeRole) valid for 15 minutes to 12 hours. The credentials inherit the caller's permissions, optionally narrowed by an inline session policy; RustFS derives the role from the calling user and ignores the role ARN. Not available in read-only mode or on a server started with --allowed-buckets",
        annotations(destructive_hint = false)
    )]
    pub async fn assume_role(&self, Parameters(req): Parameters<AssumeRoleRequest>) -> String {
        info!(
            "Executing assume_role tool for {} second(s)",
            req.duration_seconds
        );

        let duration_seconds = req.duration_seconds;
        if !(crate::s3_client::MIN_DURATION_SECONDS..=crate::s3_client::MAX_DURATION_SECONDS)
            .contains(&duration_seconds)
        {
            return format!(
                "❌ **Invalid duration_seconds {}**\n\n\
                 The credentials stay valid for 900-43200 seconds (15 minutes to 12 hours) \
                 — adjust duration_seconds and try again.",
                duration_seconds
            );
        }

        let role_arn = req
            .role_arn
            .clone()
            .unwrap_or_else(|| crate::s3_client::DEFAULT_ROLE_ARN.to_string());
        let role_session_name = req
            .role_session_name
            .clone()
            .unwrap_or_else(|| crate::s3_client::DEFAULT_SESSION_NAME.to_string());
        // The policy is checked before anything is sent: a backend that
        // refuses it names no field, and RustFS accepts one without a
        // statement by minting credentials that can do nothing.
        let policy = match &req.policy {
            Some(policy) => match crate::s3_client::session_policy_document(policy) {
                Ok(document) => Some(document),
                Err(error) => {
                    return format!(
                        "❌ **Invalid session policy**\n\n\
                             **Error:** {error:#}\n\n\
                             Pass a JSON policy document with `Version` (\"2012-10-17\") and a \
                             `Statement` array, at most {} characters as sent.",
                        crate::s3_client::MAX_SESSION_POLICY_CHARS
                    );
                }
            },
            None => None,
        };

        match crate::s3_client::assume_role(
            self.config(),
            duration_seconds,
            &role_arn,
            &role_session_name,
            policy.as_deref(),
        )
        .await
        {
            Ok(credentials) => {
                info!("assume_role tool executed successfully");
                let mut result_text = format!(
                    "✅ **Temporary credentials minted!**\n\n\
                     **Access Key ID:** {}\n\
                     **Secret Access Key:** {}\n\
                     **Session Token:** {}\n",
                    credentials.access_key_id,
                    credentials.secret_access_key,
                    credentials.session_token
                );
                if let Some(ref expiration) = credentials.expiration {
                    result_text.push_str(&format!("**Valid Until:** {expiration}\n"));
                }
                result_text.push_str(
                    "\nℹ️ **Note:** The credentials carry this caller's permissions (narrowed \
                     by the session policy when one was given) until they expire — share them \
                     carefully. Pass them to another rustfs-mcp instance with \
                     `--session-token` or the `AWS_SESSION_TOKEN` environment variable.",
                );
                result_text
            }
            Err(e) => {
                error!("Failed to assume role: {:?}", e);
                let config = self.config();
                let mut causes = String::from(
                    "• The storage backend does not serve the STS query API on its endpoint\n\
                     • The caller's policy does not allow sts:AssumeRole\n\
                     • The backend refused the session policy: RustFS takes Version \
                     \"2012-10-17\" only and needs Effect and Resource in every statement\n",
                );
                if config.normalized_session_token().is_some() {
                    causes.push_str(
                        "• This server was started with --session-token: RustFS answers an \
                         AssumeRole made with temporary credentials with AccessDenied, so \
                         temporary credentials cannot mint credentials of their own\n",
                    );
                }
                if config.endpoint_url.is_none() {
                    causes.push_str(&format!(
                        "• No --endpoint-url is configured, so the request went to AWS STS \
                         (sts.{}.amazonaws.com), not to a storage backend\n",
                        config.region
                    ));
                }
                causes.push_str("• AWS credentials lack permission or the endpoint is unreachable");
                format!(
                    "❌ **Failed to mint temporary credentials**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n{causes}",
                    e
                )
            }
        }
    }

    #[tool(
        description = "Mint temporary STS credentials (AssumeRoleWithWebIdentity) from an OIDC web identity token, valid for 15 minutes to 12 hours. The token is the authentication: the credentials carry the identity it proves, optionally narrowed by an inline session policy. The token travels as the request body, so the endpoint must speak HTTPS — plain HTTP is only accepted on a loopback address for a local setup. Not available in read-only mode or on a server started with --allowed-buckets",
        annotations(destructive_hint = false)
    )]
    pub async fn assume_role_with_web_identity(
        &self,
        Parameters(req): Parameters<AssumeRoleWithWebIdentityRequest>,
    ) -> String {
        info!(
            "Executing assume_role_with_web_identity tool for {} second(s)",
            req.duration_seconds
        );

        let duration_seconds = req.duration_seconds;
        if !(crate::s3_client::MIN_DURATION_SECONDS..=crate::s3_client::MAX_DURATION_SECONDS)
            .contains(&duration_seconds)
        {
            return format!(
                "❌ **Invalid duration_seconds {}**\n\n\
                 The credentials stay valid for 900-43200 seconds (15 minutes to 12 hours) \
                 — adjust duration_seconds and try again.",
                duration_seconds
            );
        }

        let role_arn = req
            .role_arn
            .clone()
            .unwrap_or_else(|| crate::s3_client::DEFAULT_ROLE_ARN.to_string());
        let role_session_name = req
            .role_session_name
            .clone()
            .unwrap_or_else(|| crate::s3_client::DEFAULT_SESSION_NAME.to_string());
        // The policy is checked before anything is sent: a backend that
        // refuses it names no field, and RustFS accepts one without a
        // statement by minting credentials that can do nothing.
        let policy = match &req.policy {
            Some(policy) => match crate::s3_client::session_policy_document(policy) {
                Ok(document) => Some(document),
                Err(error) => {
                    return format!(
                        "❌ **Invalid session policy**\n\n\
                             **Error:** {error:#}\n\n\
                             Pass a JSON policy document with `Version` (\"2012-10-17\") and a \
                             `Statement` array, at most {} characters as sent.",
                        crate::s3_client::MAX_SESSION_POLICY_CHARS
                    );
                }
            },
            None => None,
        };

        match crate::s3_client::assume_role_with_web_identity(
            self.config(),
            &req.web_identity_token,
            duration_seconds,
            &role_arn,
            &role_session_name,
            policy.as_deref(),
        )
        .await
        {
            Ok(credentials) => {
                info!("assume_role_with_web_identity tool executed successfully");
                let mut result_text = format!(
                    "✅ **Temporary credentials minted!**\n\n\
                     **Access Key ID:** {}\n\
                     **Secret Access Key:** {}\n\
                     **Session Token:** {}\n",
                    credentials.access_key_id,
                    credentials.secret_access_key,
                    credentials.session_token
                );
                if let Some(ref expiration) = credentials.expiration {
                    result_text.push_str(&format!("**Valid Until:** {expiration}\n"));
                }
                result_text.push_str(
                    "\nℹ️ **Note:** The credentials carry the identity the web identity token \
                     proves (narrowed by the session policy when one was given) until they \
                     expire — share them carefully. Pass them to another rustfs-mcp instance \
                     with `--session-token` or the `AWS_SESSION_TOKEN` environment variable.",
                );
                result_text
            }
            Err(e) => {
                error!("Failed to assume role with web identity: {:?}", e);
                let config = self.config();
                let mut causes = String::from(
                    "• The storage backend does not serve the STS query API on its endpoint\n\
                     • The backend has no OIDC provider configured, or the web identity token \
                     is expired, malformed, or not issued by it\n\
                     • The backend refused the session policy: RustFS takes Version \
                     \"2012-10-17\" only and needs Effect and Resource in every statement\n",
                );
                if config.endpoint_url.is_none() {
                    causes.push_str(&format!(
                        "• No --endpoint-url is configured, so the request went to AWS STS \
                         (sts.{}.amazonaws.com), not to a storage backend\n",
                        config.region
                    ));
                }
                causes.push_str("• The endpoint is unreachable");
                format!(
                    "❌ **Failed to mint temporary credentials from the web identity token**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n{causes}",
                    e
                )
            }
        }
    }

    #[tool(
        description = "Generate a presigned URL for an S3 object: 'get' URLs grant temporary download access, 'put' URLs grant temporary upload access, without embedding AWS credentials in the client",
        annotations(destructive_hint = false, idempotent_hint = true)
    )]
    pub async fn presigned_url(&self, Parameters(req): Parameters<PresignUrlRequest>) -> String {
        // Clamp to the SigV4 limits as documented in the schema
        // (1-604800 seconds, 7-day maximum).
        let expires_in_secs = req.expires_in_secs.clamp(1, 604800);

        info!(
            "Executing presigned_url tool: {:?} s3://{}/{} (expires in {}s)",
            req.method, req.bucket_name, req.object_key, expires_in_secs
        );

        match self
            .s3_client
            .presigned_url(
                &req.bucket_name,
                &req.object_key,
                req.method,
                expires_in_secs,
                req.version_id.as_deref(),
                req.content_type.as_deref(),
                req.response_content_type.as_deref(),
                req.response_content_disposition.as_deref(),
            )
            .await
        {
            Ok(result) => {
                let expiry_hint = if result.expires_in_secs % 3600 == 0 {
                    format!("{} hour(s)", result.expires_in_secs / 3600)
                } else {
                    format!("{} minute(s)", result.expires_in_secs / 60)
                };

                let mut result_text = format!(
                    "✅ **Presigned URL generated!**\n\n\
                     **S3 Location:** s3://{}/{}\n\
                     **Method:** {}\n\
                     **Valid For:** {} seconds (~{})\n\n\
                     **URL:**\n```\n{}\n```\n",
                    result.bucket,
                    result.key,
                    result.method,
                    result.expires_in_secs,
                    expiry_hint,
                    result.url
                );

                if req.expires_in_secs != expires_in_secs {
                    result_text.push_str(&format!(
                        "\n💡 **Note:** the requested expiry of {} seconds was clamped to the allowed range of 1-604800 seconds.",
                        req.expires_in_secs
                    ));
                }

                match req.method {
                    PresignMethod::Get => {
                        let suggested_name = result.key.rsplit('/').next().unwrap_or("download");
                        result_text.push_str(&format!(
                            "\n**Download example:**\n```\ncurl -o {} \"<url>\"\n```",
                            shell_single_quote(suggested_name)
                        ));
                    }
                    PresignMethod::Put => {
                        if let Some(ref content_type) = req.content_type {
                            result_text.push_str(&format!(
                                "\n**Upload example:**\n```\ncurl -X PUT -H {} --upload-file '<local-file>' \"<url>\"\n```",
                                shell_single_quote(&format!("Content-Type: {content_type}"))
                            ));
                        } else {
                            result_text.push_str(
                                "\n**Upload example:**\n```\ncurl -X PUT --upload-file '<local-file>' \"<url>\"\n```",
                            );
                        }
                    }
                }

                result_text.push_str(
                    "\n\n⚠️ **Note:** Anyone holding this URL can perform the operation until it expires — share it carefully.",
                );

                info!("presigned_url tool executed successfully");
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to generate presigned URL for s3://{}/{}: {:?}",
                    req.bucket_name, req.object_key, e
                );

                format!(
                    "❌ **Failed to generate presigned URL for S3 bucket '{}'**\n\n\
                     **Object Key:** {}\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • AWS credentials are missing or invalid (presigning signs with the configured credentials)\n\
                     • The configured region does not match the bucket\n\
                     • expires_in_secs is outside the 1-604800 seconds range\n\
                     • Custom endpoint is misconfigured\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify your AWS credentials are set and valid\n\
                     2. Ensure the region and endpoint configuration are correct\n\
                     3. Use an expires_in_secs value between 1 and 604800",
                    req.bucket_name, req.object_key, e
                )
            }
        }
    }

    #[tool(
        description = "Generate a presigned S3 POST policy for browser form uploads: the form action URL and its signed fields (key, policy, x-amz-signature, ...) let a client upload an object directly, without embedding AWS credentials in the client",
        annotations(destructive_hint = false, idempotent_hint = true)
    )]
    pub async fn presigned_post(
        &self,
        Parameters(req): Parameters<PresignedPostRequest>,
    ) -> String {
        // Clamp to the SigV4 limits as documented in the schema
        // (1-604800 seconds, 7-day maximum).
        let expires_in_secs = req.expires_in_secs.clamp(1, 604800);

        info!(
            "Executing presigned_post tool: s3://{} (expires in {}s)",
            req.bucket_name, expires_in_secs
        );

        match crate::s3_client::presigned_post(
            self.config(),
            &req.bucket_name,
            req.key.as_deref(),
            req.key_prefix.as_deref(),
            req.content_type.as_deref(),
            req.content_length_min,
            req.content_length_max,
            expires_in_secs,
        ) {
            Ok(result) => {
                let expiry_hint = if result.expires_in_secs % 3600 == 0 {
                    format!("{} hour(s)", result.expires_in_secs / 3600)
                } else {
                    format!("{} minute(s)", result.expires_in_secs / 60)
                };

                let location = match &result.key_prefix {
                    Some(prefix) => {
                        format!(
                            "s3://{}/{}* (any key under the prefix)",
                            result.bucket, prefix
                        )
                    }
                    None => format!("s3://{}/{}", result.bucket, result.key),
                };

                let mut result_text = format!(
                    "✅ **Presigned POST policy generated!**\n\n\
                     **S3 Location:** {location}\n\
                     **Valid Until:** {} ({} seconds, ~{})\n\n\
                     **Form action:**\n```\n{}\n```\n",
                    result.expiration, result.expires_in_secs, expiry_hint, result.url
                );

                // Markdown table cells do not carry a raw pipe, so the
                // values (base64 aside, caller-chosen keys) are escaped.
                result_text.push_str("\n**Form fields:**\n\n| Field | Value |\n| --- | --- |\n");
                for (name, value) in &result.fields {
                    result_text
                        .push_str(&format!("| `{name}` | `{}` |\n", value.replace('|', "\\|")));
                }

                if result.key_prefix.is_some() {
                    result_text.push_str(&format!(
                        "\n💡 **Note:** the form's `key` field carries `{}`: the browser expands \
                         `${{filename}}` to the selected file's name, so every upload lands under \
                         the prefix.",
                        result.key
                    ));
                }

                // The multipart form posts every field and then the file,
                // so a ready-to-paste example can name them in order.
                let mut curl = String::from("curl ");
                for (name, value) in &result.fields {
                    curl.push_str(&format!(
                        "--form-string {} ",
                        shell_single_quote(&format!("{name}={value}"))
                    ));
                }
                curl.push_str(&format!(
                    "-F {} {}",
                    shell_single_quote("file=@<local-file>"),
                    shell_single_quote(&result.url)
                ));
                result_text.push_str(&format!("\n**Upload example:**\n```\n{curl}\n```"));

                if req.expires_in_secs != expires_in_secs {
                    result_text.push_str(&format!(
                        "\n\n💡 **Note:** the requested expiry of {} seconds was clamped to the allowed range of 1-604800 seconds.",
                        req.expires_in_secs
                    ));
                }

                result_text.push_str(
                    "\n\n⚠️ **Note:** Anyone holding these form fields can upload under this policy until it expires — share it carefully.",
                );

                info!("presigned_post tool executed successfully");
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to generate presigned POST policy for s3://{}: {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to generate presigned POST policy for S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • key and key_prefix are mutually exclusive: give one exact destination (key) or one destination prefix (key_prefix), and neither may be empty\n\
                     • expires_in_secs is outside the 1-604800 seconds range\n\
                     • content_length_min and content_length_max must be provided together, non-negative, with min not exceeding max\n\n\
                     **Troubleshooting steps:**\n\
                     1. Provide either key or key_prefix\n\
                     2. Use an expires_in_secs value between 1 and 604800\n\
                     3. Provide content_length_min and content_length_max together, with min ≤ max",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Get the cross-origin resource sharing (CORS) rules of an S3 bucket: the origins, HTTP methods, and headers that browsers on other origins may use",
        annotations(read_only_hint = true)
    )]
    pub async fn get_bucket_cors(
        &self,
        Parameters(req): Parameters<GetBucketCorsRequest>,
    ) -> String {
        info!(
            "Executing get_bucket_cors tool for bucket: {}",
            req.bucket_name
        );

        match self.s3_client.get_bucket_cors(&req.bucket_name).await {
            Ok(result) => {
                if result.rules.is_empty() {
                    // A bucket without a CORS configuration is in its default
                    // state, not in an error state; say so instead of failing.
                    info!(
                        "get_bucket_cors tool executed successfully: bucket '{}' has no CORS configuration",
                        req.bucket_name
                    );
                    return format!(
                        "✅ **Bucket CORS configuration retrieved!**\n\n\
                         **Bucket:** {}\n\n\
                         ℹ️ **Note:** No CORS configuration is set for this bucket; browser cross-origin requests from other origins are not allowed.",
                        result.bucket
                    );
                }

                let mut result_text = format!(
                    "✅ **Bucket CORS configuration retrieved!**\n\n\
                     **Bucket:** {}\n\n",
                    result.bucket
                );

                for (index, rule) in result.rules.iter().enumerate() {
                    let number = index + 1;
                    result_text.push_str(&format!("{number}. **Rule {number}**\n"));
                    if let Some(ref id) = rule.id {
                        result_text.push_str(&format!("   - ID: `{id}`\n"));
                    }
                    result_text.push_str(&format!(
                        "   - Allowed Methods: {}\n",
                        rule.allowed_methods.join(", ")
                    ));
                    result_text.push_str(&format!(
                        "   - Allowed Origins: {}\n",
                        rule.allowed_origins.join(", ")
                    ));
                    if !rule.allowed_headers.is_empty() {
                        result_text.push_str(&format!(
                            "   - Allowed Headers: {}\n",
                            rule.allowed_headers.join(", ")
                        ));
                    }
                    if !rule.expose_headers.is_empty() {
                        result_text.push_str(&format!(
                            "   - Expose Headers: {}\n",
                            rule.expose_headers.join(", ")
                        ));
                    }
                    if let Some(max_age_seconds) = rule.max_age_seconds {
                        result_text.push_str(&format!("   - Max Age: {max_age_seconds} seconds\n"));
                    }
                    result_text.push('\n');
                }

                info!(
                    "get_bucket_cors tool executed successfully for bucket '{}': {} rule(s)",
                    req.bucket_name,
                    result.rules.len()
                );
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to get the CORS configuration for bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to get the CORS configuration of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permissions to read the bucket configuration\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Replace the cross-origin resource sharing (CORS) configuration of an S3 bucket with the given rules, which decide the origins, HTTP methods, and headers browsers on other origins may use. The rules replace the whole configuration, so send every rule that should apply",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn put_bucket_cors(
        &self,
        Parameters(req): Parameters<PutBucketCorsRequest>,
    ) -> String {
        info!(
            "Executing put_bucket_cors tool for bucket '{}' with {} rule(s)",
            req.bucket_name,
            req.rules.len()
        );

        match self
            .s3_client
            .put_bucket_cors(&req.bucket_name, &req.rules)
            .await
        {
            Ok(()) => {
                let mut result_text = format!(
                    "✅ **Bucket CORS configuration updated!**\n\n\
                     **Bucket:** {}\n\
                     **Rules:** {}\n\n\
                     **Rules applied:**\n",
                    req.bucket_name,
                    req.rules.len()
                );

                for (index, rule) in req.rules.iter().enumerate() {
                    result_text.push_str(&format!(
                        "• {}: methods {}; origins {}\n",
                        rule.label(index),
                        rule.allowed_methods.join(", "),
                        rule.allowed_origins.join(", ")
                    ));
                }

                info!(
                    "put_bucket_cors tool executed successfully for bucket '{}': {} rule(s) set",
                    req.bucket_name,
                    req.rules.len()
                );
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to set the CORS configuration of bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to update the CORS configuration of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • The rule list is empty (remove the configuration with delete_bucket_cors instead)\n\
                     • A rule has no allowed methods, an unsupported method (only GET, PUT, POST, DELETE, HEAD), or no allowed origins\n\
                     • A rule's max_age_seconds is outside the allowed range of 0-86400\n\
                     • AWS credentials lack permissions to change the bucket configuration\n\
                     • Bucket does not exist or is not accessible\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Correct the rule named in the error; each rule needs at least one allowed method and one allowed origin\n\
                     2. Check your AWS credentials and permissions\n\
                     3. Verify the bucket exists using list_buckets",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Remove the cross-origin resource sharing (CORS) configuration of an S3 bucket: afterwards browsers on other origins are no longer allowed to make cross-origin requests to it",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn delete_bucket_cors(
        &self,
        Parameters(req): Parameters<DeleteBucketCorsRequest>,
    ) -> String {
        info!(
            "Executing delete_bucket_cors tool for bucket: {}",
            req.bucket_name
        );

        match self.s3_client.delete_bucket_cors(&req.bucket_name).await {
            Ok(()) => {
                info!("delete_bucket_cors tool executed successfully");

                format!(
                    "✅ **Bucket CORS configuration removed!**\n\n\
                     **Bucket:** {}\n\n\
                     ⚠️ **Note:** Browser cross-origin requests to this bucket are no longer allowed; pages served from other origins cannot access it until put_bucket_cors sets a new configuration.",
                    req.bucket_name
                )
            }
            Err(e) => {
                error!(
                    "Failed to delete the CORS configuration of bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to remove the CORS configuration of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permissions to change the bucket configuration\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Get the notification configuration of an S3 bucket: which object events (created, removed, ...) are delivered to which Lambda functions, queues, or topics, optionally limited to keys with a given prefix or suffix. Returns a readable summary plus the rules as JSON, which can be edited and sent back through put_bucket_notification",
        annotations(read_only_hint = true)
    )]
    pub async fn get_bucket_notification(
        &self,
        Parameters(req): Parameters<GetBucketNotificationRequest>,
    ) -> String {
        info!(
            "Executing get_bucket_notification tool for bucket: {}",
            req.bucket_name
        );

        match self
            .s3_client
            .get_bucket_notification(&req.bucket_name)
            .await
        {
            Ok(result) => {
                if result.rules.is_empty() {
                    info!(
                        "get_bucket_notification tool executed successfully: bucket '{}' delivers no notifications",
                        req.bucket_name
                    );
                    return format!(
                        "✅ **Bucket notification configuration retrieved!**\n\n\
                         **Bucket:** {}\n\n\
                         ℹ️ **Note:** No notifications are configured for this bucket: object events are not delivered anywhere. Add rules with put_bucket_notification.",
                        result.bucket
                    );
                }

                let rules_json = match serde_json::to_string_pretty(&result.rules) {
                    Ok(json) => json,
                    Err(e) => {
                        error!(
                            "Failed to render the notification rules of bucket '{}': {:?}",
                            req.bucket_name, e
                        );
                        return format!(
                            "❌ **Failed to render the notification rules as JSON**\n\n\
                             **Error:** {e:#}"
                        );
                    }
                };

                let mut result_text = format!(
                    "✅ **Bucket notification configuration retrieved!**\n\n\
                     **Bucket:** {}\n\
                     **Notification Rules:** {}\n\n",
                    result.bucket,
                    result.rules.len()
                );

                for (index, rule) in result.rules.iter().enumerate() {
                    let number = index + 1;
                    result_text.push_str(&format!(
                        "{number}. **{}** → {}\n",
                        rule.label(index),
                        rule.destination.label()
                    ));
                    result_text.push_str(&format!("   - Target ARN: `{}`\n", rule.arn));
                    result_text.push_str(&format!("   - Events: {}\n", rule.events.join(", ")));
                    if let Some(ref prefix) = rule.prefix {
                        result_text.push_str(&format!("   - Key Prefix: {prefix}\n"));
                    }
                    if let Some(ref suffix) = rule.suffix {
                        result_text.push_str(&format!("   - Key Suffix: {suffix}\n"));
                    }
                    result_text.push('\n');
                }

                result_text.push_str(&format!(
                    "**Rules as JSON** (edit them and pass the result to put_bucket_notification):\n```json\n{rules_json}\n```\n"
                ));

                info!(
                    "get_bucket_notification tool executed successfully for bucket '{}': {} rule(s)",
                    req.bucket_name,
                    result.rules.len()
                );
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to get the notification configuration for bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to get the notification configuration of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permission to read the bucket configuration (s3:GetBucketNotification)\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Replace the notification configuration of an S3 bucket with the given rules, which decide which object events are delivered to which destinations. The rules replace the whole configuration, so send every rule that should apply. Each rule needs a destination (lambda, queue, or topic), the ARN of the target, and at least one S3 event; an optional prefix and suffix limit it to matching keys",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn put_bucket_notification(
        &self,
        Parameters(req): Parameters<PutBucketNotificationRequest>,
    ) -> String {
        info!(
            "Executing put_bucket_notification tool for bucket '{}' with {} rule(s)",
            req.bucket_name,
            req.rules.len()
        );

        match self
            .s3_client
            .put_bucket_notification(&req.bucket_name, &req.rules)
            .await
        {
            Ok(()) => {
                let mut result_text = format!(
                    "✅ **Bucket notification configuration updated!**\n\n\
                     **Bucket:** {}\n\
                     **Notification Rules:** {}\n\n\
                     **Rules applied:**\n",
                    req.bucket_name,
                    req.rules.len()
                );

                for (index, rule) in req.rules.iter().enumerate() {
                    result_text.push_str(&format!("• {}: {}\n", rule.label(index), rule.summary()));
                }

                result_text.push_str(
                    "\n⚠️ **Note:** The rules take effect immediately and replace the previous configuration. From now on every matching object event is sent to these destinations.",
                );

                info!(
                    "put_bucket_notification tool executed successfully for bucket '{}': {} rule(s) set",
                    req.bucket_name,
                    req.rules.len()
                );
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to set the notification configuration of bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to update the notification configuration of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • A rule is malformed: an ARN that does not start with arn:, no events, an event name that is not an S3 event, or a missing destination\n\
                     • The storage backend has no notification target configured yet (RustFS answers \"No notify targets configured\" until a webhook, Kafka, or other target is defined in its environment)\n\
                     • An ARN does not name a target of the storage backend: RustFS expects arn:rustfs:sqs::<id>:<name>, AWS the ARN of a Lambda function, SQS queue, or SNS topic\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permission to write the notification configuration (s3:PutBucketNotification)\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Read the current rules with get_bucket_notification and compare them\n\
                     2. Check every rule: a destination, an ARN, and at least one event such as s3:ObjectCreated:*\n\
                     3. On RustFS, make sure a notification target is configured and use its ARN (arn:rustfs:sqs::<id>:<name>)\n\
                     4. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Remove every notification rule from an S3 bucket; object events of the bucket are then no longer delivered anywhere",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn delete_bucket_notification(
        &self,
        Parameters(req): Parameters<DeleteBucketNotificationRequest>,
    ) -> String {
        info!(
            "Executing delete_bucket_notification tool for bucket: {}",
            req.bucket_name
        );

        match self
            .s3_client
            .delete_bucket_notification(&req.bucket_name)
            .await
        {
            Ok(removed) => {
                info!(
                    "delete_bucket_notification tool executed successfully for bucket '{}' (removed: {removed})",
                    req.bucket_name
                );
                if removed {
                    format!(
                        "✅ **Bucket notification configuration removed!**\n\n\
                         **Bucket:** {}\n\n\
                         ℹ️ **Note:** Object events of this bucket are no longer delivered anywhere. Notifications can be set again with put_bucket_notification.",
                        req.bucket_name
                    )
                } else {
                    format!(
                        "✅ **Bucket notification configuration is not set!**\n\n\
                         **Bucket:** {}\n\n\
                         ℹ️ **Note:** No notification rules are configured on this bucket, so there was nothing to remove.",
                        req.bucket_name
                    )
                }
            }
            Err(e) => {
                error!(
                    "Failed to remove the notification configuration of bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to remove the notification configuration of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • The storage backend has no notification target configured yet (RustFS rejects every notification request, including an empty one, until a target is defined in its environment)\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permission to write the notification configuration (s3:PutBucketNotification)\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    /// Start a multipart upload.
    pub async fn initiate_multipart_upload(
        &self,
        Parameters(req): Parameters<InitiateMultipartUploadRequest>,
    ) -> String {
        self.initiate_multipart_upload_sse_tool(Parameters(req.into()))
            .await
    }

    #[tool(
        name = "initiate_multipart_upload",
        description = "Initiate a multipart upload for a large file and return an upload ID used by upload_part, list_parts, complete_multipart_upload, and abort_multipart_upload",
        annotations(destructive_hint = false)
    )]
    async fn initiate_multipart_upload_sse_tool(
        &self,
        Parameters(MultipartToolRequest {
            multipart:
                MultipartSseRequest {
                    request: req,
                    sse_customer_algorithm,
                    sse_customer_key,
                },
            extra: MultipartInitChecksumInput { checksum_type },
        }): Parameters<
            MultipartToolRequest<InitiateMultipartUploadRequest, MultipartInitChecksumInput>,
        >,
    ) -> String {
        info!(
            "Executing initiate_multipart_upload tool: s3://{}/{}",
            req.bucket_name, req.object_key
        );

        let options = UploadFileOptions {
            content_type: req.content_type.clone(),
            storage_class: req.storage_class.clone(),
            cache_control: req.cache_control.clone(),
            metadata: req.metadata.clone(),
            server_side_encryption: req.server_side_encryption.clone(),
            ssekms_key_id: req.kms_key_id.clone(),
            tagging: req.tagging.clone(),
            content_disposition: req.content_disposition.clone(),
            content_encoding: req.content_encoding.clone(),
            content_language: req.content_language.clone(),
            checksum_algorithm: req.checksum_algorithm.clone(),
            object_lock_mode: req.object_lock_mode.clone(),
            object_lock_retain_until_date: req.object_lock_retain_until_date.clone(),
            object_lock_legal_hold_status: req.object_lock_legal_hold_status.clone(),
            website_redirect_location: req.website_redirect_location.clone(),
            expires: req.expires.clone(),
            sse_customer_algorithm: sse_customer_algorithm.clone(),
            sse_customer_key: sse_customer_key.clone(),
            ..UploadFileOptions::default()
        };

        match self
            .s3_client
            .initiate_multipart_upload_with_checksum_type(
                &req.bucket_name,
                &req.object_key,
                options,
                checksum_type.as_deref(),
            )
            .await
        {
            Ok(result) => {
                let mut result_text = format!(
                    "✅ **Multipart upload initiated!**\n\n\
                     **S3 Location:** s3://{}/{}\n\
                     **Upload ID:** `{}`\n\n\
                     **Next steps:**\n\
                     1. Split the large file into part files (5 MB minimum per part, except the last)\n\
                     2. Call upload_part for each part with this upload ID and a part number (1-10000)\n\
                     3. Record each part's ETag\n\
                     4. Call complete_multipart_upload with all collected parts",
                    result.bucket, result.key, result.upload_id
                );

                if sse_customer_key.is_some() {
                    result_text.push_str("\n\n**SSE-C:** Pass the same algorithm and key on each part upload and on completion. Provide them to list_parts when the backend requires them.");
                }
                if let Some(ref ct) = req.content_type {
                    result_text.push_str(&format!("\n\n**Content Type:** {ct}"));
                }
                if let Some(ref mode) = req.object_lock_mode {
                    result_text.push_str(&format!(
                        "\n\n⚠️ **Object Lock:** completing this upload stores the version under \
                         {mode} retention until {}. Until the retention expires, the version \
                         cannot be deleted or overwritten (GOVERNANCE retention can be lifted \
                         early by a user allowed to bypass it).",
                        req.object_lock_retain_until_date
                            .as_deref()
                            .unwrap_or("the given date")
                    ));
                }
                if let Some(ref algorithm) = req.checksum_algorithm {
                    result_text.push_str(&format!(
                        "\n\n**Checksums ({algorithm}):** Set `checksum_algorithm` to {algorithm} on \
                         each upload_part call. For upload_part_copy, the backend computes the checksum. \
                         Record the Base64 checksum returned with each part's ETag. For composite-checksum \
                         uploads, pass the algorithm and value as `checksum` on each part in complete_multipart_upload."
                    ));
                }

                if checksum_type.as_deref() == Some("FULL_OBJECT") {
                    result_text.push_str("\n\n**Full-object checksum:** To verify the assembled bytes on completion, pass the independently computed Base64 CRC and the same algorithm as `expected_checksum`.");
                }

                info!("initiate_multipart_upload tool executed successfully");
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to initiate multipart upload for s3://{}/{}: {:?}",
                    req.bucket_name, req.object_key, e
                );

                format!(
                    "❌ **Failed to initiate multipart upload for S3 bucket '{}'**\n\n\
                     **Object Key:** {}\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • AWS credentials lack permissions to write to this bucket\n\
                     • Bucket does not exist or is not accessible\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Check your AWS credentials and permissions\n\
                     2. Ensure the bucket name and object key are correct\n\
                     3. Verify the destination bucket is writable",
                    req.bucket_name, req.object_key, e
                )
            }
        }
    }

    /// Upload a local file as one multipart part.
    pub async fn upload_part(&self, Parameters(req): Parameters<UploadPartRequest>) -> String {
        self.upload_part_sse_tool(Parameters(req.into())).await
    }

    #[tool(
        name = "upload_part",
        description = "Upload a local file as a single multipart part (part numbers 1-10000); record the returned ETag for complete_multipart_upload",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    async fn upload_part_sse_tool(
        &self,
        Parameters(MultipartSseRequest {
            request: req,
            sse_customer_algorithm,
            sse_customer_key,
        }): Parameters<MultipartSseRequest<UploadPartRequest>>,
    ) -> String {
        info!(
            "Executing upload_part tool: part {} from '{}' -> s3://{}/{}",
            req.part_number, req.local_file_path, req.bucket_name, req.object_key
        );

        if !(1..=10000).contains(&req.part_number) {
            return format!(
                "❌ **Invalid part_number: {}**\n\n\
                 Part numbers must be between 1 and 10000.",
                req.part_number
            );
        }

        match self
            .s3_client
            .upload_part_with_sse(
                &req.local_file_path,
                &req.bucket_name,
                &req.object_key,
                &req.upload_id,
                req.part_number,
                UploadPartOptions {
                    checksum_algorithm: req.checksum_algorithm,
                },
                (
                    sse_customer_algorithm.as_deref(),
                    sse_customer_key.as_deref(),
                ),
            )
            .await
        {
            Ok((result, checksum)) => {
                let mut result_text = format!(
                    "✅ **Part {} uploaded successfully!**\n\n\
                     **S3 Location:** s3://{}/{}\n\
                     **Part Number:** {}\n\
                     **Part Size:** {} bytes ({:.2} MB)\n\
                     **Part ETag:** `{}`\n\n\
                     💡 **Record this ETag** — you need it (paired with part number {}) for complete_multipart_upload.\n\
                     You can also call list_parts at any time to see all uploaded parts.",
                    result.part_number,
                    req.bucket_name,
                    req.object_key,
                    result.part_number,
                    result.size,
                    result.size as f64 / 1_048_576.0,
                    result.etag,
                    result.part_number
                );
                if let Some(checksum) = checksum {
                    result_text.push_str(&format!(
                        "\n\n**Part Checksum ({}):** `{}`\nPass it with this part in complete_multipart_upload.",
                        checksum.algorithm, checksum.value
                    ));
                }
                // Every part but the last has to be at least 5 MB, and
                // which one is last is only known when completing: say so
                // here instead of letting the completion fail.
                if result.size < 5 * 1024 * 1024 {
                    result_text.push_str(
                        "\n\n⚠️ **Note:** This part is under the 5 MB minimum. As the last part \
                         of the upload it is fine; as any other part, complete_multipart_upload \
                         will refuse the upload with EntityTooSmall - merge it with a \
                         neighboring part and upload that part again.",
                    );
                }
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to upload part {} for s3://{}/{}: {:?}",
                    req.part_number, req.bucket_name, req.object_key, e
                );

                format!(
                    "❌ **Failed to upload part {} to S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Upload ID is invalid, expired, or was aborted\n\
                     • Local file does not exist or is not readable\n\
                     • Part number is out of the 1-10000 range\n\
                     • Parts must be at least 5 MB each (except the last part)\n\
                     • The multipart upload was created with a checksum algorithm and this part \
                     named another one or none; pass the upload's algorithm as checksum_algorithm\n\
                     • AWS credentials lack permissions to upload\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the upload ID with list_parts\n\
                     2. Verify the local file exists and is readable\n\
                     3. Ensure each part (except the last) is at least 5 MB\n\
                     4. Pass checksum_algorithm when initiate_multipart_upload named one\n\
                     5. Check your AWS credentials and permissions",
                    req.part_number, req.bucket_name, e
                )
            }
        }
    }

    /// Complete an upload called through the ETag-only Rust interface.
    pub async fn complete_multipart_upload(
        &self,
        Parameters(mut req): Parameters<CompleteMultipartUploadRequest>,
    ) -> String {
        req.parts.sort_unstable_by_key(|part| part.part_number);
        self.complete_multipart_response(
            &req.bucket_name,
            &req.object_key,
            &req.upload_id,
            req.parts
                .into_iter()
                .map(|part| (part.part_number, part.etag, None)),
            crate::s3_client::MultipartCompletionOptions::default(),
        )
        .await
    }

    /// Complete a multipart upload using part ETags and available checksums.
    pub async fn complete_multipart_upload_tool(
        &self,
        Parameters(req): Parameters<CompleteMultipartUploadRequest<CompletedPartWithChecksum>>,
    ) -> String {
        self.complete_multipart_upload_sse_tool(Parameters(req.into()))
            .await
    }

    #[tool(
        name = "complete_multipart_upload",
        description = "Assemble a multipart upload from part numbers and ETags. Optionally require a matching destination ETag or create only when no current object exists. For composite-checksum uploads, include the checksum returned for every part. Parts are sorted by part number.",
        annotations(destructive_hint = true)
    )]
    async fn complete_multipart_upload_sse_tool(
        &self,
        Parameters(MultipartToolRequest {
            multipart:
                MultipartSseRequest {
                    request: mut req,
                    sse_customer_algorithm,
                    sse_customer_key,
                },
            extra:
                MultipartCompleteOptionsInput {
                    expected_checksum,
                    if_match,
                    if_none_match,
                },
        }): Parameters<
            MultipartToolRequest<
                CompleteMultipartUploadRequest<CompletedPartWithChecksum>,
                MultipartCompleteOptionsInput,
            >,
        >,
    ) -> String {
        req.parts.sort_unstable_by_key(|part| part.part.part_number);
        self.complete_multipart_response(
            &req.bucket_name,
            &req.object_key,
            &req.upload_id,
            req.parts
                .into_iter()
                .map(|part| (part.part.part_number, part.part.etag, part.checksum)),
            crate::s3_client::MultipartCompletionOptions {
                sse: (
                    sse_customer_algorithm.as_deref(),
                    sse_customer_key.as_deref(),
                ),
                expected_checksum: expected_checksum.as_ref(),
                if_match: if_match.as_deref(),
                if_none_match: if_none_match.as_deref(),
            },
        )
        .await
    }

    async fn complete_multipart_response(
        &self,
        bucket_name: &str,
        object_key: &str,
        upload_id: &str,
        parts: impl ExactSizeIterator<Item = (i32, String, Option<crate::s3_client::Checksum>)> + Send,
        options: crate::s3_client::MultipartCompletionOptions<'_>,
    ) -> String {
        let part_count = parts.len();
        info!(
            "Executing complete_multipart_upload tool: {part_count} part(s) for s3://{bucket_name}/{object_key}"
        );

        if part_count == 0 {
            return "❌ No parts provided. Collect part ETags with upload_part or list_parts first."
                .to_string();
        }

        match self
            .s3_client
            .complete_sorted_multipart_parts(bucket_name, object_key, upload_id, parts, options)
            .await
        {
            Ok(result) => {
                let mut result_text = format!(
                    "✅ **Multipart upload completed!**\n\n\
                     **S3 Location:** s3://{}/{}\n\
                     **Parts Assembled:** {}\n",
                    result.bucket, result.key, part_count
                );

                if let Some(ref location) = result.location {
                    result_text.push_str(&format!("**Location:** {location}\n"));
                }
                if let Some(ref etag) = result.etag {
                    result_text.push_str(&format!("**ETag:** {etag}\n"));
                }
                if let Some(ref version_id) = result.version_id {
                    result_text.push_str(&format!("**Version ID:** {version_id}\n"));
                }

                if !result.checksums.is_empty() || result.checksum_type.is_some() {
                    result_text.push_str("**Object Checksums:**\n");
                    for checksum in &result.checksums {
                        let _ = writeln!(
                            result_text,
                            "• {}: `{}`",
                            checksum.algorithm, checksum.value
                        );
                    }
                    if let Some(ref kind) = result.checksum_type {
                        let _ = writeln!(result_text, "• Type: {kind}");
                    }
                }

                info!("complete_multipart_upload tool executed successfully");
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to complete multipart upload for s3://{}/{}: {:?}",
                    bucket_name, object_key, e
                );

                format!(
                    "❌ **Failed to complete multipart upload for S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Upload ID is invalid, expired, or was aborted\n\
                     • One or more part ETags are wrong or belong to a different part number\n\
                     • A part is missing from the list\n\
                     • Parts must be at least 5 MB each (except the last part)\n\n\
                     **Troubleshooting steps:**\n\
                     1. Call list_parts to verify the uploaded parts and their ETags\n\
                     2. Ensure every part number/ETag pair matches an uploaded part\n\
                     3. Ensure all parts except the last are at least 5 MiB\n\n\
                     4. For a composite-checksum upload, verify each part's `checksum` object against the algorithm and Base64 value returned for that part",
                    bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Abort a multipart upload and permanently discard all parts uploaded so far",
        annotations(destructive_hint = true)
    )]
    pub async fn abort_multipart_upload(
        &self,
        Parameters(req): Parameters<AbortMultipartUploadRequest>,
    ) -> String {
        info!(
            "Executing abort_multipart_upload tool: s3://{}/{}",
            req.bucket_name, req.object_key
        );

        match self
            .s3_client
            .abort_multipart_upload(&req.bucket_name, &req.object_key, &req.upload_id)
            .await
        {
            Ok(_) => {
                format!(
                    "✅ **Multipart upload aborted!**\n\n\
                     **S3 Location:** s3://{}/{}\n\
                     **Upload ID:** `{}`\n\n\
                     ⚠️ **Note:** All parts uploaded under this upload ID have been permanently discarded.",
                    req.bucket_name, req.object_key, req.upload_id
                )
            }
            Err(e) => {
                error!(
                    "Failed to abort multipart upload for s3://{}/{}: {:?}",
                    req.bucket_name, req.object_key, e
                );

                format!(
                    "❌ **Failed to abort multipart upload for S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Upload ID is invalid or was already completed or aborted\n\
                     • AWS credentials lack permissions for this operation\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the upload ID with list_parts\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    /// List uploaded parts and their available checksums.
    pub async fn list_parts(&self, Parameters(req): Parameters<ListPartsRequest>) -> String {
        self.list_parts_sse_tool(Parameters(req.into())).await
    }

    #[tool(
        name = "list_parts",
        description = "List uploaded parts with ETags and available checksums for complete_multipart_upload",
        annotations(read_only_hint = true)
    )]
    async fn list_parts_sse_tool(
        &self,
        Parameters(MultipartSseRequest {
            request: req,
            sse_customer_algorithm,
            sse_customer_key,
        }): Parameters<MultipartSseRequest<ListPartsRequest>>,
    ) -> String {
        info!(
            "Executing list_parts tool: s3://{}/{}",
            req.bucket_name, req.object_key
        );

        match self
            .s3_client
            .list_parts_with_sse(
                &req.bucket_name,
                &req.object_key,
                &req.upload_id,
                (
                    sse_customer_algorithm.as_deref(),
                    sse_customer_key.as_deref(),
                ),
            )
            .await
        {
            Ok(parts) => {
                if parts.is_empty() {
                    return format!(
                        "No parts uploaded yet for upload ID `{}` on s3://{}/{}.",
                        req.upload_id, req.bucket_name, req.object_key
                    );
                }

                let mut result_text = format!(
                    "Found {} uploaded part(s) for s3://{}/{}:\n\n",
                    parts.len(),
                    req.bucket_name,
                    req.object_key
                );

                for (part, checksum) in &parts {
                    result_text.push_str(&format!("**Part {}**\n", part.part_number));
                    if let Some(ref etag) = part.etag {
                        result_text.push_str(&format!("   - ETag: {etag}\n"));
                    }
                    if let Some(checksum) = checksum {
                        result_text.push_str(&format!(
                            "   - Checksum ({}): {}\n",
                            checksum.algorithm, checksum.value
                        ));
                    }
                    if let Some(size) = part.size {
                        result_text.push_str(&format!("   - Size: {size} bytes\n"));
                    }
                    if let Some(ref last_modified) = part.last_modified {
                        result_text.push_str(&format!("   - Last Modified: {last_modified}\n"));
                    }
                    result_text.push('\n');
                }

                result_text.push_str(
                    "💡 Use these part numbers, ETags, and available checksums with complete_multipart_upload.",
                );
                if sse_customer_key.is_some()
                    && parts.iter().any(|(_, checksum)| checksum.is_none())
                {
                    result_text.push_str(
                        "\n\nFor a composite-checksum upload, use the checksum from upload_part or upload_part_copy for each part whose checksum is missing here.",
                    );
                }

                info!("list_parts tool executed successfully");
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to list parts for s3://{}/{}: {:?}",
                    req.bucket_name, req.object_key, e
                );

                format!(
                    "❌ **Failed to list parts for S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Upload ID is invalid, expired, or was aborted or completed\n\
                     • AWS credentials lack permissions for this operation\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the upload ID returned by initiate_multipart_upload\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "List the in-progress multipart uploads of a bucket with optional prefix filtering, directory-style browsing (delimiter), and pagination (max_uploads + key_marker / upload_id_marker). Each entry carries the upload ID used by upload_part, upload_part_copy, list_parts, complete_multipart_upload, and abort_multipart_upload; unfinished uploads keep consuming storage until they are completed or aborted",
        annotations(read_only_hint = true)
    )]
    pub async fn list_multipart_uploads(
        &self,
        Parameters(req): Parameters<ListMultipartUploadsRequest>,
    ) -> String {
        info!(
            "Executing list_multipart_uploads tool for bucket: {}",
            req.bucket_name
        );

        // The S3 ListMultipartUploads API accepts at most 1000 uploads per page.
        let max_uploads = req.max_uploads.map(|uploads| uploads.clamp(1, 1000));

        let options = crate::s3_client::ListMultipartUploadsOptions {
            prefix: req.prefix.clone(),
            delimiter: req.delimiter.clone(),
            max_uploads,
            key_marker: req.key_marker.clone(),
            upload_id_marker: req.upload_id_marker.clone(),
            encoding_type: req.encoding_type.clone(),
        };

        match self
            .s3_client
            .list_multipart_uploads(&req.bucket_name, options)
            .await
        {
            Ok(result) => {
                debug!(
                    "Successfully retrieved {} multipart upload(s) and {} common prefixes from bucket '{}'",
                    result.uploads.len(),
                    result.common_prefixes.len(),
                    req.bucket_name
                );

                if result.uploads.is_empty() && result.common_prefixes.is_empty() {
                    return format!(
                        "No in-progress multipart uploads found in bucket '{}'.",
                        req.bucket_name
                    );
                }

                let mut result_text = format!(
                    "Found {} in-progress multipart upload(s) in bucket **{}**",
                    result.uploads.len(),
                    req.bucket_name
                );

                if let Some(ref p) = req.prefix {
                    result_text.push_str(&format!(" with prefix '{p}'"));
                }
                result_text.push_str(":\n\n");

                if !result.common_prefixes.is_empty() {
                    result_text.push_str("**Directories:**\n");
                    for (index, prefix) in result.common_prefixes.iter().enumerate() {
                        result_text.push_str(&format!("{}. 📁 {prefix}\n", index + 1));
                    }
                    result_text.push('\n');
                }

                for (index, upload) in result.uploads.iter().enumerate() {
                    result_text.push_str(&format!("{}. **{}**\n", index + 1, upload.key));
                    result_text.push_str(&format!("   - Upload ID: `{}`\n", upload.upload_id));

                    if let Some(ref initiated) = upload.initiated {
                        result_text.push_str(&format!("   - Initiated: {initiated}\n"));
                    }

                    if let Some(ref storage_class) = upload.storage_class {
                        result_text.push_str(&format!("   - Storage Class: {storage_class}\n"));
                    }
                    result_text.push('\n');
                }

                if result.is_truncated {
                    result_text.push_str("**Note:** Results are truncated. ");
                    match (
                        result.next_key_marker.as_ref(),
                        result.next_upload_id_marker.as_ref(),
                    ) {
                        (Some(key_marker), Some(upload_id_marker)) => {
                            result_text.push_str(&format!(
                                "Call this tool again with key_marker=\"{key_marker}\" and upload_id_marker=\"{upload_id_marker}\" to fetch the next page.\n"
                            ));
                        }
                        (Some(key_marker), None) => {
                            result_text.push_str(&format!(
                                "Call this tool again with key_marker=\"{key_marker}\" to fetch the next page.\n"
                            ));
                        }
                        (None, Some(upload_id_marker)) => {
                            result_text.push_str(&format!(
                                "Call this tool again with upload_id_marker=\"{upload_id_marker}\" to fetch the next page.\n"
                            ));
                        }
                        (None, None) => result_text.push_str(
                            "Call this tool again with a later key_marker to fetch the next page.\n",
                        ),
                    }
                }

                result_text.push('\n');
                result_text.push_str(
                    "💡 **Note:** Unfinished multipart uploads keep consuming storage. Cancel the ones you no longer need with abort_multipart_upload.",
                );

                info!(
                    "list_multipart_uploads tool executed successfully for bucket '{}'",
                    req.bucket_name
                );
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to list multipart uploads in bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to list multipart uploads for S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permissions to list multipart uploads in this bucket\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    /// Upload a multipart part by copying an object or byte range.
    pub async fn upload_part_copy(
        &self,
        Parameters(req): Parameters<UploadPartCopyRequest>,
    ) -> String {
        self.upload_part_copy_sse_tool(Parameters(req.into())).await
    }

    #[tool(
        name = "upload_part_copy",
        description = "Upload one part of a multipart upload by copying an existing object server-side, without downloading it: either the whole source object or an inclusive byte range of it (range \"<start>-<end>\"). Assembles large objects from data already in S3. Each part except the last must be at least 5 MiB",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    async fn upload_part_copy_sse_tool(
        &self,
        Parameters(MultipartToolRequest {
            multipart:
                MultipartSseRequest {
                    request: req,
                    sse_customer_algorithm,
                    sse_customer_key,
                },
            extra: source,
        }): Parameters<
            MultipartToolRequest<UploadPartCopyRequest, MultipartCopySourceInput>,
        >,
    ) -> String {
        info!(
            "Executing upload_part_copy tool: part {} from s3://{}/{} -> s3://{}/{}",
            req.part_number, req.source_bucket, req.source_key, req.bucket_name, req.object_key
        );

        if !(1..=10000).contains(&req.part_number) {
            return format!(
                "❌ **Invalid part_number: {}**\n\n\
                 Part numbers must be between 1 and 10000.",
                req.part_number
            );
        }

        let range = match req.range.as_deref().map(crate::s3_client::CopyRange::parse) {
            Some(Ok(range)) => Some(range),
            Some(Err(e)) => {
                error!(
                    "Invalid range '{}' for part {} of s3://{}/{}",
                    req.range.clone().unwrap_or_default(),
                    req.part_number,
                    req.bucket_name,
                    req.object_key
                );

                return format!(
                    "❌ **Failed to copy part {} to S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • The range is not written as \"<start>-<end>\" (zero-based, inclusive byte offsets of the source object)\n\
                     • The start offset is greater than the end offset\n\n\
                     **Troubleshooting steps:**\n\
                     1. Pass range as \"<start>-<end>\", e.g. \"0-5242879\" for the first 5 MiB of the source object\n\
                     2. Omit range to copy the whole source object as this part\n\
                     3. Check the source object's size with head_object to choose valid offsets",
                    req.part_number, req.bucket_name, e
                );
            }
            None => None,
        };

        match self
            .s3_client
            .upload_part_copy_conditionally(
                &req.bucket_name,
                &req.object_key,
                &req.upload_id,
                req.part_number,
                &req.source_bucket,
                &req.source_key,
                req.source_version_id.as_deref(),
                range,
                req.copy_source_sse_customer_algorithm.as_deref(),
                req.copy_source_sse_customer_key.as_deref(),
                (
                    sse_customer_algorithm.as_deref(),
                    sse_customer_key.as_deref(),
                ),
                crate::s3_client::PartCopySourceConditions {
                    if_match: source.copy_source_if_match.as_deref(),
                    if_none_match: source.copy_source_if_none_match.as_deref(),
                    modified_since: source.copy_source_if_modified_since.as_deref(),
                    unmodified_since: source.copy_source_if_unmodified_since.as_deref(),
                },
            )
            .await
        {
            Ok((result, checksum)) => {
                debug!(
                    "Successfully copied part {} of s3://{}/{} from s3://{}/{} (ETag {})",
                    result.part_number,
                    req.bucket_name,
                    req.object_key,
                    req.source_bucket,
                    req.source_key,
                    result.etag
                );

                let mut result_text = format!(
                    "✅ **Part {} uploaded successfully (server-side copy)!**\n\n\
                     **S3 Location:** s3://{}/{}\n\
                     **Part Number:** {}\n",
                    result.part_number, req.bucket_name, req.object_key, result.part_number
                );

                if let Some(size) = result.size {
                    result_text.push_str(&format!(
                        "**Part Size:** {size} bytes ({:.2} MiB)\n",
                        size as f64 / 1_048_576.0
                    ));
                }

                if let Some(ref last_modified) = result.last_modified {
                    result_text.push_str(&format!("**Last Modified:** {last_modified}\n"));
                }

                result_text.push_str(&format!(
                    "**Copied From:** s3://{}/{}",
                    req.source_bucket, req.source_key
                ));
                if let Some(ref version_id) = req.source_version_id {
                    result_text.push_str(&format!(" (version {version_id})"));
                }
                result_text.push('\n');

                if let Some(range) = range {
                    result_text.push_str(&format!("**Source Range:** {}\n", range.to_header()));
                }

                result_text.push_str(&format!(
                    "**Part ETag:** `{}`\n\n\
                     💡 **Record this ETag** — you need it (paired with part number {}) for complete_multipart_upload.\n\
                     You can also call list_parts at any time to see all uploaded parts.",
                    result.etag, result.part_number
                ));

                if let Some(checksum) = checksum {
                    result_text.push_str(&format!(
                        "\n\n**Part Checksum ({}):** `{}`\nPass it with this part in complete_multipart_upload.",
                        checksum.algorithm, checksum.value
                    ));
                }
                // The same 5 MiB rule as a part uploaded from a file, and
                // which part is last is only known when completing.
                if result.size.is_some_and(|size| size < 5 * 1024 * 1024) {
                    result_text.push_str(
                        "\n\n⚠️ **Note:** This part is under the 5 MiB minimum. As the last part \
                         of the upload it is fine; as any other part, complete_multipart_upload \
                         will refuse the upload with EntityTooSmall - widen the source range \
                         and copy that part again.",
                    );
                }

                info!(
                    "upload_part_copy tool executed successfully: part {} of s3://{}/{}",
                    result.part_number, req.bucket_name, req.object_key
                );
                result_text
            }
            Err(e) => {
                error!(
                    "Failed to copy part {} for s3://{}/{} from s3://{}/{}: {:?}",
                    req.part_number,
                    req.bucket_name,
                    req.object_key,
                    req.source_bucket,
                    req.source_key,
                    e
                );

                format!(
                    "❌ **Failed to copy part {} to S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Upload ID is invalid, expired, or was aborted\n\
                     • Source object (or the requested source version) does not exist\n\
                     • The source object is SSE-C-encrypted and the copy_source_sse_customer_algorithm / copy_source_sse_customer_key pair is missing\n\
                     • The part is smaller than 5 MiB but is not the last part (all other parts must be at least 5 MiB)\n\
                     • The range lies outside the source object\n\
                     • Source bucket is in a different region (not supported by the storage backend)\n\
                     • AWS credentials lack permissions to read the source or upload to this bucket\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the upload ID with list_parts\n\
                     2. Verify the source object exists using head_object (pass its version ID if one was given)\n\
                     3. Keep every part except the last at 5 MiB or more; smaller parts are rejected by complete_multipart_upload\n\
                     4. Ensure the source and destination buckets are served by the same region/endpoint\n\
                     5. Check your AWS credentials and permissions",
                    req.part_number, req.bucket_name, e
                )
            }
        }
    }
    #[tool(
        description = "Get the website configuration of an S3 bucket: the index document served for a request ending with '/', the error document, a redirect of all requests, and routing rules. Returns a readable summary plus the configuration as JSON, which can be edited and sent back through put_bucket_website",
        annotations(read_only_hint = true)
    )]
    pub async fn get_bucket_website(
        &self,
        Parameters(req): Parameters<GetBucketWebsiteRequest>,
    ) -> String {
        info!(
            "Executing get_bucket_website tool for bucket: {}",
            req.bucket_name
        );

        match self.s3_client.get_bucket_website(&req.bucket_name).await {
            Ok(result) => {
                let Some(configuration) = result.configuration else {
                    info!(
                        "get_bucket_website tool executed successfully: bucket '{}' has no website configuration",
                        req.bucket_name
                    );
                    return format!(
                        "✅ **Bucket website configuration retrieved!**\n\n\
                         **Bucket:** {}\n\n\
                         ℹ️ **Note:** No website configuration is set for this bucket, so its objects are not served as a website. Set one with put_bucket_website.",
                        result.bucket
                    );
                };

                let json = match serde_json::to_string_pretty(&configuration) {
                    Ok(json) => json,
                    Err(e) => {
                        error!(
                            "Failed to render the website configuration of bucket '{}': {:?}",
                            req.bucket_name, e
                        );
                        return format!(
                            "❌ **Failed to render the website configuration as JSON**\n\n\
                             **Error:** {e:#}"
                        );
                    }
                };

                info!(
                    "get_bucket_website tool executed successfully for bucket '{}'",
                    req.bucket_name
                );
                format!(
                    "✅ **Bucket website configuration retrieved!**\n\n\
                     **Bucket:** {}\n\
                     {}\n\
                     {}\n\
                     **Website configuration as JSON** (edit it and pass it to put_bucket_website):\n```json\n{json}\n```\n",
                    result.bucket,
                    configuration.summary(),
                    Self::website_routing_lines(&configuration.routing_rules)
                )
            }
            Err(e) => {
                error!(
                    "Failed to get the website configuration of bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to get the website configuration of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permission to read the bucket configuration (s3:GetBucketWebsite)\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Set the website configuration of an S3 bucket, replacing the current one: the index document served for a request ending with '/', an optional error document, and optional routing rules - or a redirect of every request to another host. Visitors can only be served objects that a bucket policy lets everyone read",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn put_bucket_website(
        &self,
        Parameters(req): Parameters<PutBucketWebsiteRequest>,
    ) -> String {
        info!(
            "Executing put_bucket_website tool for bucket: {}",
            req.bucket_name
        );

        let configuration = crate::s3_client::WebsiteConfiguration {
            index_document_suffix: req.index_document_suffix,
            error_document_key: req.error_document_key,
            redirect_all_requests_to: req.redirect_all_requests_to,
            routing_rules: req.routing_rules,
        };

        match self
            .s3_client
            .put_bucket_website(&req.bucket_name, &configuration)
            .await
        {
            Ok(()) => {
                info!(
                    "put_bucket_website tool executed successfully for bucket '{}'",
                    req.bucket_name
                );
                format!(
                    "✅ **Bucket website configuration updated!**\n\n\
                     **Bucket:** {}\n\
                     {}\n\
                     {}\n\
                     ℹ️ **Note:** The configuration replaces the previous one. The storage backend serves the website on its website endpoint, and only for objects that a bucket policy lets everyone read (put_bucket_policy); its S3 endpoint keeps answering S3 requests.",
                    req.bucket_name,
                    configuration.summary(),
                    Self::website_routing_lines(&configuration.routing_rules)
                )
            }
            Err(e) => {
                error!(
                    "Failed to set the website configuration of bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to update the website configuration of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • No index document was given and no redirect of all requests\n\
                     • The index document suffix is a path instead of a single name such as 'index.html'\n\
                     • A redirect of all requests was combined with documents or routing rules\n\
                     • A routing rule lacks its key prefix or the prefix it redirects to\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permission to change the bucket configuration (s3:PutBucketWebsite)\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Read the current configuration with get_bucket_website and compare it\n\
                     2. Pass index_document_suffix (e.g. index.html), or redirect_all_requests_to on its own\n\
                     3. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    #[tool(
        description = "Delete the website configuration of an S3 bucket; its objects are then no longer served as a website. The objects themselves stay in place",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn delete_bucket_website(
        &self,
        Parameters(req): Parameters<DeleteBucketWebsiteRequest>,
    ) -> String {
        info!(
            "Executing delete_bucket_website tool for bucket: {}",
            req.bucket_name
        );

        match self.s3_client.delete_bucket_website(&req.bucket_name).await {
            Ok(()) => {
                info!(
                    "delete_bucket_website tool executed successfully for bucket '{}'",
                    req.bucket_name
                );
                format!(
                    "✅ **Bucket website configuration removed!**\n\n\
                     **Bucket:** {}\n\n\
                     ℹ️ **Note:** The objects of this bucket are no longer served as a website. The objects themselves stay in place.",
                    req.bucket_name
                )
            }
            Err(e) => {
                error!(
                    "Failed to delete the website configuration of bucket '{}': {:?}",
                    req.bucket_name, e
                );

                format!(
                    "❌ **Failed to remove the website configuration of S3 bucket '{}'**\n\n\
                     **Error:** {:#}\n\n\
                     **Possible causes:**\n\
                     • Bucket does not exist or is not accessible\n\
                     • AWS credentials lack permission to delete the website configuration (s3:DeleteBucketWebsite)\n\
                     • Network connectivity issues\n\n\
                     **Troubleshooting steps:**\n\
                     1. Verify the bucket exists using list_buckets\n\
                     2. Check your AWS credentials and permissions",
                    req.bucket_name, e
                )
            }
        }
    }

    /// The routing rules of a website configuration for tool output.
    fn website_routing_lines(rules: &[crate::s3_client::RoutingRule]) -> String {
        if rules.is_empty() {
            return String::new();
        }
        let mut text = format!("**Routing Rules:** {}\n", rules.len());
        for rule in rules {
            text.push_str(&format!(
                "• {} → {}\n",
                rule.key_prefix_equals, rule.replace_key_prefix_with
            ));
        }
        text
    }

    /// The admin client, when --enable-admin is set. Every admin tool
    /// fails with a clear error when it was not configured.
    fn admin(&self) -> anyhow::Result<&crate::admin_client::AdminClient> {
        self.admin_client.as_ref().ok_or_else(|| {
            anyhow::anyhow!(
                "The admin API tools are disabled on this server: start it with \
                 --enable-admin (they need admin-grade credentials) to serve them."
            )
        })
    }

    async fn admin_get(&self, path: &str) -> anyhow::Result<serde_json::Value> {
        let admin = self.admin()?;
        admin.get_json(path).await
    }

    async fn admin_put(
        &self,
        path: &str,
        body: &serde_json::Value,
    ) -> anyhow::Result<serde_json::Value> {
        let admin = self.admin()?;
        admin.put_json(path, body).await
    }

    async fn admin_post(
        &self,
        path: &str,
        body: &serde_json::Value,
    ) -> anyhow::Result<serde_json::Value> {
        let admin = self.admin()?;
        admin.post_json(path, body).await
    }

    async fn admin_delete_with_body(
        &self,
        path: &str,
        body: &serde_json::Value,
    ) -> anyhow::Result<serde_json::Value> {
        let admin = self.admin()?;
        admin.delete_json_with_body(path, body).await
    }

    async fn save_admin_archive(
        &self,
        path: &str,
        file_path: &str,
        request: Option<&serde_json::Value>,
    ) -> anyhow::Result<(String, u64)> {
        let admin = self.admin()?;
        let destination = std::path::PathBuf::from(file_path);
        let (staged, destination, _) =
            tokio::task::spawn_blocking(move || crate::s3_client::stage_download(&destination))
                .await
                .context("Archive staging task failed")??;

        // The tempfile starts owner-only on Unix. Keep its permissions
        // when replacing a destination that other users could read.
        let (file, staged_path) = staged.into_parts();
        let mut file =
            tokio::io::BufWriter::with_capacity(64 * 1024, tokio::fs::File::from_std(file));
        let size = admin.stream_archive(path, request, &mut file).await?;
        drop(file.into_inner());
        let absolute = destination.to_string_lossy().into_owned();
        tokio::task::spawn_blocking(move || {
            staged_path
                .persist(destination)
                .map_err(|error| error.error)
        })
        .await
        .context("Archive publication task failed")?
        .context("Failed to publish the admin archive")?;
        Ok((absolute, size))
    }

    async fn read_import_archive(file_path: &str, max_bytes: u64) -> anyhow::Result<Vec<u8>> {
        use tokio::io::AsyncReadExt as _;
        // On Unix a path can resolve to a FIFO at open time. Open without
        // waiting for a peer, then verify the type of the opened descriptor.
        let mut options = tokio::fs::OpenOptions::new();
        options.read(true);
        #[cfg(unix)]
        options.custom_flags(libc::O_NONBLOCK);
        anyhow::ensure!(
            tokio::fs::metadata(file_path)
                .await
                .context("Failed to inspect the archive")?
                .is_file(),
            "The input is not a regular archive file"
        );
        let file = options
            .open(file_path)
            .await
            .context("Failed to open the archive")?;
        let metadata = file
            .metadata()
            .await
            .context("Failed to inspect the open archive")?;
        anyhow::ensure!(
            metadata.is_file(),
            "The input is not a regular archive file"
        );
        anyhow::ensure!(
            metadata.len() <= max_bytes,
            "Archive is too large (limit: {max_bytes} compressed bytes)"
        );

        // Enforce the bound again against the actual read in case the file grows.
        let mut payload = Vec::new();
        file.take(max_bytes + 1)
            .read_to_end(&mut payload)
            .await
            .context("Failed to read the archive bytes")?;
        anyhow::ensure!(
            payload.len() as u64 <= max_bytes,
            "Archive is too large (limit: {max_bytes} compressed bytes)"
        );
        Ok(payload)
    }

    /// Render one admin read: the curated fields, then the raw JSON the
    /// backend answered with, so the caller can read anything the summary
    /// leaves out. A larger answer is cut at [`MAX_ADMIN_RAW_JSON_BYTES`]
    /// and says so: a big deployment answers a cluster usage or a user
    /// listing with megabytes of JSON, which would flood the caller.
    fn admin_json_answer(
        label: &str,
        fields: Vec<(&'static str, String)>,
        value: &serde_json::Value,
    ) -> String {
        let mut result_text = format!("✅ **{label}**\n\n");
        for (name, rendered) in fields {
            writeln!(result_text, "**{name}:** {rendered}")
                .expect("writing to a String cannot fail");
        }
        let mut prefix = AdminJsonPrefix(Vec::with_capacity(128));
        let truncated = match serde_json::to_writer_pretty(&mut prefix, &AdminJsonPreview(value)) {
            Ok(()) => false,
            Err(error) if error.io_error_kind() == Some(io::ErrorKind::WriteZero) => true,
            Err(error) => {
                debug!(%error, "Unable to render the admin JSON preview");
                result_text.push_str("\n**Raw JSON:** unavailable");
                return result_text;
            }
        };
        // The serializer produces UTF-8. A short write can split its last character.
        let raw = str::from_utf8(&prefix.0).unwrap_or_else(|error| {
            str::from_utf8(&prefix.0[..error.valid_up_to()]).expect("valid UTF-8 prefix")
        });
        result_text.push_str("\n**Raw JSON:**\n```json\n");
        result_text.push_str(raw);
        result_text.push_str("\n```");
        if truncated {
            result_text
                .push_str("\n\nℹ️ The JSON is truncated. The fields listed above are complete.");
        }
        result_text
    }

    fn admin_error(label: &str, e: anyhow::Error) -> String {
        format!("❌ **{label}**\n\n**Error:** {:#}\n", e)
    }

    /// Render one admin read whose answer is plain text (the config
    /// routes): the curated fields, then the directive lines the backend
    /// answered, cut at [`MAX_ADMIN_RAW_JSON_BYTES`] with a notice — the
    /// text counterpart of [`Self::admin_json_answer`].
    fn admin_text_answer(label: &str, fields: Vec<(&'static str, String)>, text: &str) -> String {
        let mut result_text = format!("✅ **{label}**\n\n");
        for (name, rendered) in fields {
            writeln!(result_text, "**{name}:** {rendered}")
                .expect("writing to a String cannot fail");
        }
        result_text.push_str("\n**Config:**\n```text\n");
        if text.len() <= MAX_ADMIN_RAW_JSON_BYTES {
            result_text.push_str(text);
            result_text.push_str("\n```");
            return result_text;
        }
        let cut = text.floor_char_boundary(MAX_ADMIN_RAW_JSON_BYTES);
        result_text.push_str(&text[..cut]);
        result_text.push_str(
            "\n```\n\nℹ️ The config text is truncated. Read single subsystems with \
             admin_get_config_kv to see the rest.",
        );
        result_text
    }

    /// A number the backend reports, or what to say when it does not: the
    /// admin API answers `null` while a value is not set or, for usage
    /// figures, not measured yet.
    fn admin_number(value: &serde_json::Value, name: &str, unset: &str) -> String {
        match value.get(name) {
            Some(number) if !number.is_null() => number.to_string(),
            _ => unset.to_string(),
        }
    }

    /// A boolean the backend reports, said in the words the tool's answer
    /// uses, or what to say when it was not reported at all.
    fn admin_bool_word(
        value: &serde_json::Value,
        name: &str,
        when_true: &str,
        when_false: &str,
    ) -> String {
        match value.get(name).and_then(|v| v.as_bool()) {
            Some(true) => when_true.to_string(),
            Some(false) => when_false.to_string(),
            None => "?".to_string(),
        }
    }

    /// The bucket as the one path segment an admin route names it by, or
    /// the refusal to render when the name is not one the storage accepts:
    /// such a name cannot address a bucket, and the signature check refuses
    /// the odd path it would make with a misleading error.
    fn admin_bucket_segment(bucket: &str) -> Result<String, String> {
        if !crate::admin_client::is_valid_bucket_name(bucket) {
            return Err(format!(
                "❌ **Invalid bucket name '{bucket}'**\n\n\
                 Bucket names are 3-63 lowercase letters, digits, hyphens, or dots, starting and \
                 ending with a letter or digit."
            ));
        }
        // A valid name needs no encoding; encoding it anyway keeps it one
        // segment whatever the rules allow one day.
        Ok(urlencoding::encode(bucket).into_owned())
    }

    /// Any identifier an admin route carries as one path segment (a tier
    /// name, a target type, a target instance name): non-empty, no path
    /// separator, no query or fragment introducer.
    fn admin_path_segment(value: &str, label: &str) -> Result<String, String> {
        let value = value.trim();
        if value.is_empty() || value.contains('/') || value.contains('?') || value.contains('#') {
            return Err(format!(
                "❌ **Invalid {label} '{value}'**\n\n\
                 It must be one non-empty path segment without '/', '?' or '#'."
            ));
        }
        Ok(urlencoding::encode(value).into_owned())
    }

    /// The target type and instance name an admin target route names by.
    fn admin_target_segments(
        target_type: &str,
        target_name: &str,
    ) -> Result<(String, String), String> {
        let target_type = Self::admin_path_segment(target_type, "target type")?;
        let target_name = Self::admin_path_segment(target_name, "target name")?;
        Ok((target_type, target_name))
    }

    /// The status word the user and group status routes accept, or None for
    /// anything else: the server answers a bare "invalid status" for the rest.
    fn admin_account_status(status: &str) -> Option<&'static str> {
        match status {
            "enabled" => Some("enabled"),
            "disabled" => Some("disabled"),
            _ => None,
        }
    }

    /// The group name as the one path segment the group deletion route
    /// names it by, or the refusal to render: the server decodes the segment,
    /// trims it, and refuses empty names, path separators, and names over
    /// 256 bytes, so the tool trims first and sends the same name it checked.
    fn admin_group_segment(group: &str) -> Result<String, String> {
        let trimmed = group.trim();
        if trimmed.is_empty() || trimmed.len() > 256 || trimmed.contains(['/', '\\', '\0']) {
            return Err(format!(
                "❌ **Invalid group name '{group}'**\n\n\
                 A group name is 1-256 characters and carries no slash or backslash."
            ));
        }
        // Encoding keeps the name one path segment whatever it carries.
        Ok(urlencoding::encode(trimmed).into_owned())
    }

    #[tool(
        description = "Admin: show the server identity and counters (mode, deployment ID, bucket/object counts, usage). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_server_info(&self) -> String {
        let value = match self.admin_get("/rustfs/admin/v3/info").await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to read the server info", e),
        };
        let fields = vec![
            (
                "Mode",
                value
                    .pointer("/info/mode")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Deployment ID",
                value
                    .pointer("/info/deploymentID")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Buckets",
                value
                    .pointer("/info/buckets/count")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Objects",
                value
                    .pointer("/info/objects/count")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Versions",
                value
                    .pointer("/info/versions/count")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Delete markers",
                value
                    .pointer("/info/deletemarkers/count")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Usage (bytes)",
                value
                    .pointer("/info/usage/size")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
        ];
        Self::admin_json_answer("Server info retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: show the storage pools and drives (capacity, online/offline). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_storage_info(&self) -> String {
        let value = match self.admin_get("/rustfs/admin/v3/storageinfo").await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to read the storage info", e),
        };
        let mut drives = 0usize;
        let mut online = 0usize;
        if let Some(list) = value.pointer("/info/disks").and_then(|v| v.as_array()) {
            for disk in list {
                drives += 1;
                if disk.get("state").and_then(|v| v.as_str()) == Some("ok") {
                    online += 1;
                }
            }
        }
        let fields = vec![("Drives", format!("{online} of {drives} online"))];
        Self::admin_json_answer("Storage info retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: show cluster-wide usage (capacity, objects, per-bucket snapshot). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_cluster_usage(&self) -> String {
        let value = match self
            .admin_get("/rustfs/admin/v3/datausageinfo?view=snapshot")
            .await
        {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to read the cluster usage", e),
        };
        let mut bucket_lines = String::new();
        if let Some(buckets) = value.get("buckets").and_then(|v| v.as_array()) {
            for bucket in buckets {
                let name = bucket.get("name").and_then(|v| v.as_str()).unwrap_or("?");
                let size = bucket
                    .pointer("/usage/size")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                let objects = bucket
                    .pointer("/usage/objects")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                bucket_lines.push_str(&format!("• {name}: {objects} object(s), {size} bytes\n"));
            }
        }
        let fields = vec![
            (
                "Capacity (bytes)",
                value
                    .get("total_capacity")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Used (bytes)",
                value
                    .get("total_used_capacity")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Objects total",
                value
                    .get("objects_total_count")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
        ];
        let mut text = Self::admin_json_answer("Cluster usage retrieved!", fields, &value);
        if !bucket_lines.is_empty() {
            text.push_str(&format!("\n**Per-bucket usage:**\n{bucket_lines}"));
        }
        text
    }

    #[tool(
        description = "Admin: show the runtime capabilities the server advertises (observability, profiling, replication, diagnostics). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_runtime_capabilities(&self) -> String {
        let value = match self
            .admin_get("/rustfs/admin/v4/runtime/capabilities")
            .await
        {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to read the runtime capabilities", e),
        };
        let mut advertised = String::new();
        if let Some(list) = value.get("advertised").and_then(|v| v.as_array()) {
            for cap in list {
                let name = cap.get("name").and_then(|v| v.as_str()).unwrap_or("?");
                let status = cap.get("status").and_then(|v| v.as_str()).unwrap_or("?");
                advertised.push_str(&format!("• {name}: {status}\n"));
            }
        }
        let fields = vec![];
        let mut text = Self::admin_json_answer("Runtime capabilities retrieved!", fields, &value);
        if !advertised.is_empty() {
            text.push_str(&format!("\n**Advertised capabilities:**\n{advertised}"));
        }
        text
    }

    #[tool(
        description = "Admin: show per-prefix usage of one bucket (object counts and sizes under a prefix). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_bucket_usage(
        &self,
        Parameters(req): Parameters<AdminBucketUsageRequest>,
    ) -> String {
        let bucket = match Self::admin_bucket_segment(&req.bucket_name) {
            Ok(bucket) => bucket,
            Err(refusal) => return refusal,
        };
        let mut path = format!("/rustfs/admin/v3/usage/{bucket}");
        let mut query = Vec::new();
        if let Some(prefix) = &req.prefix {
            query.push(format!("prefix={}", urlencoding::encode(prefix)));
        }
        if let Some(max_entries) = req.max_entries {
            query.push(format!("max-entries={max_entries}"));
        }
        if !query.is_empty() {
            path.push('?');
            path.push_str(&query.join("&"));
        }
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to read the usage of bucket '{}'", req.bucket_name),
                    e,
                );
            }
        };
        let size = value
            .pointer("/usage/size")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let objects = value
            .pointer("/usage/objects")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let mut prefixes = String::new();
        if let Some(list) = value.get("subPrefixes").and_then(|v| v.as_array()) {
            for entry in list {
                let name = entry.get("prefix").and_then(|v| v.as_str()).unwrap_or("?");
                let psize = entry
                    .pointer("/usage/size")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                let pobjects = entry
                    .pointer("/usage/objects")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                prefixes.push_str(&format!("• {name}: {pobjects} object(s), {psize} bytes\n"));
            }
        }
        let fields = vec![
            ("Bucket", req.bucket_name.clone()),
            ("Objects", objects.to_string()),
            ("Size (bytes)", size.to_string()),
        ];
        let mut text = Self::admin_json_answer("Bucket usage retrieved!", fields, &value);
        if !prefixes.is_empty() {
            text.push_str(&format!("\n**Per-prefix usage:**\n{prefixes}"));
        }
        text
    }

    #[tool(
        description = "Admin: show who the configured credentials belong to (identity, admin status, attached policies, groups). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_account_info(&self) -> String {
        let value = match self.admin_get("/rustfs/admin/v3/account/info").await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to read the account info", e),
        };
        let fields = vec![
            (
                "Access Key",
                value
                    .get("access_key")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Identity Type",
                value
                    .get("identity_type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Is Admin",
                value
                    .get("is_admin")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Status",
                value
                    .get("status")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Policies",
                value
                    .get("policies")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Groups",
                value
                    .get("member_of")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
        ];
        Self::admin_json_answer("Account info retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: check whether the authenticated caller has administrator privileges. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_is_admin(&self) -> String {
        let value = match self.admin_get("/rustfs/admin/v3/is-admin").await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to check admin status", e),
        };
        let fields = vec![
            (
                "Is Admin",
                value
                    .get("is_admin")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Access Key",
                value
                    .get("access_key")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Message",
                value
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
        ];
        Self::admin_json_answer("Admin status retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: evaluate effective S3, Admin, or KMS permissions for 1 to 128 advisory caller-bound checks without executing any operation. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_evaluate_account_permissions(
        &self,
        Parameters(req): Parameters<AdminEvaluateAccountPermissionsRequest>,
    ) -> String {
        if req.checks.is_empty() || req.checks.len() > 128 {
            return "❌ **Invalid permission checks**\n\n\
                    Provide between 1 and 128 permission checks."
                .to_string();
        }
        let mut seen_ids = std::collections::HashSet::with_capacity(req.checks.len());
        let mut wire_checks = Vec::with_capacity(req.checks.len());
        for check in &req.checks {
            if check.id.is_empty() || check.id.len() > 128 || !seen_ids.insert(check.id.as_str()) {
                return "❌ **Invalid permission check ID**\n\n\
                        Every check needs a unique, non-empty `id` of at most 128 characters."
                    .to_string();
            }
            if check.action.is_empty() || check.action.contains(['*', '?']) {
                return format!(
                    "❌ **Invalid permission action for check '{}'**\n\n\
                     Permission checks require a concrete action without wildcards ('*' or '?').",
                    check.id
                );
            }
            let mut obj = serde_json::Map::new();
            obj.insert(
                "id".to_string(),
                serde_json::Value::String(check.id.clone()),
            );
            obj.insert(
                "action".to_string(),
                serde_json::Value::String(check.action.clone()),
            );
            if let Some(bucket) = &check.bucket {
                obj.insert(
                    "bucket".to_string(),
                    serde_json::Value::String(bucket.clone()),
                );
            }
            if let Some(object) = &check.object {
                obj.insert(
                    "object".to_string(),
                    serde_json::Value::String(object.clone()),
                );
            }
            if let Some(version_id) = &check.version_id {
                obj.insert(
                    "versionId".to_string(),
                    serde_json::Value::String(version_id.clone()),
                );
            }
            if let Some(key_id) = &check.key_id {
                obj.insert(
                    "keyId".to_string(),
                    serde_json::Value::String(key_id.clone()),
                );
            }
            if let Some(prefix) = &check.prefix {
                obj.insert(
                    "prefix".to_string(),
                    serde_json::Value::String(prefix.clone()),
                );
            }
            if let Some(retain_until_date) = &check.retain_until_date {
                obj.insert(
                    "retainUntilDate".to_string(),
                    serde_json::Value::String(retain_until_date.clone()),
                );
            }
            if let Some(retention_mode) = &check.retention_mode {
                obj.insert(
                    "retentionMode".to_string(),
                    serde_json::Value::String(retention_mode.clone()),
                );
            }
            if let Some(legal_hold_status) = &check.legal_hold_status {
                obj.insert(
                    "legalHoldStatus".to_string(),
                    serde_json::Value::String(legal_hold_status.clone()),
                );
            }
            if let Some(request_tags) = &check.request_tags {
                let tags = request_tags
                    .iter()
                    .map(|(k, v)| (k.clone(), serde_json::Value::String(v.clone())))
                    .collect();
                obj.insert("requestTags".to_string(), serde_json::Value::Object(tags));
            }
            if let Some(auth_type) = &check.auth_type {
                obj.insert(
                    "authType".to_string(),
                    serde_json::Value::String(auth_type.clone()),
                );
            }
            if let Some(copy_source) = &check.copy_source {
                let mut src = serde_json::Map::new();
                src.insert(
                    "bucket".to_string(),
                    serde_json::Value::String(copy_source.bucket.clone()),
                );
                src.insert(
                    "object".to_string(),
                    serde_json::Value::String(copy_source.object.clone()),
                );
                if let Some(version_id) = &copy_source.version_id {
                    src.insert(
                        "versionId".to_string(),
                        serde_json::Value::String(version_id.clone()),
                    );
                }
                obj.insert("copySource".to_string(), serde_json::Value::Object(src));
            }
            if let Some(if_match) = &check.if_match {
                obj.insert(
                    "ifMatch".to_string(),
                    serde_json::Value::String(if_match.clone()),
                );
            }
            if let Some(if_none_match) = &check.if_none_match {
                obj.insert(
                    "ifNoneMatch".to_string(),
                    serde_json::Value::String(if_none_match.clone()),
                );
            }
            if let Some(operation) = &check.operation {
                obj.insert(
                    "operation".to_string(),
                    serde_json::Value::String(operation.clone()),
                );
            }
            wire_checks.push(serde_json::Value::Object(obj));
        }

        let body = serde_json::json!({ "checks": wire_checks });
        let value = match self
            .admin_post("/rustfs/admin/v4/account/permissions", &body)
            .await
        {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to evaluate account permissions", e),
        };
        let results = value
            .get("results")
            .and_then(|v| v.as_array())
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let allowed = results
            .iter()
            .filter(|r| r.get("decision").and_then(|d| d.as_str()) == Some("allowed"))
            .count();
        let denied = results
            .iter()
            .filter(|r| r.get("decision").and_then(|d| d.as_str()) == Some("denied"))
            .count();
        let unknown = results
            .iter()
            .filter(|r| r.get("decision").and_then(|d| d.as_str()) == Some("unknown"))
            .count();
        let fields = vec![
            ("Checks Evaluated", results.len().to_string()),
            ("Allowed", allowed.to_string()),
            ("Denied", denied.to_string()),
            ("Unknown", unknown.to_string()),
        ];
        Self::admin_json_answer("Account permissions evaluated!", fields, &value)
    }

    #[tool(
        description = "Admin: rotate the authenticated account's own secret key (password). Existing sessions are revoked by the server; root credentials provisioned from the environment cannot be rotated at runtime. Both secrets travel in the tool call - share them carefully. Needs --enable-admin and admin-grade credentials. Unavailable with --allowed-buckets",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_change_own_password(
        &self,
        Parameters(req): Parameters<AdminChangeOwnPasswordRequest>,
    ) -> String {
        if req.current_secret_key.is_empty() {
            return "❌ **Invalid current secret key**\n\n\
                    Provide the account's current secret key as proof of possession."
                .to_string();
        }
        if req.new_secret_key.len() < 8 {
            return "❌ **Invalid new secret key**\n\n\
                    The new secret key is too short: it needs at least 8 characters."
                .to_string();
        }
        if req.current_secret_key == req.new_secret_key {
            return "❌ **Invalid new secret key**\n\n\
                    The new secret key must differ from the current secret key."
                .to_string();
        }
        let body = serde_json::json!({
            "current_secret_key": req.current_secret_key,
            "new_secret_key": req.new_secret_key,
        });
        let value = match self
            .admin_post("/rustfs/admin/v3/account/password", &body)
            .await
        {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to change the account password", e),
        };
        let fields = vec![(
            "Sessions Revoked",
            value
                .get("sessions_revoked")
                .map(|v| v.to_string())
                .unwrap_or_else(|| "?".into()),
        )];
        let mut text = Self::admin_json_answer("Account password changed!", fields, &value);
        text.push_str(
            "\n⚠️ **Note:** Existing sessions were revoked and the old secret key is no longer \
             valid. Update this server's configured credentials to the new secret key.",
        );
        text
    }

    #[tool(
        description = "Admin: inspect the authenticated caller's own MFA (two-factor authentication) status, enrollment availability, and remaining recovery codes. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_get_account_mfa(&self) -> String {
        let value = match self.admin_get("/rustfs/admin/v3/account/mfa").await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to read account MFA status", e),
        };
        let mut fields = vec![
            (
                "Enabled",
                value
                    .get("enabled")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Pending",
                value
                    .get("pending")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Recovery Codes Remaining",
                value
                    .get("recovery_codes_remaining")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Enrollment Available",
                value
                    .get("enrollment_available")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
        ];
        if let Some(activated_at) = value.get("activated_at").and_then(|v| v.as_str()) {
            fields.push(("Activated At", activated_at.to_string()));
        }
        Self::admin_json_answer("Account MFA status retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: inspect an IAM user's MFA (two-factor authentication) status and remaining recovery codes. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_get_user_mfa(
        &self,
        Parameters(req): Parameters<AdminAccessKeyRequest>,
    ) -> String {
        if req.access_key.trim().is_empty() {
            return "❌ **Invalid access key**\n\n\
                    Provide a non-empty `access_key`."
                .to_string();
        }
        let path = format!(
            "/rustfs/admin/v3/user/mfa?accessKey={}",
            urlencoding::encode(&req.access_key)
        );
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to read MFA status for user '{}'", req.access_key),
                    e,
                );
            }
        };
        let mut fields = vec![
            (
                "Access Key",
                value
                    .get("access_key")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&req.access_key)
                    .to_string(),
            ),
            (
                "Enabled",
                value
                    .get("enabled")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Recovery Codes Remaining",
                value
                    .get("recovery_codes_remaining")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
        ];
        if let Some(activated_at) = value.get("activated_at").and_then(|v| v.as_str()) {
            fields.push(("Activated At", activated_at.to_string()));
        }
        Self::admin_json_answer("User MFA status retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: break-glass reset of an IAM user's MFA (two-factor authentication), clearing their TOTP secret and recovery codes so they can re-enroll. Needs --enable-admin and admin-grade credentials. Unavailable with --allowed-buckets",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_reset_user_mfa(
        &self,
        Parameters(req): Parameters<AdminAccessKeyRequest>,
    ) -> String {
        if req.access_key.trim().is_empty() {
            return "❌ **Invalid access key**\n\n\
                    Provide a non-empty `access_key`."
                .to_string();
        }
        let path = format!(
            "/rustfs/admin/v3/user/mfa?accessKey={}",
            urlencoding::encode(&req.access_key)
        );
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.delete_json(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to reset MFA for user '{}'", req.access_key),
                    e,
                );
            }
        };
        let fields = vec![("Access Key", req.access_key.clone())];
        let mut text = Self::admin_json_answer("User MFA reset!", fields, &value);
        text.push_str(
            "\n⚠️ **Note:** The user's TOTP factor and recovery codes have been cleared; they \
             can enroll a new second factor on their next login.",
        );
        text
    }
    #[tool(
        description = "Admin: list the IAM users with their status and attached policy. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_list_users(&self) -> String {
        let value = match self.admin_get("/rustfs/admin/v3/list-users").await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to list the IAM users", e),
        };
        let mut lines = String::new();
        if let Some(users) = value.as_object() {
            for (name, info) in users {
                let status = info.get("status").and_then(|v| v.as_str()).unwrap_or("?");
                let policy = info
                    .get("policyName")
                    .and_then(|v| v.as_str())
                    .unwrap_or("-");
                lines.push_str(&format!("• {name}: {status}, policy: {policy}\n"));
            }
        }
        let fields = vec![("Users", users_count(&value))];
        let mut text = Self::admin_json_answer("IAM users listed!", fields, &value);
        if !lines.is_empty() {
            text.push_str(&format!("\n**Users:**\n{lines}"));
        }
        text
    }

    #[tool(
        description = "Admin: show one IAM user's status, attached policy, and groups. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_get_user(
        &self,
        Parameters(req): Parameters<AdminAccessKeyRequest>,
    ) -> String {
        let path = format!(
            "/rustfs/admin/v3/user-info?accessKey={}",
            urlencoding::encode(&req.access_key)
        );
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to read the IAM user '{}'", req.access_key),
                    e,
                );
            }
        };
        let fields = vec![
            ("Access Key", req.access_key.clone()),
            (
                "Status",
                value
                    .get("status")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Policy",
                value
                    .get("policyName")
                    .and_then(|v| v.as_str())
                    .unwrap_or("none (inherits only)")
                    .to_string(),
            ),
            (
                "Groups",
                value
                    .get("memberOf")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "[]".into()),
            ),
            (
                "Updated At",
                value
                    .get("updatedAt")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
        ];
        Self::admin_json_answer("IAM user retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: create an IAM user (or update one) with a secret key and enabled/disabled status. The secret travels in the tool call - share it carefully. Needs --enable-admin and admin-grade credentials. Unavailable with --allowed-buckets",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_add_user(&self, Parameters(req): Parameters<AdminAddUserRequest>) -> String {
        let path = format!(
            "/rustfs/admin/v3/add-user?accessKey={}",
            urlencoding::encode(&req.user_name)
        );
        let body = serde_json::json!({
            "secretKey": req.secret_key,
            "status": req.status.as_deref().unwrap_or("enabled"),
        });
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.put_json(&path, &body).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to create the IAM user '{}'", req.user_name),
                    e,
                );
            }
        };
        let note = format!(
            "The user '{}' is created (or updated) with status {}. Attach a policy with \
             admin_set_user_policy - without one the user can do nothing. The secret key \
             was provided in this call: store it now, it is not shown again.",
            req.user_name,
            req.status.as_deref().unwrap_or("enabled")
        );
        Self::admin_json_answer("IAM user created!", vec![("Note", note)], &value)
    }

    #[tool(
        description = "Admin: delete an IAM user. The user's service accounts are not deleted with it. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_delete_user(
        &self,
        Parameters(req): Parameters<AdminAccessKeyRequest>,
    ) -> String {
        let path = format!(
            "/rustfs/admin/v3/remove-user?accessKey={}",
            urlencoding::encode(&req.access_key)
        );
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.delete_json(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to delete the IAM user '{}'", req.access_key),
                    e,
                );
            }
        };
        let fields = vec![("Deleted", format!("IAM user {}", req.access_key))];
        Self::admin_json_answer("IAM user deleted!", fields, &value)
    }

    #[tool(
        description = "Admin: attach a canned policy to a user or group, replacing the identity's previous policy mapping. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_set_user_policy(
        &self,
        Parameters(req): Parameters<AdminSetUserPolicyRequest>,
    ) -> String {
        let path = format!(
            "/rustfs/admin/v3/set-user-or-group-policy?policyName={}&userOrGroup={}&isGroup={}",
            urlencoding::encode(&req.policy_name),
            urlencoding::encode(&req.user_or_group),
            req.is_group,
        );
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.put_empty(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to attach policy '{}' to '{}'",
                        req.policy_name, req.user_or_group
                    ),
                    e,
                );
            }
        };
        let fields = vec![
            ("Policy", req.policy_name.clone()),
            (
                "Attached To",
                format!(
                    "{} ({})",
                    req.user_or_group,
                    if req.is_group { "group" } else { "user" }
                ),
            ),
        ];
        Self::admin_json_answer("Policy attached!", fields, &value)
    }

    #[tool(
        description = "Admin: list the IAM groups with their status and policy. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_list_groups(&self) -> String {
        let value = match self.admin_get("/rustfs/admin/v3/groups").await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to list the IAM groups", e),
        };
        let mut lines = String::new();
        if let Some(groups) = value.as_array() {
            for group in groups {
                let name = group.as_str().unwrap_or("?");
                lines.push_str(&format!("• {name}\n"));
            }
        }
        let fields = vec![("Groups", group_count(&value))];
        let mut text = Self::admin_json_answer("IAM groups listed!", fields, &value);
        if !lines.is_empty() {
            text.push_str(&format!("\n**Groups:**\n{lines}"));
        }
        text
    }

    #[tool(
        description = "Admin: show one IAM group's members, status, and attached policy. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_get_group(&self, Parameters(req): Parameters<AdminGroupRequest>) -> String {
        let path = format!(
            "/rustfs/admin/v3/group?group={}",
            urlencoding::encode(&req.group)
        );
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to read the IAM group '{}'", req.group),
                    e,
                );
            }
        };
        let fields = vec![
            ("Group", req.group.clone()),
            (
                "Status",
                value
                    .get("groupStatus")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Policy",
                value
                    .get("policy")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "none".into()),
            ),
            (
                "Members",
                value
                    .get("members")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "[]".into()),
            ),
        ];
        Self::admin_json_answer("IAM group retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: list the canned (custom) IAM policies by name. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_list_policies(&self) -> String {
        let value = match self
            .admin_get("/rustfs/admin/v3/list-canned-policies")
            .await
        {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to list the IAM policies", e),
        };
        let mut lines = String::new();
        if let Some(policies) = value.as_object() {
            for name in policies.keys() {
                lines.push_str(&format!("• {name}\n"));
            }
        }
        let fields = vec![("Policies", policy_count(&value))];
        let mut text = Self::admin_json_answer("IAM policies listed!", fields, &value);
        if !lines.is_empty() {
            text.push_str(&format!("\n**Policies:**\n{lines}"));
        }
        text
    }

    #[tool(
        description = "Admin: show one canned IAM policy document. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_get_policy(
        &self,
        Parameters(req): Parameters<AdminPolicyNameRequest>,
    ) -> String {
        let path = format!(
            "/rustfs/admin/v3/info-canned-policy?name={}",
            urlencoding::encode(&req.name)
        );
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to read the IAM policy '{}'", req.name),
                    e,
                );
            }
        };
        let fields = vec![
            ("Policy", req.name.clone()),
            (
                "Document",
                value
                    .pointer("/policy")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
        ];
        Self::admin_json_answer("IAM policy retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: create or replace a canned IAM policy from a JSON policy document (Version + Statement). Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_add_policy(
        &self,
        Parameters(req): Parameters<AdminAddPolicyRequest>,
    ) -> String {
        let path = format!(
            "/rustfs/admin/v3/add-canned-policy?name={}",
            urlencoding::encode(&req.name)
        );
        let document = match serde_json::to_value(&req.policy) {
            Ok(document) => document,
            Err(e) => return Self::admin_error("Failed to encode the policy document", e.into()),
        };
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.put_json(&path, &document).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to store the IAM policy '{}'", req.name),
                    e,
                );
            }
        };
        let fields = vec![
            ("Policy", req.name.clone()),
            (
                "Document",
                serde_json::to_string(&req.policy).unwrap_or_else(|_| "?".into()),
            ),
        ];
        Self::admin_json_answer("IAM policy stored!", fields, &value)
    }

    #[tool(
        description = "Admin: delete a canned IAM policy. Identities the policy was attached to lose its permissions. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_delete_policy(
        &self,
        Parameters(req): Parameters<AdminPolicyNameRequest>,
    ) -> String {
        let path = format!(
            "/rustfs/admin/v3/remove-canned-policy?name={}",
            urlencoding::encode(&req.name)
        );
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.delete_json(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to delete the IAM policy '{}'", req.name),
                    e,
                );
            }
        };
        let fields = vec![("Deleted", format!("IAM policy {}", req.name))];
        Self::admin_json_answer("IAM policy deleted!", fields, &value)
    }

    #[tool(
        description = "Admin: create a service account (access key) for a user, optionally with its own inline session policy. The credentials are shown once, when they are created. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = false)
    )]
    pub async fn admin_add_service_account(
        &self,
        Parameters(req): Parameters<AdminAddServiceAccountRequest>,
    ) -> String {
        let mut body = serde_json::Map::new();
        if let Some(target) = &req.target_user {
            body.insert(
                "targetUser".into(),
                serde_json::Value::String(target.clone()),
            );
        }
        if let Some(name) = &req.name {
            body.insert("name".into(), serde_json::Value::String(name.clone()));
        }
        if let Some(description) = &req.description {
            body.insert(
                "description".into(),
                serde_json::Value::String(description.clone()),
            );
        }
        if let Some(policy) = &req.policy {
            match serde_json::to_value(policy) {
                Ok(policy) => {
                    body.insert("policy".into(), policy);
                }
                Err(e) => {
                    return Self::admin_error("Failed to encode the session policy", e.into());
                }
            }
        }
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin
            .put_json(
                "/rustfs/admin/v3/add-service-account",
                &serde_json::Value::Object(body),
            )
            .await
        {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to create the service account", e),
        };
        let credentials = value.pointer("/credentials");
        let fields = vec![
            (
                "Access Key",
                credentials
                    .and_then(|c| c.get("accessKey"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Secret Key",
                credentials
                    .and_then(|c| c.get("secretKey"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "For User",
                req.target_user
                    .clone()
                    .unwrap_or_else(|| "the caller".into()),
            ),
        ];
        let mut text = Self::admin_json_answer("Service account created!", fields, &value);
        text.push_str(
            "\n⚠️ **Note:** The credentials are shown only here - store them now. They carry \
             the target user's permissions (narrowed by the session policy when one was \
             given) and can be passed to another rustfs-mcp instance with `--session-token`.",
        );
        text
    }

    #[tool(
        description = "Admin: list the service accounts of one user (or all of them) with their status and parent user. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_list_service_accounts(
        &self,
        Parameters(req): Parameters<AdminListServiceAccountsRequest>,
    ) -> String {
        let mut path = "/rustfs/admin/v3/list-service-accounts".to_string();
        if let Some(user) = &req.user {
            path.push_str(&format!("?user={}", urlencoding::encode(user)));
        }
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to list the service accounts", e),
        };
        let mut lines = String::new();
        if let Some(accounts) = value.get("accounts").and_then(|v| v.as_array()) {
            for account in accounts {
                let access_key = account
                    .get("accessKey")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?");
                let parent = account
                    .get("parentUser")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?");
                let status = account
                    .get("accountStatus")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?");
                let name = account.get("name").and_then(|v| v.as_str()).unwrap_or("-");
                lines.push_str(&format!(
                    "• {access_key}: parent {parent}, {status}, name: {name}\n"
                ));
            }
        }
        let fields = vec![(
            "Service Accounts",
            value
                .get("accounts")
                .and_then(|v| v.as_array())
                .map(|a| a.len().to_string())
                .unwrap_or_else(|| "0".into()),
        )];
        let mut text = Self::admin_json_answer("Service accounts listed!", fields, &value);
        if !lines.is_empty() {
            text.push_str(&format!("\n**Accounts:**\n{lines}"));
        }
        text
    }

    #[tool(
        description = "Admin: delete a service account (access key). What it could reach stays untouched - only the key stops working. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_delete_service_account(
        &self,
        Parameters(req): Parameters<AdminAccessKeyRequest>,
    ) -> String {
        let path = format!(
            "/rustfs/admin/v3/delete-service-account?accessKey={}",
            urlencoding::encode(&req.access_key)
        );
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.delete_json(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to delete the service account '{}'", req.access_key),
                    e,
                );
            }
        };
        let fields = vec![("Deleted", format!("service account {}", req.access_key))];
        Self::admin_json_answer("Service account deleted!", fields, &value)
    }

    #[tool(
        description = "Admin: enable or disable an IAM user without touching its credentials, policies, or groups. The calling admin cannot change its own status. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_set_user_status(
        &self,
        Parameters(req): Parameters<AdminSetUserStatusRequest>,
    ) -> String {
        let Some(status) = Self::admin_account_status(&req.status) else {
            return format!(
                "❌ **Invalid status '{}'**\n\n\
                 The status of a user is 'enabled' or 'disabled'.",
                req.status
            );
        };
        let path = format!(
            "/rustfs/admin/v3/set-user-status?accessKey={}&status={status}",
            urlencoding::encode(&req.access_key)
        );
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.put_empty(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to set the status of the IAM user '{}'",
                        req.access_key
                    ),
                    e,
                );
            }
        };
        let fields = vec![
            ("User", req.access_key.clone()),
            ("Status", status.to_string()),
        ];
        let mut text = Self::admin_json_answer("IAM user status set!", fields, &value);
        if status == "disabled" {
            text.push_str(
                "\n⚠️ **Note:** A disabled user's access keys are refused, but nothing it \
                 created is removed - re-enable it any time.",
            );
        }
        text
    }

    #[tool(
        description = "Admin: replace an IAM user's secret key. Existing sessions of the user are revoked by the server; service accounts are rotated with admin_update_service_account instead. The secret travels in the tool call - share it carefully. Needs --enable-admin and admin-grade credentials. Unavailable with --allowed-buckets",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_set_user_secret_key(
        &self,
        Parameters(req): Parameters<AdminSetUserSecretKeyRequest>,
    ) -> String {
        if req.secret_key.len() < 8 {
            return format!(
                "❌ **Invalid secret key for '{}'**\n\n\
                 The new secret key is too short: it needs at least 8 characters.",
                req.access_key
            );
        }
        let path = format!(
            "/rustfs/admin/v3/set-user-secret-key?accessKey={}",
            urlencoding::encode(&req.access_key)
        );
        let body = serde_json::json!({ "secret_key": req.secret_key });
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.put_json(&path, &body).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to replace the secret key of the IAM user '{}'",
                        req.access_key
                    ),
                    e,
                );
            }
        };
        let fields = vec![("User", req.access_key.clone())];
        let mut text = Self::admin_json_answer("IAM user secret key replaced!", fields, &value);
        text.push_str(
            "\n⚠️ **Note:** The new key was provided in this call: store it now, it is not \
             shown again. Credentials made with the old key stop working.",
        );
        text
    }

    #[tool(
        description = "Admin: update a service account (access key): rotate its secret key, enable or disable it, change its display name or description, or replace its inline session policy. Only the given fields change. Needs --enable-admin and admin-grade credentials. Unavailable with --allowed-buckets",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_update_service_account(
        &self,
        Parameters(req): Parameters<AdminUpdateServiceAccountRequest>,
    ) -> String {
        if let Some(secret) = &req.new_secret_key
            && secret.len() < 8
        {
            return format!(
                "❌ **Invalid new secret key for '{}'**\n\n\
                 The new secret key is too short: it needs at least 8 characters.",
                req.access_key
            );
        }
        if let Some(status) = &req.new_status
            && Self::admin_account_status(status).is_none()
        {
            return format!(
                "❌ **Invalid status '{status}'**\n\n\
                 The status of a service account is 'enabled' or 'disabled'."
            );
        }
        let mut body = serde_json::Map::new();
        if let Some(secret) = &req.new_secret_key {
            body.insert(
                "newSecretKey".into(),
                serde_json::Value::String(secret.clone()),
            );
        }
        if let Some(status) = &req.new_status {
            body.insert(
                "newStatus".into(),
                serde_json::Value::String(status.clone()),
            );
        }
        if let Some(name) = &req.new_name {
            body.insert("newName".into(), serde_json::Value::String(name.clone()));
        }
        if let Some(description) = &req.new_description {
            body.insert(
                "newDescription".into(),
                serde_json::Value::String(description.clone()),
            );
        }
        if let Some(policy) = &req.new_policy {
            match serde_json::to_value(policy) {
                Ok(policy) => {
                    body.insert("newPolicy".into(), policy);
                }
                Err(e) => {
                    return Self::admin_error("Failed to encode the session policy", e.into());
                }
            }
        }
        if body.is_empty() {
            return format!(
                "❌ **Nothing to update on '{}'**\n\n\
                 Give at least one of new_secret_key, new_status, new_name, \
                 new_description, or new_policy. Read the current state first with \
                 admin_get_service_account.",
                req.access_key
            );
        }
        let path = format!(
            "/rustfs/admin/v3/update-service-account?accessKey={}",
            urlencoding::encode(&req.access_key)
        );
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin
            .post_json(&path, &serde_json::Value::Object(body))
            .await
        {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to update the service account '{}'", req.access_key),
                    e,
                );
            }
        };
        let mut fields = vec![("Service Account", req.access_key.clone())];
        for (given, label) in [
            (req.new_secret_key.as_ref().map(|_| "rotated"), "Secret Key"),
            (req.new_status.as_deref(), "Status"),
            (req.new_name.as_deref(), "Name"),
            (req.new_description.as_deref(), "Description"),
            (
                req.new_policy.as_ref().map(|_| "replaced"),
                "Session Policy",
            ),
        ] {
            if let Some(given) = given {
                fields.push((label, given.to_string()));
            }
        }
        let mut text = Self::admin_json_answer("Service account updated!", fields, &value);
        if req.new_secret_key.is_some() {
            text.push_str(
                "\n⚠️ **Note:** The new key was provided in this call: store it now, it is \
                 not shown again. Credentials made with the old key stop working.",
            );
        }
        text
    }

    #[tool(
        description = "Admin: show one service account: parent user, status, effective policy, name, description, expiration. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_get_service_account(
        &self,
        Parameters(req): Parameters<AdminAccessKeyRequest>,
    ) -> String {
        let path = format!(
            "/rustfs/admin/v3/info-service-account?accessKey={}",
            urlencoding::encode(&req.access_key)
        );
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to read the service account '{}'", req.access_key),
                    e,
                );
            }
        };
        let fields = vec![
            ("Access Key", req.access_key.clone()),
            (
                "Parent User",
                value
                    .get("parentUser")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Status",
                value
                    .get("accountStatus")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Implied Policy",
                value
                    .get("impliedPolicy")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Expiration",
                value
                    .get("expiration")
                    .filter(|v| !v.is_null())
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "none".into()),
            ),
        ];
        Self::admin_json_answer("Service account retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: show one temporary (STS) account: parent user, status, effective policy, expiration. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_temporary_account_info(
        &self,
        Parameters(req): Parameters<AdminAccessKeyRequest>,
    ) -> String {
        let path = format!(
            "/rustfs/admin/v3/temporary-account-info?accessKey={}",
            urlencoding::encode(&req.access_key)
        );
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to read the temporary account '{}'", req.access_key),
                    e,
                );
            }
        };
        let fields = vec![
            ("Access Key", req.access_key.clone()),
            (
                "Parent User",
                value
                    .get("parentUser")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Status",
                value
                    .get("accountStatus")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Expiration",
                value
                    .get("expiration")
                    .filter(|v| !v.is_null())
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "none".into()),
            ),
        ];
        Self::admin_json_answer("Temporary account retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: show what kind of identity an access key belongs to (IAM user, service account, or temporary STS credential) with its parent, status, and effective policy. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_get_access_key(
        &self,
        Parameters(req): Parameters<AdminAccessKeyRequest>,
    ) -> String {
        let path = format!(
            "/rustfs/admin/v3/info-access-key?accessKey={}",
            urlencoding::encode(&req.access_key)
        );
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to read the access key '{}'", req.access_key),
                    e,
                );
            }
        };
        let fields = vec![
            ("Access Key", req.access_key.clone()),
            (
                "Identity Type",
                value
                    .get("userType")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Provider",
                value
                    .get("userProvider")
                    .and_then(|v| v.as_str())
                    .unwrap_or("builtin")
                    .to_string(),
            ),
            (
                "Parent User",
                value
                    .get("parentUser")
                    .and_then(|v| v.as_str())
                    .unwrap_or("-")
                    .to_string(),
            ),
            (
                "Status",
                value
                    .get("accountStatus")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
        ];
        Self::admin_json_answer("Access key retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: list the access keys of several users at once - IAM users, temporary STS credentials, and service accounts, selectable by type. Without arguments it lists the calling identity's keys. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_list_access_keys_bulk(
        &self,
        Parameters(req): Parameters<AdminListAccessKeysBulkRequest>,
    ) -> String {
        let list_type = req.list_type.as_deref().unwrap_or("all");
        if !matches!(list_type, "all" | "users-only" | "sts-only" | "svcacc-only") {
            return format!(
                "❌ **Invalid list_type '{list_type}'**\n\n\
                 The type of keys to list is 'all', 'users-only', 'sts-only', or \
                 'svcacc-only'."
            );
        }
        let all = req.all == Some(true);
        let users = req.users.clone().unwrap_or_default();
        if all && !users.is_empty() {
            return "❌ **Conflicting arguments**\n\n\
                    Give 'users' or 'all', not both: the bulk listing either names the \
                    users or covers every one of them."
                .to_string();
        }
        let mut query: Vec<String> = Vec::new();
        if all {
            query.push("all=true".to_string());
        }
        for user in &users {
            query.push(format!("users={}", urlencoding::encode(user)));
        }
        if list_type != "all" {
            query.push(format!("listType={list_type}"));
        }
        let mut path = "/rustfs/admin/v3/list-access-keys-bulk".to_string();
        if !query.is_empty() {
            path.push('?');
            path.push_str(&query.join("&"));
        }
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to list the access keys", e),
        };
        let mut lines = String::new();
        let mut total = 0usize;
        if let Some(per_user) = value.as_object() {
            for (user, keys) in per_user {
                if list_type == "users-only" {
                    total += 1;
                    lines.push_str(&format!("• {user}: IAM user\n"));
                    continue;
                }
                for (kind, name) in [
                    ("serviceAccounts", "service account"),
                    ("stsKeys", "STS credential"),
                ] {
                    if let Some(entries) = keys.get(kind).and_then(|v| v.as_array()) {
                        for entry in entries {
                            total += 1;
                            let access_key = entry
                                .get("accessKey")
                                .and_then(|v| v.as_str())
                                .unwrap_or("?");
                            let expiration = entry
                                .get("expiration")
                                .filter(|v| !v.is_null())
                                .and_then(|v| v.as_str())
                                .unwrap_or("no expiry");
                            lines.push_str(&format!(
                                "• {user} / {access_key}: {name}, expires: {expiration}\n"
                            ));
                        }
                    }
                }
            }
        }
        let fields = vec![("Access Keys", total.to_string())];
        let mut text = Self::admin_json_answer("Access keys listed!", fields, &value);
        if !lines.is_empty() {
            text.push_str(&format!("\n**Keys:**\n{lines}"));
        }
        text
    }

    #[tool(
        description = "Admin: delete an empty IAM group. Remove its members first with admin_update_group_members. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_remove_group(
        &self,
        Parameters(req): Parameters<AdminGroupRequest>,
    ) -> String {
        let group = match Self::admin_group_segment(&req.group) {
            Ok(group) => group,
            Err(refusal) => return refusal,
        };
        let path = format!("/rustfs/admin/v3/group/{group}");
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.delete_json(&path).await {
            Ok(v) => v,
            Err(e) => {
                let mut text = Self::admin_error(
                    &format!("Failed to delete the IAM group '{}'", req.group),
                    e,
                );
                text.push_str(
                    "\nℹ️ **Note:** The server deletes empty groups only: remove the \
                     members first with admin_update_group_members (remove=true).",
                );
                return text;
            }
        };
        let fields = vec![("Deleted", format!("IAM group {}", req.group))];
        Self::admin_json_answer("IAM group deleted!", fields, &value)
    }

    #[tool(
        description = "Admin: add users to, or remove them from, an IAM group (the group is created by the first member add). Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_update_group_members(
        &self,
        Parameters(req): Parameters<AdminUpdateGroupMembersRequest>,
    ) -> String {
        if req.members.is_empty() {
            return format!(
                "❌ **No members given for group '{}'**\n\n\
                 Name at least one user to {} the group. To delete the group itself, \
                 remove all members and call admin_remove_group.",
                req.group,
                if req.remove { "remove from" } else { "add to" }
            );
        }
        let body = serde_json::json!({
            "group": req.group,
            "members": req.members,
            "groupStatus": "enabled",
            "isRemove": req.remove,
        });
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin
            .put_json("/rustfs/admin/v3/update-group-members", &body)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to {} group '{}'",
                        if req.remove {
                            "remove the members from"
                        } else {
                            "add the members to"
                        },
                        req.group
                    ),
                    e,
                );
            }
        };
        let fields = vec![
            ("Group", req.group.clone()),
            (
                if req.remove { "Removed" } else { "Added" },
                req.members.join(", "),
            ),
        ];
        let mut text = Self::admin_json_answer("Group members updated!", fields, &value);
        if !req.remove {
            text.push_str(
                "\nℹ️ **Note:** Members keep their own policies and gain everything the \
                 group's policy grants; the group policy is attached with \
                 admin_set_user_policy (is_group=true).",
            );
        }
        text
    }

    #[tool(
        description = "Admin: enable or disable an IAM group. A disabled group's members lose what the group's policy grants. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_set_group_status(
        &self,
        Parameters(req): Parameters<AdminSetGroupStatusRequest>,
    ) -> String {
        let Some(status) = Self::admin_account_status(&req.status) else {
            return format!(
                "❌ **Invalid status '{}'**\n\n\
                 The status of a group is 'enabled' or 'disabled'.",
                req.status
            );
        };
        let path = format!(
            "/rustfs/admin/v3/set-group-status?group={}&status={status}",
            urlencoding::encode(&req.group)
        );
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.put_empty(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to set the status of the IAM group '{}'", req.group),
                    e,
                );
            }
        };
        let fields = vec![("Group", req.group.clone()), ("Status", status.to_string())];
        Self::admin_json_answer("IAM group status set!", fields, &value)
    }

    #[tool(
        description = "Admin: export the whole IAM state (policies, users with secret keys, groups, service accounts, policy mappings) as a ZIP archive saved to a local file. The archive holds every secret key - store it carefully. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_export_iam(
        &self,
        Parameters(req): Parameters<AdminExportIamRequest>,
    ) -> String {
        let (absolute, size) = match self
            .save_admin_archive("/rustfs/admin/v3/export-iam", &req.file_path, None)
            .await
        {
            Ok(saved) => saved,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to export the IAM state to '{}'", req.file_path),
                    e,
                );
            }
        };
        let fields = vec![
            ("Saved To", absolute.clone()),
            ("Size (bytes)", size.to_string()),
            (
                "Contents",
                "policies, users, groups, service accounts, policy mappings".to_string(),
            ),
        ];
        let mut text =
            Self::admin_json_answer("IAM state exported!", fields, &serde_json::Value::Null);
        text.push_str(&format!(
            "\n⚠️ **Note:** The archive at `{absolute}` carries every user's and service \
             account's secret key. Store it where only admins can read it. Restore it \
             into a server with admin_import_iam."
        ));
        text
    }

    #[tool(
        description = "Admin: import IAM entities from a local iam-assets.zip archive (as admin_export_iam saves it): policies (an empty document deletes the policy), users with their secret keys, groups, service accounts, and policy mappings. Existing identities are replaced. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true)
    )]
    pub async fn admin_import_iam(
        &self,
        Parameters(req): Parameters<AdminImportIamRequest>,
    ) -> String {
        const MAX_IMPORT_BYTES: u64 = 10 * 1024 * 1024;
        let payload = match Self::read_import_archive(&req.file_path, MAX_IMPORT_BYTES).await {
            Ok(payload) => payload,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to read the IAM archive '{}'", req.file_path),
                    e,
                );
            }
        };
        // A ZIP archive starts with the local file header 'PK\x03\x04' or,
        // when it holds nothing, with the end-of-archive record 'PK\x05\x06'.
        if payload.len() < 4 || !payload.starts_with(b"PK") {
            return format!(
                "❌ **'{}' is not a ZIP archive**\n\n\
                 The IAM import expects the iam-assets.zip archive admin_export_iam \
                 saves, not a JSON document or a single policy file.",
                req.file_path
            );
        }
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin
            .put_archive("/rustfs/admin/v3/import-iam", payload)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error("Failed to import the IAM state", e);
            }
        };
        let count = |category: &str, entity: &str| -> usize {
            value
                .pointer(category)
                .and_then(|v| v.get(entity))
                .and_then(|v| v.as_array())
                .map(|a| a.len())
                .unwrap_or(0)
        };
        let (added, skipped, removed, failed) = (
            count("/added", "policies")
                + count("/added", "users")
                + count("/added", "groups")
                + count("/added", "serviceAccounts")
                + count("/added", "userPolicies")
                + count("/added", "groupPolicies")
                + count("/added", "stsPolicies"),
            count("/skipped", "policies")
                + count("/skipped", "users")
                + count("/skipped", "groups")
                + count("/skipped", "serviceAccounts"),
            count("/removed", "policies")
                + count("/removed", "users")
                + count("/removed", "groups")
                + count("/removed", "serviceAccounts"),
            count("/failed", "policies")
                + count("/failed", "users")
                + count("/failed", "groups")
                + count("/failed", "serviceAccounts")
                + count("/failed", "userPolicies")
                + count("/failed", "groupPolicies")
                + count("/failed", "stsPolicies"),
        );
        let fields = vec![
            ("Archive", req.file_path.clone()),
            ("Added", added.to_string()),
            ("Skipped", skipped.to_string()),
            ("Removed", removed.to_string()),
            ("Failed", failed.to_string()),
        ];
        let mut text = Self::admin_json_answer("IAM state imported!", fields, &value);
        if failed > 0 {
            text.push_str(
                "\n⚠️ **Note:** Some entities failed - the report in the raw JSON names \
                 each one and its error. Entries an archive references but does not \
                 contain are skipped, not failed.",
            );
        }
        text
    }
    #[tool(
        description = "Admin: show the hard quota of one bucket (limit, current usage) as configured on the server. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_get_bucket_quota(
        &self,
        Parameters(req): Parameters<AdminBucketRequest>,
    ) -> String {
        let bucket = match Self::admin_bucket_segment(&req.bucket_name) {
            Ok(bucket) => bucket,
            Err(refusal) => return refusal,
        };
        let path = format!("/rustfs/admin/v3/quota/{bucket}");
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to read the quota of bucket '{}'", req.bucket_name),
                    e,
                );
            }
        };
        let fields = vec![
            ("Bucket", req.bucket_name.clone()),
            (
                "Quota (bytes)",
                Self::admin_number(&value, "quota", "none (no quota set)"),
            ),
            (
                "Current Usage (bytes)",
                Self::admin_number(&value, "size", "not measured yet"),
            ),
            (
                "Quota Type",
                value
                    .get("quota_type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
        ];
        Self::admin_json_answer("Bucket quota retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: set the hard quota of one bucket in bytes; writes past it answer a quota-exceeded error. RustFS supports hard quotas only. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_set_bucket_quota(
        &self,
        Parameters(req): Parameters<AdminSetBucketQuotaRequest>,
    ) -> String {
        if req.quota <= 0 {
            return format!(
                "❌ **Invalid quota {}**\n\n\
                 The hard quota is a positive number of bytes - remove the quota with \
                 admin_delete_bucket_quota instead of setting zero.",
                req.quota
            );
        }
        let bucket = match Self::admin_bucket_segment(&req.bucket_name) {
            Ok(bucket) => bucket,
            Err(refusal) => return refusal,
        };
        let path = format!("/rustfs/admin/v3/quota/{bucket}");
        let body = serde_json::json!({ "quota": req.quota, "quotatype": "hard" });
        let value = match self.admin_put(&path, &body).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to set the quota of bucket '{}'", req.bucket_name),
                    e,
                );
            }
        };
        let fields = vec![
            ("Bucket", req.bucket_name.clone()),
            ("Quota (bytes)", req.quota.to_string()),
            (
                "Reload",
                value
                    .get("metadata_reload")
                    .and_then(|v| v.get("status"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
        ];
        let mut text = Self::admin_json_answer("Bucket quota set!", fields, &value);
        text.push_str(
            "\nℹ️ **Note:** Writes past the quota answer a quota-exceeded error. The very \
             first write after the quota changes can answer one `SlowDown` while the server \
             reloads the metadata - SDK clients retry it automatically.",
        );
        text
    }

    #[tool(
        description = "Admin: remove the hard quota of one bucket, so its storage is limited only by the cluster. Existing objects stay in place. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_delete_bucket_quota(
        &self,
        Parameters(req): Parameters<AdminBucketRequest>,
    ) -> String {
        let bucket = match Self::admin_bucket_segment(&req.bucket_name) {
            Ok(bucket) => bucket,
            Err(refusal) => return refusal,
        };
        let path = format!("/rustfs/admin/v3/quota/{bucket}");
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.delete_json(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to remove the quota of bucket '{}'", req.bucket_name),
                    e,
                );
            }
        };
        let fields = vec![
            ("Bucket", req.bucket_name.clone()),
            ("Quota", "removed (unlimited)".to_string()),
        ];
        Self::admin_json_answer("Bucket quota removed!", fields, &value)
    }

    #[tool(
        description = "Admin: show the quota statistics of one bucket (limit vs current usage and the percentage used). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_bucket_quota_stats(
        &self,
        Parameters(req): Parameters<AdminBucketRequest>,
    ) -> String {
        let bucket = match Self::admin_bucket_segment(&req.bucket_name) {
            Ok(bucket) => bucket,
            Err(refusal) => return refusal,
        };
        let path = format!("/rustfs/admin/v3/quota-stats/{bucket}");
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to read the quota statistics of bucket '{}'",
                        req.bucket_name
                    ),
                    e,
                );
            }
        };
        let quota_set = matches!(value.get("quota_limit"), Some(limit) if !limit.is_null());
        let measured = matches!(value.get("current_usage"), Some(usage) if !usage.is_null());
        let fields = vec![
            ("Bucket", req.bucket_name.clone()),
            (
                "Quota (bytes)",
                Self::admin_number(&value, "quota_limit", "none (no quota set)"),
            ),
            (
                "Current Usage (bytes)",
                Self::admin_number(&value, "current_usage", "not measured yet"),
            ),
            (
                "Remaining (bytes)",
                if !quota_set {
                    "unlimited".to_string()
                } else {
                    Self::admin_number(&value, "remaining_quota", "not measured yet")
                },
            ),
            (
                "Used (%)",
                if quota_set {
                    Self::admin_number(&value, "usage_percentage", "not measured yet")
                } else {
                    "not applicable (no quota set)".to_string()
                },
            ),
        ];
        let mut text =
            Self::admin_json_answer("Bucket quota statistics retrieved!", fields, &value);
        if !measured {
            // The usage scanner of the server measures buckets in the
            // background; until it has, the API answers null.
            text.push_str(
                "\nℹ️ **Note:** The server measures bucket usage in the background. The usage \
                 figures fill in shortly after the first writes - ask again in a minute.",
            );
        }
        text
    }

    #[tool(
        description = "Admin: dry-run check whether a hypothetical operation (PUT, POST, COPY, DELETE) of operation_size bytes would be allowed under a bucket's quota. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_quota_check(
        &self,
        Parameters(req): Parameters<AdminQuotaCheckRequest>,
    ) -> String {
        let operation_type = req.operation_type.trim().to_ascii_uppercase();
        if !matches!(
            operation_type.as_str(),
            "PUT"
                | "PUTOBJECT"
                | "POST"
                | "POSTOBJECT"
                | "COPY"
                | "COPYOBJECT"
                | "DELETE"
                | "DELETEOBJECT"
        ) {
            return format!(
                "❌ **Invalid quota check operation '{}'**\n\n\
                 Use one of: PUT, PUTOBJECT, POST, POSTOBJECT, COPY, COPYOBJECT, DELETE, or DELETEOBJECT.",
                req.operation_type
            );
        }
        let bucket = match Self::admin_bucket_segment(&req.bucket_name) {
            Ok(bucket) => bucket,
            Err(refusal) => return refusal,
        };
        let path = format!("/rustfs/admin/v3/quota-check/{bucket}");
        let body = serde_json::json!({
            "operation_type": operation_type,
            "operation_size": req.operation_size,
        });
        let value = match self.admin_post(&path, &body).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to check the quota of bucket '{}'", req.bucket_name),
                    e,
                );
            }
        };
        let fields = vec![
            ("Bucket", req.bucket_name.clone()),
            ("Operation", operation_type),
            ("Operation Size (bytes)", req.operation_size.to_string()),
            (
                "Allowed",
                value
                    .get("allowed")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Current Usage (bytes)",
                Self::admin_number(&value, "current_usage", "not measured yet"),
            ),
            (
                "Quota Limit (bytes)",
                Self::admin_number(&value, "quota_limit", "none (no quota set)"),
            ),
            (
                "Remaining (bytes)",
                Self::admin_number(&value, "remaining_quota", "unlimited"),
            ),
        ];
        Self::admin_json_answer("Bucket quota check completed!", fields, &value)
    }

    #[tool(
        description = "Admin: migrate all buckets whose quota predates the sharded durable reservation protocol (v2) without changing limits or types, returning a per-bucket report. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_quota_migration(&self) -> String {
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.post_empty("/rustfs/admin/v3/quota-migration").await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to run the quota protocol migration", e),
        };
        let fields = vec![
            (
                "Target Protocol",
                Self::admin_number(&value, "target_reservation_protocol", "?"),
            ),
            ("Migrated", Self::admin_number(&value, "migrated", "?")),
            (
                "Already Durable",
                Self::admin_number(&value, "already_durable", "?"),
            ),
            ("No Quota", Self::admin_number(&value, "no_quota", "?")),
            ("Skipped", Self::admin_number(&value, "skipped", "?")),
            ("Failed", Self::admin_number(&value, "failed", "?")),
        ];
        Self::admin_json_answer("Quota protocol migration completed!", fields, &value)
    }

    #[tool(
        description = "Admin: list the remote replication targets configured on the server (the ARNs bucket replication rules point at). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_list_remote_targets(&self) -> String {
        let value = match self.admin_get("/rustfs/admin/v3/list-remote-targets").await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to list the remote targets", e),
        };
        let mut lines = String::new();
        if let Some(targets) = value.as_array() {
            for target in targets {
                let arn = target.get("arn").and_then(|v| v.as_str()).unwrap_or("?");
                let endpoint = target
                    .get("endpoint")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?");
                let bucket = target
                    .get("targetBucket")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?");
                lines.push_str(&format!("• {arn} → {endpoint}/{bucket}\n"));
            }
        }
        let fields = vec![(
            "Remote Targets",
            value
                .as_array()
                .map(|a| a.len().to_string())
                .unwrap_or_else(|| "?".into()),
        )];
        let mut text = Self::admin_json_answer("Remote targets listed!", fields, &value);
        if !lines.is_empty() {
            text.push_str(&format!("\n**Targets:**\n{lines}"));
        }
        text
    }

    #[tool(
        description = "Admin: list the notification targets configured on the server (webhook, Kafka, AMQP, ...) that bucket notification rules deliver into. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_list_notification_targets(&self) -> String {
        let value = match self.admin_get("/rustfs/admin/v3/target/list").await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to list the notification targets", e),
        };
        let enabled = value
            .get("notify_enabled")
            .map(|v| v.to_string())
            .unwrap_or_else(|| "?".into());
        let mut lines = String::new();
        if let Some(endpoints) = value
            .get("notification_endpoints")
            .and_then(|v| v.as_array())
        {
            for endpoint in endpoints {
                let arn = endpoint.get("arn").and_then(|v| v.as_str()).unwrap_or("?");
                let kind = endpoint
                    .get("target_type")
                    .or_else(|| endpoint.get("type"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("?");
                lines.push_str(&format!("• {arn} ({kind})\n"));
            }
        }
        let fields = vec![("Notify Enabled", enabled)];
        let mut text = Self::admin_json_answer("Notification targets listed!", fields, &value);
        if !lines.is_empty() {
            text.push_str(&format!("\n**Endpoints:**\n{lines}"));
        }
        text
    }

    #[tool(
        description = "Admin: list the ARNs of the notification targets configured on the server, for use in put_bucket_notification rules. Needs --enable-admin and admin-grade credentials; the notify module must be enabled on the server (RUSTFS_NOTIFY_ENABLE=true)",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_list_notification_arns(&self) -> String {
        let value = match self.admin_get("/rustfs/admin/v3/target/arns").await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to list the notification ARNs", e),
        };
        let mut lines = String::new();
        if let Some(arns) = value.as_array() {
            for entry in arns {
                if let Some(arn) = entry.as_str() {
                    lines.push_str(&format!("• {arn}\n"));
                } else {
                    lines.push_str(&format!("• {}\n", entry));
                }
            }
        }
        let fields = vec![(
            "ARNs",
            value
                .as_array()
                .map(|a| a.len().to_string())
                .unwrap_or_else(|| "?".into()),
        )];
        let mut text = Self::admin_json_answer("Notification ARNs listed!", fields, &value);
        if !lines.is_empty() {
            text.push_str(&format!("\n**ARNs:**\n{lines}"));
        }
        text
    }

    #[tool(
        description = "Admin: list all bucket notification subscriptions delivering into a specific notification target (target_type and target_name). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_list_notification_subscriptions(
        &self,
        Parameters(req): Parameters<AdminTargetNameRequest>,
    ) -> String {
        let (target_type, target_name) =
            match Self::admin_target_segments(&req.target_type, &req.target_name) {
                Ok(segments) => segments,
                Err(refusal) => return refusal,
            };
        let path = format!("/rustfs/admin/v3/target/{target_type}/{target_name}/subscriptions");
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to list subscriptions for {} target '{}'",
                        req.target_type, req.target_name
                    ),
                    e,
                );
            }
        };
        let mut lines = String::new();
        if let Some(subs) = value.as_array() {
            for sub in subs {
                let bucket = sub.get("bucket").and_then(|v| v.as_str()).unwrap_or("?");
                let id = sub.get("id").and_then(|v| v.as_str()).unwrap_or("-");
                let events = sub
                    .get("events")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|e| e.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_else(|| "?".into());
                lines.push_str(&format!("• {bucket} (id {id}): {events}\n"));
            }
        }
        let fields = vec![
            ("Target", format!("{}:{}", req.target_type, req.target_name)),
            (
                "Subscriptions",
                value
                    .as_array()
                    .map(|a| a.len().to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
        ];
        let mut text =
            Self::admin_json_answer("Notification target subscriptions listed!", fields, &value);
        if !lines.is_empty() {
            text.push_str(&format!("\n**Subscriptions:**\n{lines}"));
        }
        text
    }

    #[tool(
        description = "Admin: list the remote storage tiers configured on the server that lifecycle transition rules move cold objects to (S3, MinIO, GCS, Azure, ...). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_list_tiers(&self) -> String {
        let value = match self.admin_get("/rustfs/admin/v3/tier").await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to list the storage tiers", e),
        };
        let mut lines = String::new();
        if let Some(tiers) = value.as_array() {
            for tier in tiers {
                let name = tier.get("name").and_then(|v| v.as_str()).unwrap_or("?");
                let kind = tier.get("type").and_then(|v| v.as_str()).unwrap_or("?");
                let bucket = tier.get("bucket").and_then(|v| v.as_str()).unwrap_or("?");
                lines.push_str(&format!("• {name} ({kind}) → {bucket}\n"));
            }
        }
        let fields = vec![(
            "Tiers",
            value
                .as_array()
                .map(|a| a.len().to_string())
                .unwrap_or_else(|| "?".into()),
        )];
        let mut text = Self::admin_json_answer("Storage tiers listed!", fields, &value);
        if !lines.is_empty() {
            text.push_str(&format!("\n**Tiers:**\n{lines}"));
        }
        text
    }

    #[tool(
        description = "Admin: read the cluster health snapshot (runtime readiness, topology, membership, peer health, RPC planes, workload admission, usage freshness, pool meta write gate). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_get_cluster_snapshot(&self) -> String {
        let value = match self.admin_get("/rustfs/admin/v4/cluster/snapshot").await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to read the cluster snapshot", e),
        };
        let state = |pointer: &str| -> String {
            value
                .pointer(pointer)
                .map(|v| v.to_string())
                .unwrap_or_else(|| "?".into())
        };
        let fields = vec![
            (
                "Actionable Pressure",
                state("/snapshot/actionable_pressure"),
            ),
            ("Runtime", state("/snapshot/summary/runtime/state")),
            ("Topology", state("/snapshot/summary/topology/state")),
            ("Storage", state("/snapshot/components/storage/condition")),
            (
                "Peer Health",
                state("/snapshot/components/peer_health/condition"),
            ),
            (
                "Usage Freshness",
                state("/snapshot/components/usage/condition"),
            ),
            (
                "Pool Meta Write Gate",
                state("/snapshot/pool_meta_write_gate/state"),
            ),
        ];
        Self::admin_json_answer("Cluster snapshot retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: submit a batch job definition (MinIO-compatible POST /v3/start-job). RustFS currently ships no batch-job execution backend: a well-formed definition is answered with a deliberate not-implemented error, an unknown job type with invalid-request. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = false)
    )]
    pub async fn admin_start_batch_job(
        &self,
        Parameters(req): Parameters<AdminStartBatchJobRequest>,
    ) -> String {
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        // The endpoint reads the raw body and looks for the top-level job
        // type, so the definition travels as its original text: wrapping it
        // in a JSON string would turn a multi-line YAML definition into one
        // escaped line the line-based parser cannot read.
        let value = match admin
            .post_text("/rustfs/admin/v3/start-job", &req.job_definition)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                let mut text = Self::admin_error("Failed to start the batch job", e);
                text.push_str(
                    "\nℹ️ **Note:** RustFS has no batch-job execution backend yet: the server \
                     deliberately refuses every definition (a recognized job type with \
                     not-implemented, anything else with invalid-request). Point log shipping \
                     or replication at the S3 API until a batch engine lands.\n",
                );
                return text;
            }
        };
        Self::admin_json_answer("Batch job started!", Vec::new(), &value)
    }

    #[tool(
        description = "Admin: list the batch jobs on the server (MinIO-compatible GET /v3/list-jobs). RustFS currently ships no batch-job execution backend, so the list is always empty. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_list_batch_jobs(
        &self,
        Parameters(req): Parameters<AdminListBatchJobsRequest>,
    ) -> String {
        let mut path = "/rustfs/admin/v3/list-jobs".to_string();
        if let Some(job_type) = &req.job_type {
            path.push_str(&format!("?jobType={}", urlencoding::encode(job_type)));
        }
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to list the batch jobs", e),
        };
        let count = value
            .get("jobs")
            .and_then(|v| v.as_array())
            .map(|a| a.len().to_string())
            .unwrap_or_else(|| "?".into());
        let fields = vec![("Jobs", count)];
        let mut text = Self::admin_json_answer("Batch jobs listed!", fields, &value);
        text.push_str(
            "\nℹ️ **Note:** RustFS has no batch-job execution backend yet, so no job can be \
             running: the list is empty by design.\n",
        );
        text
    }

    #[tool(
        description = "Admin: read the status of one batch job by id (MinIO-compatible GET /v3/status-job). RustFS currently ships no batch-job execution backend, so a well-formed id is answered with a no-such-job error. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_get_batch_job_status(
        &self,
        Parameters(req): Parameters<AdminBatchJobIdRequest>,
    ) -> String {
        let path = format!(
            "/rustfs/admin/v3/status-job?jobId={}",
            urlencoding::encode(&req.job_id)
        );
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to read the status of batch job '{}'", req.job_id),
                    e,
                );
            }
        };
        Self::admin_json_answer("Batch job status retrieved!", Vec::new(), &value)
    }

    #[tool(
        description = "Admin: read the definition of one batch job by id (MinIO-compatible GET /v3/describe-job). RustFS currently ships no batch-job execution backend, so a well-formed id is answered with a no-such-job error. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_get_batch_job_definition(
        &self,
        Parameters(req): Parameters<AdminBatchJobIdRequest>,
    ) -> String {
        let path = format!(
            "/rustfs/admin/v3/describe-job?jobId={}",
            urlencoding::encode(&req.job_id)
        );
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to describe batch job '{}'", req.job_id),
                    e,
                );
            }
        };
        Self::admin_json_answer("Batch job definition retrieved!", Vec::new(), &value)
    }

    #[tool(
        description = "Admin: cancel one batch job by id (MinIO-compatible DELETE /v3/cancel-job). RustFS currently ships no batch-job execution backend, so a well-formed id is answered with a no-such-job error. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_cancel_batch_job(
        &self,
        Parameters(req): Parameters<AdminBatchJobIdRequest>,
    ) -> String {
        let path = format!(
            "/rustfs/admin/v3/cancel-job?jobId={}",
            urlencoding::encode(&req.job_id)
        );
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.delete_json(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to cancel batch job '{}'", req.job_id),
                    e,
                );
            }
        };
        let fields = vec![("Cancelled", format!("batch job {}", req.job_id))];
        Self::admin_json_answer("Batch job cancelled!", fields, &value)
    }

    #[tool(
        description = "Admin: show the module switches (whether the event notification and audit modules are enabled, where the setting comes from, and what is persisted). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_get_module_switches(&self) -> String {
        let value = match self.admin_get("/rustfs/admin/v3/module-switches").await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to read the module switches", e),
        };
        let boolean = |name: &str| -> String {
            value
                .get(name)
                .map(|v| v.to_string())
                .unwrap_or_else(|| "?".into())
        };
        let fields = vec![
            ("Notify Enabled", boolean("notify_enabled")),
            ("Audit Enabled", boolean("audit_enabled")),
            ("Persisted Notify", boolean("persisted_notify_enabled")),
            ("Persisted Audit", boolean("persisted_audit_enabled")),
            ("Notify Source", boolean("notify_source")),
            ("Audit Source", boolean("audit_source")),
        ];
        Self::admin_json_answer("Module switches retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: enable or disable the event notification and audit modules cluster-wide (persists the switches and reloads the runtimes). A setting overridden by an environment variable is refused. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_set_module_switches(
        &self,
        Parameters(req): Parameters<AdminSetModuleSwitchesRequest>,
    ) -> String {
        let body = serde_json::json!({
            "notify_enabled": req.notify_enabled,
            "audit_enabled": req.audit_enabled,
        });
        let value = match self
            .admin_put("/rustfs/admin/v3/module-switches", &body)
            .await
        {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to set the module switches", e),
        };
        let boolean = |name: &str| -> String {
            value
                .get(name)
                .map(|v| v.to_string())
                .unwrap_or_else(|| "?".into())
        };
        let fields = vec![
            ("Notify Enabled", boolean("notify_enabled")),
            ("Audit Enabled", boolean("audit_enabled")),
            ("Persisted Notify", boolean("persisted_notify_enabled")),
            ("Persisted Audit", boolean("persisted_audit_enabled")),
        ];
        Self::admin_json_answer("Module switches set!", fields, &value)
    }

    #[tool(
        description = "Admin: read the extension catalog (built-in extension schemas, the ops diagnostics and profiler runtime contracts, the cluster snapshot discovery, and the external plugin flow gate). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_get_extensions_catalog(&self) -> String {
        let value = match self.admin_get("/rustfs/admin/v4/extensions/catalog").await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to read the extension catalog", e),
        };
        let fields = vec![
            (
                "Extensions",
                value
                    .get("extensions")
                    .and_then(|v| v.as_array())
                    .map(|a| a.len().to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "External Plugin Flow Enabled",
                value
                    .pointer("/external_plugin_flow/enabled")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
        ];
        Self::admin_json_answer("Extension catalog retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: list extension instances (configured and running target plugin extensions) with status, operational state, diagnostics, and optional filtering/pagination. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_list_extension_instances(
        &self,
        Parameters(req): Parameters<AdminListPluginInstancesRequest>,
    ) -> String {
        let mut query = Vec::new();
        if let Some(domain) = &req.domain {
            query.push(format!("domain={}", urlencoding::encode(domain)));
        }
        if let Some(service) = &req.service {
            query.push(format!("service={}", urlencoding::encode(service)));
        }
        if let Some(status) = &req.status {
            query.push(format!("status={}", urlencoding::encode(status)));
        }
        if let Some(source) = &req.source {
            query.push(format!("source={}", urlencoding::encode(source)));
        }
        if let Some(code) = &req.diagnostic_code {
            query.push(format!("diagnostic_code={}", urlencoding::encode(code)));
        }
        if let Some(enabled) = req.enabled {
            query.push(format!("enabled={enabled}"));
        }
        if let Some(q) = &req.q {
            query.push(format!("q={}", urlencoding::encode(q)));
        }
        if let Some(limit) = req.limit {
            query.push(format!("limit={limit}"));
        }
        if let Some(marker) = &req.marker {
            query.push(format!("marker={}", urlencoding::encode(marker)));
        }
        let path = if query.is_empty() {
            "/rustfs/admin/v4/extensions/instances".to_string()
        } else {
            format!("/rustfs/admin/v4/extensions/instances?{}", query.join("&"))
        };
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to list the extension instances", e),
        };
        let mut lines = String::new();
        if let Some(instances) = value.get("instances").and_then(|v| v.as_array()) {
            for instance in instances {
                let id = instance.get("id").and_then(|v| v.as_str()).unwrap_or("?");
                let ext = instance
                    .get("extension_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?");
                let status = instance
                    .get("status")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?");
                lines.push_str(&format!("• {id} ({ext}): {status}\n"));
            }
        }
        let fields = vec![
            (
                "Instances",
                value
                    .get("instances")
                    .and_then(|v| v.as_array())
                    .map(|a| a.len().to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Truncated",
                value
                    .get("truncated")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
        ];
        let mut text = Self::admin_json_answer("Extension instances listed!", fields, &value);
        if !lines.is_empty() {
            text.push_str(&format!("\n**Instances:**\n{lines}"));
        }
        if let Some(next) = value.get("next_marker").and_then(|v| v.as_str()) {
            text.push_str(&format!(
                "\nPass `marker: \"{next}\"` to list the next page.\n"
            ));
        }
        text
    }

    #[tool(
        description = "Admin: read the plugin catalog (the built-in target plugins with their packaging, runtime contracts, supported notify/audit domains, and secret field names). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_get_plugins_catalog(&self) -> String {
        let value = match self.admin_get("/rustfs/admin/v4/plugins/catalog").await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to read the plugin catalog", e),
        };
        let mut lines = String::new();
        if let Some(plugins) = value.get("plugins").and_then(|v| v.as_array()) {
            for plugin in plugins {
                let plugin_id = plugin
                    .get("plugin_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?");
                let target_type = plugin
                    .get("target_type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?");
                let provider = plugin
                    .get("provider")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?");
                let version = plugin
                    .get("version")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?");
                lines.push_str(&format!(
                    "• {plugin_id} ({target_type}, {provider} v{version})\n"
                ));
            }
        }
        let fields = vec![(
            "Plugins",
            value
                .get("plugins")
                .and_then(|v| v.as_array())
                .map(|a| a.len().to_string())
                .unwrap_or_else(|| "?".into()),
        )];
        let mut text = Self::admin_json_answer("Plugin catalog retrieved!", fields, &value);
        if !lines.is_empty() {
            text.push_str(&format!("\n**Plugins:**\n{lines}"));
        }
        text
    }

    #[tool(
        description = "Admin: list the plugin instances (the configured and running notification and audit targets) with status, health, configuration source, and diagnostics. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_list_plugin_instances(
        &self,
        Parameters(req): Parameters<AdminListPluginInstancesRequest>,
    ) -> String {
        let mut query = Vec::new();
        if let Some(domain) = &req.domain {
            query.push(format!("domain={}", urlencoding::encode(domain)));
        }
        if let Some(service) = &req.service {
            query.push(format!("service={}", urlencoding::encode(service)));
        }
        if let Some(status) = &req.status {
            query.push(format!("status={}", urlencoding::encode(status)));
        }
        if let Some(source) = &req.source {
            query.push(format!("source={}", urlencoding::encode(source)));
        }
        if let Some(code) = &req.diagnostic_code {
            query.push(format!("diagnostic_code={}", urlencoding::encode(code)));
        }
        if let Some(enabled) = req.enabled {
            query.push(format!("enabled={enabled}"));
        }
        if let Some(q) = &req.q {
            query.push(format!("q={}", urlencoding::encode(q)));
        }
        if let Some(limit) = req.limit {
            query.push(format!("limit={limit}"));
        }
        if let Some(marker) = &req.marker {
            query.push(format!("marker={}", urlencoding::encode(marker)));
        }
        let path = if query.is_empty() {
            "/rustfs/admin/v4/plugins/instances".to_string()
        } else {
            format!("/rustfs/admin/v4/plugins/instances?{}", query.join("&"))
        };
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to list the plugin instances", e),
        };
        let mut lines = String::new();
        if let Some(instances) = value.get("instances").and_then(|v| v.as_array()) {
            for instance in instances {
                let id = instance.get("id").and_then(|v| v.as_str()).unwrap_or("?");
                let status = instance
                    .get("status")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?");
                let enabled = instance.get("enabled").and_then(|v| v.as_bool());
                let source = instance
                    .get("source")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?");
                lines.push_str(&format!(
                    "• {id}: {status}, {} (source {source})\n",
                    match enabled {
                        Some(true) => "enabled",
                        Some(false) => "disabled",
                        None => "?",
                    }
                ));
            }
        }
        let fields = vec![
            (
                "Instances",
                value
                    .get("instances")
                    .and_then(|v| v.as_array())
                    .map(|a| a.len().to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Truncated",
                value
                    .get("truncated")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
        ];
        let mut text = Self::admin_json_answer("Plugin instances listed!", fields, &value);
        if !lines.is_empty() {
            text.push_str(&format!("\n**Instances:**\n{lines}"));
        }
        if let Some(next) = value.get("next_marker").and_then(|v| v.as_str()) {
            text.push_str(&format!(
                "\nPass `marker: \"{next}\"` to list the next page.\n"
            ));
        }
        text
    }

    fn admin_plugin_instance_path(instance_id: &str) -> Result<String, String> {
        // Split from the right like RustFS. Built-in plugin IDs contain a
        // colon themselves, and the router passes the raw segment to the parser.
        let mut parts = instance_id.rsplitn(3, ':');
        let safe_component = |part: &str| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"-._~".contains(&byte))
        };
        if let (Some(name), Some(domain), Some(plugin)) = (parts.next(), parts.next(), parts.next())
            && safe_component(name)
            && (domain.eq_ignore_ascii_case("notify") || domain.eq_ignore_ascii_case("audit"))
            && plugin.split(':').all(safe_component)
        {
            return Ok(format!("/rustfs/admin/v4/plugins/instances/{instance_id}"));
        }
        Err("❌ **Invalid plugin instance ID**. Use plugin-id:domain:name with a notify or audit domain and a single URL-safe path segment."
            .to_string())
    }

    #[tool(
        description = "Admin: create or replace the configuration of one plugin instance (a notification or audit target), e.g. set the endpoint and enable a webhook. The response redacts secret fields; sending the ***redacted*** placeholder back keeps the stored secret. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_add_plugin_instance(
        &self,
        Parameters(req): Parameters<AdminAddPluginInstanceRequest>,
    ) -> String {
        let body = serde_json::json!({
            "key_values": req.key_values.iter().map(|kv| {
                serde_json::json!({ "key": kv.key, "value": kv.value })
            }).collect::<Vec<_>>(),
        });
        let path = match Self::admin_plugin_instance_path(&req.instance_id) {
            Ok(path) => path,
            Err(refusal) => return refusal,
        };
        let value = match self.admin_put(&path, &body).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to write the configuration of plugin instance '{}'",
                        req.instance_id
                    ),
                    e,
                );
            }
        };
        let fields = vec![
            ("Instance", req.instance_id.clone()),
            ("Keys Set", req.key_values.len().to_string()),
        ];
        Self::admin_json_answer("Plugin instance configured!", fields, &value)
    }

    #[tool(
        description = "Admin: remove the configuration of one plugin instance, so the notification or audit target stops and disappears from the persisted config (environment-managed instances cannot be removed). Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_remove_plugin_instance(
        &self,
        Parameters(req): Parameters<AdminPluginInstanceIdRequest>,
    ) -> String {
        let path = match Self::admin_plugin_instance_path(&req.instance_id) {
            Ok(path) => path,
            Err(refusal) => return refusal,
        };
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.delete_json(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to remove plugin instance '{}'", req.instance_id),
                    e,
                );
            }
        };
        let fields = vec![("Removed", req.instance_id.clone())];
        Self::admin_json_answer("Plugin instance removed!", fields, &value)
    }

    #[tool(
        description = "Admin: scan stored object keys for names the S3 gateway would refuse after a migration (encoded separators, control characters, traversal segments, ...) and list them per bucket so they can be copied to safe keys first. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_get_gateway_key_inventory(
        &self,
        Parameters(req): Parameters<AdminGatewayKeyInventoryRequest>,
    ) -> String {
        if let Some(reason) = self
            .guard
            .unscoped_bucket_refusal("admin_get_gateway_key_inventory", req.bucket_name.is_some())
        {
            return format!("❌ {reason}");
        }
        let mut query = Vec::new();
        if let Some(bucket) = &req.bucket_name {
            let bucket = match Self::admin_bucket_segment(bucket) {
                Ok(bucket) => bucket,
                Err(refusal) => return refusal,
            };
            query.push(format!("bucket={bucket}"));
        }
        if let Some(max_findings) = req.max_findings {
            query.push(format!("max-findings={max_findings}"));
        }
        let path = if query.is_empty() {
            "/rustfs/admin/v3/gateway-key-inventory".to_string()
        } else {
            format!("/rustfs/admin/v3/gateway-key-inventory?{}", query.join("&"))
        };
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to read the gateway key inventory", e),
        };
        let mut lines = String::new();
        if let Some(findings) = value.get("findings").and_then(|v| v.as_array()) {
            for finding in findings {
                let bucket = finding
                    .get("bucket")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?");
                let key = finding.get("key").and_then(|v| v.as_str()).unwrap_or("?");
                let rule = finding.get("rule").and_then(|v| v.as_str()).unwrap_or("?");
                lines.push_str(&format!("• {bucket}/{key} ({rule})\n"));
            }
        }
        let number = |name: &str| -> String {
            value
                .get(name)
                .map(|v| v.to_string())
                .unwrap_or_else(|| "?".into())
        };
        let fields = vec![
            ("Buckets Scanned", number("buckets_scanned")),
            ("Keys Scanned", number("keys_scanned")),
            ("Refused Keys", number("refused_keys")),
            ("Findings Truncated", number("findings_truncated")),
        ];
        let mut text = Self::admin_json_answer("Gateway key inventory retrieved!", fields, &value);
        if !lines.is_empty() {
            text.push_str(&format!("\n**Findings:**\n{lines}"));
        }
        text
    }

    #[tool(
        description = "Admin: fetch the encrypted drive-metadata inspect archive for one object (a RFSINSP1 stream, RSA-OAEP + AES-256-GCM framed, sanitized: no raw object data, no raw xl.meta, no endpoints) and save it to a local file. Decrypt it with the private key of the given public key. Writes the local file, so --read-only servers do not serve it. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_inspect_archive(
        &self,
        Parameters(req): Parameters<AdminInspectArchiveRequest>,
    ) -> String {
        if let Err(refusal) = Self::admin_bucket_segment(&req.bucket_name) {
            return refusal;
        }
        let key = &req.object_key;
        if key.is_empty()
            || key.len() > 1024
            || key.starts_with('/')
            || key.contains("//")
            || key.contains('\0')
            || key
                .split(['/', '\\'])
                .any(|part| matches!(part.trim(), "." | ".."))
        {
            return "❌ **Invalid inspect archive object key**. Supply a non-empty object key of up to 1024 bytes without a leading slash, empty path components, NUL, or traversal segments."
                .to_string();
        }
        let body = serde_json::json!({
            "bucket": req.bucket_name,
            "object": req.object_key,
            "public_key_pem": req.public_key_pem,
        });
        let (destination, size) = match self
            .save_admin_archive(
                "/rustfs/admin/v4/inspect/archive",
                &req.file_path,
                Some(&body),
            )
            .await
        {
            Ok(saved) => saved,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to save the inspect archive of {}/{} to '{}'",
                        req.bucket_name, req.object_key, req.file_path
                    ),
                    e,
                );
            }
        };
        let fields = vec![
            (
                "Target",
                format!("s3://{}/{}", req.bucket_name, req.object_key),
            ),
            ("Saved To", destination),
            ("Archive (bytes)", size.to_string()),
            (
                "Format",
                "RFSINSP1 (RSA-OAEP-SHA256 + AES-256-GCM, tar of sanitized drive metadata)"
                    .to_string(),
            ),
        ];
        let mut text =
            Self::admin_json_answer("Inspect archive saved!", fields, &serde_json::Value::Null);
        text.push_str(
            "\nℹ️ **Note:** The archive is encrypted to the given public key: decrypt it with \
             the matching private key, then untar it. It carries per-drive summaries of the \
             object's metadata only - never object contents, raw xl.meta, drive paths, \
             endpoints, or encryption keys.\n",
        );
        text
    }

    #[tool(
        description = "Admin: read the host and storage telemetry of the server node (CPU, memory, process, OS, and per-drive throughput and latency). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_get_health_info(&self) -> String {
        let value = match self.admin_get("/rustfs/admin/v3/healthinfo").await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to read the health info", e),
        };
        let text_at = |pointer: &str| -> String {
            value
                .pointer(pointer)
                .map(|v| v.to_string())
                .unwrap_or_else(|| "?".into())
        };
        let fields = vec![
            ("Version", text_at("/version")),
            ("Hostname", text_at("/os/hostname")),
            (
                "OS",
                format!("{} ({})", text_at("/os/os"), text_at("/os/arch")),
            ),
            ("CPU Usage (%)", text_at("/cpu/usage_percent")),
            (
                "Memory (bytes)",
                format!(
                    "{} used of {}",
                    text_at("/memory/used_bytes"),
                    text_at("/memory/total_bytes")
                ),
            ),
            ("Process Memory (bytes)", text_at("/process/memory_bytes")),
            (
                "Drives",
                value
                    .get("drives")
                    .and_then(|v| v.as_array())
                    .map(|a| a.len().to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
        ];
        Self::admin_json_answer("Health info retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: read the on-board diagnostics (OBD) host and storage telemetry via the legacy /v3/obdinfo alias (CPU, memory, OS, process, and per-drive metrics). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_obd_info(&self) -> String {
        let value = match self.admin_get("/rustfs/admin/v3/obdinfo").await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to read the OBD info", e),
        };
        let text_at = |pointer: &str| -> String {
            value
                .pointer(pointer)
                .map(|v| v.to_string())
                .unwrap_or_else(|| "?".into())
        };
        let fields = vec![
            ("Version", text_at("/version")),
            ("Hostname", text_at("/os/hostname")),
            (
                "OS",
                format!("{} ({})", text_at("/os/os"), text_at("/os/arch")),
            ),
            ("CPU Usage (%)", text_at("/cpu/usage_percent")),
            (
                "Memory (bytes)",
                format!(
                    "{} used of {}",
                    text_at("/memory/used_bytes"),
                    text_at("/memory/total_bytes")
                ),
            ),
            (
                "Drives",
                value
                    .get("drives")
                    .and_then(|v| v.as_array())
                    .map(|a| a.len().to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
        ];
        Self::admin_json_answer("OBD info retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: check the server's current version against the latest known release snapshot (current_version, latest_version, update_available). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_version_check(&self) -> String {
        let value = match self.admin_get("/rustfs/admin/v3/version-check").await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to check the server version", e),
        };
        let text_at = |name: &str| -> String {
            value
                .get(name)
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .or_else(|| value.get(name).map(|v| v.to_string()))
                .unwrap_or_else(|| "?".into())
        };
        let fields = vec![
            ("Current Version", text_at("current_version")),
            ("Latest Version", text_at("latest_version")),
            ("Update Available", text_at("update_available")),
        ];
        Self::admin_json_answer("Version check retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: enumerate the longest-held namespace locks on the server (resource, type, owner, holder count, elapsed time, and remaining TTL). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_top_locks(
        &self,
        Parameters(req): Parameters<AdminTopLocksRequest>,
    ) -> String {
        if let Some(count) = req.count
            && !(1..=10_000).contains(&count)
        {
            return format!(
                "❌ **Invalid lock count {count}**\n\n\
                 `count` must be between 1 and 10000."
            );
        }
        let path = match req.count {
            Some(count) => format!("/rustfs/admin/v3/top/locks?count={count}"),
            None => "/rustfs/admin/v3/top/locks".to_string(),
        };
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to list the top locks", e),
        };
        let mut lines = String::new();
        if let Some(locks) = value.get("locks").and_then(|v| v.as_array()) {
            for lock in locks {
                let resource = lock.get("resource").and_then(|v| v.as_str()).unwrap_or("?");
                let lock_type = lock.get("type").and_then(|v| v.as_str()).unwrap_or("?");
                let owner = lock.get("owner").and_then(|v| v.as_str()).unwrap_or("?");
                let elapsed = lock
                    .get("elapsed_secs")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into());
                lines.push_str(&format!(
                    "• {resource} ({lock_type}, owner {owner}, held {elapsed}s)\n"
                ));
            }
        }
        let fields = vec![
            ("Total Locks", Self::admin_number(&value, "total", "?")),
            (
                "Returned",
                value
                    .get("locks")
                    .and_then(|v| v.as_array())
                    .map(|a| a.len().to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Truncated",
                value
                    .get("truncated")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
        ];
        let mut text = Self::admin_json_answer("Top locks retrieved!", fields, &value);
        if !lines.is_empty() {
            text.push_str(&format!("\n**Locks:**\n{lines}"));
        }
        text
    }

    #[tool(
        description = "Admin: force-release held namespace locks on one or more resources (each 'bucket/object' or bucket name). Use only to clear wedged locks identified via admin_top_locks. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_force_unlock(
        &self,
        Parameters(req): Parameters<AdminForceUnlockRequest>,
    ) -> String {
        let mut resources = Vec::with_capacity(req.resources.len());
        for raw in &req.resources {
            let trimmed = raw.trim().trim_start_matches('/');
            if trimmed.is_empty() {
                return "❌ **Invalid lock resource**\n\n\
                        Every entry in `resources` must be a non-empty 'bucket/object' path or bucket name."
                    .to_string();
            }
            resources.push(trimmed.to_string());
        }
        if resources.is_empty() {
            return "❌ **No lock resources specified**\n\n\
                    Provide at least one 'bucket/object' or bucket name in `resources`."
                .to_string();
        }
        let body = serde_json::json!({ "resources": resources });
        let value = match self
            .admin_post("/rustfs/admin/v3/force-unlock", &body)
            .await
        {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to force-unlock the resources", e),
        };
        let fields = vec![
            ("Requested Resources", resources.len().to_string()),
            (
                "Total Released Owners",
                Self::admin_number(&value, "total_released", "?"),
            ),
        ];
        Self::admin_json_answer("Force-unlock completed!", fields, &value)
    }

    #[tool(
        description = "Admin: run a server speedtest (optional mode: object, drive, net, or site; omitting mode runs /v3/speedtest). Drive reports live per-drive throughput and net probes inter-node peers. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = false, idempotent_hint = true)
    )]
    pub async fn admin_speedtest(
        &self,
        Parameters(req): Parameters<AdminSpeedtestRequest>,
    ) -> String {
        let path = match req.mode.as_deref().map(str::trim).filter(|m| !m.is_empty()) {
            None => "/rustfs/admin/v3/speedtest".to_string(),
            Some(mode) => {
                let normalized = mode.to_ascii_lowercase();
                if !matches!(normalized.as_str(), "object" | "drive" | "net" | "site") {
                    return format!(
                        "❌ **Invalid speedtest mode '{mode}'**\n\n\
                         Supported modes are: object, drive, net, or site (or omit mode for the default endpoint)."
                    );
                }
                format!("/rustfs/admin/v3/speedtest/{normalized}")
            }
        };
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.post_empty(&path).await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to run the speedtest", e),
        };
        let fields = vec![
            (
                "Kind",
                value
                    .get("kind")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Measured",
                value
                    .get("measured")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Read Throughput (B/s)",
                Self::admin_number(&value, "aggregate_read_throughput_bytes_per_sec", "-"),
            ),
            (
                "Write Throughput (B/s)",
                Self::admin_number(&value, "aggregate_write_throughput_bytes_per_sec", "-"),
            ),
        ];
        Self::admin_json_answer("Speedtest completed!", fields, &value)
    }

    #[tool(
        description = "Admin: read the object data cache statistics (mode, entries against the cap, lookups, hits, fills, invalidations, memory pressure events). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_get_object_data_cache(&self) -> String {
        let value = match self
            .admin_get("/rustfs/admin/v3/object-data-cache/stats")
            .await
        {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to read the object data cache stats", e),
        };
        let number = |name: &str| -> String {
            value
                .get(name)
                .map(|v| v.to_string())
                .unwrap_or_else(|| "?".into())
        };
        let fields = vec![
            ("Mode", number("mode")),
            ("Disabled", number("disabled")),
            (
                "Entries",
                format!("{} of {}", number("entries"), number("max_entries")),
            ),
            ("Lookups", number("lookups")),
            ("Hits", number("hits")),
            ("Fills", number("fills")),
            ("Invalidations", number("invalidations")),
            ("Memory Pressure Events", number("memory_pressure_events")),
        ];
        Self::admin_json_answer("Object data cache stats retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: flush the object data cache - everything by default, one bucket with bucket_name, or one object with bucket_name plus object; the remediation for a poisoned cache entry. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_flush_object_data_cache(
        &self,
        Parameters(req): Parameters<AdminFlushObjectDataCacheRequest>,
    ) -> String {
        if req.object.is_some() && req.bucket_name.is_none() {
            return "❌ **Object flush needs a bucket**\n\n\
                    Flushing one object requires `bucket_name` next to `object`; flush a whole \
                    bucket with `bucket_name` alone, or everything with no arguments."
                .to_string();
        }
        if let Some(reason) = self
            .guard
            .unscoped_bucket_refusal("admin_flush_object_data_cache", req.bucket_name.is_some())
        {
            return format!("❌ {reason}");
        }
        let mut query = Vec::new();
        if let Some(bucket) = &req.bucket_name {
            let bucket = match Self::admin_bucket_segment(bucket) {
                Ok(bucket) => bucket,
                Err(refusal) => return refusal,
            };
            query.push(format!("bucket={bucket}"));
        }
        if let Some(object) = &req.object {
            if object.is_empty() {
                return "❌ **Object key cannot be empty**. Omit object to flush a bucket."
                    .to_string();
            }
            query.push(format!("object={}", urlencoding::encode(object)));
        }
        let path = if query.is_empty() {
            "/rustfs/admin/v3/object-data-cache/flush".to_string()
        } else {
            format!(
                "/rustfs/admin/v3/object-data-cache/flush?{}",
                query.join("&")
            )
        };
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.post_empty(&path).await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to flush the object data cache", e),
        };
        let text_at = |name: &str| -> String {
            value
                .get(name)
                .map(|v| v.to_string())
                .unwrap_or_else(|| "?".into())
        };
        let fields = vec![
            ("Scope", text_at("scope")),
            ("Outcome", text_at("outcome")),
            ("Removed Keys", text_at("removed_keys")),
        ];
        Self::admin_json_answer("Object data cache flushed!", fields, &value)
    }

    #[tool(
        description = "Admin: read the TLS runtime debug status of the server node (certificate source path, reload settings, root CA and mTLS identity presence, and per-consumer views). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_get_tls_debug(&self) -> String {
        let value = match self.admin_get("/rustfs/admin/debug/tls/status").await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to read the TLS debug status", e),
        };
        let number = |pointer: &str| -> String {
            value
                .pointer(pointer)
                .map(|v| v.to_string())
                .unwrap_or_else(|| "?".into())
        };
        let fields = vec![
            ("Source Path", number("/foundation/runtime/source_path")),
            ("Generation", number("/foundation/runtime/generation")),
            (
                "Reload Enabled",
                number("/foundation/runtime/reload_enabled"),
            ),
            ("Has Root CA", number("/foundation/outbound/has_roots")),
            (
                "Has mTLS Identity",
                number("/foundation/outbound/has_mtls_identity"),
            ),
            (
                "Consumers",
                value
                    .get("consumers")
                    .and_then(|v| v.as_array())
                    .map(|a| a.len().to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
        ];
        Self::admin_json_answer("TLS debug status retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: read the published TLS certificate state of the server (target revision, certificate fingerprint, expiry, last issuance). The listener must run native TLS. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_list_tls_certificates(&self) -> String {
        let value = match self
            .admin_get("/rustfs/admin/v3/tls/certificate-state")
            .await
        {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to read the TLS certificate state", e),
        };
        let text_at = |name: &str| -> String {
            value
                .get(name)
                .map(|v| v.to_string())
                .unwrap_or_else(|| "?".into())
        };
        let fields = vec![
            ("Target Revision", text_at("target_revision")),
            (
                "Certificate Fingerprint",
                text_at("certificate_fingerprint"),
            ),
            ("Not After (unix)", text_at("not_after_unix")),
            ("Last Issuance", text_at("last_issuance_id")),
            (
                "Observed Fingerprint Matches",
                match (
                    value.get("certificate_fingerprint"),
                    value.get("observed_certificate_fingerprint"),
                ) {
                    (Some(expected), Some(observed)) => (expected == observed).to_string(),
                    _ => "?".into(),
                },
            ),
        ];
        Self::admin_json_answer("TLS certificate state retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: publish a new server TLS certificate and private key using optimistic concurrency (expected_target_revision from admin_list_tls_certificates and a fresh issuance_id UUID). The listener must run native TLS; the private key is sent once and never echoed back. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_publish_tls_certificate(
        &self,
        Parameters(req): Parameters<AdminPublishTlsCertificateRequest>,
    ) -> String {
        let expected_target_revision = req.expected_target_revision.trim();
        if expected_target_revision.is_empty() {
            return "❌ **Missing expected_target_revision**\n\n\
                    Read the current `target_revision` with admin_list_tls_certificates and pass it as `expected_target_revision`."
                .to_string();
        }
        let issuance_id = req.issuance_id.trim();
        if !crate::admin_client::is_uuid_string(issuance_id) {
            return format!(
                "❌ **Invalid issuance_id '{issuance_id}'**\n\n\
                 `issuance_id` must be a non-nil UUID (8-4-4-4-12 hex digits)."
            );
        }
        if req.certificate_pem.trim().is_empty() {
            return "❌ **Empty certificate_pem**\n\nProvide a PEM-encoded certificate."
                .to_string();
        }
        if req.private_key_pem.trim().is_empty() {
            return "❌ **Empty private_key_pem**\n\nProvide a PEM-encoded private key."
                .to_string();
        }
        let schema_version = req
            .schema_version
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("rustfs.tls-publish/v1alpha1");
        let resource_id = req
            .resource_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("server-default");
        let body = serde_json::json!({
            "schema_version": schema_version,
            "resource_id": resource_id,
            "expected_target_revision": expected_target_revision,
            "issuance_id": issuance_id,
            "certificate_pem": req.certificate_pem,
            "private_key_pem": req.private_key_pem,
        });
        let value = match self
            .admin_post("/rustfs/admin/v3/tls/certificate", &body)
            .await
        {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to publish the TLS certificate", e),
        };
        let text_at = |name: &str| -> String {
            value
                .get(name)
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .or_else(|| value.get(name).map(|v| v.to_string()))
                .unwrap_or_else(|| "?".into())
        };
        let fields = vec![
            ("Resource", resource_id.to_string()),
            ("Issuance ID", issuance_id.to_string()),
            ("Target Revision", text_at("target_revision")),
            (
                "Certificate Fingerprint",
                text_at("certificate_fingerprint"),
            ),
            ("Not After (unix)", text_at("not_after_unix")),
        ];
        let mut text = Self::admin_json_answer("TLS certificate published!", fields, &value);
        text.push_str(
            "\nℹ️ **Note:** The private key was sent to the server once and is not echoed back.",
        );
        text
    }

    /// The heal route for a target: `/v3/heal/{bucket}[/{prefix}]` for a
    /// bucket scope, the root `/v3/heal/` for a cluster scope, or the
    /// refusal when the bucket name is not one the storage accepts.
    fn admin_heal_route(bucket: Option<&str>, prefix: Option<&str>) -> Result<String, String> {
        let bucket = bucket.filter(|name| !name.is_empty());
        let Some(bucket) = bucket else {
            // A prefix without a bucket has no scope: the root route heals
            // the whole cluster, so a supplied prefix cannot be honored and
            // silently ignoring it would widen the repair.
            if prefix.is_some() {
                return Err("❌ **Invalid heal scope**\n\n\
                     A `prefix` needs a `bucket_name` to scope it to - a prefix without \
                     a bucket would start a cluster-wide heal instead of the named \
                     subtree. Name the bucket, or drop the prefix."
                    .to_string());
            }
            return Ok("/rustfs/admin/v3/heal/".to_string());
        };
        let bucket = Self::admin_bucket_segment(bucket)?;
        let mut route = format!("/rustfs/admin/v3/heal/{bucket}");
        if let Some(prefix) = prefix.filter(|prefix| !prefix.is_empty()) {
            // The wildcard route hands the rest of the path to the backend,
            // which decodes it once: encoding keeps a slashy prefix one
            // segment and lets `?` or `#` travel inside it.
            route.push('/');
            route.push_str(&urlencoding::encode(prefix));
        }
        Ok(route)
    }

    /// The heal start request the backend parses into its heal options:
    /// the scope check mirrors the backend's (a root heal needs
    /// `recursive`, or a pool/set pair naming one erasure set), and the
    /// scan mode is the integer the backend's wire format spells.
    fn admin_heal_start_body(req: &AdminHealRequest) -> Result<serde_json::Value, String> {
        let root = req.bucket_name.as_deref().unwrap_or_default().is_empty();
        if root {
            match (req.pool, req.set) {
                (Some(_), Some(_)) | (None, None) => {}
                _ => {
                    return Err("❌ **Invalid heal scope**\n\n\
                         A cluster heal on one erasure set needs both `pool` and `set`; \
                         a heal of everything needs `recursive: true` (or a bucket scope)."
                        .to_string());
                }
            }
            if req.pool.is_none() && !req.recursive {
                return Err("❌ **Invalid heal scope**\n\n\
                     A cluster-wide heal without a bucket needs `recursive: true` \
                     (or a `pool` and `set` pair naming one erasure set). Healing every \
                     object in the cluster is a heavy operation: scope it to a bucket \
                     when you can."
                    .to_string());
            }
        }
        let scan_mode = match req.scan_mode {
            Some(AdminHealScanMode::Deep) => 2,
            _ => 1,
        };
        Ok(serde_json::json!({
            "recursive": req.recursive,
            "dryRun": req.dry_run,
            "remove": req.remove,
            "recreate": req.recreate,
            "scanMode": scan_mode,
            "updateParity": req.update_parity,
            "pool": req.pool,
            "set": req.set,
        }))
    }

    #[tool(
        description = "Admin: start a heal scan that repairs damaged or missing object shards (erasure repairs, bit rot). Defaults to a dry run that reports without writing; set dry_run=false to apply repairs. Cluster-wide scans are heavy: scope them to a bucket or prefix when you can. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true)
    )]
    pub async fn admin_heal(&self, Parameters(req): Parameters<AdminHealRequest>) -> String {
        let route = match Self::admin_heal_route(req.bucket_name.as_deref(), req.prefix.as_deref())
        {
            Ok(route) => route,
            Err(refusal) => return refusal,
        };
        // A cluster-scope heal repairs data outside any bucket the
        // allowlist names: the guard only sees bucket arguments, and an
        // omitted bucket here means everything. Refuse the scope instead
        // of healing past the configured list.
        let cluster_scoped = req.bucket_name.as_deref().unwrap_or_default().is_empty();
        if cluster_scoped && !self.config().normalized_allowed_buckets().is_empty() {
            return "❌ **Cluster-scope heal is disabled on this server**\n\n\
                 This server runs with `--allowed-buckets`, and a heal without a bucket \
                 would repair data outside that list. Scope the heal to a bucket the \
                 allowlist names."
                .to_string();
        }
        let body = match Self::admin_heal_start_body(&req) {
            Ok(body) => body,
            Err(refusal) => return refusal,
        };
        let mut path = route;
        if req.force_start {
            path.push_str("?forceStart=true");
        }
        let value = match self.admin_post(&path, &body).await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to start the heal scan", e),
        };
        let target = match req.bucket_name.as_deref() {
            Some(bucket) if !bucket.is_empty() => {
                let mut target = bucket.to_string();
                if let Some(prefix) = req.prefix.as_deref().filter(|p| !p.is_empty()) {
                    target.push('/');
                    target.push_str(prefix);
                }
                target
            }
            _ => "cluster".to_string(),
        };
        let fields = vec![
            ("Target", target),
            (
                "Dry run",
                if req.dry_run {
                    "yes (nothing written; set dry_run=false to apply repairs)".to_string()
                } else {
                    "no (repairs are applied)".to_string()
                },
            ),
            (
                "Scan mode",
                match req.scan_mode {
                    Some(AdminHealScanMode::Deep) => "deep",
                    _ => "normal",
                }
                .to_string(),
            ),
            (
                "Task token",
                value
                    .get("clientToken")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Started at",
                value
                    .get("startTime")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
        ];
        let mut text = Self::admin_json_answer("Heal scan started!", fields, &value);
        text.push_str(
            "\nℹ️ **Note:** This answer is the backend's admission receipt for the heal \
             task, not its report: the inspection and repairs run in the background, \
             and `dry_run: true` records the task as a dry run rather than applying \
             repairs. Poll admin_background_heal_status for progress.",
        );
        if req.dry_run {
            text.push_str(
                " Run the tool again with `dry_run: false` to let the applied task \
                 repair what it finds.",
            );
        }
        text
    }

    #[tool(
        description = "Admin: show the cluster's background heal state (runtime state, queue length, active tasks, healed items, how many nodes answered). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_background_heal_status(&self) -> String {
        // The status read is served by POST on the wire (a compatibility
        // quirk of the route); the handler reads no body.
        let value = match self
            .admin_post(
                "/rustfs/admin/v3/background-heal/status",
                &serde_json::json!({}),
            )
            .await
        {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to read the background heal status", e),
        };
        let coverage = |name: &str| {
            value
                .pointer(&format!("/coverage/{name}"))
                .map(|v| v.to_string())
                .unwrap_or_else(|| "?".into())
        };
        let fields = vec![
            (
                "State",
                value
                    .get("state")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Queue length",
                Self::admin_number(&value, "healQueueLength", "0"),
            ),
            (
                "Active tasks",
                Self::admin_number(&value, "healActiveTasks", "0"),
            ),
            (
                "Healed items",
                Self::admin_number(&value, "healed_items", "0"),
            ),
            (
                "Cluster status complete",
                value
                    .get("clusterStatusComplete")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Coverage",
                format!(
                    "{} of {} nodes answered ({} unknown)",
                    coverage("responded"),
                    coverage("expected"),
                    coverage("unknown")
                ),
            ),
        ];
        let mut text = Self::admin_json_answer("Background heal status read!", fields, &value);
        if value.get("clusterStatusComplete") == Some(&serde_json::Value::Bool(false)) {
            text.push_str(
                "\nℹ️ **Note:** Some nodes did not answer, so this is a partial view: a \
                 node that stays unreachable may still be healing.",
            );
        }
        text
    }

    #[tool(
        description = "Admin: observe the missing-reclaim (MRF) state across the cluster - pending responsibilities, failed recreation loops, scanner heal and read repair counters - node by node. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_heal_mrf(&self, Parameters(req): Parameters<AdminHealMrfRequest>) -> String {
        if let Some(limit) = req.limit
            && !(1..=32).contains(&limit)
        {
            return format!(
                "❌ **Invalid limit {}**\n\nThe cluster MRF summary pages at most 32 nodes per call.",
                limit
            );
        }
        let mut path = "/rustfs/admin/v4/heal/mrf/cluster".to_string();
        let mut query = Vec::new();
        if let Some(cursor) = req.cursor.as_deref().filter(|c| !c.is_empty()) {
            query.push(format!("cursor={}", urlencoding::encode(cursor)));
        }
        if let Some(limit) = req.limit {
            query.push(format!("limit={limit}"));
        }
        if !query.is_empty() {
            path.push('?');
            path.push_str(&query.join("&"));
        }
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to observe the cluster MRF state", e),
        };
        let fields = vec![
            (
                "Pending responsibilities",
                Self::admin_number(&value, "pending_count", "not reported"),
            ),
            (
                "Recreate failed loops",
                Self::admin_number(&value, "recreate_failed_loops", "not reported"),
            ),
            (
                "Scanner heal executed",
                Self::admin_number(&value, "scanner_heal_executed", "not reported"),
            ),
            (
                "Read repair executed",
                Self::admin_number(&value, "read_repair_executed", "not reported"),
            ),
            (
                "Expected nodes",
                Self::admin_number(&value, "expectedNodes", "?"),
            ),
            (
                "Page complete",
                value
                    .get("pageComplete")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Next cursor",
                value
                    .get("nextCursor")
                    .filter(|v| !v.is_null())
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "none (last page)".to_string()),
            ),
        ];
        Self::admin_json_answer("Cluster MRF summary read!", fields, &value)
    }

    #[tool(
        description = "Admin: list the legacy (unverified-generation) MRF responsibilities this node still holds, with their checkpoints and acceptance state. Refresh/recheck/risk-accept actions on individual responsibilities are not exposed here. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_heal_mrf_responsibilities(
        &self,
        Parameters(req): Parameters<AdminHealMrfRequest>,
    ) -> String {
        if let Some(limit) = req.limit
            && !(1..=256).contains(&limit)
        {
            return format!(
                "❌ **Invalid limit {}**\n\nThe legacy MRF listing pages between 1 and 256 entries per call.",
                limit
            );
        }
        let mut path = "/rustfs/admin/v4/heal/mrf/responsibilities".to_string();
        let mut query = Vec::new();
        if let Some(cursor) = req.cursor.as_deref().filter(|c| !c.is_empty()) {
            query.push(format!("cursor={}", urlencoding::encode(cursor)));
        }
        if let Some(limit) = req.limit {
            query.push(format!("limit={limit}"));
        }
        if !query.is_empty() {
            path.push('?');
            path.push_str(&query.join("&"));
        }
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error("Failed to list the legacy MRF responsibilities", e);
            }
        };
        let count = |name: &str| Self::admin_number(&value, name, "?");
        let fields = vec![
            ("Held", count("heldCount")),
            ("Generation unknown", count("legacyGenerationUnknownCount")),
            (
                "Bucket incarnation changed",
                count("bucketIncarnationChangedCount"),
            ),
            ("Operator accepted", count("operatorAcceptedCount")),
            (
                "Next cursor",
                value
                    .get("nextCursor")
                    .filter(|v| !v.is_null())
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "none (last page)".to_string()),
            ),
        ];
        Self::admin_json_answer("Legacy MRF responsibilities listed!", fields, &value)
    }

    #[tool(
        description = "Admin: show the replacement-recovery status - what the cluster knows about shards left behind after disk replacement, per survivor disk, with the local blocks and diagnostics. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_heal_replacement_recovery_status(&self) -> String {
        let value = match self
            .admin_get("/rustfs/admin/v4/heal/replacement-recovery")
            .await
        {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error("Failed to read the replacement-recovery status", e);
            }
        };
        let fields = vec![
            (
                "Scope",
                value
                    .get("scope")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Cluster status definitive",
                value
                    .pointer("/cluster/definitive")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Cluster records",
                value
                    .pointer("/cluster/records")
                    .and_then(|v| v.as_array())
                    .map(|a| a.len().to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Local blocked generations",
                value
                    .get("localBlocked")
                    .and_then(|v| v.as_array())
                    .map(|a| a.len().to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
        ];
        Self::admin_json_answer("Replacement-recovery status read!", fields, &value)
    }

    #[tool(
        description = "Admin: start rebalancing data across storage pools (moves objects from fuller pools toward emptier ones until usage converges). Runs in the background on every pool; single-pool clusters have nothing to rebalance. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true)
    )]
    pub async fn admin_rebalance_start(&self) -> String {
        let value = match self
            .admin_post("/rustfs/admin/v3/rebalance/start", &serde_json::json!({}))
            .await
        {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to start the rebalance", e),
        };
        let fields = vec![(
            "Rebalance ID",
            value
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("?")
                .to_string(),
        )];
        let mut text = Self::admin_json_answer("Rebalance started!", fields, &value);
        text.push_str(
            "\nℹ️ **Note:** The rebalance runs in the background and moves data between \
             pools for as long as it takes; watch admin_rebalance_status and stop it with \
             admin_rebalance_stop when needed. The backend refuses to start while a \
             decommission is running.",
        );
        text
    }

    #[tool(
        description = "Admin: show the pool rebalance status (rebalance ID, per-pool progress with bytes/objects/ETA, usage, errors, stop propagation). Answers an error naming 'pool rebalance is not started' before the first rebalance. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_rebalance_status(&self) -> String {
        let value = match self.admin_get("/rustfs/admin/v3/rebalance/status").await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to read the rebalance status", e),
        };
        let fields = vec![
            (
                "Rebalance ID",
                value
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Pools",
                value
                    .get("pools")
                    .and_then(|v| v.as_array())
                    .map(|a| a.len().to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Stopped at",
                value
                    .get("stoppedAt")
                    .filter(|v| !v.is_null())
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "still running (or not stopped)".to_string()),
            ),
            (
                "Stop propagation pending",
                value
                    .pointer("/stopPropagation/pendingTerminalReload")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
        ];
        Self::admin_json_answer("Rebalance status read!", fields, &value)
    }

    #[tool(
        description = "Admin: stop a running pool rebalance. The in-flight object moves finish their current step; the pools stop taking new rebalance work. Answers an error when no rebalance is running. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_rebalance_stop(&self) -> String {
        // The backend answers 200 with an empty body for a successful stop.
        let value = match self
            .admin_post("/rustfs/admin/v3/rebalance/stop", &serde_json::json!({}))
            .await
        {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to stop the rebalance", e),
        };
        let fields = vec![("Rebalance", "stopped".to_string())];
        Self::admin_json_answer("Rebalance stopped!", fields, &value)
    }

    #[tool(
        description = "Admin: list the storage pools with their usage, status, and decommission/rebalance state. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_pools_list(&self) -> String {
        let value = match self.admin_get("/rustfs/admin/v3/pools/list").await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to list the storage pools", e),
        };
        let mut lines = String::new();
        if let Some(pools) = value.as_array() {
            for pool in pools {
                let id = pool
                    .get("id")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into());
                let status = pool.get("status").and_then(|v| v.as_str()).unwrap_or("?");
                let used = pool
                    .get("used")
                    .and_then(|v| v.as_f64())
                    .map(|fraction| format!("{:.1}%", fraction * 100.0))
                    .unwrap_or_else(|| "?".into());
                let decommission = pool
                    .get("decommissionStatus")
                    .and_then(|v| v.as_str())
                    .unwrap_or("-");
                lines.push_str(&format!(
                    "• pool {id}: {status}, used {used}, decommission {decommission}\n"
                ));
            }
        }
        let fields = vec![(
            "Pools",
            value
                .as_array()
                .map(|a| a.len().to_string())
                .unwrap_or_else(|| "?".into()),
        )];
        let mut text = Self::admin_json_answer("Storage pools listed!", fields, &value);
        if !lines.is_empty() {
            text.push_str(&format!("\n**Pools:**\n{lines}"));
        }
        text
    }

    #[tool(
        description = "Admin: show the status of one storage pool (endpoint layout, total/used size, availability, decommission and rebalance state). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_pools_status(
        &self,
        Parameters(req): Parameters<AdminPoolStatusRequest>,
    ) -> String {
        // The status route resolves exactly one pool selector on the
        // backend - there is no all-pools branch - so an omitted or empty
        // selector serves the pools listing instead of an empty query that
        // could only fail.
        let pool = req.pool.as_deref().map(str::trim).filter(|p| !p.is_empty());
        if pool.is_none() {
            return self.admin_pools_list().await;
        }
        let mut path = "/rustfs/admin/v3/pools/status".to_string();
        let mut query = Vec::new();
        query.push(format!("pool={}", urlencoding::encode(pool.unwrap())));
        if req.by_id {
            query.push("by-id=true".to_string());
        }
        path.push('?');
        path.push_str(&query.join("&"));
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to read the pool status", e),
        };
        let fields = vec![
            (
                "Pool requested",
                req.pool.clone().unwrap_or_else(|| "all".to_string()),
            ),
            (
                "Id",
                value
                    .pointer("/pool/id")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Cmdline",
                value
                    .pointer("/pool/cmdline")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Status",
                value
                    .pointer("/pool/status")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Used (%)",
                value
                    .pointer("/pool/used")
                    .and_then(|v| v.as_f64())
                    .map(|fraction| format!("{:.1}", fraction * 100.0))
                    .unwrap_or_else(|| "?".into()),
            ),
        ];
        Self::admin_json_answer("Pool status read!", fields, &value)
    }

    #[tool(
        description = "Admin: show the cluster's pool maintenance window state (active or not, mode, who entered it and why, config lock, pending commit, per-peer state). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_pools_maintenance_status(&self) -> String {
        let value = match self
            .admin_get("/rustfs/admin/v3/pools/maintenance/status")
            .await
        {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to read the maintenance status", e),
        };
        let fields = vec![
            (
                "Active",
                value
                    .get("active")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Mode",
                value
                    .get("mode")
                    .filter(|v| !v.is_null())
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "none".to_string()),
            ),
            (
                "Entered by",
                value
                    .get("enteredBy")
                    .filter(|v| !v.is_null())
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "-".to_string()),
            ),
            (
                "Can exit maintenance",
                value
                    .get("canExitMaintenance")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Ready for hot reload",
                value
                    .get("readyForHotReload")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Peers",
                value
                    .get("peers")
                    .and_then(|v| v.as_array())
                    .map(|a| a.len().to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
        ];
        Self::admin_json_answer("Pool maintenance status read!", fields, &value)
    }

    #[tool(
        description = "Admin: enter the pool maintenance window that freezes pool topology changes while a config or volume change (expand or decommission) is prepared and verified. Pass the mode the window is for. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_pools_maintenance_enter(
        &self,
        Parameters(req): Parameters<AdminPoolMaintenanceEnterRequest>,
    ) -> String {
        let mode = match req.mode {
            AdminTopologyReloadMode::Expand => "expand",
            AdminTopologyReloadMode::Decommission => "decommission",
        };
        let mut body = serde_json::json!({ "mode": mode });
        if let Some(reason) = req.reason.as_deref().filter(|r| !r.is_empty()) {
            body["reason"] = serde_json::Value::String(reason.to_string());
        }
        if let Some(config) = req.config_file_path.as_deref().filter(|c| !c.is_empty()) {
            body["configFilePath"] = serde_json::Value::String(config.to_string());
        }
        let value = match self
            .admin_post("/rustfs/admin/v3/pools/maintenance/enter", &body)
            .await
        {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to enter pool maintenance", e),
        };
        let fields = vec![
            ("Mode", mode.to_string()),
            (
                "Maintenance active",
                value
                    .get("active")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
        ];
        let mut text = Self::admin_json_answer("Pool maintenance entered!", fields, &value);
        text.push_str(
            "\nℹ️ **Note:** While the window is open, check admin_pools_config_check / \
             admin_pools_preflight before applying anything, and leave with \
             admin_pools_maintenance_exit when done.",
        );
        text
    }

    #[tool(
        description = "Admin: leave the pool maintenance window, optionally applying the candidate topology (volumes or config file) that was prepared in it. With apply=false it only releases the window. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_pools_maintenance_exit(
        &self,
        Parameters(req): Parameters<AdminPoolMaintenanceExitRequest>,
    ) -> String {
        let mode = match req.mode {
            Some(AdminTopologyReloadMode::Expand) => Some("expand"),
            Some(AdminTopologyReloadMode::Decommission) => Some("decommission"),
            None => None,
        };
        // An empty object keeps every unspecified option at the backend's
        // default (apply=true, no force) - the route answers 400 for a body
        // it cannot parse.
        let mut body = serde_json::json!({});
        if let Some(apply) = req.apply {
            body["apply"] = serde_json::Value::Bool(apply);
        }
        if let Some(force) = req.force {
            body["force"] = serde_json::Value::Bool(force);
        }
        if let Some(mode) = mode {
            body["mode"] = serde_json::Value::String(mode.to_string());
        }
        if let Some(volumes) = req.volumes.as_ref().filter(|v| !v.is_empty()) {
            body["volumes"] = serde_json::json!(volumes);
        }
        if let Some(spec) = req.volumes_spec.as_deref().filter(|s| !s.is_empty()) {
            body["volumesSpec"] = serde_json::Value::String(spec.to_string());
        }
        if let Some(config) = req.config_file_path.as_deref().filter(|c| !c.is_empty()) {
            body["configFilePath"] = serde_json::Value::String(config.to_string());
        }
        let value = match self
            .admin_post("/rustfs/admin/v3/pools/maintenance/exit", &body)
            .await
        {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to exit pool maintenance", e),
        };
        let fields = vec![
            (
                "Reloaded",
                value
                    .get("reloaded")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Aborted",
                value
                    .get("aborted")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
        ];
        Self::admin_json_answer("Pool maintenance exit done!", fields, &value)
    }

    #[tool(
        description = "Admin: check a candidate pool topology configuration (inline volumes or a server-side config file) against the running cluster and get the validity report with per-check findings, without applying anything. The POST endpoint records the last_check_* bookkeeping state, so it is not served under --read-only. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = false, idempotent_hint = true)
    )]
    pub async fn admin_pools_config_check(
        &self,
        Parameters(req): Parameters<AdminPoolConfigCheckRequest>,
    ) -> String {
        let body = Self::admin_pool_config_body(&req);
        let value = match self
            .admin_post("/rustfs/admin/v3/pools/config/check", &body)
            .await
        {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to check the pool config", e),
        };
        let fields = vec![
            (
                "Valid",
                value
                    .get("valid")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Can exit maintenance",
                value
                    .get("canExitMaintenance")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Checks",
                value
                    .get("checks")
                    .and_then(|v| v.as_array())
                    .map(|a| a.len().to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Errors",
                value
                    .get("errors")
                    .and_then(|v| v.as_array())
                    .map(|a| a.len().to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
        ];
        Self::admin_json_answer("Pool config checked!", fields, &value)
    }

    #[tool(
        description = "Admin: run the full live reload preflight (config check, maintenance state, movement locks, peer reachability and consistency, candidate disk and format probing) and get the readiness report, without applying anything. The POST endpoint records the last_preflight_* bookkeeping state and probes disks and cluster peers, so it is not served under --read-only. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = false, idempotent_hint = true)
    )]
    pub async fn admin_pools_preflight(
        &self,
        Parameters(req): Parameters<AdminPoolConfigCheckRequest>,
    ) -> String {
        let body = Self::admin_pool_config_body(&req);
        let value = match self
            .admin_post("/rustfs/admin/v3/pools/preflight", &body)
            .await
        {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to run the pool reload preflight", e),
        };
        let fields = vec![
            (
                "Ready",
                value
                    .get("ready")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Checks",
                value
                    .get("checks")
                    .and_then(|v| v.as_array())
                    .map(|a| a.len().to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Errors",
                value
                    .get("errors")
                    .and_then(|v| v.as_array())
                    .map(|a| a.len().to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Warnings",
                value
                    .get("warnings")
                    .and_then(|v| v.as_array())
                    .map(|a| a.len().to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
        ];
        Self::admin_json_answer("Pool reload preflight finished!", fields, &value)
    }

    /// The candidate-topology body both pool evaluation reads take; an
    /// empty object keeps the running config (the routes answer 400 for a
    /// body they cannot parse, so `null` is not an option).
    fn admin_pool_config_body(req: &AdminPoolConfigCheckRequest) -> serde_json::Value {
        let mut body = serde_json::json!({});
        if let Some(mode) = req.mode {
            body["mode"] = serde_json::Value::String(
                match mode {
                    AdminTopologyReloadMode::Expand => "expand",
                    AdminTopologyReloadMode::Decommission => "decommission",
                }
                .to_string(),
            );
        }
        if let Some(volumes) = req.volumes.as_ref().filter(|v| !v.is_empty()) {
            body["volumes"] = serde_json::json!(volumes);
        }
        if let Some(spec) = req.volumes_spec.as_deref().filter(|s| !s.is_empty()) {
            body["volumesSpec"] = serde_json::Value::String(spec.to_string());
        }
        if let Some(config) = req.config_file_path.as_deref().filter(|c| !c.is_empty()) {
            body["configFilePath"] = serde_json::Value::String(config.to_string());
        }
        body
    }

    #[tool(
        description = "Admin: export bucket metadata (policy, lifecycle, tagging, versioning, encryption, replication, quota, durability, ETag algorithm, ...) as a ZIP archive that can replace a local file. An allowlisted server requires one allowed bucket. Diagnostic mode saves an inspection-only archive with a manifest of unreadable configurations. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true)
    )]
    pub async fn admin_export_bucket_metadata(
        &self,
        Parameters(req): Parameters<AdminExportBucketMetadataRequest>,
    ) -> String {
        let mut query = Vec::new();
        let scope = match &req.bucket_name {
            Some(bucket) => {
                let segment = match Self::admin_bucket_segment(bucket) {
                    Ok(segment) => segment,
                    Err(refusal) => return refusal,
                };
                query.push(format!("bucket={segment}"));
                bucket.clone()
            }
            None => "all buckets".to_string(),
        };
        let diagnostic = req.diagnostic == Some(true);
        if diagnostic {
            query.push("diagnostic=true".to_string());
        }
        let mut path = "/rustfs/admin/v3/export-bucket-metadata".to_string();
        if !query.is_empty() {
            path.push('?');
            path.push_str(&query.join("&"));
        }
        let (absolute, size) = match self.save_admin_archive(&path, &req.file_path, None).await {
            Ok(saved) => saved,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to export the bucket metadata to '{}'",
                        req.file_path
                    ),
                    e,
                );
            }
        };
        let fields = vec![
            ("Scope", scope),
            ("Saved To", absolute.clone()),
            ("Size (bytes)", size.to_string()),
        ];
        let mut text = Self::admin_json_answer(
            "Bucket metadata exported!",
            fields,
            &serde_json::Value::Null,
        );
        if diagnostic {
            text.push_str(
                "\n⚠️ **Inspection only:** RustFS refuses to import diagnostic archives. Review the manifest and the configurations under the _diagnostic/ prefix.",
            );
        } else {
            text.push_str(
                "\nℹ️ **Note:** To restore these settings on a RustFS server, use admin_import_bucket_metadata.",
            );
        }
        text
    }

    #[tool(
        description = "Admin: import bucket metadata from a local bucket-meta.zip archive (an ordinary export): archived buckets are recreated when missing and their policy, lifecycle, tagging, versioning, encryption, replication, targets, and quota settings are applied, replacing what those buckets carry now. Disabled when --allowed-buckets is configured. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true)
    )]
    pub async fn admin_import_bucket_metadata(
        &self,
        Parameters(req): Parameters<AdminImportBucketMetadataRequest>,
    ) -> String {
        const MAX_IMPORT_BYTES: u64 = 100 * 1024 * 1024;
        let payload = match Self::read_import_archive(&req.file_path, MAX_IMPORT_BYTES).await {
            Ok(payload) => payload,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to read the bucket metadata archive '{}'",
                        req.file_path
                    ),
                    e,
                );
            }
        };
        // A ZIP archive starts with the local file header 'PK\x03\x04' or,
        // when it holds nothing, with the end-of-archive record 'PK\x05\x06'.
        if payload.len() < 4 || !payload.starts_with(b"PK") {
            return format!(
                "❌ **'{}' is not a ZIP archive**\n\n\
                 The bucket metadata import expects the bucket-meta.zip archive \
                 admin_export_bucket_metadata saves, not a JSON document or a \
                 single configuration file.",
                req.file_path
            );
        }
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin
            .put_archive("/rustfs/admin/v3/import-bucket-metadata", payload)
            .await
        {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to import the bucket metadata", e),
        };
        let fields = vec![("Archive", req.file_path.clone())];
        let mut text = Self::admin_json_answer("Bucket metadata imported!", fields, &value);
        text.push_str(
            "\nℹ️ **Note:** The import answers an empty body: entries it could not apply - \
             a bucket that could not be created or a configuration that failed to parse - \
             are logged on the server, not reported here.",
        );
        text
    }

    #[tool(
        description = "Admin: recover an orphaned bucket by retiring the metadata generation named by expected_incarnation_id; the recovery is refused unless the bucket metadata still carries that incarnation, so a stale generation cannot be resurrected by accident. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_recover_orphaned_bucket(
        &self,
        Parameters(req): Parameters<AdminRecoverOrphanedBucketRequest>,
    ) -> String {
        let bucket = match Self::admin_bucket_segment(&req.bucket_name) {
            Ok(bucket) => bucket,
            Err(refusal) => return refusal,
        };
        if !crate::admin_client::is_uuid_string(&req.expected_incarnation_id) {
            return format!(
                "❌ **Invalid incarnation id '{}'**\n\n\
                 The expected incarnation is a UUID, e.g. \
                 7b2e1c5a-9f3d-4a8b-b6c1-2e9f0a7d8e4c, and not the all-zero nil UUID.",
                req.expected_incarnation_id
            );
        }
        let path = format!("/rustfs/admin/v3/recover-orphaned-bucket/{bucket}");
        let body = serde_json::json!({ "expectedIncarnationId": req.expected_incarnation_id });
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.post_json(&path, &body).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to recover the orphaned bucket '{}'",
                        req.bucket_name
                    ),
                    e,
                );
            }
        };
        let fields = vec![
            ("Bucket", req.bucket_name.clone()),
            (
                "Retired Incarnation",
                value
                    .get("retiredIncarnationId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
        ];
        Self::admin_json_answer("Orphaned bucket recovered!", fields, &value)
    }

    #[tool(
        description = "Admin: show the durability tier override of one bucket (strict, file-sync, relaxed, none; no override means the bucket inherits the process-wide durability mode). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_bucket_durability(
        &self,
        Parameters(req): Parameters<AdminBucketRequest>,
    ) -> String {
        let bucket = match Self::admin_bucket_segment(&req.bucket_name) {
            Ok(bucket) => bucket,
            Err(refusal) => return refusal,
        };
        let path = format!("/rustfs/admin/v3/bucket-durability/{bucket}");
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to read the durability of bucket '{}'",
                        req.bucket_name
                    ),
                    e,
                );
            }
        };
        let fields = vec![
            ("Bucket", req.bucket_name.clone()),
            (
                "Mode",
                match value.get("mode") {
                    Some(mode) if !mode.is_null() => {
                        format!("{} (bucket override)", mode.as_str().unwrap_or("?"))
                    }
                    _ => "inherit (no bucket override)".to_string(),
                },
            ),
        ];
        Self::admin_json_answer("Bucket durability retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: set the durability tier override of one bucket (strict, file-sync, relaxed, or none). System buckets cannot carry an override. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_set_bucket_durability(
        &self,
        Parameters(req): Parameters<AdminSetBucketDurabilityRequest>,
    ) -> String {
        let mode = req.mode.trim().to_ascii_lowercase();
        if !matches!(mode.as_str(), "strict" | "file-sync" | "relaxed" | "none") {
            return format!(
                "❌ **Invalid durability mode '{}'**\n\n\
                 Supported modes are: strict, file-sync, relaxed, or none.",
                req.mode
            );
        }
        let bucket = match Self::admin_bucket_segment(&req.bucket_name) {
            Ok(bucket) => bucket,
            Err(refusal) => return refusal,
        };
        let path = format!("/rustfs/admin/v3/bucket-durability/{bucket}");
        let body = serde_json::json!({ "mode": mode });
        let value = match self.admin_put(&path, &body).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to set the durability of bucket '{}'",
                        req.bucket_name
                    ),
                    e,
                );
            }
        };
        let fields = vec![
            ("Bucket", req.bucket_name.clone()),
            ("Mode", format!("{mode} (bucket override)")),
        ];
        Self::admin_json_answer("Bucket durability override set!", fields, &value)
    }

    #[tool(
        description = "Admin: clear the durability tier override of one bucket so it inherits the process-wide durability mode again. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_delete_bucket_durability(
        &self,
        Parameters(req): Parameters<AdminBucketRequest>,
    ) -> String {
        let bucket = match Self::admin_bucket_segment(&req.bucket_name) {
            Ok(bucket) => bucket,
            Err(refusal) => return refusal,
        };
        let path = format!("/rustfs/admin/v3/bucket-durability/{bucket}");
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.delete_json(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to clear the durability override of bucket '{}'",
                        req.bucket_name
                    ),
                    e,
                );
            }
        };
        let fields = vec![
            ("Bucket", req.bucket_name.clone()),
            ("Mode", "inherit (bucket override cleared)".to_string()),
        ];
        Self::admin_json_answer("Bucket durability override cleared!", fields, &value)
    }

    #[tool(
        description = "Admin: show the ETag algorithm of one bucket (md5 or xxh3; objects written without Content-MD5 get their ETag from it). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_get_bucket_etag(
        &self,
        Parameters(req): Parameters<AdminBucketRequest>,
    ) -> String {
        let bucket = match Self::admin_bucket_segment(&req.bucket_name) {
            Ok(bucket) => bucket,
            Err(refusal) => return refusal,
        };
        let path = format!("/rustfs/admin/v3/bucket-etag/{bucket}");
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to read the ETag algorithm of bucket '{}'",
                        req.bucket_name
                    ),
                    e,
                );
            }
        };
        let fields = vec![
            ("Bucket", req.bucket_name.clone()),
            (
                "Algorithm",
                match value.get("algorithm") {
                    Some(algorithm) if !algorithm.is_null() => {
                        format!("{} (bucket setting)", algorithm.as_str().unwrap_or("?"))
                    }
                    _ => "md5 (default, no bucket setting)".to_string(),
                },
            ),
        ];
        Self::admin_json_answer("Bucket ETag algorithm retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: set the ETag algorithm of one bucket to md5 or xxh3; a multipart upload keeps the algorithm it was created with. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_set_bucket_etag(
        &self,
        Parameters(req): Parameters<AdminSetBucketEtagRequest>,
    ) -> String {
        let algorithm = req.algorithm.trim().to_ascii_lowercase();
        if algorithm != "md5" && algorithm != "xxh3" {
            return format!(
                "❌ **Invalid ETag algorithm '{}'**\n\n\
                 The algorithm is 'md5' (the default) or 'xxh3'.",
                req.algorithm
            );
        }
        let bucket = match Self::admin_bucket_segment(&req.bucket_name) {
            Ok(bucket) => bucket,
            Err(refusal) => return refusal,
        };
        let path = format!("/rustfs/admin/v3/bucket-etag/{bucket}");
        let body = serde_json::json!({ "algorithm": algorithm });
        let value = match self.admin_put(&path, &body).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to set the ETag algorithm of bucket '{}'",
                        req.bucket_name
                    ),
                    e,
                );
            }
        };
        let fields = vec![
            ("Bucket", req.bucket_name.clone()),
            ("Algorithm", algorithm),
        ];
        Self::admin_json_answer("Bucket ETag algorithm set!", fields, &value)
    }

    #[tool(
        description = "Admin: remove the ETag algorithm setting of one bucket, so objects written without Content-MD5 get MD5 ETags again. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_delete_bucket_etag(
        &self,
        Parameters(req): Parameters<AdminBucketRequest>,
    ) -> String {
        let bucket = match Self::admin_bucket_segment(&req.bucket_name) {
            Ok(bucket) => bucket,
            Err(refusal) => return refusal,
        };
        let path = format!("/rustfs/admin/v3/bucket-etag/{bucket}");
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.delete_json(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to remove the ETag algorithm of bucket '{}'",
                        req.bucket_name
                    ),
                    e,
                );
            }
        };
        let fields = vec![
            ("Bucket", req.bucket_name.clone()),
            ("Algorithm", "md5 (default, setting removed)".to_string()),
        ];
        Self::admin_json_answer("Bucket ETag algorithm removed!", fields, &value)
    }

    #[tool(
        description = "Admin: configure the on-demand migration source of one bucket (an external S3-compatible bucket whose objects are pulled on first access); the server validates the configuration and probes the source. Set dry_run true to probe without saving. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_on_demand_migrate(
        &self,
        Parameters(req): Parameters<AdminOnDemandMigrateRequest>,
    ) -> String {
        let bucket = match Self::admin_bucket_segment(&req.bucket_name) {
            Ok(bucket) => bucket,
            Err(refusal) => return refusal,
        };
        let mut path = format!("/rustfs/admin/v3/on-demand-migration/{bucket}");
        if req.dry_run == Some(true) {
            path.push_str("?dry-run=true");
        }
        let body = serde_json::Value::Object(
            req.config
                .into_iter()
                .collect::<serde_json::Map<String, serde_json::Value>>(),
        );
        let value = match self.admin_put(&path, &body).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to configure the on-demand migration of bucket '{}'",
                        req.bucket_name
                    ),
                    e,
                );
            }
        };
        let fields = vec![
            ("Bucket", req.bucket_name.clone()),
            (
                "Dry Run",
                req.dry_run
                    .map(|dry| if dry { "yes (nothing saved)" } else { "no" })
                    .unwrap_or("no")
                    .to_string(),
            ),
            (
                "Source Reachable",
                value
                    .pointer("/probe/reachable")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
        ];
        let mut text = Self::admin_json_answer("On-demand migration configured!", fields, &value);
        text.push_str(
            "\nℹ️ **Note:** Credentials in the configuration are never echoed: the answer \
             carries the redacted configuration. A probe failure names only the error class.",
        );
        text
    }

    #[tool(
        description = "Admin: show the on-demand migration state of one bucket (configured, enabled, module switch, provider, endpoint, circuit breaker, counters, last source error, and the backfill job summary). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_on_demand_migration_status(
        &self,
        Parameters(req): Parameters<AdminBucketRequest>,
    ) -> String {
        let bucket = match Self::admin_bucket_segment(&req.bucket_name) {
            Ok(bucket) => bucket,
            Err(refusal) => return refusal,
        };
        let path = format!("/rustfs/admin/v3/on-demand-migration/{bucket}/status");
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to read the on-demand migration status of bucket '{}'",
                        req.bucket_name
                    ),
                    e,
                );
            }
        };
        let fields = vec![
            ("Bucket", req.bucket_name.clone()),
            (
                "Configured",
                value
                    .get("configured")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Enabled",
                value
                    .get("enabled")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Provider",
                value
                    .get("provider")
                    .filter(|v| !v.is_null())
                    .and_then(|v| v.as_str())
                    .unwrap_or("-")
                    .to_string(),
            ),
            (
                "Inflight Pulls",
                Self::admin_number(&value, "inflight_pulls", "0"),
            ),
            (
                "Queue Depth",
                Self::admin_number(&value, "queue_depth", "0"),
            ),
        ];
        Self::admin_json_answer("On-demand migration status retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: start or cancel the background backfill job that pulls the on-demand migration source of one bucket in bulk (operation start or cancel; start takes an optional prefix, skip_existing always|etag_or_size, and dry_run). Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_on_demand_backfill(
        &self,
        Parameters(req): Parameters<AdminOnDemandBackfillRequest>,
    ) -> String {
        let bucket = match Self::admin_bucket_segment(&req.bucket_name) {
            Ok(bucket) => bucket,
            Err(refusal) => return refusal,
        };
        let operation = req.operation.trim().to_ascii_lowercase();
        if operation != "start" && operation != "cancel" {
            return format!(
                "❌ **Invalid operation '{}'**\n\n\
                 The backfill operation is 'start' or 'cancel'.",
                req.operation
            );
        }
        let path = format!("/rustfs/admin/v3/on-demand-migration/{bucket}/backfill?op={operation}");
        let mut body = serde_json::Map::new();
        if let Some(prefix) = &req.prefix {
            body.insert("prefix".to_string(), serde_json::json!(prefix));
        }
        if let Some(skip_existing) = &req.skip_existing {
            body.insert(
                "skip_existing".to_string(),
                serde_json::json!(skip_existing),
            );
        }
        if let Some(dry_run) = req.dry_run {
            body.insert("dry_run".to_string(), serde_json::json!(dry_run));
        }
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin
            .post_json(&path, &serde_json::Value::Object(body))
            .await
        {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to {operation} the backfill of bucket '{}'",
                        req.bucket_name
                    ),
                    e,
                );
            }
        };
        let fields = vec![
            ("Bucket", req.bucket_name.clone()),
            ("Operation", operation.clone()),
            (
                "Job",
                value
                    .pointer("/job/job_id")
                    .or_else(|| value.pointer("/job/id"))
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
        ];
        Self::admin_json_answer(
            if operation == "start" {
                "Backfill started!"
            } else {
                "Backfill canceled!"
            },
            fields,
            &value,
        )
    }

    #[tool(
        description = "Admin: show the integrity readiness of the server (whether the protected-write and migration prerequisites are in place). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_integrity_readiness(&self) -> String {
        let value = match self.admin_get("/rustfs/admin/v3/integrity/readiness").await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error("Failed to read the integrity readiness", e);
            }
        };
        let fields = vec![(
            "Ready",
            value
                .get("ready")
                .map(|v| v.to_string())
                .unwrap_or_else(|| "?".into()),
        )];
        Self::admin_json_answer("Integrity readiness retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: list the objects of one bucket the integrity jobs can address (an inventory page scoped by an optional prefix, with pagination markers and a limit). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_integrity_inventory(
        &self,
        Parameters(req): Parameters<AdminIntegrityInventoryRequest>,
    ) -> String {
        let bucket = match Self::admin_bucket_segment(&req.bucket_name) {
            Ok(bucket) => bucket,
            Err(refusal) => return refusal,
        };
        let mut query = Vec::new();
        if let Some(prefix) = &req.prefix {
            query.push(format!("prefix={}", urlencoding::encode(prefix)));
        }
        if let Some(key_marker) = &req.key_marker {
            query.push(format!("key-marker={}", urlencoding::encode(key_marker)));
        }
        if let Some(version_marker) = &req.version_marker {
            query.push(format!(
                "version-marker={}",
                urlencoding::encode(version_marker)
            ));
        }
        if let Some(limit) = req.limit {
            query.push(format!("limit={limit}"));
        }
        let mut path = format!("/rustfs/admin/v3/integrity/{bucket}/inventory");
        if !query.is_empty() {
            path.push('?');
            path.push_str(&query.join("&"));
        }
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to read the integrity inventory of bucket '{}'",
                        req.bucket_name
                    ),
                    e,
                );
            }
        };
        let fields = vec![("Bucket", req.bucket_name.clone())];
        Self::admin_json_answer("Integrity inventory retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: create an integrity job for one bucket: audit copies verify objects against expected SHA-256 digests, migrate copies re-stage objects under a new key. The request names 1-64 explicit source versions and bounds the transfer rate. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_integrity_job_create(
        &self,
        Parameters(req): Parameters<AdminIntegrityJobCreateRequest>,
    ) -> String {
        let bucket = match Self::admin_bucket_segment(&req.bucket_name) {
            Ok(bucket) => bucket,
            Err(refusal) => return refusal,
        };
        let path = format!("/rustfs/admin/v3/integrity/{bucket}/jobs");
        let body = serde_json::Value::Object(
            req.job
                .into_iter()
                .collect::<serde_json::Map<String, serde_json::Value>>(),
        );
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.post_json(&path, &body).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to create the integrity job for bucket '{}'",
                        req.bucket_name
                    ),
                    e,
                );
            }
        };
        let fields = vec![
            ("Bucket", req.bucket_name.clone()),
            (
                "Job",
                value
                    .get("id")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "State",
                value
                    .get("state")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
        ];
        Self::admin_json_answer("Integrity job created!", fields, &value)
    }

    #[tool(
        description = "Admin: show one integrity job of a bucket (state, progress, per-item results). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_integrity_job_status(
        &self,
        Parameters(req): Parameters<AdminIntegrityJobStatusRequest>,
    ) -> String {
        let bucket = match Self::admin_bucket_segment(&req.bucket_name) {
            Ok(bucket) => bucket,
            Err(refusal) => return refusal,
        };
        if !crate::admin_client::is_uuid_string(&req.job_id) {
            return format!(
                "❌ **Invalid job id '{}'**\n\n\
                 The job id is the UUID a integrity job creation answered, e.g. \
                 7b2e1c5a-9f3d-4a8b-b6c1-2e9f0a7d8e4c.",
                req.job_id
            );
        }
        let path = format!("/rustfs/admin/v3/integrity/{bucket}/jobs/{}", req.job_id);
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to read the integrity job '{}' of bucket '{}'",
                        req.job_id, req.bucket_name
                    ),
                    e,
                );
            }
        };
        let fields = vec![
            ("Bucket", req.bucket_name.clone()),
            ("Job", req.job_id.clone()),
            (
                "State",
                value
                    .get("state")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
        ];
        Self::admin_json_answer("Integrity job status retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: pause, resume, or cancel a running integrity job of one bucket (operation pause, resume, or cancel). Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_integrity_job_control(
        &self,
        Parameters(req): Parameters<AdminIntegrityJobControlRequest>,
    ) -> String {
        let bucket = match Self::admin_bucket_segment(&req.bucket_name) {
            Ok(bucket) => bucket,
            Err(refusal) => return refusal,
        };
        if !crate::admin_client::is_uuid_string(&req.job_id) {
            return format!(
                "❌ **Invalid job id '{}'**\n\n\
                 The job id is the UUID a integrity job creation answered, e.g. \
                 7b2e1c5a-9f3d-4a8b-b6c1-2e9f0a7d8e4c.",
                req.job_id
            );
        }
        let operation = req.operation.trim().to_ascii_lowercase();
        if operation != "pause" && operation != "resume" && operation != "cancel" {
            return format!(
                "❌ **Invalid operation '{}'**\n\n\
                 The integrity job control is 'pause', 'resume', or 'cancel'.",
                req.operation
            );
        }
        let path = format!(
            "/rustfs/admin/v3/integrity/{bucket}/jobs/{}/control",
            req.job_id
        );
        let body = serde_json::json!({ "operation": operation });
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.post_json(&path, &body).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to {} the integrity job '{}' of bucket '{}'",
                        operation, req.job_id, req.bucket_name
                    ),
                    e,
                );
            }
        };
        let fields = vec![
            ("Bucket", req.bucket_name.clone()),
            ("Job", req.job_id.clone()),
            ("Operation", operation),
            (
                "State",
                value
                    .get("state")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
        ];
        Self::admin_json_answer("Integrity job controlled!", fields, &value)
    }

    #[tool(
        description = "Admin: show the hourly lifecycle rules of one bucket (per-rule id, status, hours, prefix filter, and the configuration revision). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_get_hourly_lifecycle(
        &self,
        Parameters(req): Parameters<AdminBucketRequest>,
    ) -> String {
        let bucket = match Self::admin_bucket_segment(&req.bucket_name) {
            Ok(bucket) => bucket,
            Err(refusal) => return refusal,
        };
        let path = format!("/rustfs/admin/v4/buckets/{bucket}/lifecycle/hourly");
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to read the hourly lifecycle of bucket '{}'",
                        req.bucket_name
                    ),
                    e,
                );
            }
        };
        let mut lines = String::new();
        if let Some(rules) = value.get("rules").and_then(|v| v.as_array()) {
            for rule in rules {
                let id = rule.get("id").and_then(|v| v.as_str()).unwrap_or("?");
                let status = rule.get("status").and_then(|v| v.as_str()).unwrap_or("?");
                let hours = rule
                    .get("hours")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into());
                let prefix = rule
                    .pointer("/filter/prefix")
                    .and_then(|v| v.as_str())
                    .unwrap_or("-");
                lines.push_str(&format!(
                    "• {id}: {status}, expires after {hours} h, prefix {prefix}\n"
                ));
            }
        }
        let fields = vec![
            ("Bucket", req.bucket_name.clone()),
            (
                "Rules",
                value
                    .get("rules")
                    .and_then(|v| v.as_array())
                    .map(|a| a.len().to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Revision",
                value
                    .get("revision")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
        ];
        let mut text = Self::admin_json_answer("Hourly lifecycle retrieved!", fields, &value);
        if !lines.is_empty() {
            text.push_str(&format!("\n**Rules:**\n{lines}"));
        }
        text
    }

    #[tool(
        description = "Admin: replace the hourly lifecycle expiration rules of one bucket using optimistic concurrency (expected_revision UUID from admin_get_hourly_lifecycle, sent in the signed If-Match header). Pass an empty rules list to clear all hourly rules. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_put_hourly_lifecycle(
        &self,
        Parameters(req): Parameters<AdminPutHourlyLifecycleRequest>,
    ) -> String {
        let bucket = match Self::admin_bucket_segment(&req.bucket_name) {
            Ok(bucket) => bucket,
            Err(refusal) => return refusal,
        };
        let raw_revision = req
            .expected_revision
            .trim()
            .trim_start_matches('"')
            .trim_end_matches('"');
        if !crate::admin_client::is_uuid_string(raw_revision) {
            return format!(
                "❌ **Invalid expected_revision '{}'\n\n\
                 Read the current `revision` UUID with admin_get_hourly_lifecycle and pass it as `expected_revision`.",
                req.expected_revision
            );
        }
        if req.rules.len() > 1000 {
            return "❌ **Too many hourly lifecycle rules**\n\n\
                    A bucket may have at most 1000 hourly lifecycle rules."
                .to_string();
        }
        let mut seen_ids = std::collections::HashSet::with_capacity(req.rules.len());
        let mut wire_rules = Vec::with_capacity(req.rules.len());
        for rule in &req.rules {
            if rule.id.is_empty()
                || rule.id.len() > 255
                || rule
                    .id
                    .chars()
                    .any(|c| c.is_control() || matches!(c, '"' | '\\'))
                || !seen_ids.insert(rule.id.as_str())
            {
                return format!(
                    "❌ **Invalid or duplicate hourly lifecycle rule ID '{}'**\n\n\
                     Rule IDs must be unique, 1-255 characters, and contain no control characters, quotes, or backslashes.",
                    rule.id
                );
            }
            let status = match rule.status.trim().to_ascii_lowercase().as_str() {
                "enabled" => "Enabled",
                "disabled" => "Disabled",
                _ => {
                    return format!(
                        "❌ **Invalid hourly lifecycle rule status '{}'**\n\n\
                         Rule status must be 'Enabled' or 'Disabled'.",
                        rule.status
                    );
                }
            };
            if rule.hours == 0 || rule.hours > i32::MAX as u32 {
                return format!(
                    "❌ **Invalid hours {} for rule '{}'**\n\n\
                     `hours` must be a positive 32-bit integer (1..=2147483647).",
                    rule.hours, rule.id
                );
            }
            let mut filter = serde_json::Map::new();
            if let Some(prefix) = &rule.prefix {
                if prefix.len() > 1024 {
                    return format!(
                        "❌ **Invalid prefix on rule '{}'**\n\nPrefix must be at most 1024 bytes.",
                        rule.id
                    );
                }
                filter.insert("prefix".to_string(), serde_json::json!(prefix));
            }
            if let Some(tags) = &rule.tags {
                if tags.len() > 10 {
                    return format!(
                        "❌ **Too many filter tags on rule '{}'**\n\nAt most 10 filter tags are allowed.",
                        rule.id
                    );
                }
                let mut seen_keys = std::collections::HashSet::with_capacity(tags.len());
                let mut wire_tags = Vec::with_capacity(tags.len());
                for tag in tags {
                    if tag.key.is_empty()
                        || tag.key.chars().count() > 128
                        || tag.value.chars().count() > 256
                        || !seen_keys.insert(tag.key.as_str())
                    {
                        return format!(
                            "❌ **Invalid or duplicate filter tag '{}' on rule '{}'**\n\n\
                             Tag keys must be unique (1-128 chars) and values at most 256 chars.",
                            tag.key, rule.id
                        );
                    }
                    wire_tags.push(serde_json::json!({
                        "key": tag.key,
                        "value": tag.value,
                    }));
                }
                if !wire_tags.is_empty() {
                    filter.insert("tags".to_string(), serde_json::Value::Array(wire_tags));
                }
            }
            if let Some(min) = rule.object_size_greater_than {
                filter.insert("objectSizeGreaterThan".to_string(), serde_json::json!(min));
            }
            if let Some(max) = rule.object_size_less_than {
                filter.insert("objectSizeLessThan".to_string(), serde_json::json!(max));
            }
            wire_rules.push(serde_json::json!({
                "id": rule.id,
                "status": status,
                "hours": rule.hours,
                "filter": filter,
            }));
        }
        let body = serde_json::json!({
            "version": 1,
            "rules": wire_rules,
        });
        let path = format!("/rustfs/admin/v4/buckets/{bucket}/lifecycle/hourly");
        let if_match = format!("\"{raw_revision}\"");
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin
            .put_json_with_headers(&path, &body, &[("if-match", &if_match)])
            .await
        {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to update the hourly lifecycle of bucket '{}'",
                        req.bucket_name
                    ),
                    e,
                );
            }
        };
        let fields = vec![
            ("Bucket", req.bucket_name.clone()),
            (
                "Rules",
                value
                    .get("rules")
                    .and_then(|v| v.as_array())
                    .map(|a| a.len().to_string())
                    .unwrap_or_else(|| req.rules.len().to_string()),
            ),
            (
                "New Revision",
                value
                    .get("revision")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
        ];
        Self::admin_json_answer("Hourly lifecycle updated!", fields, &value)
    }
    #[tool(
        description = "Admin: show the remote tier statistics (cluster-wide stored inventory per tier, transitions of the last 24 hours, scanner and node coverage). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_tier_stats(
        &self,
        Parameters(req): Parameters<AdminTierStatsRequest>,
    ) -> String {
        let mut path = "/rustfs/admin/v3/tier-stats".to_string();
        if let Some(tier) = req
            .tier
            .as_deref()
            .map(str::trim)
            .filter(|tier| !tier.is_empty())
        {
            path.push_str(&format!("?tier={}", urlencoding::encode(tier)));
        }
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to read the tier statistics", e),
        };
        let mut lines = String::new();
        if let Some(tiers) = value.get("tiers").and_then(|v| v.as_array()) {
            for tier in tiers {
                let name = tier.get("name").and_then(|v| v.as_str()).unwrap_or("?");
                let kind = tier.get("type").and_then(|v| v.as_str()).unwrap_or("?");
                let inventory = tier.get("inventory");
                let stored = inventory
                    .and_then(|inv| inv.get("totalSize"))
                    .and_then(|v| v.as_u64())
                    .map(|size| format!("{size} bytes"))
                    .unwrap_or_else(|| "not accounted yet".to_string());
                let objects = inventory
                    .and_then(|inv| inv.get("numObjects"))
                    .and_then(|v| v.as_u64())
                    .map(|count| format!("across {count} object(s)"))
                    .unwrap_or_else(|| "(object count unknown)".to_string());
                let transitions = tier
                    .pointer("/transitionsLast24h/totalSize")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                let transitioned = tier
                    .pointer("/transitionsLast24h/numObjects")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                lines.push_str(&format!(
                    "• {name} ({kind}): stored {stored} {objects}; transitions (24h): {transitioned} object(s), {transitions} bytes\n"
                ));
            }
        }
        let coverage = match (
            value
                .pointer("/activity/nodesReporting")
                .and_then(|v| v.as_u64()),
            value
                .pointer("/activity/nodesExpected")
                .and_then(|v| v.as_u64()),
        ) {
            (Some(reporting), Some(expected)) => {
                format!("{reporting} of {expected} nodes reporting")
            }
            _ => "?".to_string(),
        };
        let fields = vec![
            (
                "Contract Version",
                Self::admin_number(&value, "contractVersion", "?"),
            ),
            (
                "Stored Inventory",
                value
                    .pointer("/inventory/status")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            ("Activity Coverage", coverage),
        ];
        let mut text = Self::admin_json_answer("Tier statistics retrieved!", fields, &value);
        if !lines.is_empty() {
            text.push_str(&format!("\n**Tiers:**\n{lines}"));
        }
        text
    }

    #[tool(
        description = "Admin: add a remote storage tier that lifecycle transition rules move cold objects to (minio, s3, r2, wasabi, rustfs, aliyun, tencent, huaweicloud, azure, or gcs). The remote credentials travel in this call and are never echoed back. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_add_tier(&self, Parameters(req): Parameters<AdminAddTierRequest>) -> String {
        const TIER_TYPES: [&str; 10] = [
            "minio",
            "s3",
            "r2",
            "wasabi",
            "rustfs",
            "aliyun",
            "tencent",
            "huaweicloud",
            "azure",
            "gcs",
        ];
        const STORAGE_CLASS_TYPES: [&str; 3] = ["s3", "rustfs", "gcs"];
        let tier_type = req.tier_type.trim().to_ascii_lowercase();
        if !TIER_TYPES.contains(&tier_type.as_str()) {
            return format!(
                "❌ **Unsupported tier type '{}'**\n\n\
                 Supported types: {}.",
                req.tier_type,
                TIER_TYPES.join(", ")
            );
        }
        let name = req.name.trim();
        if name.is_empty() {
            return "❌ **Missing tier name**\n\n\
                    The tier name addresses the tier in lifecycle transition rules; the server \
                    requires an UPPERCASE name, e.g. WARM-MINIO."
                .to_string();
        }
        let access_key = req.access_key.as_deref().map(str::trim).unwrap_or("");
        let secret_key = req.secret_key.as_deref().map(str::trim).unwrap_or("");
        let gcs_creds = req.gcs_creds.as_deref().map(str::trim).unwrap_or("");
        if tier_type == "gcs" {
            if gcs_creds.is_empty() {
                return "❌ **gcs tiers need gcs_creds**\n\n\
                        A GCS tier authenticates with the service-account credentials JSON, not \
                        with an access/secret key pair."
                    .to_string();
            }
        } else if access_key.is_empty() || secret_key.is_empty() {
            return format!(
                "❌ **Missing remote credentials**\n\n\
                 access_key and secret_key are required for a {tier_type} tier."
            );
        }
        let storage_class = req.storage_class.as_deref().map(str::trim).unwrap_or("");
        if !storage_class.is_empty() && !STORAGE_CLASS_TYPES.contains(&tier_type.as_str()) {
            return format!(
                "❌ **storage_class applies to {} tiers only**\n\n\
                 The {tier_type} tier type has no remote storage class.",
                STORAGE_CLASS_TYPES.join(", ")
            );
        }

        if tier_type == "azure"
            && [
                &req.azure_tenant_id,
                &req.azure_client_id,
                &req.azure_client_secret,
            ]
            .into_iter()
            .any(|value| {
                value
                    .as_deref()
                    .is_some_and(|value| !value.trim().is_empty())
            })
        {
            return "❌ **Azure tiers do not support service-principal credentials**. Use the storage account name and account key."
                .to_string();
        }
        let region = req
            .region
            .as_deref()
            .map(str::trim)
            .filter(|region| !region.is_empty());
        if tier_type == "wasabi" && region.is_none() {
            return "❌ **Wasabi tiers require a non-empty region**.".to_string();
        }

        let mut backend = serde_json::Map::new();
        backend.insert("name".into(), serde_json::Value::String(name.to_string()));
        backend.insert(
            "endpoint".into(),
            serde_json::Value::String(req.endpoint.clone()),
        );
        backend.insert(
            "bucket".into(),
            serde_json::Value::String(req.tier_bucket.clone()),
        );
        if let Some(prefix) = req
            .prefix
            .as_deref()
            .map(str::trim)
            .filter(|prefix| !prefix.is_empty())
        {
            backend.insert(
                "prefix".into(),
                serde_json::Value::String(prefix.to_string()),
            );
        }
        if let Some(region) = region {
            backend.insert(
                "region".into(),
                serde_json::Value::String(region.to_string()),
            );
        }
        if tier_type == "gcs" {
            backend.insert(
                "creds".into(),
                serde_json::Value::String(gcs_creds.to_string()),
            );
        } else {
            backend.insert(
                "accessKey".into(),
                serde_json::Value::String(access_key.to_string()),
            );
            backend.insert(
                "secretKey".into(),
                serde_json::Value::String(secret_key.to_string()),
            );
        }
        if !storage_class.is_empty() {
            backend.insert(
                "storageClass".into(),
                serde_json::Value::String(storage_class.to_string()),
            );
        }
        let mut body = serde_json::Map::new();
        body.insert("type".into(), serde_json::Value::String(tier_type.clone()));
        body.insert(tier_type.clone(), serde_json::Value::Object(backend));

        let mut path = "/rustfs/admin/v3/tier".to_string();
        if req.force.unwrap_or(false) {
            path.push_str("?force=true");
        }
        let value = match self
            .admin_put(&path, &serde_json::Value::Object(body))
            .await
        {
            Ok(v) => v,
            Err(e) => return Self::admin_error(&format!("Failed to add the tier '{name}'"), e),
        };
        let fields = vec![
            ("Tier", name.to_string()),
            ("Type", tier_type.clone()),
            ("Remote Bucket", req.tier_bucket.clone()),
            ("Endpoint", req.endpoint.clone()),
            (
                "Prefix",
                req.prefix.clone().unwrap_or_else(|| "-".to_string()),
            ),
        ];
        let mut text = Self::admin_json_answer("Remote tier added!", fields, &value);
        text.push_str(
            "\nℹ️ **Note:** The remote credentials were sent to the server once and are not \
             echoed back. The server verifies the remote backend and refuses a tier whose \
             remote backend is not empty unless force was set. Reference the tier by its name \
             in a lifecycle transition rule (put_bucket_lifecycle) to move objects to it.",
        );
        text
    }

    #[tool(
        description = "Admin: remove a remote storage tier. Objects already transitioned to it stay on the remote service; lifecycle rules still naming the tier must be updated (or force must be set). Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_remove_tier(
        &self,
        Parameters(req): Parameters<AdminRemoveTierRequest>,
    ) -> String {
        let tier = match Self::admin_path_segment(&req.tier_name, "tier name") {
            Ok(tier) => tier,
            Err(refusal) => return refusal,
        };
        let mut path = format!("/rustfs/admin/v3/tier/{tier}");
        if req.force.unwrap_or(false) {
            path.push_str("?force=true");
        }
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.delete_json(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to remove the tier '{}'", req.tier_name),
                    e,
                );
            }
        };
        let fields = vec![("Deleted", format!("tier {}", req.tier_name))];
        let mut text = Self::admin_json_answer("Remote tier removed!", fields, &value);
        text.push_str(
            "\nℹ️ **Note:** Objects already transitioned to this tier stay on the remote \
             service. The server refuses to remove a tier still referenced by a lifecycle \
             rule unless force was set - update those rules with put_bucket_lifecycle.",
        );
        text
    }

    #[tool(
        description = "Admin: verify connectivity to one remote storage tier and read its configuration. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_get_tier(
        &self,
        Parameters(req): Parameters<AdminTierNameRequest>,
    ) -> String {
        let tier = match Self::admin_path_segment(&req.tier_name, "tier name") {
            Ok(tier) => tier,
            Err(refusal) => return refusal,
        };
        let path = format!("/rustfs/admin/v3/tier/{tier}");
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to verify or read tier '{}'", req.tier_name),
                    e,
                );
            }
        };
        let fields = vec![
            ("Tier", req.tier_name.clone()),
            (
                "Type",
                value
                    .get("type")
                    .or_else(|| value.get("Type"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            ("Connectivity", "verified".to_string()),
        ];
        Self::admin_json_answer("Remote tier verified and retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: rotate or update credentials of an existing remote storage tier (access/secret keys, AWS IAM role, Azure Service Principal, or base64 GCS credentials JSON). Secrets are sent once and never echoed back. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_edit_tier(
        &self,
        Parameters(req): Parameters<AdminEditTierRequest>,
    ) -> String {
        let tier = match Self::admin_path_segment(&req.tier_name, "tier name") {
            Ok(tier) => tier,
            Err(refusal) => return refusal,
        };
        let any_azure = req.azure_tenant_id.is_some()
            || req.azure_client_id.is_some()
            || req.azure_client_secret.is_some();
        if any_azure
            && (req
                .azure_tenant_id
                .as_deref()
                .unwrap_or("")
                .trim()
                .is_empty()
                || req
                    .azure_client_id
                    .as_deref()
                    .unwrap_or("")
                    .trim()
                    .is_empty()
                || req
                    .azure_client_secret
                    .as_deref()
                    .unwrap_or("")
                    .trim()
                    .is_empty())
        {
            return "❌ **Incomplete Azure Service Principal credentials**\n\n\
                    Provide all three of `azure_tenant_id`, `azure_client_id`, and `azure_client_secret` together."
                .to_string();
        }
        let mut body = serde_json::Map::new();
        let mut updated_fields = Vec::new();
        if let Some(access) = req.access_key.as_deref().filter(|s| !s.is_empty()) {
            body.insert("access".to_string(), serde_json::json!(access));
            updated_fields.push("access_key");
        }
        if let Some(secret) = req.secret_key.as_deref().filter(|s| !s.is_empty()) {
            body.insert("secret".to_string(), serde_json::json!(secret));
            updated_fields.push("secret_key");
        }
        if let Some(aws_role) = req.aws_role {
            body.insert("awsrole".to_string(), serde_json::json!(aws_role));
            updated_fields.push("aws_role");
        }
        if let Some(token_file) = req
            .aws_role_web_identity_token_file
            .as_deref()
            .filter(|s| !s.is_empty())
        {
            body.insert(
                "awsroleWebIdentity".to_string(),
                serde_json::json!(token_file),
            );
            updated_fields.push("aws_role_web_identity_token_file");
        }
        if let Some(arn) = req.aws_role_arn.as_deref().filter(|s| !s.is_empty()) {
            body.insert("awsroleARN".to_string(), serde_json::json!(arn));
            updated_fields.push("aws_role_arn");
        }
        if any_azure {
            body.insert(
                "azSP".to_string(),
                serde_json::json!({
                    "TenantID": req.azure_tenant_id.as_deref().unwrap_or(""),
                    "ClientID": req.azure_client_id.as_deref().unwrap_or(""),
                    "ClientSecret": req.azure_client_secret.as_deref().unwrap_or(""),
                }),
            );
            updated_fields.push("azure_service_principal");
        }
        if let Some(creds) = req.creds_json_base64.as_deref().filter(|s| !s.is_empty()) {
            body.insert("creds".to_string(), serde_json::json!(creds));
            updated_fields.push("creds_json_base64");
        }
        if body.is_empty() {
            return "❌ **No tier credentials provided**\n\n\
                    Provide at least one credential field (such as access_key/secret_key, aws_role, Azure Service Principal, or creds_json_base64)."
                .to_string();
        }
        let path = format!("/rustfs/admin/v3/tier/{tier}");
        let value = match self
            .admin_post(&path, &serde_json::Value::Object(body))
            .await
        {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to update credentials of tier '{}'", req.tier_name),
                    e,
                );
            }
        };
        let fields = vec![
            ("Tier", req.tier_name.clone()),
            ("Updated Fields", updated_fields.join(", ")),
        ];
        let mut text = Self::admin_json_answer("Remote tier credentials updated!", fields, &value);
        text.push_str(
            "\nℹ️ **Note:** Secret values were sent to the server once and are not echoed back.",
        );
        text
    }

    #[tool(
        description = "Admin: run a deletion-safety diagnostic check for one remote storage tier before removing it (reports referencing buckets/rules or pending cleanup). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_tier_deletion_check(
        &self,
        Parameters(req): Parameters<AdminTierNameRequest>,
    ) -> String {
        let tier = match Self::admin_path_segment(&req.tier_name, "tier name") {
            Ok(tier) => tier,
            Err(refusal) => return refusal,
        };
        let path = format!("/rustfs/admin/v3/tier/{tier}/deletion-check");
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to run deletion check for tier '{}'", req.tier_name),
                    e,
                );
            }
        };
        let fields = vec![("Tier", req.tier_name.clone())];
        Self::admin_json_answer("Tier deletion check completed!", fields, &value)
    }

    #[tool(
        description = "Admin: trigger a retry of deferred free-version cleanup on one remote storage tier. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_tier_cleanup_retry(
        &self,
        Parameters(req): Parameters<AdminTierNameRequest>,
    ) -> String {
        let tier = match Self::admin_path_segment(&req.tier_name, "tier name") {
            Ok(tier) => tier,
            Err(refusal) => return refusal,
        };
        let path = format!("/rustfs/admin/v3/tier/{tier}/cleanup-retry");
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.post_empty(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to retry cleanup for tier '{}'", req.tier_name),
                    e,
                );
            }
        };
        let fields = vec![("Tier", req.tier_name.clone())];
        Self::admin_json_answer("Tier cleanup retry accepted!", fields, &value)
    }

    #[tool(
        description = "Admin: clear ALL remote storage tier configurations from the cluster (requires the server's confirmation_token as the 'rand' query parameter; optionally set force=true). Destructive cluster-wide operation. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true)
    )]
    pub async fn admin_tier_clear(
        &self,
        Parameters(req): Parameters<AdminTierClearRequest>,
    ) -> String {
        let token = req.confirmation_token.trim();
        if token.is_empty() {
            return "❌ **Missing confirmation_token**\n\n\
                    Clearing all tiers requires the server's confirmation token (sent as the `rand` query parameter)."
                .to_string();
        }
        let mut path = format!(
            "/rustfs/admin/v3/tier/clear?rand={}",
            urlencoding::encode(token)
        );
        if let Some(force) = req.force {
            path.push_str(&format!("&force={force}"));
        }
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.post_empty(&path).await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to clear all remote tiers", e),
        };
        let fields = vec![
            ("Cleared", "all remote tiers".to_string()),
            ("Force", req.force.unwrap_or(false).to_string()),
        ];
        Self::admin_json_answer("All remote tiers cleared!", fields, &value)
    }

    #[tool(
        description = "Admin: configure the remote replication target a bucket replicates into (endpoint, credentials, remote bucket). The remote credentials travel in this call and are never echoed back. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_set_remote_target(
        &self,
        Parameters(req): Parameters<AdminSetRemoteTargetRequest>,
    ) -> String {
        let bucket = match Self::admin_bucket_segment(&req.bucket_name) {
            Ok(bucket) => bucket,
            Err(refusal) => return refusal,
        };
        let target_type = req
            .target_type
            .as_deref()
            .map(str::trim)
            .filter(|target_type| !target_type.is_empty())
            .unwrap_or("replication");
        if target_type != "replication" && target_type != "ilm" {
            return format!(
                "❌ **Unsupported target type '{target_type}'**\n\n\
                 A remote target serves either 'replication' (bucket replication) or 'ilm' \
                 (lifecycle transition)."
            );
        }
        let update = req.update.unwrap_or(false);
        let arn = req.arn.as_deref().map(str::trim).unwrap_or("");
        if update && arn.is_empty() {
            return "❌ **Updating a remote target needs arn**\n\n\
                    Set arn to the target's ARN (admin_list_remote_targets reports them) when \
                    update is true."
                .to_string();
        }
        let endpoint = req.endpoint.trim();
        let target_bucket = req.target_bucket.trim();
        let access_key = req.access_key.as_deref().map(str::trim).unwrap_or("");
        let secret_key = req.secret_key.as_deref().map(str::trim).unwrap_or("");
        let session_token = req.session_token.as_deref().map(str::trim).unwrap_or("");
        let region = req
            .region
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());
        let storage_class = req
            .storage_class
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());

        let connection_requested = !endpoint.is_empty()
            || !target_bucket.is_empty()
            || req.access_key.is_some()
            || req.secret_key.is_some()
            || req.session_token.is_some()
            || req.secure.is_some()
            || req.skip_tls_verify.is_some()
            || req.ca_cert_pem.is_some();
        let set_connection = !update || connection_requested;
        if set_connection && (access_key.is_empty() || secret_key.is_empty()) {
            return "❌ **Missing remote credentials**. Set both access_key and secret_key when creating a target or replacing its connection."
                .to_string();
        }
        if set_connection && (endpoint.is_empty() || target_bucket.is_empty()) {
            return "❌ **Missing remote connection settings**. Set both endpoint and target_bucket when creating a target or replacing its connection."
                .to_string();
        }
        if update && (region.is_some() || storage_class.is_some()) {
            return "❌ **region and storage_class are creation-only settings**. RustFS does not update them on an existing target."
                .to_string();
        }

        let mut query = format!("bucket={bucket}");
        if update {
            query.push_str("&update=true");
            let mut groups = [
                (set_connection, "&creds=true"),
                (req.replication_sync.is_some(), "&sync=true"),
                (req.disable_proxy.is_some(), "&proxy=true"),
                (req.bandwidth_limit.is_some(), "&bandwidth=true"),
                (req.path.is_some(), "&path=true"),
            ]
            .into_iter()
            .filter_map(|(selected, flag)| selected.then_some(flag))
            .peekable();
            if groups.peek().is_none() {
                return "❌ **No remote target changes requested**. Supply a connection, sync, proxy, bandwidth, or path setting to update."
                    .to_string();
            }
            query.extend(groups);
        }
        let path = format!("/rustfs/admin/v3/set-remote-target?{query}");

        let mut body = serde_json::Map::new();
        body.insert(
            "type".into(),
            serde_json::Value::String(target_type.to_string()),
        );
        body.insert("api".into(), serde_json::Value::String("s3v4".to_string()));
        if update {
            body.insert("arn".into(), serde_json::Value::String(arn.to_string()));
        }
        if set_connection {
            let secure = req.secure.unwrap_or_else(|| {
                endpoint
                    .split_once("://")
                    .is_some_and(|(scheme, _)| scheme.eq_ignore_ascii_case("https"))
            });
            body.insert(
                "endpoint".into(),
                serde_json::Value::String(endpoint.to_string()),
            );
            body.insert(
                "targetbucket".into(),
                serde_json::Value::String(target_bucket.to_string()),
            );
            body.insert(
                "credentials".into(),
                remote_target_credentials(access_key, secret_key, session_token),
            );
            body.insert("secure".into(), serde_json::Value::Bool(secure));
        }
        if let Some(path_style) = req.path.as_deref() {
            body.insert(
                "path".into(),
                serde_json::Value::String(path_style.trim().to_string()),
            );
        }
        if let Some(region) = region {
            body.insert(
                "region".into(),
                serde_json::Value::String(region.to_string()),
            );
        }
        if let Some(bandwidth) = req.bandwidth_limit {
            body.insert("bandwidthlimit".into(), serde_json::Value::from(bandwidth));
        }
        if let Some(sync) = req.replication_sync {
            body.insert("replicationSync".into(), serde_json::Value::Bool(sync));
        }
        if let Some(storage_class) = storage_class {
            body.insert(
                "storageclass".into(),
                serde_json::Value::String(storage_class.to_string()),
            );
        }
        if let Some(skip) = req.skip_tls_verify {
            body.insert("skipTlsVerify".into(), serde_json::Value::Bool(skip));
        }
        if let Some(ca) = req.ca_cert_pem.as_deref().filter(|ca| !ca.is_empty()) {
            body.insert(
                "caCertPem".into(),
                serde_json::Value::String(ca.to_string()),
            );
        }
        if let Some(disable_proxy) = req.disable_proxy {
            body.insert(
                "disableProxy".into(),
                serde_json::Value::Bool(disable_proxy),
            );
        }

        let value = match self
            .admin_put(&path, &serde_json::Value::Object(body))
            .await
        {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to configure the remote target of bucket '{}'",
                        req.bucket_name
                    ),
                    e,
                );
            }
        };
        let mut fields = vec![
            ("Bucket", req.bucket_name.clone()),
            (
                "ARN",
                value
                    .as_str()
                    .map(str::to_string)
                    .unwrap_or_else(|| "?".into()),
            ),
            ("Mode", if update { "update" } else { "create" }.to_string()),
        ];
        if set_connection {
            fields.extend([
                ("Endpoint", endpoint.to_string()),
                ("Target Bucket", target_bucket.to_string()),
            ]);
        }
        let mut text = Self::admin_json_answer("Remote target configured!", fields, &value);
        if set_connection {
            text.push_str("\nℹ️ **Note:** Remote credentials are sent to the server and omitted from this answer.");
        }
        if !update {
            text.push_str(
                "\nℹ️ **Note:** Point a bucket replication rule at the ARN with put_bucket_replication. The source bucket must have versioning enabled.",
            );
        }
        text
    }

    #[tool(
        description = "Admin: remove one of a bucket's remote replication targets by ARN. Replication rules still referencing the ARN must be removed first. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_remove_remote_target(
        &self,
        Parameters(req): Parameters<AdminRemoveRemoteTargetRequest>,
    ) -> String {
        let bucket = match Self::admin_bucket_segment(&req.bucket_name) {
            Ok(bucket) => bucket,
            Err(refusal) => return refusal,
        };
        let arn = req.arn.trim();
        if arn.is_empty() {
            return "❌ **Missing arn**\n\n\
                    Set arn to the target's ARN (admin_list_remote_targets reports them)."
                .to_string();
        }
        let path = format!(
            "/rustfs/admin/v3/remove-remote-target?bucket={bucket}&arn={}",
            urlencoding::encode(arn)
        );
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.delete_json(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to remove the remote target of bucket '{}'",
                        req.bucket_name
                    ),
                    e,
                );
            }
        };
        let fields = vec![
            ("Bucket", req.bucket_name.clone()),
            ("Removed", arn.to_string()),
        ];
        let mut text = Self::admin_json_answer("Remote target removed!", fields, &value);
        text.push_str(
            "\nℹ️ **Note:** The server refuses to remove a target that replication rules still \
             reference - remove those rules with put_bucket_replication first.",
        );
        text
    }

    #[tool(
        description = "Admin: show the replication metrics of one bucket (replicated, replica, failed, queued, per-target counters). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_replication_metrics(
        &self,
        Parameters(req): Parameters<AdminBucketRequest>,
    ) -> String {
        let bucket = match Self::admin_bucket_segment(&req.bucket_name) {
            Ok(bucket) => bucket,
            Err(refusal) => return refusal,
        };
        let path = format!("/rustfs/admin/v3/replicationmetrics?bucket={bucket}");
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to read the replication metrics of bucket '{}'",
                        req.bucket_name
                    ),
                    e,
                );
            }
        };
        let stat = |pointer: &str, unit: &str| {
            value
                .pointer(pointer)
                .and_then(|v| v.as_f64())
                .map(|number| format!("{number} {unit}"))
                .unwrap_or_else(|| "?".into())
        };
        let coverage = match (
            value.get("observed_node_count").and_then(|v| v.as_u64()),
            value.get("expected_node_count").and_then(|v| v.as_u64()),
            value.get("cluster_complete").and_then(|v| v.as_bool()),
        ) {
            (Some(observed), Some(expected), Some(complete)) if complete => {
                format!("{observed} of {expected} nodes (cluster complete)")
            }
            (Some(observed), Some(expected), _) => {
                format!("{observed} of {expected} nodes (partial)")
            }
            _ => "?".to_string(),
        };
        let fields = vec![
            ("Bucket", req.bucket_name.clone()),
            ("Replicated", stat("/replicationCount", "object(s)")),
            (
                "Replicated (bytes)",
                stat("/completedReplicationSize", "bytes"),
            ),
            ("Replica (incoming)", stat("/replicaCount", "object(s)")),
            ("Failed", stat("/failed/totals/count", "object(s)")),
            ("Failed (bytes)", stat("/failed/totals/bytes", "bytes")),
            ("Queued Now", stat("/queued/curr/count", "object(s)")),
            ("Coverage", coverage),
        ];
        let mut lines = String::new();
        if let Some(targets) = value.get("Stats").and_then(|v| v.as_object()) {
            for (arn, target) in targets {
                let replicated = target
                    .get("replicationCount")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into());
                let failed = target
                    .pointer("/failed/totals/count")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into());
                let failed_size = target
                    .pointer("/failed/totals/bytes")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into());
                lines.push_str(&format!(
                    "• {arn}: replicated {replicated}, failed {failed} ({failed_size} bytes)\n"
                ));
            }
        }
        let mut text = Self::admin_json_answer("Replication metrics retrieved!", fields, &value);
        if !lines.is_empty() {
            text.push_str(&format!("\n**Per-target:**\n{lines}"));
        }
        text
    }

    #[tool(
        description = "Admin: list the object versions of one bucket whose replication is still pending or has failed (a scan of up to 10000 versions). Read-only despite being a POST on the wire. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_replication_diff(
        &self,
        Parameters(req): Parameters<AdminReplicationDiffRequest>,
    ) -> String {
        let bucket = match Self::admin_bucket_segment(&req.bucket_name) {
            Ok(bucket) => bucket,
            Err(refusal) => return refusal,
        };
        let path = format!("/rustfs/admin/v3/replication/diff?bucket={bucket}&aggregate=true");
        // The prefix travels in the JSON body - the shape the handler keeps
        // for RustFS clients - so it never doubles up in the query.
        let body = serde_json::json!({ "prefix": req.prefix.as_deref().unwrap_or("") });
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.post_json(&path, &body).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to compute the replication diff of bucket '{}'",
                        req.bucket_name
                    ),
                    e,
                );
            }
        };
        let prefix_label = match req.prefix.as_deref().map(str::trim) {
            Some(prefix) if !prefix.is_empty() => prefix.to_string(),
            _ => "the whole bucket".to_string(),
        };
        let entries = value.get("Entries").and_then(|v| v.as_array());
        let fields = vec![
            ("Bucket", req.bucket_name.clone()),
            ("Scanned Prefix", prefix_label),
            (
                "Pending/Failed Versions",
                entries
                    .map(|entries| entries.len().to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Versions Scanned",
                value
                    .get("ScannedVersions")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Complete Scan",
                match value.get("IsTruncated").and_then(|v| v.as_bool()) {
                    Some(false) => "yes".to_string(),
                    Some(true) => "no (scan hit the server's version cap)".to_string(),
                    None => "?".to_string(),
                },
            ),
        ];
        let mut lines = String::new();
        let mut omitted = 0;
        if let Some(entries) = entries {
            for (index, entry) in entries.iter().enumerate() {
                let object = entry.get("object").and_then(|v| v.as_str()).unwrap_or("?");
                let version = entry
                    .get("versionId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("-");
                let status = entry.get("rStatus").and_then(|v| v.as_str()).unwrap_or("?");
                let size = Self::admin_number(entry, "Size", "?");
                let line = format!("• {object} (version {version}): {status}, {size} bytes\n");
                if line.len() > MAX_ADMIN_RAW_JSON_BYTES - lines.len() {
                    omitted = entries.len() - index;
                    break;
                }
                lines.push_str(&line);
            }
        }
        let mut text = Self::admin_json_answer("Replication diff retrieved!", fields, &value);
        if !lines.is_empty() {
            text.push_str(&format!("\n**Pending/failed versions:**\n{lines}"));
        }
        if omitted > 0 {
            let _ = writeln!(
                text,
                "\nPreview entries omitted: {omitted}. Use a narrower prefix to see more."
            );
        }
        if value.get("IsTruncated").and_then(|v| v.as_bool()) == Some(true) {
            text.push_str(
                "\nℹ️ **Note:** The scan stopped at the server's version cap, so the diff is \
                 partial - re-run it with a narrower prefix.",
            );
        }
        text
    }

    #[tool(
        description = "Admin: show the failed-replication backlog (MRF) of one bucket (per-target failed and durable recovery totals, queue health). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_replication_mrf(
        &self,
        Parameters(req): Parameters<AdminBucketRequest>,
    ) -> String {
        let bucket = match Self::admin_bucket_segment(&req.bucket_name) {
            Ok(bucket) => bucket,
            Err(refusal) => return refusal,
        };
        let path = format!("/rustfs/admin/v3/replication/mrf?bucket={bucket}&aggregate=true");
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to read the replication backlog of bucket '{}'",
                        req.bucket_name
                    ),
                    e,
                );
            }
        };
        let available = |name: &str| value.get(name).and_then(|v| v.as_bool()) == Some(true);
        let runtime_available = available("RuntimeStatsAvailable");
        let durable_available = available("DurableBacklogAvailable");
        let per_target_durable_available =
            durable_available && available("PerTargetDurableEntriesAvailable");
        let counters = |count: &str, size: &str, available| {
            if available {
                format!(
                    "{} object(s), {} bytes",
                    Self::admin_number(&value, count, "unknown"),
                    Self::admin_number(&value, size, "unknown"),
                )
            } else {
                "unknown".to_string()
            }
        };
        let coverage = match (
            value.get("ObservedNodeCount").and_then(|v| v.as_u64()),
            value.get("ExpectedNodeCount").and_then(|v| v.as_u64()),
            value.get("ClusterComplete").and_then(|v| v.as_bool()),
        ) {
            (Some(observed), Some(expected), Some(complete)) if complete => {
                format!("{observed} of {expected} nodes (cluster complete)")
            }
            (Some(observed), Some(expected), _) => {
                format!("{observed} of {expected} nodes (partial)")
            }
            _ => "?".to_string(),
        };
        let fields = vec![
            ("Bucket", req.bucket_name.clone()),
            (
                "Failed",
                counters("TotalFailedCount", "TotalFailedSize", runtime_available),
            ),
            (
                "Queued",
                counters("QueuedCount", "QueuedSize", runtime_available),
            ),
            (
                "Durable Backlog",
                counters("DurableCount", "DurableSize", durable_available),
            ),
            ("Coverage", coverage),
        ];
        let mut lines = String::new();
        if let Some(targets) = value.get("Targets").and_then(|v| v.as_array()) {
            for target in targets {
                let arn = target.get("ARN").and_then(|v| v.as_str()).unwrap_or("?");
                let failed = if runtime_available {
                    Self::admin_number(target, "FailedCount", "unknown")
                } else {
                    "unknown".to_string()
                };
                let durable = if per_target_durable_available {
                    Self::admin_number(target, "DurableCount", "unknown")
                } else {
                    "unknown".to_string()
                };
                lines.push_str(&format!("• {arn}: failed {failed}, durable {durable}\n"));
            }
        }
        let mut text = Self::admin_json_answer("Replication backlog retrieved!", fields, &value);
        if !lines.is_empty() {
            text.push_str(&format!("\n**Per-target:**\n{lines}"));
        }
        if !runtime_available {
            text.push_str("\nℹ️ **Note:** Runtime replication statistics are unavailable.");
        }
        if !durable_available {
            text.push_str("\nℹ️ **Note:** The durable backlog ledger is unavailable.");
        } else if !per_target_durable_available {
            text.push_str("\nℹ️ **Note:** Durable backlog entries cannot all be attributed to individual targets.");
        }
        text
    }

    #[tool(
        description = "Admin: configure a notification target instance (webhook, Kafka, AMQP, MQTT, MySQL, NATS, PostgreSQL, Redis, or Pulsar) that bucket notification rules deliver into. The keys are validated against the target type and the target is enabled; secret values travel in this call and are never echoed back. Needs --enable-admin and admin-grade credentials; the notify module must be enabled on the server (RUSTFS_NOTIFY_ENABLE=true)",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_set_notification_target(
        &self,
        Parameters(req): Parameters<AdminSetTargetRequest>,
    ) -> String {
        let (target_type, target_name) =
            match Self::admin_target_segments(&req.target_type, &req.target_name) {
                Ok(segments) => segments,
                Err(refusal) => return refusal,
            };
        let path = format!("/rustfs/admin/v3/target/{target_type}/{target_name}");
        let body = target_key_values_body(&req.key_values);
        let value = match self.admin_put(&path, &body).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to configure the {} target '{}'",
                        req.target_type, req.target_name
                    ),
                    e,
                );
            }
        };
        let fields = vec![
            ("Target", req.target_name.clone()),
            ("Type", req.target_type.clone()),
            ("Keys", target_keys_line(&req.key_values)),
        ];
        let mut text = Self::admin_json_answer("Notification target configured!", fields, &value);
        text.push_str(
            "\nℹ️ **Note:** The values were sent to the server once and are not echoed back. \
             The server enables the target (the 'enable' key is set to on) and validates the \
             keys against the target type. A target managed by environment variables cannot \
             be changed here. Reference its ARN (admin_list_notification_arns) in \
             put_bucket_notification rules.",
        );
        text
    }

    #[tool(
        description = "Admin: remove a notification target instance. Bucket notification rules still delivering into it stop working. Needs --enable-admin and admin-grade credentials; the notify module must be enabled on the server (RUSTFS_NOTIFY_ENABLE=true)",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_remove_notification_target(
        &self,
        Parameters(req): Parameters<AdminTargetNameRequest>,
    ) -> String {
        let (target_type, target_name) =
            match Self::admin_target_segments(&req.target_type, &req.target_name) {
                Ok(segments) => segments,
                Err(refusal) => return refusal,
            };
        let path = format!("/rustfs/admin/v3/target/{target_type}/{target_name}/reset");
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.delete_json(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to remove the {} target '{}'",
                        req.target_type, req.target_name
                    ),
                    e,
                );
            }
        };
        let fields = vec![
            ("Target", req.target_name.clone()),
            ("Type", req.target_type.clone()),
            ("Removed", "yes".to_string()),
        ];
        let mut text = Self::admin_json_answer("Notification target removed!", fields, &value);
        text.push_str(
            "\nℹ️ **Note:** Bucket notification rules that deliver into this target must be \
             updated (put_bucket_notification). The server refuses changes to a target \
             managed by environment variables.",
        );
        text
    }

    #[tool(
        description = "Admin: list the audit targets configured on the server (webhook, Kafka, AMQP, ...) with their health and configuration source. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_list_audit_targets(&self) -> String {
        let value = match self.admin_get("/rustfs/admin/v3/audit/target/list").await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to list the audit targets", e),
        };
        let mut lines = String::new();
        if let Some(endpoints) = value.get("audit_endpoints").and_then(|v| v.as_array()) {
            for endpoint in endpoints {
                let name = endpoint
                    .get("account_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?");
                let service = endpoint
                    .get("service")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?");
                let status = endpoint
                    .get("status")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?");
                let reason = endpoint
                    .get("health_reason")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?");
                let source = endpoint
                    .get("source")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?");
                lines.push_str(&format!(
                    "• {name} ({service}): {status} - {reason} [{source}]\n"
                ));
            }
        }
        let fields = vec![(
            "Audit Targets",
            value
                .get("audit_endpoints")
                .and_then(|v| v.as_array())
                .map(|a| a.len().to_string())
                .unwrap_or_else(|| "?".into()),
        )];
        let mut text = Self::admin_json_answer("Audit targets listed!", fields, &value);
        if !lines.is_empty() {
            text.push_str(&format!("\n**Endpoints:**\n{lines}"));
        }
        text
    }

    #[tool(
        description = "Admin: configure an audit target instance (webhook, Kafka, AMQP, MQTT, NATS, or Pulsar) the server ships audit logs to. The keys are validated against the target type and the target is enabled; secret values travel in this call and are never echoed back. Needs --enable-admin and admin-grade credentials; the audit module must be enabled on the server (RUSTFS_AUDIT_ENABLE=true)",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_set_audit_target(
        &self,
        Parameters(req): Parameters<AdminSetTargetRequest>,
    ) -> String {
        let (target_type, target_name) =
            match Self::admin_target_segments(&req.target_type, &req.target_name) {
                Ok(segments) => segments,
                Err(refusal) => return refusal,
            };
        let path = format!("/rustfs/admin/v3/audit/target/{target_type}/{target_name}");
        let body = target_key_values_body(&req.key_values);
        let value = match self.admin_put(&path, &body).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to configure the {} target '{}'",
                        req.target_type, req.target_name
                    ),
                    e,
                );
            }
        };
        let fields = vec![
            ("Target", req.target_name.clone()),
            ("Type", req.target_type.clone()),
            ("Keys", target_keys_line(&req.key_values)),
        ];
        let mut text = Self::admin_json_answer("Audit target configured!", fields, &value);
        text.push_str(
            "\nℹ️ **Note:** The values were sent to the server once and are not echoed back. \
             The server enables the target (the 'enable' key is set to on) and validates the \
             keys against the target type. A target managed by environment variables cannot \
             be changed here. Verify it with admin_list_audit_targets.",
        );
        text
    }

    #[tool(
        description = "Admin: remove an audit target instance, so the server stops shipping audit logs to it. The server's removal route carries the reset suffix. Needs --enable-admin and admin-grade credentials; the audit module must be enabled on the server (RUSTFS_AUDIT_ENABLE=true)",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_remove_audit_target(
        &self,
        Parameters(req): Parameters<AdminTargetNameRequest>,
    ) -> String {
        let (target_type, target_name) =
            match Self::admin_target_segments(&req.target_type, &req.target_name) {
                Ok(segments) => segments,
                Err(refusal) => return refusal,
            };
        let path = format!("/rustfs/admin/v3/audit/target/{target_type}/{target_name}/reset");
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.delete_json(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to remove the {} target '{}'",
                        req.target_type, req.target_name
                    ),
                    e,
                );
            }
        };
        let fields = vec![
            ("Target", req.target_name.clone()),
            ("Type", req.target_type.clone()),
            ("Removed", "yes".to_string()),
        ];
        let mut text = Self::admin_json_answer("Audit target removed!", fields, &value);
        text.push_str(
            "\nℹ️ **Note:** Audit logs stop flowing to this target. A target managed by \
             environment variables cannot be changed here.",
        );
        text
    }
    #[tool(
        description = "Admin: show the site replication configuration of this site (enabled, site name, peer sites with their deployment IDs, service account, pending lifecycle operations). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_site_replication_info(&self) -> String {
        let value = match self
            .admin_get("/rustfs/admin/v3/site-replication/info")
            .await
        {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to read the site replication info", e),
        };
        let sites = value
            .get("sites")
            .and_then(|v| v.as_array())
            .map(|sites| {
                let mut lines = String::new();
                for site in sites {
                    let name = site.get("name").and_then(|v| v.as_str()).unwrap_or("?");
                    let deployment = site
                        .get("deploymentID")
                        .and_then(|v| v.as_str())
                        .unwrap_or("?");
                    let endpoint = site.get("endpoint").and_then(|v| v.as_str()).unwrap_or("?");
                    lines.push_str(&format!("• {name} ({deployment}) — {endpoint}\n"));
                }
                lines
            })
            .unwrap_or_default();
        let fields = vec![
            (
                "Enabled",
                value
                    .get("enabled")
                    .and_then(|v| v.as_bool())
                    .map(|enabled| enabled.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Site Name",
                value
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Sites",
                value
                    .get("sites")
                    .and_then(|v| v.as_array())
                    .map(|sites| sites.len().to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "API Version",
                value
                    .get("apiVersion")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
        ];
        let mut text = Self::admin_json_answer("Site replication info retrieved!", fields, &value);
        if !sites.is_empty() {
            text.push_str(&format!("\n**Peers:**\n{sites}"));
        }
        let pending = value.get("pendingOperation");
        if pending.is_some_and(|v| !v.is_null()) {
            text.push_str(
                "\n⚠️ **Note:** A lifecycle operation is still pending — while it is, this site \
                 may refuse peer operations. Check the raw JSON for what it is.\n",
            );
        }
        text
    }

    #[tool(
        description = "Admin: show the site replication status of this site against every peer (reachability, per-site metadata summaries, peer errors, replication statistics). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_site_replication_status(&self) -> String {
        let value = match self
            .admin_get("/rustfs/admin/v3/site-replication/status")
            .await
        {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to read the site replication status", e),
        };
        let fields = vec![
            (
                "Enabled",
                value
                    .get("enabled")
                    .and_then(|v| v.as_bool())
                    .map(|enabled| enabled.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Sites",
                value
                    .get("Sites")
                    .and_then(|v| v.as_object())
                    .map(|sites| sites.len().to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Peer Errors",
                value
                    .get("PeerErrors")
                    .and_then(|v| v.as_object())
                    .map(|errors| errors.len().to_string())
                    .unwrap_or_else(|| "0".into()),
            ),
            (
                "Pending Operation",
                if value.get("PendingOperation").is_some_and(|v| !v.is_null()) {
                    "yes".to_string()
                } else {
                    "none".to_string()
                },
            ),
        ];
        Self::admin_json_answer("Site replication status retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: show the metadata the site replication state carries for this site (replicated buckets, IAM policies, users, groups, ILM expiry rules). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_site_replication_metainfo(&self) -> String {
        let value = match self
            .admin_get("/rustfs/admin/v3/site-replication/metainfo")
            .await
        {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to read the site replication metainfo", e),
        };
        let fields = vec![
            (
                "Deployment ID",
                value
                    .get("deploymentID")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            ("Buckets", policy_count(&value["buckets"])),
            ("Policies", policy_count(&value["policies"])),
            ("Users", policy_count(&value["userInfoMap"])),
            ("Groups", policy_count(&value["groupDescMap"])),
        ];
        Self::admin_json_answer("Site replication metainfo retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: report the progress of one site replication repair operation (state, per-site task outcomes) named by the operation ID supplied for execute. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_site_replication_repair_status(
        &self,
        Parameters(req): Parameters<AdminSiteReplicationRepairStatusRequest>,
    ) -> String {
        let operation_id = req.operation_id.trim();
        if operation_id.is_empty() {
            return "❌ **Missing operation ID**\n\n\
                 Pass the operation ID (a UUID) a dry-run or execute answer reported."
                .to_string();
        }
        let path = format!(
            "/rustfs/admin/v3/site-replication/repair/status?operation-id={}",
            urlencoding::encode(operation_id)
        );
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to read the repair status of operation '{operation_id}'"),
                    e,
                );
            }
        };
        let fields = vec![
            ("Operation ID", operation_id.to_string()),
            (
                "Status",
                value
                    .get("status")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Mode",
                value
                    .get("mode")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
        ];
        Self::admin_json_answer("Site replication repair status retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: run one site replication resync operation against a peer site: 'start' resynchronizes every bucket of this site into the peer (large, repeated data transfer), 'cancel' stops an active resync, 'status' reports paginated bucket outcomes. Requires --enable-admin and admin-grade credentials. Disabled when --allowed-buckets is configured",
        annotations(destructive_hint = true)
    )]
    pub async fn admin_site_replication_resync(
        &self,
        Parameters(req): Parameters<AdminSiteReplicationResyncRequest>,
    ) -> String {
        let deployment_id = req.deployment_id.trim();
        if deployment_id.is_empty() {
            return "❌ **Missing deployment ID**\n\n\
                 Pass the deployment ID of the peer site (see admin_site_replication_info)."
                .to_string();
        }
        let operation = req.operation.trim();
        if !matches!(operation, "start" | "cancel" | "status") {
            return format!(
                "❌ **Unsupported resync operation '{operation}'**\n\n\
                 The operation is one of 'start', 'cancel', or 'status'."
            );
        }
        if operation != "status" && (req.continuation_token.is_some() || req.limit.is_some()) {
            return "❌ **Pagination applies to resync status only**.".to_string();
        }
        let mut path = format!("/rustfs/admin/v3/site-replication/resync/op?operation={operation}");
        if let Some(token) = req.continuation_token.as_deref() {
            if token.is_empty() {
                return "❌ **The continuation token cannot be empty**.".to_string();
            }
            write!(path, "&continuationToken={}", urlencoding::encode(token))
                .expect("writing to a String cannot fail");
        }
        if let Some(limit) = req.limit {
            if !(1..=1000).contains(&limit) {
                return "❌ **Resync status limit must be between 1 and 1000**.".to_string();
            }
            write!(path, "&limit={limit}").expect("writing to a String cannot fail");
        }
        // The route addresses the peer by its deployment ID.
        let body = serde_json::json!({ "deploymentID": deployment_id });
        let value = match self.admin_put(&path, &body).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to run the resync operation '{operation}' against peer \
                         '{deployment_id}'"
                    ),
                    e,
                );
            }
        };
        let mut fields = vec![
            ("Peer", deployment_id.to_string()),
            (
                "Operation",
                value
                    .get("op")
                    .and_then(|v| v.as_str())
                    .unwrap_or(operation)
                    .to_string(),
            ),
            (
                "State",
                value
                    .get("state")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Status",
                value
                    .get("status")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Resync ID",
                value
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Failed Buckets",
                value
                    .get("failedBuckets")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "0".into()),
            ),
        ];
        if let Some(token) = value
            .get("nextContinuationToken")
            .and_then(|value| value.as_str())
            .filter(|token| !token.is_empty())
        {
            fields.push(("Next Continuation Token", token.to_string()));
        }
        let mut text = Self::admin_json_answer("Site resync operation answered!", fields, &value);
        if operation == "start" {
            text.push_str(
                "\nℹ️ **Note:** The resync copies every bucket of this site into the peer in the \
                 background. Watch it with operation 'status'; running it again while one is \
                 active is refused.\n",
            );
        }
        text
    }

    #[tool(
        description = "Admin: repair the site replication metadata of this site. Start with mode 'dry-run' (plans the repair and answers a preflight token), then repeat with mode 'execute', that token, and a caller-generated operation UUID. Requires --enable-admin and admin-grade credentials. Disabled when --allowed-buckets is configured",
        annotations(destructive_hint = true)
    )]
    pub async fn admin_site_replication_repair(
        &self,
        Parameters(req): Parameters<AdminSiteReplicationRepairRequest>,
    ) -> String {
        let mode = req.mode.trim();
        if !matches!(mode, "dry-run" | "execute") {
            return format!(
                "❌ **Unsupported repair mode '{mode}'**\n\n\
                 The mode is 'dry-run' or 'execute'."
            );
        }
        let preflight_token = req
            .preflight_token
            .as_deref()
            .map(str::trim)
            .filter(|token| !token.is_empty());
        let operation_id = req
            .operation_id
            .as_deref()
            .map(str::trim)
            .filter(|id| !id.is_empty());
        if mode == "dry-run" && (preflight_token.is_some() || operation_id.is_some()) {
            return "❌ **A dry-run takes no preflight token or operation ID**\n\n\
                 Call it with mode 'dry-run' alone; then run 'execute' with the token it answers."
                .to_string();
        }
        let mut body = serde_json::json!({ "mode": mode });
        if mode == "execute" {
            let Some(token) = preflight_token else {
                return "❌ **Execute needs a preflight token**\n\n\
                     Run a 'dry-run' first and pass the 'preflightToken' it answers."
                    .to_string();
            };
            let Some(operation_id) = operation_id else {
                return "❌ **Execute needs an operation ID**. Supply a UUID you can use to look up the repair if the request times out."
                    .to_string();
            };
            body["preflightToken"] = serde_json::Value::String(token.to_string());
            body["operationId"] = serde_json::Value::String(operation_id.to_string());
        }
        let value = match self
            .admin_put("/rustfs/admin/v3/site-replication/repair", &body)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                let mut text = Self::admin_error(
                    &format!("Failed to run the site replication repair ({mode})"),
                    e,
                );
                if let Some(operation_id) = operation_id {
                    write!(
                        text,
                        "\n**Operation ID:** {operation_id}\nCheck it with admin_site_replication_repair_status before retrying."
                    )
                    .expect("writing to a String cannot fail");
                }
                return text;
            }
        };
        let mut fields = vec![("Mode", mode.to_string())];
        if let Some(operation_id) = operation_id {
            fields.push(("Operation ID", operation_id.to_string()));
        }
        if let Some(status) = value
            .get("status")
            .or_else(|| value.get("Status"))
            .and_then(|v| v.as_str())
        {
            fields.push(("Status", status.to_string()));
        }
        if let Some(token) = value.get("preflightToken").and_then(|v| v.as_str()) {
            fields.push(("Preflight Token", token.to_string()));
        }
        let mut text = Self::admin_json_answer("Site replication repair answered!", fields, &value);
        if mode == "dry-run" {
            text.push_str(
                "\nℹ️ **Note:** Nothing was changed yet. Run this tool again with mode \
                 'execute', this 'preflightToken', and a UUID as operation_id. Keep the UUID \
                 for admin_site_replication_repair_status.\n",
            );
        }
        text
    }
    #[tool(
        description = "Admin: read the current server config entries of one subsystem, optionally of one named target (key like notify_webhook or notify_webhook:primary). The server shows sensitive values as *redacted*. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_get_config_kv(
        &self,
        Parameters(req): Parameters<AdminGetConfigKvRequest>,
    ) -> String {
        let key = req.key.trim();
        if !valid_config_component(key) {
            return "❌ **Invalid config key**\n\n\
                    Give the subsystem to read, optionally with a target such as \
                    notify_webhook:primary - a single word with no whitespace, quotes, \
                    backslashes, or '='. admin_help_config_kv lists the subsystems."
                .to_string();
        }
        let path = format!(
            "/rustfs/admin/v3/get-config-kv?key={}",
            urlencoding::encode(key)
        );
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let text = match admin.get_text(&path).await {
            Ok(text) => text,
            Err(e) => {
                return Self::admin_error(&format!("Failed to read the config of '{key}'"), e);
            }
        };
        let mut fields = vec![("Subsystem", key.to_string())];
        if text.contains("*redacted*") {
            fields.push((
                "Redaction",
                "The server masks sensitive values; this answer carries them only masked"
                    .to_string(),
            ));
        }
        Self::admin_text_answer("Config retrieved!", fields, &text)
    }

    #[tool(
        description = "Admin: set one or more entries of a server config subsystem (subsystem + optional target + key/value settings). Dynamic subsystems apply at once; the previous configuration is kept as a history entry admin_restore_config_history can roll back to. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_set_config_kv(
        &self,
        Parameters(req): Parameters<AdminSetConfigKvRequest>,
    ) -> String {
        let subsystem = req.subsystem.trim();
        if !valid_config_component(subsystem) {
            return "❌ **Invalid config subsystem**\n\n\
                    Give the subsystem to change as a single word with no whitespace, \
                    quotes, backslashes, or '=' (e.g. notify_webhook) - \
                    admin_help_config_kv lists the subsystems and their keys."
                .to_string();
        }
        if let Some(target) = req.target.as_deref().map(str::trim).filter(|target| {
            !target.is_empty()
                && *target != "default"
                && *target != "_"
                && !valid_config_component(target)
        }) {
            return format!(
                "❌ **Invalid config target '{target}'**\n\n\
                 A target is a single word with no whitespace, quotes, backslashes, \
                 or '=' - a crafted one could reach other targets' settings."
            );
        }
        if req.settings.is_empty() {
            return "❌ **No settings to apply**\n\n\
                    Give at least one key/value pair in settings, e.g. \
                    {\"enable\": \"on\"}. Removing entries is admin_delete_config_kv's job."
                .to_string();
        }
        if let Some((bad_key, _bad_value)) = req.settings.iter().find(|(key, value)| {
            !valid_config_component(key) || value.chars().any(char::is_control)
        }) {
            return format!(
                "❌ **Invalid config key '{}'**\n\n\
                 Keys are single words without whitespace, quotes, backslashes, or '=' \
                 (the content belongs into the value), and a value carries no control \
                 characters such as line breaks: one of the two would turn this entry \
                 into another directive.",
                bad_key.escape_debug()
            );
        }
        let scope = config_scope(subsystem, req.target.as_deref());
        let pairs = req
            .settings
            .iter()
            .map(|(key, value)| format_kv_pair(key, value))
            .collect::<Vec<_>>();
        let directives = format!("{scope} {}", pairs.join(" "));
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin
            .put_text("/rustfs/admin/v3/set-config-kv", &directives)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(&format!("Failed to set the config of '{scope}'"), e);
            }
        };
        let fields = vec![
            ("Subsystem", scope.clone()),
            (
                "Set",
                req.settings.keys().cloned().collect::<Vec<_>>().join(", "),
            ),
        ];
        let mut text = Self::admin_json_answer("Config updated!", fields, &value);
        text.push_str(
            "\nℹ️ **Note:** Dynamic subsystems (notifications, scanner, storage class, ...) \
             apply at once; the rest takes effect after a restart. The configuration as it \
             was is kept as a config history entry - roll back with \
             admin_restore_config_history.",
        );
        text
    }

    #[tool(
        description = "Admin: delete entries of a server config subsystem target; without keys the whole target's entries are deleted, reverting it to its defaults. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_delete_config_kv(
        &self,
        Parameters(req): Parameters<AdminDeleteConfigKvRequest>,
    ) -> String {
        let subsystem = req.subsystem.trim();
        if !valid_config_component(subsystem) {
            return "❌ **Invalid config subsystem**\n\n\
                    Give the subsystem to change as a single word with no whitespace, \
                    quotes, backslashes, or '=' (e.g. notify_webhook)."
                .to_string();
        }
        if let Some(target) = req.target.as_deref().map(str::trim).filter(|target| {
            !target.is_empty()
                && *target != "default"
                && *target != "_"
                && !valid_config_component(target)
        }) {
            return format!(
                "❌ **Invalid config target '{target}'**\n\n\
                 A target is a single word with no whitespace, quotes, backslashes, \
                 or '=' - a crafted one could reach other targets' settings."
            );
        }
        let keys = req.keys.unwrap_or_default();
        for key in &keys {
            if !valid_config_component(key) {
                return format!(
                    "❌ **Invalid config key '{key}'**\n\n\
                     Keys are single words without whitespace, quotes, backslashes, or '='. \
                     Omit keys entirely to delete the whole subsystem target."
                );
            }
        }
        let scope = config_scope(subsystem, req.target.as_deref());
        let directives = if keys.is_empty() {
            scope.clone()
        } else {
            format!("{scope} {}", keys.join(" "))
        };
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin
            .delete_with_text_body("/rustfs/admin/v3/del-config-kv", &directives)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(&format!("Failed to delete the config of '{scope}'"), e);
            }
        };
        let fields = vec![
            ("Subsystem", scope),
            (
                "Deleted",
                if keys.is_empty() {
                    "the whole target: every entry is back at its default".to_string()
                } else {
                    format!("{} (back at their defaults)", keys.join(", "))
                },
            ),
        ];
        let mut text = Self::admin_json_answer("Config entries deleted!", fields, &value);
        if keys.is_empty() {
            text.push_str(
                "\nℹ️ **Note:** The whole target's configuration was deleted - the subsystem \
                 target runs on its defaults again. Set the entries again with \
                 admin_set_config_kv, or roll the change back with admin_restore_config_history.",
            );
        }
        text
    }

    #[tool(
        description = "Admin: show the server config help - the keys, types, and defaults one subsystem takes (sub_system + optional key), or the list of subsystems this server takes when sub_system is omitted. With env=true the RUSTFS_... environment variables are named instead. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_help_config_kv(
        &self,
        Parameters(req): Parameters<AdminHelpConfigKvRequest>,
    ) -> String {
        let mut query = Vec::new();
        if let Some(sub_system) = req
            .sub_system
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            query.push(format!("subSys={}", urlencoding::encode(sub_system)));
        }
        if let Some(key) = req.key.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            query.push(format!("key={}", urlencoding::encode(key)));
        }
        if req.env {
            query.push("env=true".to_string());
        }
        let path = if query.is_empty() {
            "/rustfs/admin/v3/help-config-kv".to_string()
        } else {
            format!("/rustfs/admin/v3/help-config-kv?{}", query.join("&"))
        };
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to read the config help", e),
        };
        let fields = vec![
            (
                "Sub-system",
                value
                    .get("subSys")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or("all this server takes")
                    .to_string(),
            ),
            (
                "Description",
                value
                    .get("description")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Multiple targets",
                value
                    .get("multipleTargets")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
        ];
        let mut entries = String::new();
        if let Some(keys_help) = value.get("keysHelp").and_then(|v| v.as_array()) {
            for entry in keys_help {
                let key = entry.get("key").and_then(|v| v.as_str()).unwrap_or("?");
                let type_name = entry.get("type").and_then(|v| v.as_str()).unwrap_or("?");
                let optional = entry
                    .get("optional")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let description = entry
                    .get("description")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?");
                // The top-level help lists subsystems, which carry no type.
                let shape = if type_name.is_empty() {
                    String::new()
                } else {
                    format!(" ({type_name}{})", if optional { ", optional" } else { "" })
                };
                entries.push_str(&format!("• {key}{shape}: {description}\n"));
            }
        }
        let mut text = Self::admin_json_answer("Config help retrieved!", fields, &value);
        if !entries.is_empty() {
            text.push_str(&format!("\n**Keys:**\n{entries}"));
        }
        text
    }

    #[tool(
        description = "Admin: list the server config history - the snapshots the server records before every config change, from which admin_restore_config_history rolls back. Each entry names its RestoreID and creation time. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_list_config_history(
        &self,
        Parameters(req): Parameters<AdminListConfigHistoryRequest>,
    ) -> String {
        let path = format!(
            "/rustfs/admin/v3/list-config-history-kv?count={}",
            req.count
        );
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to list the config history", e),
        };
        let mut entries = String::new();
        if let Some(list) = value.as_array() {
            for entry in list {
                let restore_id = entry
                    .get("RestoreID")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?");
                let create_time = entry
                    .get("CreateTime")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?");
                entries.push_str(&format!("• {restore_id} (recorded {create_time})\n"));
            }
        }
        let fields = vec![(
            "Entries",
            value
                .as_array()
                .map(|a| a.len().to_string())
                .unwrap_or_else(|| "?".into()),
        )];
        let mut text = Self::admin_json_answer("Config history listed!", fields, &value);
        if !entries.is_empty() {
            text.push_str(&format!("\n**History:**\n{entries}"));
        }
        text.push_str(
            "\nℹ️ **Note:** Each entry's Data field carries the configuration it restores, \
             with sensitive values shown as *redacted*. Roll back to one with \
             admin_restore_config_history; clear snapshots with admin_clear_config_history.",
        );
        text
    }

    #[tool(
        description = "Admin: delete server config history snapshots (the undo records of earlier config changes). restore_id \"all\" deletes every snapshot - earlier configurations can then no longer be restored. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_clear_config_history(
        &self,
        Parameters(req): Parameters<AdminConfigHistoryIdRequest>,
    ) -> String {
        let restore_id = req.restore_id.trim();
        if restore_id.is_empty() {
            return "❌ **Missing restore ID**\n\n\
                    Give the RestoreID of one history entry (admin_list_config_history lists \
                    them) or \"all\" to delete every entry."
                .to_string();
        }
        let path = format!(
            "/rustfs/admin/v3/clear-config-history-kv?restoreId={}",
            urlencoding::encode(restore_id)
        );
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.delete_json(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to delete the config history entry '{restore_id}'"),
                    e,
                );
            }
        };
        let fields = vec![(
            "Deleted",
            if restore_id == "all" {
                "every config history snapshot".to_string()
            } else {
                format!("config history snapshot {restore_id}")
            },
        )];
        let mut text = Self::admin_json_answer("Config history cleared!", fields, &value);
        if restore_id == "all" {
            text.push_str(
                "\n⚠️ **Warning:** Every history snapshot is gone. The configurations they \
                 recorded can no longer be restored, and future rollbacks have nothing to \
                 fall back to beyond the snapshots later changes create.",
            );
        }
        text
    }

    #[tool(
        description = "Admin: restore the server configuration from a config history snapshot - the ENTIRE current configuration is replaced by the one recorded under the RestoreID (admin_list_config_history lists them). Every setting changed since the snapshot is lost. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_restore_config_history(
        &self,
        Parameters(req): Parameters<AdminConfigHistoryIdRequest>,
    ) -> String {
        let restore_id = req.restore_id.trim();
        if restore_id.is_empty() || restore_id == "all" {
            return "❌ **Invalid restore ID**\n\n\
                    Give the RestoreID of one history entry - a restore takes exactly one \
                    snapshot, and \"all\" only clears history (admin_clear_config_history)."
                .to_string();
        }
        let path = format!(
            "/rustfs/admin/v3/restore-config-history-kv?restoreId={}",
            urlencoding::encode(restore_id)
        );
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.put_empty(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to restore the config history entry '{restore_id}'"),
                    e,
                );
            }
        };
        let fields = vec![("Restored", format!("snapshot {restore_id}"))];
        let mut text = Self::admin_json_answer("Config restored!", fields, &value);
        text.push_str(
            "\n⚠️ **Note:** The whole server configuration is now the one recorded under \
             this RestoreID - settings changed since the snapshot are gone. The configuration \
             the restore replaced was itself recorded as a new history entry, so the change \
             can be undone by restoring that entry. Verify a single subsystem with admin_get_config_kv.",
        );
        text
    }

    #[tool(
        description = "Admin: export the full server configuration as plain-text directive lines (one subsystem/target per line; sensitive values are masked as *redacted*). Complements admin_set_config. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_get_config(&self) -> String {
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let text = match admin.get_text("/rustfs/admin/v3/config").await {
            Ok(text) => text,
            Err(e) => return Self::admin_error("Failed to export the server config", e),
        };
        let line_count = text.lines().filter(|line| !line.trim().is_empty()).count();
        let mut fields = vec![("Config lines", line_count.to_string())];
        if text.contains("*redacted*") {
            fields.push((
                "Redaction",
                "The server masks sensitive values; this answer carries them only masked"
                    .to_string(),
            ));
        }
        Self::admin_text_answer("Server config retrieved!", fields, &text)
    }

    #[tool(
        description = "Admin: replace the ENTIRE server configuration with the given config lines (one subsystem per line, e.g. notify_webhook enable=off) - every subsystem the text does not name is reset to its defaults. Prefer admin_set_config_kv to change single entries. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_set_config(
        &self,
        Parameters(req): Parameters<AdminSetConfigRequest>,
    ) -> String {
        let config = req.config.trim();
        if config.is_empty() {
            return "❌ **Empty configuration**\n\n\
                    This import replaces the whole server config: give at least one config \
                    line, e.g. notify_webhook enable=off. To change single entries use \
                    admin_set_config_kv instead."
                .to_string();
        }
        let admin = match self.admin() {
            Ok(admin) => admin,
            Err(e) => return Self::admin_error("The admin API is not available", e),
        };
        let value = match admin.put_text("/rustfs/admin/v3/config", config).await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to import the server config", e),
        };
        let lines = config.lines().count();
        let fields = vec![("Config lines", lines.to_string())];
        let mut text = Self::admin_json_answer("Server config replaced!", fields, &value);
        text.push_str(
            "\n⚠️ **Note:** The server configuration is now exactly the text of this call - \
             subsystems it did not name are back at their defaults. The configuration as it \
             was is kept as a config history entry: verify a subsystem with admin_get_config_kv and roll \
             back with admin_restore_config_history if needed.",
        );
        text
    }
    #[tool(
        description = "Admin: show the KMS service status (backend type and health, cache stats, default key ID, backend capabilities, per-node configuration fingerprints). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_kms_status(&self) -> String {
        let value = match self.admin_get("/rustfs/admin/v3/kms/status").await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to read the KMS service status", e),
        };
        let cache_stats = match value.get("cache_stats") {
            Some(stats) if !stats.is_null() => format!(
                "{} hits, {} misses, {} entries, {} evictions",
                Self::admin_number(stats, "hit_count", "?"),
                Self::admin_number(stats, "miss_count", "?"),
                Self::admin_number(stats, "entry_count", "?"),
                Self::admin_number(stats, "eviction_count", "?"),
            ),
            _ => "no cache statistics reported".to_string(),
        };
        let fields = vec![
            (
                "Backend",
                value
                    .get("backend_type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Status",
                value
                    .get("backend_status")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Cache",
                Self::admin_bool_word(&value, "cache_enabled", "enabled", "disabled"),
            ),
            (
                "Default Key ID",
                value
                    .get("default_key_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("none")
                    .to_string(),
            ),
            ("Cache Stats", cache_stats),
            (
                "Cluster Configuration",
                match value.pointer("/cluster_config/consistent") {
                    Some(true_value) if true_value.as_bool() == Some(true) => {
                        "consistent across nodes".to_string()
                    }
                    Some(_) => "divergent across nodes".to_string(),
                    None => "?".to_string(),
                },
            ),
        ];
        Self::admin_json_answer("KMS status retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: describe one KMS key (state, usage, description, creation and deletion dates, tags). Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_kms_describe_key(
        &self,
        Parameters(req): Parameters<AdminKmsKeyIdRequest>,
    ) -> String {
        let path = format!(
            "/rustfs/admin/v3/kms/describe-key?keyId={}",
            urlencoding::encode(&req.key_id)
        );
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to describe the KMS key '{}'", req.key_id),
                    e,
                );
            }
        };
        let fields = Self::kms_key_metadata_fields(&req.key_id, value.get("key_metadata"));
        Self::admin_json_answer("KMS key described!", fields, &value)
    }

    #[tool(
        description = "Admin: show one KMS key's status (enabled, disabled, or pending deletion, with its usage and dates) - the health check for a single key. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_kms_key_status(
        &self,
        Parameters(req): Parameters<AdminKmsKeyIdRequest>,
    ) -> String {
        let path = format!(
            "/rustfs/admin/v3/kms/key/status?keyId={}",
            urlencoding::encode(&req.key_id)
        );
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to read the status of the KMS key '{}'", req.key_id),
                    e,
                );
            }
        };
        let fields = Self::kms_key_metadata_fields(&req.key_id, value.get("key_metadata"));
        Self::admin_json_answer("KMS key status retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: list the KMS keys with their status, usage, and version, optionally filtered by status or usage and paged - a truncated page carries a next_marker to resume from. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_list_kms_keys(
        &self,
        Parameters(req): Parameters<AdminKmsListKeysRequest>,
    ) -> String {
        let status = match req.status.as_deref() {
            Some(value) => match kms_filter("status", value, &KMS_KEY_STATUS_FILTERS) {
                Ok(status) => Some(status),
                Err(message) => {
                    return Self::admin_error(
                        "Invalid KMS key status filter",
                        anyhow::anyhow!(message),
                    );
                }
            },
            None => None,
        };
        let usage = match req.usage.as_deref() {
            Some(value) => match kms_filter("usage", value, &KMS_KEY_USAGE_FILTERS) {
                Ok(usage) => Some(usage),
                Err(message) => {
                    return Self::admin_error(
                        "Invalid KMS key usage filter",
                        anyhow::anyhow!(message),
                    );
                }
            },
            None => None,
        };

        let mut query = Vec::new();
        if let Some(limit) = req.limit {
            query.push(format!("limit={limit}"));
        }
        if let Some(marker) = req.marker.as_deref().filter(|marker| !marker.is_empty()) {
            query.push(format!("marker={}", urlencoding::encode(marker)));
        }
        if let Some(status) = status {
            query.push(format!("status={status}"));
        }
        if let Some(usage) = usage {
            query.push(format!("usage={usage}"));
        }
        let path = if query.is_empty() {
            "/rustfs/admin/v3/kms/keys".to_string()
        } else {
            format!("/rustfs/admin/v3/kms/keys?{}", query.join("&"))
        };

        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to list the KMS keys", e),
        };

        let mut lines = String::new();
        if let Some(keys) = value.get("keys").and_then(|v| v.as_array()) {
            for key in keys {
                let id = key.get("key_id").and_then(|v| v.as_str()).unwrap_or("?");
                let status = key.get("status").and_then(|v| v.as_str()).unwrap_or("?");
                let usage = key.get("usage").and_then(|v| v.as_str()).unwrap_or("?");
                let version = Self::admin_number(key, "version", "?");
                lines.push_str(&format!("• {id}: {status}, {usage}, version {version}\n"));
            }
        }
        let fields = vec![
            (
                "Keys",
                value
                    .get("keys")
                    .and_then(|v| v.as_array())
                    .map(|a| a.len().to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            (
                "Truncated",
                Self::admin_bool_word(
                    &value,
                    "truncated",
                    "yes (page again with next_marker)",
                    "no",
                ),
            ),
            (
                "Next Marker",
                value
                    .get("next_marker")
                    .and_then(|v| v.as_str())
                    .unwrap_or("none")
                    .to_string(),
            ),
        ];
        let mut text = Self::admin_json_answer("KMS keys listed!", fields, &value);
        if !lines.is_empty() {
            text.push_str(&format!("\n**Keys:**\n{lines}"));
        }
        text
    }

    #[tool(
        description = "Admin: read one KMS key's full metadata by ID, optionally with the configuration that still points at it (bucket default encryption settings, service default key) so a deletion's blast radius can be inspected without scheduling one. Needs --enable-admin and admin-grade credentials",
        annotations(read_only_hint = true)
    )]
    pub async fn admin_get_kms_key(
        &self,
        Parameters(req): Parameters<AdminKmsGetKeyRequest>,
    ) -> String {
        let mut path = format!(
            "/rustfs/admin/v3/kms/keys/{}",
            urlencoding::encode(&req.key_id)
        );
        if req.include_impact.unwrap_or(false) {
            path.push_str("?impact=true");
        }
        let value = match self.admin_get(&path).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to read the KMS key '{}'", req.key_id),
                    e,
                );
            }
        };
        let mut fields = Self::kms_key_metadata_fields(&req.key_id, value.get("key_metadata"));
        fields.push((
            "Configuration Impact",
            match value.get("impact") {
                Some(impact) if !impact.is_null() => format!(
                    "{} reference(s) found, completeness: {} - see the raw JSON below",
                    impact
                        .get("references")
                        .and_then(|v| v.as_array())
                        .map(|a| a.len())
                        .unwrap_or(0),
                    impact
                        .get("completeness")
                        .and_then(|v| v.as_str())
                        .unwrap_or("?"),
                ),
                _ => "not collected (pass include_impact=true to collect it)".to_string(),
            },
        ));
        Self::admin_json_answer("KMS key retrieved!", fields, &value)
    }

    #[tool(
        description = "Admin: create a KMS key with an optional name, usage (EncryptDecrypt or SignVerify), description, and tags; the response carries the key ID every other admin_kms_* tool refers to. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = false)
    )]
    pub async fn admin_kms_create_key(
        &self,
        Parameters(req): Parameters<AdminKmsCreateKeyRequest>,
    ) -> String {
        let key_usage = match req.key_usage.as_deref() {
            Some(value) => match kms_filter("key_usage", value, &KMS_KEY_USAGE_FILTERS) {
                Ok(usage) => usage,
                Err(message) => {
                    return Self::admin_error("Invalid KMS key usage", anyhow::anyhow!(message));
                }
            },
            None => "EncryptDecrypt".to_string(),
        };
        let mut tags = req.tags.unwrap_or_default();
        if let Some(name) = &req.name {
            match tags.get("name") {
                // The backend refuses a create whose two names disagree;
                // catching it here keeps the refusal before any request.
                Some(existing) if existing != name => {
                    return format!(
                        "❌ **Conflicting key names**\n\n\
                         The `name` argument ('{name}') and the `name` tag ('{existing}') \
                         differ - agree them and try again.\n"
                    );
                }
                _ => {
                    tags.insert("name".to_string(), name.clone());
                }
            }
        }
        let body = serde_json::json!({
            "key_usage": key_usage,
            "description": req.description,
            "tags": tags,
        });
        let value = match self
            .admin_post("/rustfs/admin/v3/kms/create-key", &body)
            .await
        {
            Ok(v) => v,
            Err(e) => return Self::admin_error("Failed to create the KMS key", e),
        };
        let fields = vec![
            (
                "Key ID",
                value
                    .get("key_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            ("Key Usage", key_usage),
            (
                "Description",
                req.description.as_deref().unwrap_or("none").to_string(),
            ),
            (
                "Name",
                req.name
                    .as_deref()
                    .unwrap_or("none (random ID only)")
                    .to_string(),
            ),
        ];
        let mut text = Self::admin_json_answer("KMS key created!", fields, &value);
        text.push_str(
            "\nℹ️ **Note:** Store the key ID: bucket default encryption, SSE-KMS writes, \
             and the other admin_kms_* tools refer to the key by it. A repeat call creates \
             a different key, it does not update this one.\n",
        );
        text
    }

    #[tool(
        description = "Admin: derive a data encryption key from a KMS key (specs: Aes256, Aes128, ChaCha20) and receive its plaintext - for diagnosis of envelope-encryption setups only. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = false)
    )]
    pub async fn admin_kms_generate_data_key(
        &self,
        Parameters(req): Parameters<AdminKmsGenerateDataKeyRequest>,
    ) -> String {
        let key_spec = match kms_filter("key_spec", &req.key_spec, &KMS_KEY_SPEC_FILTERS) {
            Ok(key_spec) => key_spec,
            Err(message) => {
                return Self::admin_error("Invalid KMS key spec", anyhow::anyhow!(message));
            }
        };
        let body = serde_json::json!({
            "key_id": req.key_id,
            "key_spec": key_spec,
            "encryption_context": req.encryption_context,
        });
        let value = match self
            .admin_post("/rustfs/admin/v3/kms/generate-data-key", &body)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to generate a data key under the KMS key '{}'",
                        req.key_id
                    ),
                    e,
                );
            }
        };
        let fields = vec![
            (
                "Key ID",
                value
                    .get("key_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&req.key_id)
                    .to_string(),
            ),
            ("Key Spec", key_spec),
            (
                "Plaintext Data Key (base64)",
                value
                    .get("plaintext_key")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Ciphertext Blob (base64)",
                value
                    .get("ciphertext_blob")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
        ];
        let mut text = Self::admin_json_answer("Data key generated!", fields, &value);
        text.push_str(
            "\n⚠️ **WARNING:** The plaintext data key above decrypts everything it encrypts. \
             It is carried in this answer, so it survives in the MCP conversation, its logs, \
             and any transcript that records it - encrypt your data with it in memory and \
             discard it, store only the ciphertext blob next to the data, and never send the \
             plaintext key anywhere the ciphertext itself travels. This tool relays the key \
             in memory only; it writes nothing to disk.\n",
        );
        text
    }

    #[tool(
        description = "Admin: schedule KMS key deletion by default (cancellable during the waiting window). Immediate deletion requires an already pending deletion, server-side opt-in (RUSTFS_KMS_ALLOW_IMMEDIATE_DELETION=true), no remaining configuration references, and confirm_key_id matching key_id exactly. It permanently destroys the key material. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_kms_delete_key(
        &self,
        Parameters(req): Parameters<AdminKmsDeleteKeyRequest>,
    ) -> String {
        let force_immediate = req.force_immediate.unwrap_or(false);
        if force_immediate && req.confirm_key_id.as_deref() != Some(req.key_id.as_str()) {
            return format!(
                "❌ **Immediate deletion needs an exact confirmation**\n\n\
                 Set confirm_key_id to the key's ID ('{}') to confirm destroying its key \
                 material now - every object encrypted under it becomes undecryptable, and \
                 nothing brings the material back. Omit force_immediate to schedule the \
                 deletion instead.\n",
                req.key_id
            );
        }
        let body = serde_json::json!({
            "key_id": req.key_id,
            "pending_window_in_days": req.pending_window_in_days,
            "force_immediate": force_immediate.then_some(true),
            "confirm_key_id": force_immediate.then(|| req.confirm_key_id.clone()),
        });
        let value = match self
            .admin_delete_with_body("/rustfs/admin/v3/kms/keys/delete", &body)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to delete the KMS key '{}'", req.key_id),
                    e,
                );
            }
        };
        let fields = vec![
            (
                "Key ID",
                value
                    .get("key_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&req.key_id)
                    .to_string(),
            ),
            (
                "Outcome",
                value
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
            (
                "Deletion Date",
                value
                    .get("deletion_date")
                    .filter(|v| !v.is_null())
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| {
                        if force_immediate {
                            "immediate".to_string()
                        } else {
                            "none yet".to_string()
                        }
                    }),
            ),
            (
                "References Still Pointing At The Key",
                Self::kms_impact_summary(&value),
            ),
        ];
        let mut text = Self::admin_json_answer("KMS key deletion processed!", fields, &value);
        if force_immediate {
            text.push_str(
                "\n⚠️ **WARNING:** The key material was destroyed immediately: every object \
                 encrypted under this key is now permanently undecryptable.\n",
            );
        } else {
            text.push_str(
                "\nℹ️ **Note:** The deletion is scheduled, not done: the key stays unusable \
                 for new encryption but the material is only destroyed once the waiting \
                 window ends. admin_kms_cancel_key_deletion brings it back until then - \
                 and the references listed above keep the deletion worker from destroying \
                 the material while they remain.\n",
            );
        }
        text
    }

    #[tool(
        description = "Admin: cancel the scheduled deletion of a KMS key, restoring it to active use before its waiting window ends. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_kms_cancel_key_deletion(
        &self,
        Parameters(req): Parameters<AdminKmsKeyIdRequest>,
    ) -> String {
        self.kms_key_state_write(
            "/rustfs/admin/v3/kms/keys/cancel-deletion",
            "KMS key deletion cancelled!",
            "Failed to cancel the deletion of the KMS key",
            &req.key_id,
        )
        .await
    }

    #[tool(
        description = "Admin: enable a disabled KMS key so new encryption can use it again. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_kms_enable_key(
        &self,
        Parameters(req): Parameters<AdminKmsKeyIdRequest>,
    ) -> String {
        self.kms_key_state_write(
            "/rustfs/admin/v3/kms/keys/enable",
            "KMS key enabled!",
            "Failed to enable the KMS key",
            &req.key_id,
        )
        .await
    }

    #[tool(
        description = "Admin: disable a KMS key so new encryption cannot use it; existing data stays decryptable. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_kms_disable_key(
        &self,
        Parameters(req): Parameters<AdminKmsKeyIdRequest>,
    ) -> String {
        self.kms_key_state_write(
            "/rustfs/admin/v3/kms/keys/disable",
            "KMS key disabled!",
            "Failed to disable the KMS key",
            &req.key_id,
        )
        .await
    }

    #[tool(
        description = "Admin: rotate a KMS key. Each successful call advances the key version, so retries can rotate it again. Backends without rotation support refuse the request (the local backend cannot rotate). Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_kms_rotate_key(
        &self,
        Parameters(req): Parameters<AdminKmsKeyIdRequest>,
    ) -> String {
        self.kms_key_state_write(
            "/rustfs/admin/v3/kms/keys/rotate",
            "KMS key rotated!",
            "Failed to rotate the KMS key",
            &req.key_id,
        )
        .await
    }

    #[tool(
        description = "Admin: add or overwrite tags on a KMS key; tags outside the call are left untouched, and the reserved `name` tag cannot be rewritten. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_kms_tag_key(
        &self,
        Parameters(req): Parameters<AdminKmsTagKeyRequest>,
    ) -> String {
        let body = serde_json::json!({ "key_id": req.key_id, "tags": req.tags });
        let value = match self
            .admin_post("/rustfs/admin/v3/kms/keys/tag", &body)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to tag the KMS key '{}'", req.key_id),
                    e,
                );
            }
        };
        let mut lines = String::new();
        // The BTreeMap iterates in key order, so the listing is stable.
        for (key, tag_value) in &req.tags {
            lines.push_str(&format!("• {key} = {tag_value}\n"));
        }
        let fields = vec![
            (
                "Key ID",
                value
                    .get("key_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&req.key_id)
                    .to_string(),
            ),
            ("Tags Set", req.tags.len().to_string()),
        ];
        let mut text = Self::admin_json_answer("KMS key tags updated!", fields, &value);
        if !lines.is_empty() {
            text.push_str(&format!("\n**Tags:**\n{lines}"));
        }
        text
    }

    #[tool(
        description = "Admin: remove tags from a KMS key by their keys; keys that are not set are ignored, and the reserved `name` tag cannot be removed. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_kms_untag_key(
        &self,
        Parameters(req): Parameters<AdminKmsUntagKeyRequest>,
    ) -> String {
        let body = serde_json::json!({ "key_id": req.key_id, "tag_keys": req.tag_keys });
        let value = match self
            .admin_post("/rustfs/admin/v3/kms/keys/untag", &body)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!("Failed to remove tags from the KMS key '{}'", req.key_id),
                    e,
                );
            }
        };
        let fields = vec![
            (
                "Key ID",
                value
                    .get("key_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&req.key_id)
                    .to_string(),
            ),
            ("Tag Keys Removed", req.tag_keys.join(", ")),
        ];
        Self::admin_json_answer("KMS key tags removed!", fields, &value)
    }

    #[tool(
        description = "Admin: replace a KMS key's description; an empty description clears the stored one. This changes only the label, never the key's material or state. Needs --enable-admin and admin-grade credentials",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_kms_update_key_description(
        &self,
        Parameters(req): Parameters<AdminKmsUpdateKeyDescriptionRequest>,
    ) -> String {
        let body = serde_json::json!({ "key_id": req.key_id, "description": req.description });
        let value = match self
            .admin_post("/rustfs/admin/v3/kms/keys/update-description", &body)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(
                    &format!(
                        "Failed to update the description of the KMS key '{}'",
                        req.key_id
                    ),
                    e,
                );
            }
        };
        let mut fields = vec![
            (
                "Key ID",
                value
                    .get("key_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&req.key_id)
                    .to_string(),
            ),
            (
                "Description",
                if req.description.is_empty() {
                    "cleared".to_string()
                } else {
                    req.description.clone()
                },
            ),
        ];
        if let Some(metadata) = value.get("key_metadata").filter(|m| !m.is_null()) {
            fields.push((
                "State",
                metadata
                    .get("key_state")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ));
        }
        Self::admin_json_answer("KMS key description updated!", fields, &value)
    }

    /// POST one `{key_id}` body to a key-state route and render the common
    /// `{success, message, key_id, key_metadata}` answer: cancel-deletion,
    /// enable, disable, and rotate differ only in their route and wording.
    async fn kms_key_state_write(
        &self,
        path: &str,
        title: &str,
        error_label: &str,
        key_id: &str,
    ) -> String {
        let body = serde_json::json!({ "key_id": key_id });
        let value = match self.admin_post(path, &body).await {
            Ok(v) => v,
            Err(e) => {
                return Self::admin_error(&format!("{error_label} '{key_id}'"), e);
            }
        };
        let mut fields = vec![
            (
                "Key ID",
                value
                    .get("key_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or(key_id)
                    .to_string(),
            ),
            (
                "Outcome",
                value
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
            ),
        ];
        if let Some(metadata) = value.get("key_metadata").filter(|m| !m.is_null()) {
            fields.push((
                "State",
                metadata
                    .get("key_state")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".into()),
            ));
        }
        Self::admin_json_answer(title, fields, &value)
    }

    /// The curated fields of a KMS `key_metadata` object: the state, usage,
    /// description, and dates the lifecycle tools change or report.
    fn kms_key_metadata_fields(
        key_id: &str,
        metadata: Option<&serde_json::Value>,
    ) -> Vec<(&'static str, String)> {
        let Some(metadata) = metadata.filter(|m| !m.is_null()) else {
            return vec![
                ("Key ID", key_id.to_string()),
                ("Metadata", "not reported".to_string()),
            ];
        };
        let text = |name: &str, unset: &str| -> String {
            metadata
                .get(name)
                .map(|value| {
                    value
                        .as_str()
                        .map(str::to_string)
                        .unwrap_or_else(|| value.to_string())
                })
                .unwrap_or_else(|| unset.to_string())
        };
        vec![
            (
                "Key ID",
                metadata
                    .get("key_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or(key_id)
                    .to_string(),
            ),
            ("State", text("key_state", "?")),
            ("Usage", text("key_usage", "?")),
            ("Description", text("description", "none")),
            ("Created At", text("creation_date", "?")),
            ("Deletion Date", text("deletion_date", "none")),
            ("Origin", text("origin", "?")),
        ]
    }

    /// How many configuration references a delete or describe answer
    /// reported, and how far the collection could be trusted.
    fn kms_impact_summary(value: &serde_json::Value) -> String {
        match value.get("impact") {
            Some(impact) if !impact.is_null() => format!(
                "{} reference(s), completeness: {}",
                impact
                    .get("references")
                    .and_then(|v| v.as_array())
                    .map(|a| a.len())
                    .unwrap_or(0),
                impact
                    .get("completeness")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?"),
            ),
            _ => "not reported".to_string(),
        }
    }
}

/// Whether one config component — a subsystem, a target, or a key — is
/// safe to serialize into a directive line: a single word with no
/// whitespace, quotes, backslashes, `=`, or control characters, any of
/// which would let it break out of its token or start another directive.
/// A key of only quotes, for example, vanishes in the backend's
/// tokenization and turns a key deletion into a whole-target deletion.
fn valid_config_component(value: &str) -> bool {
    !value.is_empty()
        && !value
            .chars()
            .any(|c| c.is_whitespace() || c == '"' || c == '\\' || c == '=' || c.is_control())
}

/// The `subsystem` or `subsystem:target` scope a config directive line
/// names. An empty target, `default`, or the server's `_` delimiter all
/// name the default target and are dropped, mirroring the backend's own
/// normalization. Callers validate both components first.
fn config_scope(subsystem: &str, target: Option<&str>) -> String {
    match target.map(str::trim) {
        Some(target) if !target.is_empty() && target != "default" && target != "_" => {
            format!("{subsystem}:{target}")
        }
        _ => subsystem.to_string(),
    }
}

/// One `key="value"` token of a config directive line, quoted and escaped
/// the way the backend's own renderer quotes and escapes them.
fn format_kv_pair(key: &str, value: &str) -> String {
    let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
    format!(r#"{key}="{escaped}""#)
}

/// The `credentials` object of a `set-remote-target` body.
fn remote_target_credentials(
    access_key: &str,
    secret_key: &str,
    session_token: &str,
) -> serde_json::Value {
    let mut credentials = serde_json::Map::new();
    credentials.insert(
        "accessKey".into(),
        serde_json::Value::String(access_key.to_string()),
    );
    credentials.insert(
        "secretKey".into(),
        serde_json::Value::String(secret_key.to_string()),
    );
    if !session_token.is_empty() {
        credentials.insert(
            "sessionToken".into(),
            serde_json::Value::String(session_token.to_string()),
        );
    }
    serde_json::Value::Object(credentials)
}

/// The `key_values` body of a notification or audit target configuration.
fn target_key_values_body(
    key_values: &std::collections::BTreeMap<String, String>,
) -> serde_json::Value {
    let pairs: Vec<serde_json::Value> = key_values
        .iter()
        .map(|(key, value)| serde_json::json!({ "key": key, "value": value }))
        .collect();
    serde_json::json!({ "key_values": pairs })
}

/// The configured keys, sorted, with the values left out: they may carry
/// secrets and were sent to the server once already.
fn target_keys_line(key_values: &std::collections::BTreeMap<String, String>) -> String {
    let mut keys: Vec<&str> = key_values.keys().map(String::as_str).collect();
    keys.sort_unstable();
    if keys.is_empty() {
        "(none)".to_string()
    } else {
        keys.join(", ")
    }
}

/// The number of entries a list answer carries, for the summary line.
fn users_count(value: &serde_json::Value) -> String {
    value
        .as_object()
        .map(|o| o.len().to_string())
        .unwrap_or_else(|| "?".into())
}

/// Status values a KMS key listing's `status` filter may name, spelled as
/// the answers spell them.
const KMS_KEY_STATUS_FILTERS: [&str; 4] = ["Active", "Disabled", "PendingDeletion", "Deleted"];

/// Usage values a KMS key listing's `usage` filter and a create call's
/// `key_usage` may name.
const KMS_KEY_USAGE_FILTERS: [&str; 2] = ["EncryptDecrypt", "SignVerify"];

/// Data key specifications `admin_kms_generate_data_key` accepts.
const KMS_KEY_SPEC_FILTERS: [&str; 3] = ["Aes256", "Aes128", "ChaCha20"];

/// Fold a filter value the way the admin API does before comparing: casing
/// and the `_`/`-` separators its spellings never carry do not change which
/// value a caller means (`AES_256` and `Aes256` name the same spec).
fn kms_canonical(value: &str) -> String {
    value
        .chars()
        .filter(|character| !matches!(character, '_' | '-'))
        .map(|character| character.to_ascii_lowercase())
        .collect()
}

/// Read one KMS call's enum-like string against the spellings the backend
/// accepts, and name the accepted spelling to send. A value that names none
/// is refused before a request is signed - the backend would answer an
/// opaque "invalid JSON" for it.
fn kms_filter(name: &str, value: &str, accepted: &[&str]) -> Result<String, String> {
    let wanted = kms_canonical(value);
    accepted
        .iter()
        .find(|spelling| kms_canonical(spelling) == wanted)
        .map(|spelling| (*spelling).to_string())
        .ok_or_else(|| {
            format!(
                "invalid value for '{name}': expected one of {}, got '{value}'",
                accepted.join(", ")
            )
        })
}

/// The number of groups a list answer carries.
fn group_count(value: &serde_json::Value) -> String {
    value
        .as_array()
        .map(|a| a.len().to_string())
        .unwrap_or_else(|| "?".into())
}

/// The number of policies a list answer carries.
fn policy_count(value: &serde_json::Value) -> String {
    value
        .as_object()
        .map(|o| o.len().to_string())
        .unwrap_or_else(|| "?".into())
}

/// Tags sorted by key, so tool output does not depend on hash order.
fn sorted_tags(tags: &std::collections::HashMap<String, String>) -> Vec<(&String, &String)> {
    let mut sorted: Vec<(&String, &String)> = tags.iter().collect();
    sorted.sort();
    sorted
}

/// Said when a storage backend reports ACL grants without naming who
/// receives them.
const ACL_UNREPORTED_NOTE: &str = "\nℹ️ **Note:** The storage backend does not report who receives these permissions, so the ACL cannot be inspected here. Some S3-compatible servers accept ACL requests without applying them (RustFS 1.0.6 does); manage public access with a bucket policy there (put_bucket_policy).";

/// The owner of an access control policy for tool output.
fn acl_owner_line(policy: &crate::s3_client::AccessControlPolicy) -> String {
    match &policy.owner {
        Some(owner) => match &owner.display_name {
            Some(name) if !owner.id.is_empty() => format!("{name} ({})", owner.id),
            _ => owner.id.clone(),
        },
        None => "not reported by the storage backend".to_string(),
    }
}

/// The grants of an access control policy, one per line and sorted, so tool
/// output does not depend on the order the storage backend lists them in.
fn acl_grant_lines(policy: &crate::s3_client::AccessControlPolicy) -> String {
    let mut lines: Vec<String> = policy
        .grants
        .iter()
        .map(|grant| {
            format!(
                "• {} — {}",
                grant.permission.as_str(),
                grant.grantee.label()
            )
        })
        .collect();
    lines.sort();
    if lines.is_empty() {
        lines.push("• No grants reported by the storage backend".to_string());
    }
    lines.join("\n")
}

/// The outcome of a canned ACL that was set: what was asked for, and what
/// the storage backend reports afterwards. `target` names the bucket or
/// object; `policy_tool` is the tool that manages access when ACLs are not
/// applied.
fn acl_update_text(result: crate::s3_client::AclUpdate, target: &str, policy_tool: &str) -> String {
    let acl = result.requested;
    let public_warning = match acl {
        crate::s3_client::CannedAcl::PublicReadWrite => Some(
            "⚠️ **Warning:** Anyone on the internet can read, overwrite, and delete the resource.",
        ),
        crate::s3_client::CannedAcl::PublicRead => {
            Some("⚠️ **Warning:** Anyone on the internet can read the resource.")
        }
        _ => None,
    };

    if result.confirmed {
        let policy = result
            .read_back
            .as_ref()
            .expect("a confirmed update carries its policy");
        let mut result_text = format!(
            "✅ **ACL updated!**\n\n\
             {}\n\
             **ACL:** {}\n\
             **Owner:** {}\n\
             **Grants:**\n{}\n",
            target.trim_end(),
            acl.as_str(),
            acl_owner_line(policy),
            acl_grant_lines(policy)
        );
        result_text.push_str(&format!("\nℹ️ **Note:** {}", acl.effect()));
        if let Some(warning) = public_warning {
            result_text.push_str(&format!("\n{warning}"));
        }
        info!(
            "put ACL tool executed successfully: '{}' was confirmed by reading it back",
            acl.as_str()
        );
        return result_text;
    }

    // The request was answered with success, but the policy read back does
    // not show the ACL: say so instead of claiming it was applied.
    let grants = match &result.read_back {
        Some(policy) => format!(
            "**Owner:** {}\n\
             **Grants:**\n{}\n",
            acl_owner_line(policy),
            acl_grant_lines(policy)
        ),
        None => {
            "**The storage backend did not answer the follow-up read of the ACL.**\n".to_string()
        }
    };
    let mut result_text = format!(
        "⚠️ **ACL request accepted, but its effect is not confirmed**\n\n\
         {}\n\
         **Requested ACL:** {}\n\n\
         {}\n\
         ℹ️ **Note:** {} The storage backend does not report this access after the request. Some S3-compatible servers accept ACL requests without applying them (RustFS 1.0.6 does); use a bucket policy ({policy_tool}) to manage public access there.",
        target.trim_end(),
        acl.as_str(),
        grants,
        acl.effect()
    );
    if let Some(warning) = public_warning {
        result_text.push_str(&format!("\n{warning}"));
    }
    tracing::warn!(
        "put ACL tool: '{}' was accepted, but reading the ACL back does not show it",
        acl.as_str()
    );
    result_text
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for RustfsMcpServer {
    /// Hide mutating tools from `tools/list` when `--read-only` is active.
    async fn list_tools(
        &self,
        _request: Option<rmcp::model::PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<rmcp::model::ListToolsResult, ErrorData> {
        let tools = self
            .tool_router
            .list_all()
            .into_iter()
            .filter(|tool| self.guard.is_tool_visible(tool))
            .collect();
        Ok(rmcp::model::ListToolsResult::with_all_items(tools))
    }

    fn get_tool(&self, name: &str) -> Option<rmcp::model::Tool> {
        self.tool_router
            .get(name)
            .filter(|tool| self.guard.is_tool_visible(tool))
            .cloned()
    }

    /// The guard runs before any tool: a denied tool is refused, in
    /// read-only mode only the listing and reading tools are served, and
    /// every bucket a call names must be on the allowlist.
    async fn call_tool(
        &self,
        request: rmcp::model::CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<rmcp::model::CallToolResponse, ErrorData> {
        self.guard.check_request(&request)?;
        let tcc = rmcp::handler::server::tool::ToolCallContext::new(self, request, context);
        self.tool_router.call(tcc).await
    }

    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_instructions(
                "RustFS MCP Server providing S3 operations through Model Context Protocol",
            )
            .with_server_info(Implementation::new(
                "rustfs-mcp-server",
                env!("CARGO_PKG_VERSION"),
            ))
            .with_protocol_version(ProtocolVersion::LATEST)
    }

    async fn ping(&self, _ctx: RequestContext<RoleServer>) -> Result<(), ErrorData> {
        info!("Received ping request");
        Ok(())
    }

    async fn on_initialized(&self, _ctx: NotificationContext<RoleServer>) {
        info!("Client initialized successfully");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hints of a registered tool, in `(read_only, destructive, idempotent)` order.
    fn hints(tool_name: &str) -> (Option<bool>, Option<bool>, Option<bool>) {
        let router = RustfsMcpServer::tool_router();
        let tool = router
            .get(tool_name)
            .unwrap_or_else(|| panic!("tool `{tool_name}` is not registered"));
        let annotations = tool
            .annotations
            .as_ref()
            .unwrap_or_else(|| panic!("tool `{tool_name}` declares no annotations"));
        (
            annotations.read_only_hint,
            annotations.destructive_hint,
            annotations.idempotent_hint,
        )
    }

    /// A server with the admin tools enabled, pointed at a loopback
    /// endpoint, for the admin tools that talk to it.
    async fn test_admin_server(endpoint: &str, enable_admin: bool) -> RustfsMcpServer {
        let config = Config {
            access_key_id: Some("test_key".to_string()),
            secret_access_key: Some("test_secret".to_string()),
            endpoint_url: Some(endpoint.to_string()),
            force_path_style: true,
            enable_admin,
            ..Config::default()
        };
        RustfsMcpServer::new(config).await.unwrap()
    }

    #[test]
    fn test_object_attributes_is_annotated_read_only() {
        assert_eq!(hints("get_object_attributes"), (Some(true), None, None));
    }

    #[test]
    fn test_tools_that_only_read_are_annotated_read_only() {
        for name in [
            "list_buckets",
            "list_objects",
            "list_objects_v1",
            "head_object",
            "list_parts",
        ] {
            // Read-only tools carry no destructive or idempotent hint: those
            // are only meaningful for tools that modify their environment.
            assert_eq!(hints(name), (Some(true), None, None), "{name}");
        }
    }

    #[test]
    fn test_get_object_torrent_writes_a_local_file_so_it_is_not_read_only() {
        // The torrent always lands in a caller-chosen local file and can
        // replace one, like get_object's download mode: the annotations say
        // so (no read-only hint, destructive+idempotent like get_object),
        // and the read-only guard refuses the tool instead of a mode.
        assert_eq!(hints("get_object_torrent"), (None, Some(true), Some(true)));
    }

    #[test]
    fn test_object_lock_setters_are_annotated_destructive_and_idempotent() {
        // Every setter replaces the whole setting of one bucket or version,
        // so repeating a call converges on the same state.
        for name in [
            "put_bucket_lock_configuration",
            "put_object_retention",
            "put_object_legal_hold",
        ] {
            assert_eq!(hints(name), (None, Some(true), Some(true)), "{name}");
        }
    }

    #[test]
    fn test_object_lock_getters_are_annotated_read_only() {
        for name in [
            "get_bucket_lock_configuration",
            "get_object_retention",
            "get_object_legal_hold",
        ] {
            assert_eq!(hints(name), (Some(true), None, None), "{name}");
        }
    }

    #[test]
    fn test_replication_getter_is_annotated_read_only() {
        assert_eq!(hints("get_bucket_replication"), (Some(true), None, None));
    }

    #[test]
    fn test_replication_setters_are_annotated_destructive_and_idempotent() {
        // Both setters replace the whole configuration of one bucket, so
        // repeating a call converges on the same state.
        for name in ["put_bucket_replication", "delete_bucket_replication"] {
            assert_eq!(hints(name), (None, Some(true), Some(true)), "{name}");
        }
    }

    #[test]
    fn test_request_payment_getter_is_annotated_read_only() {
        assert_eq!(
            hints("get_bucket_request_payment"),
            (Some(true), None, None)
        );
    }

    #[test]
    fn test_request_payment_setter_is_annotated_destructive_and_idempotent() {
        // Setting a payer replaces the whole configuration of one bucket, so
        // repeating a call converges on the same state.
        assert_eq!(
            hints("put_bucket_request_payment"),
            (None, Some(true), Some(true))
        );
    }

    #[test]
    fn test_tools_that_only_add_are_annotated_non_destructive() {
        // Each call creates something new, so it is not idempotent.
        assert_eq!(
            hints("initiate_multipart_upload"),
            (None, Some(false), None)
        );
    }

    #[test]
    fn test_create_bucket_is_annotated_destructive() {
        // CreateBucket is not guaranteed to target a new bucket: in
        // us-east-1 S3 answers the call for an existing bucket owned by
        // the caller with success and resets its ACLs, so it may modify
        // existing access controls.
        assert_eq!(hints("create_bucket"), (None, Some(true), None));
    }

    #[test]
    fn test_notification_setters_are_annotated_destructive_and_idempotent() {
        // Both calls replace the whole configuration of a bucket, so
        // repeating them converges on the same state.
        for name in ["put_bucket_notification", "delete_bucket_notification"] {
            assert_eq!(hints(name), (None, Some(true), Some(true)), "{name}");
        }
    }

    #[test]
    fn test_notification_getter_is_annotated_read_only() {
        assert_eq!(hints("get_bucket_notification"), (Some(true), None, None));
    }

    #[test]
    fn test_tools_that_overwrite_or_delete_are_annotated_destructive() {
        // Repeating these calls converges on the same state no matter the
        // bucket versioning: re-uploading a part replaces the same part,
        // and download mode rewrites the same local file.
        for name in ["upload_part", "get_object"] {
            assert_eq!(hints(name), (None, Some(true), Some(true)), "{name}");
        }

        // Repeating these calls fails because the resource is already gone.
        for name in [
            "delete_bucket",
            "complete_multipart_upload",
            "abort_multipart_upload",
        ] {
            assert_eq!(hints(name), (None, Some(true), None), "{name}");
        }

        // These must not claim idempotency: with bucket versioning enabled,
        // a repeated upload or copy adds another object version and a
        // repeated plain delete adds another delete marker, so retries do
        // have additional effects.
        for name in [
            "upload_file",
            "delete_object",
            "delete_objects",
            "copy_object",
        ] {
            assert_eq!(hints(name), (None, Some(true), None), "{name}");
        }
    }

    #[test]
    fn test_acl_setters_are_annotated_destructive_and_idempotent() {
        // Applying the same canned ACL twice leaves the same policy behind.
        for name in ["put_bucket_acl", "put_object_acl"] {
            assert_eq!(hints(name), (None, Some(true), Some(true)), "{name}");
        }
    }

    fn policy(grants: Vec<crate::s3_client::AclGrant>) -> crate::s3_client::AccessControlPolicy {
        crate::s3_client::AccessControlPolicy {
            owner: Some(crate::s3_client::AclOwner {
                id: "owner-id".to_string(),
                display_name: Some("rustfs".to_string()),
            }),
            grants,
        }
    }

    fn grant(
        grantee: crate::s3_client::AclGrantee,
        permission: crate::s3_client::AclPermission,
    ) -> crate::s3_client::AclGrant {
        crate::s3_client::AclGrant {
            grantee,
            permission,
        }
    }

    #[test]
    fn test_acl_grant_lines_are_sorted_and_name_the_grantees() {
        let grants = acl_grant_lines(&policy(vec![
            grant(
                crate::s3_client::AclGrantee::Group {
                    uri: "http://acs.amazonaws.com/groups/global/AllUsers".to_string(),
                },
                crate::s3_client::AclPermission::Read,
            ),
            grant(
                crate::s3_client::AclGrantee::User {
                    id: "owner-id".to_string(),
                    display_name: Some("rustfs".to_string()),
                },
                crate::s3_client::AclPermission::FullControl,
            ),
        ]));

        assert_eq!(
            grants,
            "• FULL_CONTROL — rustfs (owner-id)\n• READ — Everyone"
        );
        assert_eq!(
            acl_grant_lines(&policy(Vec::new())),
            "• No grants reported by the storage backend"
        );
        assert_eq!(acl_owner_line(&policy(Vec::new())), "rustfs (owner-id)");
        assert_eq!(
            acl_owner_line(&crate::s3_client::AccessControlPolicy {
                owner: None,
                grants: Vec::new()
            }),
            "not reported by the storage backend"
        );
    }

    #[test]
    fn test_v0_9_2_tools_have_expected_annotations_and_total_count() {
        let router = RustfsMcpServer::tool_router();
        assert_eq!(router.list_all().len(), 242);

        // The credential-minting tools are not read-only and not idempotent:
        // a second call mints a fresh, independently expiring credential.
        assert_eq!(hints("assume_role"), (None, Some(false), None));
        assert_eq!(
            hints("assume_role_with_web_identity"),
            (None, Some(false), None)
        );

        // The admin reads are annotated read-only; they are additionally
        // gated by --enable-admin (see the guard tests).
        for name in [
            "admin_server_info",
            "admin_storage_info",
            "admin_cluster_usage",
            "admin_runtime_capabilities",
            "admin_bucket_usage",
            "admin_account_info",
            "admin_is_admin",
            "admin_evaluate_account_permissions",
            "admin_get_account_mfa",
            "admin_get_user_mfa",
            "admin_list_users",
            "admin_get_user",
            "admin_list_groups",
            "admin_get_group",
            "admin_list_policies",
            "admin_get_policy",
            "admin_list_service_accounts",
            "admin_get_service_account",
            "admin_temporary_account_info",
            "admin_get_access_key",
            "admin_list_access_keys_bulk",
            "admin_get_bucket_quota",
            "admin_bucket_quota_stats",
            "admin_list_remote_targets",
            "admin_list_notification_targets",
            "admin_list_notification_arns",
            "admin_list_tiers",
            "admin_kms_status",
            "admin_kms_describe_key",
            "admin_kms_key_status",
            "admin_list_kms_keys",
            "admin_get_kms_key",
            "admin_tier_stats",
            "admin_replication_metrics",
            "admin_replication_diff",
            "admin_replication_mrf",
            "admin_site_replication_info",
            "admin_site_replication_status",
            "admin_site_replication_metainfo",
            "admin_site_replication_repair_status",
            "admin_bucket_durability",
            "admin_get_bucket_etag",
            "admin_on_demand_migration_status",
            "admin_integrity_readiness",
            "admin_integrity_inventory",
            "admin_integrity_job_status",
            "admin_get_hourly_lifecycle",
            "admin_get_config_kv",
            "admin_help_config_kv",
            "admin_list_config_history",
        ] {
            assert_eq!(hints(name), (Some(true), None, None), "{name}");
        }

        for name in [
            "get_public_access_block",
            "get_bucket_policy_status",
            "get_bucket_accelerate_configuration",
            "select_object_content",
            "get_bucket_ownership_controls",
        ] {
            assert_eq!(hints(name), (Some(true), None, None), "{name}");
        }

        for name in [
            "put_public_access_block",
            "delete_public_access_block",
            "put_bucket_accelerate_configuration",
            "put_bucket_ownership_controls",
            "delete_bucket_ownership_controls",
            "admin_export_iam",
            "admin_set_config_kv",
            "admin_delete_config_kv",
            "admin_clear_config_history",
            "admin_restore_config_history",
            "admin_set_config",
        ] {
            assert_eq!(hints(name), (None, Some(true), Some(true)), "{name}");
        }

        assert_eq!(
            hints("admin_export_bucket_metadata"),
            (None, Some(true), None)
        );
        assert_eq!(hints("restore_object"), (None, Some(false), Some(true)));
    }

    #[test]
    fn test_ops_admin_tools_annotations() {
        // The heal, rebalance, and pool reads answer status only.
        for name in [
            "admin_background_heal_status",
            "admin_heal_mrf",
            "admin_heal_mrf_responsibilities",
            "admin_heal_replacement_recovery_status",
            "admin_rebalance_status",
            "admin_pools_list",
            "admin_pools_status",
            "admin_pools_maintenance_status",
        ] {
            assert_eq!(hints(name), (Some(true), None, None), "{name}");
        }
        // The ops writes change cluster state and say so.
        for name in [
            "admin_heal",
            "admin_rebalance_start",
            "admin_rebalance_stop",
            "admin_pools_maintenance_enter",
            "admin_pools_maintenance_exit",
        ] {
            let (read_only, destructive, _) = hints(name);
            assert_eq!(read_only, None, "{name}");
            assert_eq!(destructive, Some(true), "{name}");
        }
        // The two POST evaluators write maintenance bookkeeping state
        // (last_check_* / last_preflight_*) and probe disks and peers, so
        // they are not read-only even though they apply nothing.
        for name in ["admin_pools_config_check", "admin_pools_preflight"] {
            assert_eq!(hints(name), (None, Some(false), Some(true)), "{name}");
        }
    }

    #[test]
    fn test_heal_route_covers_the_bucket_prefix_and_cluster_forms() {
        let route = RustfsMcpServer::admin_heal_route(Some("prod-data"), None).unwrap();
        assert_eq!(route, "/rustfs/admin/v3/heal/prod-data");

        // A prefix stays one path segment and survives special characters:
        // the backend route decodes the wildcard once it matches it.
        let route =
            RustfsMcpServer::admin_heal_route(Some("prod-data"), Some("reports/2026?x=1")).unwrap();
        assert_eq!(
            route,
            "/rustfs/admin/v3/heal/prod-data/reports%2F2026%3Fx%3D1"
        );

        // No bucket names the cluster root route, whose trailing slash is
        // part of the registration - but a prefix without a bucket is
        // refused: ignoring it would widen the heal to the whole cluster.
        let route = RustfsMcpServer::admin_heal_route(None, None).unwrap();
        assert_eq!(route, "/rustfs/admin/v3/heal/");
        let route = RustfsMcpServer::admin_heal_route(Some(""), None).unwrap();
        assert_eq!(route, "/rustfs/admin/v3/heal/");
        for bucket in [None, Some("")] {
            let refusal =
                RustfsMcpServer::admin_heal_route(bucket, Some("reports/2026")).unwrap_err();
            assert!(
                refusal.contains("A `prefix` needs a `bucket_name`"),
                "{refusal}"
            );
        }

        // A name the storage cannot accept is refused before signing.
        let refusal = RustfsMcpServer::admin_heal_route(Some("not_a_bucket"), None).unwrap_err();
        assert!(refusal.contains("Invalid bucket name"), "{refusal}");
    }

    #[test]
    fn test_heal_start_body_maps_options_and_refuses_unscoped_cluster_heals() {
        let base = AdminHealRequest {
            bucket_name: Some("prod-data".to_string()),
            prefix: None,
            dry_run: true,
            recursive: false,
            remove: false,
            recreate: false,
            scan_mode: None,
            update_parity: false,
            force_start: false,
            pool: None,
            set: None,
        };
        let body = RustfsMcpServer::admin_heal_start_body(&base).unwrap();
        assert_eq!(body["dryRun"], true);
        assert_eq!(body["scanMode"], 1);
        assert_eq!(body["recursive"], false);

        let deep = AdminHealRequest {
            scan_mode: Some(AdminHealScanMode::Deep),
            recreate: true,
            ..base.clone()
        };
        let body = RustfsMcpServer::admin_heal_start_body(&deep).unwrap();
        assert_eq!(body["scanMode"], 2);
        assert_eq!(body["recreate"], true);

        // A cluster heal needs a scope: recursive, or a pool/set pair.
        let mut root = base.clone();
        root.bucket_name = None;
        root.recursive = true;
        let body = RustfsMcpServer::admin_heal_start_body(&root).unwrap();
        assert_eq!(body["recursive"], true);

        root.recursive = false;
        let refusal = RustfsMcpServer::admin_heal_start_body(&root).unwrap_err();
        assert!(refusal.contains("recursive: true"), "{refusal}");

        // Half an erasure set address is refused the way the backend would.
        let mut half_set = root.clone();
        half_set.pool = Some(0);
        let refusal = RustfsMcpServer::admin_heal_start_body(&half_set).unwrap_err();
        assert!(refusal.contains("both `pool` and `set`"), "{refusal}");
        let mut erasure_set = half_set;
        erasure_set.set = Some(1);
        let body = RustfsMcpServer::admin_heal_start_body(&erasure_set).unwrap();
        assert_eq!(body["pool"], 0);
        assert_eq!(body["set"], 1);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_heal_posts_the_start_route_with_options() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| {
            Answer::ok(
                r#"{"clientToken":"task-1","clientAddress":"10.0.0.1:5000","startTime":"2026-01-01T00:00:00Z"}"#,
            )
        });
        let server = test_admin_server(endpoint.endpoint(), true).await;

        let output = server
            .admin_heal(Parameters(AdminHealRequest {
                bucket_name: Some("prod-data".to_string()),
                prefix: Some("reports/2026".to_string()),
                dry_run: true,
                recursive: false,
                remove: false,
                recreate: false,
                scan_mode: Some(AdminHealScanMode::Deep),
                update_parity: false,
                force_start: true,
                pool: None,
                set: None,
            }))
            .await;

        assert!(output.contains("Heal scan started!"), "{output}");
        assert!(output.contains("task-1"), "{output}");
        assert!(output.contains("dry_run: false"), "{output}");
        let requests = endpoint.requests();
        assert_eq!(requests.len(), 1);
        let request = &requests[0];
        assert_eq!(request.method, "POST");
        assert_eq!(
            request.target,
            "/rustfs/admin/v3/heal/prod-data/reports%2F2026?forceStart=true"
        );
        let body: serde_json::Value =
            serde_json::from_str(&request.body_text()).expect("the heal body is JSON");
        assert_eq!(body["dryRun"], true);
        assert_eq!(body["scanMode"], 2);
        assert_eq!(body["recursive"], false);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_heal_refuses_an_unscoped_cluster_heal_locally() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| Answer::ok("null"));
        let server = test_admin_server(endpoint.endpoint(), true).await;

        let output = server
            .admin_heal(Parameters(AdminHealRequest {
                bucket_name: None,
                prefix: None,
                dry_run: true,
                recursive: false,
                remove: false,
                recreate: false,
                scan_mode: None,
                update_parity: false,
                force_start: false,
                pool: None,
                set: None,
            }))
            .await;

        assert!(output.contains("Invalid heal scope"), "{output}");
        // The refusal happens before anything is sent.
        assert!(endpoint.requests().is_empty());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_rebalance_and_heal_reads_hit_their_routes() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| {
            Answer::ok(r#"{"id":"rb-1","pools":[],"stoppedAt":null,"state":"idle"}"#)
        });
        let server = test_admin_server(endpoint.endpoint(), true).await;

        let status = server.admin_rebalance_status().await;
        assert!(status.contains("Rebalance status read!"), "{status}");
        assert_eq!(endpoint.requests()[0].method, "GET");
        assert_eq!(
            endpoint.requests()[0].target,
            "/rustfs/admin/v3/rebalance/status"
        );

        let heal_status = server.admin_background_heal_status().await;
        assert!(
            heal_status.contains("Background heal status read!"),
            "{heal_status}"
        );
        // The background heal status is served by POST on the wire.
        assert_eq!(endpoint.requests()[1].method, "POST");
        assert_eq!(
            endpoint.requests()[1].target,
            "/rustfs/admin/v3/background-heal/status"
        );

        let mrf = server
            .admin_heal_mrf(Parameters(AdminHealMrfRequest {
                cursor: None,
                limit: Some(16),
            }))
            .await;
        assert!(mrf.contains("Cluster MRF summary read!"), "{mrf}");
        assert_eq!(
            endpoint.requests()[2].target,
            "/rustfs/admin/v4/heal/mrf/cluster?limit=16"
        );

        let pools = server.admin_pools_list().await;
        assert!(pools.contains("Storage pools listed!"), "{pools}");
        assert_eq!(endpoint.requests()[3].target, "/rustfs/admin/v3/pools/list");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_pools_maintenance_enter_posts_the_parsed_body() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| Answer::ok(r#"{"active":true,"mode":"expand"}"#));
        let server = test_admin_server(endpoint.endpoint(), true).await;

        let output = server
            .admin_pools_maintenance_enter(Parameters(AdminPoolMaintenanceEnterRequest {
                mode: AdminTopologyReloadMode::Expand,
                reason: Some("pool expansion".to_string()),
                config_file_path: None,
            }))
            .await;

        assert!(output.contains("Pool maintenance entered!"), "{output}");
        let requests = endpoint.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, "POST");
        assert_eq!(
            requests[0].target,
            "/rustfs/admin/v3/pools/maintenance/enter"
        );
        let body: serde_json::Value =
            serde_json::from_str(&requests[0].body_text()).expect("the enter body is JSON");
        assert_eq!(body["mode"], "expand");
        assert_eq!(body["reason"], "pool expansion");
    }

    #[test]
    fn test_acl_update_text_reports_an_unconfirmed_acl_as_such() {
        // RustFS 1.0.6 answers ACL requests with success but reports a grant
        // whose grantee carries no ID afterwards.
        let unconfirmed = acl_update_text(
            crate::s3_client::AclUpdate {
                requested: crate::s3_client::CannedAcl::PublicRead,
                confirmed: false,
                read_back: Some(policy(vec![grant(
                    crate::s3_client::AclGrantee::User {
                        id: String::new(),
                        display_name: None,
                    },
                    crate::s3_client::AclPermission::FullControl,
                )])),
            },
            "**Bucket:** b\n",
            "put_bucket_policy",
        );
        assert!(
            unconfirmed.starts_with("⚠️ **ACL request accepted, but its effect is not confirmed**")
        );
        assert!(unconfirmed.contains("**Bucket:** b\n"));
        assert!(unconfirmed.contains("**Requested ACL:** public-read"));
        assert!(unconfirmed.contains("• FULL_CONTROL — not reported by the storage backend"));
        assert!(unconfirmed.contains("RustFS 1.0.6"));
        assert!(unconfirmed.contains("put_bucket_policy"));
        assert!(unconfirmed.contains("Anyone on the internet can read"));
        // A successful tool answer must not claim the update succeeded.
        assert!(!unconfirmed.contains("✅"));

        // A failed read-back is reported in place of the grants.
        let unreadable = acl_update_text(
            crate::s3_client::AclUpdate {
                requested: crate::s3_client::CannedAcl::Private,
                confirmed: false,
                read_back: None,
            },
            "**Bucket:** b\n",
            "put_bucket_policy",
        );
        assert!(unreadable.contains("did not answer the follow-up read"));
    }

    #[test]
    fn test_acl_update_text_reports_a_confirmed_acl_with_its_grants() {
        let confirmed = acl_update_text(
            crate::s3_client::AclUpdate {
                requested: crate::s3_client::CannedAcl::PublicRead,
                confirmed: true,
                read_back: Some(policy(vec![
                    grant(
                        crate::s3_client::AclGrantee::User {
                            id: "owner-id".to_string(),
                            display_name: Some("rustfs".to_string()),
                        },
                        crate::s3_client::AclPermission::FullControl,
                    ),
                    grant(
                        crate::s3_client::AclGrantee::Group {
                            uri: "http://acs.amazonaws.com/groups/global/AllUsers".to_string(),
                        },
                        crate::s3_client::AclPermission::Read,
                    ),
                ])),
            },
            "**S3 Location:** s3://b/k\n**Version ID:** v1\n",
            "put_bucket_policy",
        );
        assert!(confirmed.starts_with("✅ **ACL updated!**"));
        assert!(confirmed.contains("**S3 Location:** s3://b/k\n**Version ID:** v1"));
        assert!(confirmed.contains("**ACL:** public-read"));
        assert!(confirmed.contains("• READ — Everyone"));
        assert!(confirmed.contains("Anyone on the internet can read"));
        assert!(!confirmed.contains("not confirmed"));
    }

    #[test]
    fn test_acl_getters_are_annotated_read_only() {
        for name in ["get_bucket_acl", "get_object_acl"] {
            assert_eq!(hints(name), (Some(true), None, None), "{name}");
        }
    }

    #[test]
    fn test_presigned_url_is_not_annotated_read_only() {
        // The tool changes nothing on S3, but it mints a credential-bearing
        // URL, so it must not be auto-approved like a read-only tool.
        assert_eq!(hints("presigned_url"), (None, Some(false), Some(true)));
    }

    #[test]
    fn test_presigned_post_is_not_annotated_read_only() {
        // Same reasoning as presigned_url: the tool changes nothing on S3,
        // but its policy grants upload access until it expires.
        assert_eq!(hints("presigned_post"), (None, Some(false), Some(true)));
    }

    /// The presigned POST tool computes everything locally, so the answer
    /// can be exercised end to end against a loopback endpoint that is
    /// never contacted.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_presigned_post_tool_renders_fields_and_refuses_bad_requests() {
        let config = Config {
            access_key_id: Some("test_key".to_string()),
            secret_access_key: Some("test_secret".to_string()),
            endpoint_url: Some("http://127.0.0.1:9000".to_string()),
            force_path_style: true,
            ..Config::default()
        };
        let server = RustfsMcpServer::new(config).await.unwrap();

        let ok = server
            .presigned_post(Parameters(PresignedPostRequest {
                bucket_name: "uploads".to_string(),
                key: Some("docs/report.pdf".to_string()),
                key_prefix: None,
                content_type: Some("application/pdf".to_string()),
                content_length_min: Some(1),
                content_length_max: Some(100),
                expires_in_secs: 3600,
            }))
            .await;
        assert!(
            ok.contains("✅ **Presigned POST policy generated!**"),
            "{ok}"
        );
        assert!(
            ok.contains("**S3 Location:** s3://uploads/docs/report.pdf"),
            "{ok}"
        );
        assert!(
            ok.contains("**Form action:**\n```\nhttp://127.0.0.1:9000/uploads\n```"),
            "{ok}"
        );
        assert!(ok.contains("| `policy` | `"), "{ok}");
        assert!(ok.contains("| `x-amz-signature` | `"), "{ok}");
        assert!(
            ok.contains("| `Content-Type` | `application/pdf` |"),
            "{ok}"
        );
        assert!(
            ok.contains("--form-string 'Content-Type=application/pdf' --form-string 'policy="),
            "{ok}"
        );
        assert!(ok.contains("--form-string 'key=docs/report.pdf'"), "{ok}");
        assert!(ok.contains("-F 'file=@<local-file>'"), "{ok}");
        assert!(ok.contains("share it carefully"), "{ok}");
        assert!(!ok.contains("key_prefix"), "{ok}");

        // Prefix mode explains the ${filename} substitution.
        let prefix = server
            .presigned_post(Parameters(PresignedPostRequest {
                bucket_name: "uploads".to_string(),
                key: None,
                key_prefix: Some("incoming/".to_string()),
                content_type: None,
                content_length_min: None,
                content_length_max: None,
                expires_in_secs: 3600,
            }))
            .await;
        assert!(
            prefix.contains("**S3 Location:** s3://uploads/incoming/*"),
            "{prefix}"
        );
        assert!(prefix.contains("`incoming/${filename}`"), "{prefix}");

        // The local validations surface as the tool's failure text.
        let both = server
            .presigned_post(Parameters(PresignedPostRequest {
                bucket_name: "uploads".to_string(),
                key: Some("a".to_string()),
                key_prefix: Some("b/".to_string()),
                content_type: None,
                content_length_min: None,
                content_length_max: None,
                expires_in_secs: 3600,
            }))
            .await;
        assert!(
            both.contains("❌ **Failed to generate presigned POST policy"),
            "{both}"
        );
        assert!(both.contains("mutually exclusive"), "{both}");

        let clamped = server
            .presigned_post(Parameters(PresignedPostRequest {
                bucket_name: "uploads".to_string(),
                key: Some("a".to_string()),
                key_prefix: None,
                content_type: None,
                content_length_min: None,
                content_length_max: None,
                expires_in_secs: 999_999_999,
            }))
            .await;
        assert!(
            clamped.contains("was clamped to the allowed range of 1-604800 seconds"),
            "{clamped}"
        );
    }

    #[test]
    fn test_website_setters_are_annotated_destructive_and_idempotent() {
        // Both calls replace or remove the whole configuration of a bucket,
        // so repeating them converges on the same state.
        for name in ["put_bucket_website", "delete_bucket_website"] {
            assert_eq!(hints(name), (None, Some(true), Some(true)), "{name}");
        }
    }

    #[test]
    fn test_website_routing_lines() {
        assert_eq!(RustfsMcpServer::website_routing_lines(&[]), "");
        let rules = [
            crate::s3_client::RoutingRule {
                key_prefix_equals: "docs/".to_string(),
                replace_key_prefix_with: "documents/".to_string(),
            },
            crate::s3_client::RoutingRule {
                key_prefix_equals: "img/".to_string(),
                replace_key_prefix_with: "images/".to_string(),
            },
        ];
        assert_eq!(
            RustfsMcpServer::website_routing_lines(&rules),
            "**Routing Rules:** 2\n• docs/ → documents/\n• img/ → images/\n"
        );
    }

    #[test]
    fn test_website_getter_is_annotated_read_only() {
        assert_eq!(hints("get_bucket_website"), (Some(true), None, None));
    }

    #[test]
    fn test_every_tool_declares_annotations() {
        for tool in RustfsMcpServer::tool_router().list_all() {
            assert!(
                tool.annotations.is_some(),
                "tool `{}` must declare annotations(...)",
                tool.name
            );
        }
    }

    #[tokio::test]
    async fn test_server_creation() {
        let config = Config {
            access_key_id: Some("test_key".to_string()),
            secret_access_key: Some("test_secret".to_string()),
            endpoint_url: Some("http://127.0.0.1:9000".to_string()),
            force_path_style: true,
            ..Config::default()
        };

        let result = RustfsMcpServer::new(config).await;
        assert!(result.is_err() || result.is_ok());
    }

    #[test]
    fn test_logging_setters_are_annotated_destructive_and_idempotent() {
        // Enabling the same logging twice and disabling it twice both leave
        // the same configuration behind.
        for name in ["put_bucket_logging", "delete_bucket_logging"] {
            assert_eq!(hints(name), (None, Some(true), Some(true)), "{name}");
        }
    }

    #[test]
    fn test_logging_getter_is_annotated_read_only() {
        assert_eq!(hints("get_bucket_logging"), (Some(true), None, None));
    }

    #[test]
    fn test_sorted_tags_orders_by_key() {
        let tags: std::collections::HashMap<String, String> =
            [("team", "storage"), ("cost-center", "42"), ("env", "dev")]
                .into_iter()
                .map(|(key, value)| (key.to_string(), value.to_string()))
                .collect();

        let sorted = sorted_tags(&tags);

        assert_eq!(
            sorted,
            [
                (&"cost-center".to_string(), &"42".to_string()),
                (&"env".to_string(), &"dev".to_string()),
                (&"team".to_string(), &"storage".to_string()),
            ]
        );
        assert!(sorted_tags(&std::collections::HashMap::new()).is_empty());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_read_only_server_hides_mutating_tools_in_get_tool() {
        let config = Config {
            access_key_id: Some("test_key".to_string()),
            secret_access_key: Some("test_secret".to_string()),
            endpoint_url: Some("http://127.0.0.1:9000".to_string()),
            force_path_style: true,
            read_only: true,
            ..Config::default()
        };

        let server = RustfsMcpServer::new(config).await.unwrap();
        assert!(server.get_tool("list_buckets").is_some());
        assert!(server.get_tool("select_object_content").is_some());
        assert!(server.get_tool("get_object").is_some());
        assert!(server.get_tool("upload_file").is_none());
        assert!(server.get_tool("delete_bucket").is_none());
        assert!(server.get_tool("presigned_url").is_none());
        assert!(server.get_tool("presigned_post").is_none());
    }

    /// `--denied-tools` hides exactly the named tools from `get_tool` (the
    /// same guard filters `tools/list`) and leaves the rest of the surface
    /// untouched, including the mutating tools read-write mode serves.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_denied_tools_server_hides_the_named_tools_in_get_tool() {
        let config = Config {
            access_key_id: Some("test_key".to_string()),
            secret_access_key: Some("test_secret".to_string()),
            endpoint_url: Some("http://127.0.0.1:9000".to_string()),
            force_path_style: true,
            enable_admin: true,
            denied_tools: vec![
                " delete_bucket ".to_string(),
                "admin_delete_user".to_string(),
            ],
            ..Config::default()
        };

        let server = RustfsMcpServer::new(config).await.unwrap();
        assert!(server.get_tool("delete_bucket").is_none());
        assert!(server.get_tool("admin_delete_user").is_none());
        // Every other tool stays, whichever gate would or would not apply.
        assert!(server.get_tool("list_buckets").is_some());
        assert!(server.get_tool("delete_object").is_some());
        assert!(server.get_tool("admin_server_info").is_some());
        assert!(server.get_tool("admin_bucket_usage").is_some());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_list_buckets_filters_by_allowed_buckets() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| {
            Answer::ok(
                r#"<ListAllMyBucketsResult xmlns="http://s3.amazonaws.com/doc/2006-03-01/">
                    <Owner><ID>owner</ID><DisplayName>owner</DisplayName></Owner>
                    <Buckets>
                        <Bucket><Name>prod-data</Name></Bucket>
                        <Bucket><Name>secret-bucket</Name></Bucket>
                        <Bucket><Name>dr-assets</Name></Bucket>
                    </Buckets>
                </ListAllMyBucketsResult>"#,
            )
        });

        let config = Config {
            access_key_id: Some("test_key".to_string()),
            secret_access_key: Some("test_secret".to_string()),
            endpoint_url: Some(endpoint.endpoint().to_string()),
            force_path_style: true,
            allowed_buckets: vec!["prod-data".to_string(), "dr-assets".to_string()],
            ..Config::default()
        };

        let server = RustfsMcpServer::new(config).await.unwrap();
        let output = server
            .list_buckets(Parameters(ListBucketsRequest {
                prefix: None,
                max_buckets: None,
                continuation_token: None,
                bucket_region: None,
            }))
            .await;

        assert!(output.contains("prod-data"), "{output}");
        assert!(output.contains("dr-assets"), "{output}");
        assert!(!output.contains("secret-bucket"), "{output}");
        assert!(
            output.contains("Filtered by --allowed-buckets (prod-data, dr-assets)"),
            "{output}"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_list_buckets_keeps_continuation_for_filtered_empty_page() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|request| {
            if request.query("continuation-token") == Some("page-2") {
                return Answer::ok(
                    "<ListAllMyBucketsResult><Buckets><Bucket><Name>prod-ok</Name></Bucket></Buckets></ListAllMyBucketsResult>",
                );
            }
            Answer::ok(
                "<ListAllMyBucketsResult><Buckets><Bucket><Name>hidden-bucket</Name></Bucket></Buckets><ContinuationToken>page-2</ContinuationToken></ListAllMyBucketsResult>",
            )
        });

        let server = RustfsMcpServer::new(Config {
            access_key_id: Some("test_key".to_string()),
            secret_access_key: Some("test_secret".to_string()),
            endpoint_url: Some(endpoint.endpoint().to_string()),
            force_path_style: true,
            allowed_buckets: vec!["prod-ok".to_string()],
            ..Config::default()
        })
        .await
        .unwrap();
        let request = |continuation_token| {
            Parameters(ListBucketsRequest {
                prefix: None,
                max_buckets: Some(1),
                continuation_token,
                bucket_region: None,
            })
        };

        let first = server.list_buckets(request(None)).await;
        assert!(first.contains("Total buckets on this page: 0"), "{first}");
        assert!(
            first.contains("**next_continuation_token:** page-2"),
            "{first}"
        );
        assert!(!first.contains("hidden-bucket"), "{first}");
        let second = server.list_buckets(request(Some("page-2".into()))).await;
        assert!(second.contains("1. **prod-ok**"), "{second}");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_get_object_attributes_sse_customer_key_on_each_page() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        const KEY: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
        const MD5: &str = "cLyPS3KoaSFGi/joRB3OUQ==";
        const MARKER: &str = "x-amz-part-number-marker";

        let endpoint = FakeS3::start(|request| {
            let page = if request.header(MARKER) == Some("1") {
                "<IsTruncated>false</IsTruncated><Part><PartNumber>2</PartNumber><Size>6</Size><ChecksumSHA256>cGFydDI=</ChecksumSHA256><ChecksumXXHASH3>eHhoYXNo</ChecksumXXHASH3><ChecksumCRC32>YWJjZA==-3</ChecksumCRC32></Part><Part><PartNumber>3</PartNumber><Size>4</Size></Part>"
            } else {
                "<IsTruncated>true</IsTruncated><NextPartNumberMarker>1</NextPartNumberMarker><Part><PartNumber>1</PartNumber><Size>5</Size><ChecksumSHA256>cGFydDE=</ChecksumSHA256></Part>"
            };
            Answer::with_headers(
                200,
                format!(
                    "<GetObjectAttributesOutput><ObjectSize>15</ObjectSize><Checksum><ChecksumCRC32>YWJjZA==-3</ChecksumCRC32><ChecksumType>COMPOSITE</ChecksumType></Checksum><ObjectParts>{page}</ObjectParts></GetObjectAttributesOutput>"
                ),
                [("x-amz-version-id", "version-1")],
            )
        });
        let server = RustfsMcpServer::new(Config {
            access_key_id: Some("test_key".to_string()),
            secret_access_key: Some("test_secret".to_string()),
            endpoint_url: Some(endpoint.endpoint().to_string()),
            force_path_style: true,
            ..Config::default()
        })
        .await
        .unwrap();
        let request = |key: &str| {
            Parameters(GetObjectAttributesRequest {
                bucket_name: "test-bucket".into(),
                object_key: "key".into(),
                version_id: None,
                sse_customer_algorithm: Some("AES256".into()),
                sse_customer_key: Some(key.into()),
            })
        };

        let invalid = server.get_object_attributes(request("not-base64")).await;
        assert!(invalid.contains("sse_customer_key"), "{invalid}");
        assert!(!invalid.contains("not-base64"), "{invalid}");
        assert!(endpoint.requests().is_empty());

        let result = server.get_object_attributes(request(KEY)).await;
        assert!(
            result.contains("Part 1: 5 bytes\n  - SHA256: `cGFydDE=`"),
            "{result}"
        );
        assert!(
            result.contains("  - SHA256: `cGFydDI=`\n  - XXHASH3: `eHhoYXNo`"),
            "{result}"
        );
        assert!(result.contains("  - CRC32: `YWJjZA==-3` (backend repeated the object checksum; not a part checksum)"), "{result}");
        assert!(result.ends_with("• Part 3: 4 bytes\n"), "{result}");
        assert!(!result.contains(KEY), "{result}");

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 2);
        for request in &requests {
            assert!(request.has("attributes"));
            assert_eq!(
                request.header("x-amz-server-side-encryption-customer-algorithm"),
                Some("AES256")
            );
            assert_eq!(
                request.header("x-amz-server-side-encryption-customer-key"),
                Some(KEY)
            );
            assert_eq!(
                request.header("x-amz-server-side-encryption-customer-key-md5"),
                Some(MD5)
            );
        }
        assert_eq!(requests[0].header(MARKER), None);
        assert_eq!(requests[0].query("versionId"), None);
        assert_eq!(requests[1].header(MARKER), Some("1"));
        assert_eq!(requests[1].query("versionId"), Some("version-1"));
    }

    #[test]
    fn test_admin_json_answer_cuts_huge_payloads() {
        let small = serde_json::json!({ "mode": "distributed" });
        let text = RustfsMcpServer::admin_json_answer("Server info!", Vec::new(), &small);
        assert!(text.ends_with("```"), "{text}");
        assert!(text.contains("\"mode\": \"distributed\""), "{text}");

        for (length, truncated) in [
            (MAX_ADMIN_RAW_JSON_BYTES, false),
            (MAX_ADMIN_RAW_JSON_BYTES + 1, true),
        ] {
            let value = serde_json::json!("a".repeat(length - 2));
            let text = RustfsMcpServer::admin_json_answer("Server info!", Vec::new(), &value);
            assert_eq!(text.contains("The JSON is truncated"), truncated);
        }

        // The byte cap falls inside a multibyte character in this fixture.
        let padding = "文".repeat(MAX_ADMIN_RAW_JSON_BYTES / 3 + 10);
        let huge = serde_json::json!({ "payloads": padding });
        let text = RustfsMcpServer::admin_json_answer("Server info!", Vec::new(), &huge);
        assert!(text.contains("The JSON is truncated"), "{text}");
        assert!(
            text.ends_with("The fields listed above are complete."),
            "{text}"
        );
        let (raw, _) = text
            .split_once("```json\n")
            .and_then(|(_, block)| block.split_once("\n```"))
            .expect("the raw JSON block is present");
        let expected = serde_json::to_string_pretty(&huge).unwrap();
        assert!(!expected.is_char_boundary(MAX_ADMIN_RAW_JSON_BYTES));
        assert!(expected.starts_with(raw));
        assert_eq!(raw.len(), MAX_ADMIN_RAW_JSON_BYTES - 2);

        let escaped = "\"\\\n文".repeat(MAX_ADMIN_RAW_JSON_BYTES / 2);
        for value in [
            serde_json::json!([{"payload": escaped}]),
            serde_json::json!([{(escaped): true}]),
        ] {
            let raw = serde_json::to_string_pretty(&value).unwrap();
            let text = RustfsMcpServer::admin_json_answer("Server info!", Vec::new(), &value);
            let cut = raw.floor_char_boundary(MAX_ADMIN_RAW_JSON_BYTES);
            let (preview, _) = text
                .split_once("```json\n")
                .and_then(|(_, block)| block.split_once("\n```"))
                .expect("the raw JSON block is present");
            assert_eq!(preview, &raw[..cut]);
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_quota_stats_distinguish_no_limit_and_unmeasured_usage() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|request| {
            let (limit, usage, percent) = match request.target.rsplit('/').next() {
                Some("no-quota") => (None, Some(256), None),
                Some("unmeasured") => (Some(1024), None, None),
                Some("empty") => (Some(1024), Some(0), Some(0)),
                Some("measured") => (Some(1024), Some(256), Some(25)),
                _ => unreachable!("unexpected quota stats request"),
            };
            Answer::ok(
                serde_json::json!({
                    "quota_limit": limit,
                    "current_usage": usage,
                    "remaining_quota": limit.zip(usage).map(|(limit, usage)| limit - usage),
                    "usage_percentage": percent,
                })
                .to_string(),
            )
        });
        let server = RustfsMcpServer::new(Config {
            access_key_id: Some("key".to_string()),
            secret_access_key: Some("secret".to_string()),
            endpoint_url: Some(endpoint.endpoint().to_string()),
            enable_admin: true,
            ..Config::default()
        })
        .await
        .unwrap();

        for (bucket_name, usage, status, show_scan_note) in [
            ("no-quota", "256", "not applicable (no quota set)", false),
            ("unmeasured", "not measured yet", "not measured yet", true),
            ("empty", "0", "0", false),
            ("measured", "256", "25", false),
        ] {
            let output = server
                .admin_bucket_quota_stats(Parameters(AdminBucketRequest {
                    bucket_name: bucket_name.to_string(),
                }))
                .await;
            assert!(
                output.contains(&format!("**Used (%):** {status}\n")),
                "{output}"
            );
            assert!(
                output.contains(&format!("**Current Usage (bytes):** {usage}\n")),
                "{output}"
            );
            assert_eq!(
                output.contains("The server measures bucket usage"),
                show_scan_note
            );
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_bucket_tools_refuse_names_that_are_no_buckets() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| Answer::ok(r#"{"quota":1024}"#));
        let config = Config {
            access_key_id: Some("key".to_string()),
            secret_access_key: Some("secret".to_string()),
            endpoint_url: Some(endpoint.endpoint().to_string()),
            force_path_style: true,
            enable_admin: true,
            ..Config::default()
        };
        let server = RustfsMcpServer::new(config).await.unwrap();

        // Route and query syntax, and names the storage refuses too, are
        // turned away before anything is signed or sent.
        for bucket in ["../info", "a/b?c#d e", "ab", "A.b"] {
            let output = server
                .admin_get_bucket_quota(Parameters(AdminBucketRequest {
                    bucket_name: bucket.to_string(),
                }))
                .await;
            assert!(
                output.starts_with(&format!("❌ **Invalid bucket name '{bucket}'**")),
                "{output}"
            );
        }
        assert!(endpoint.requests().is_empty(), "nothing was sent");

        // A valid name reaches the server as itself.
        let output = server
            .admin_get_bucket_quota(Parameters(AdminBucketRequest {
                bucket_name: "probe.bucket-1".to_string(),
            }))
            .await;
        assert!(output.contains("Bucket quota retrieved!"), "{output}");
        assert_eq!(
            endpoint.requests()[0].target,
            "/rustfs/admin/v3/quota/probe.bucket-1"
        );
    }

    /// A server with --enable-admin against a scripted admin endpoint.
    async fn admin_server(endpoint: &crate::s3_client::fake_s3::FakeS3) -> RustfsMcpServer {
        RustfsMcpServer::new(Config {
            access_key_id: Some("key".to_string()),
            secret_access_key: Some("secret".to_string()),
            endpoint_url: Some(endpoint.endpoint().to_string()),
            force_path_style: true,
            enable_admin: true,
            ..Config::default()
        })
        .await
        .unwrap()
    }

    #[test]
    fn test_admin_kms_rotation_is_not_idempotent() {
        assert_eq!(
            hints("admin_kms_rotate_key"),
            (None, Some(true), Some(false))
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_kms_delete_key_requires_exact_confirmation() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| {
            Answer::ok(r#"{"success":true,"key_id":"key-a","message":"key deleted"}"#)
        });
        let server = admin_server(&endpoint).await;

        for request in [
            serde_json::json!({"key_id": "key-a", "force_immediate": true}),
            serde_json::json!({
                "key_id": "key-a",
                "force_immediate": true,
                "confirm_key_id": "key-b",
            }),
        ] {
            let output = server
                .admin_kms_delete_key(Parameters(serde_json::from_value(request).unwrap()))
                .await;
            assert!(
                output.contains("Immediate deletion needs an exact confirmation"),
                "{output}"
            );
            assert!(endpoint.requests().is_empty(), "refusal must stay local");
        }

        let output = server
            .admin_kms_delete_key(Parameters(AdminKmsDeleteKeyRequest {
                key_id: "key-a".into(),
                pending_window_in_days: None,
                force_immediate: Some(true),
                confirm_key_id: Some("key-a".into()),
            }))
            .await;
        assert!(output.contains("key deleted"), "{output}");
        let requests = endpoint.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, "DELETE");
        assert_eq!(requests[0].target, "/rustfs/admin/v3/kms/keys/delete");
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&requests[0].body).unwrap(),
            serde_json::json!({
                "key_id": "key-a",
                "pending_window_in_days": null,
                "force_immediate": true,
                "confirm_key_id": "key-a",
            })
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_kms_delete_key_schedules_deletion_by_default() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| {
            Answer::ok(
                r#"{"success":true,"key_id":"key-a","message":"scheduled",
                     "deletion_date":"2026-12-20T00:00:00Z"}"#,
            )
        });
        let server = admin_server(&endpoint).await;
        let request = serde_json::from_value(serde_json::json!({
            "key_id": "key-a",
            "pending_window_in_days": 14,
        }))
        .unwrap();
        let output = server.admin_kms_delete_key(Parameters(request)).await;
        assert!(output.contains("**Outcome:** scheduled"), "{output}");
        assert!(output.contains("2026-12-20T00:00:00Z"), "{output}");
        let requests = endpoint.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, "DELETE");
        assert_eq!(requests[0].target, "/rustfs/admin/v3/kms/keys/delete");
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&requests[0].body).unwrap(),
            serde_json::json!({
                "key_id": "key-a",
                "pending_window_in_days": 14,
                "force_immediate": null,
                "confirm_key_id": null,
            })
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_add_tier_builds_the_provider_wire_body() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| Answer::ok("null"));
        let server = admin_server(&endpoint).await;

        let output = server
            .admin_add_tier(Parameters(AdminAddTierRequest {
                tier_type: "MinIO".to_string(),
                name: "WARM-MINIO".to_string(),
                endpoint: "http://peer.example.com:9000".to_string(),
                tier_bucket: "cold-archive".to_string(),
                access_key: Some("remote-key".to_string()),
                secret_key: Some("remote-secret".to_string()),
                prefix: Some("tiered/".to_string()),
                region: Some("us-east-1".to_string()),
                storage_class: None,
                gcs_creds: None,
                azure_tenant_id: None,
                azure_client_id: None,
                azure_client_secret: None,
                force: Some(true),
            }))
            .await;

        assert!(output.contains("Remote tier added!"), "{output}");
        assert!(output.contains("WARM-MINIO"), "{output}");
        // The secret was sent once, to the server only.
        assert!(!output.contains("remote-secret"), "{output}");

        let request = &endpoint.requests()[0];
        assert_eq!(request.method, "PUT");
        assert_eq!(request.target, "/rustfs/admin/v3/tier?force=true");
        let body: serde_json::Value =
            serde_json::from_str(&request.body_text()).expect("JSON body");
        assert_eq!(body["type"], "minio");
        assert_eq!(body["minio"]["name"], "WARM-MINIO");
        assert_eq!(body["minio"]["endpoint"], "http://peer.example.com:9000");
        assert_eq!(body["minio"]["accessKey"], "remote-key");
        assert_eq!(body["minio"]["secretKey"], "remote-secret");
        assert_eq!(body["minio"]["bucket"], "cold-archive");
        assert_eq!(body["minio"]["prefix"], "tiered/");
        assert_eq!(body["minio"]["region"], "us-east-1");

        // A GCS tier carries the service-account credentials instead of a
        // key pair, and a storage class only where the backend defines one.
        let output = server
            .admin_add_tier(Parameters(AdminAddTierRequest {
                tier_type: "gcs".to_string(),
                name: "COLD-GCS".to_string(),
                endpoint: String::new(),
                tier_bucket: "cold-bucket".to_string(),
                access_key: None,
                secret_key: None,
                prefix: None,
                region: Some("us-east1".to_string()),
                storage_class: Some("NEARLINE".to_string()),
                gcs_creds: Some(r#"{"type":"service_account"}"#.to_string()),
                azure_tenant_id: None,
                azure_client_id: None,
                azure_client_secret: None,
                force: None,
            }))
            .await;
        assert!(output.contains("Remote tier added!"), "{output}");
        let request = &endpoint.requests()[1];
        assert_eq!(request.target, "/rustfs/admin/v3/tier");
        let body: serde_json::Value =
            serde_json::from_str(&request.body_text()).expect("JSON body");
        assert_eq!(body["type"], "gcs");
        assert!(body["gcs"].get("accessKey").is_none(), "{}", body["gcs"]);
        assert_eq!(body["gcs"]["creds"], r#"{"type":"service_account"}"#);
        assert_eq!(body["gcs"]["storageClass"], "NEARLINE");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_add_tier_refuses_undefined_shapes_before_sending() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| Answer::ok("null"));
        let server = admin_server(&endpoint).await;
        let base = AdminAddTierRequest {
            tier_type: "minio".to_string(),
            name: "WARM-MINIO".to_string(),
            endpoint: "http://peer.example.com:9000".to_string(),
            tier_bucket: "cold-archive".to_string(),
            access_key: None,
            secret_key: None,
            prefix: None,
            region: None,
            storage_class: None,
            gcs_creds: None,
            azure_tenant_id: None,
            azure_client_id: None,
            azure_client_secret: None,
            force: None,
        };

        // Unknown type.
        let output = server
            .admin_add_tier(Parameters(AdminAddTierRequest {
                tier_type: "glacier".to_string(),
                ..base.clone()
            }))
            .await;
        assert!(
            output.contains("Unsupported tier type 'glacier'"),
            "{output}"
        );

        // A key-pair tier without credentials.
        let output = server.admin_add_tier(Parameters(base.clone())).await;
        assert!(
            output.contains("access_key and secret_key are required for a minio tier"),
            "{output}"
        );

        // A storage class where the backend has none.
        let output = server
            .admin_add_tier(Parameters(AdminAddTierRequest {
                access_key: Some("k".to_string()),
                secret_key: Some("s".to_string()),
                storage_class: Some("NEARLINE".to_string()),
                ..base.clone()
            }))
            .await;
        assert!(
            output.contains("storage_class applies to s3, rustfs, gcs tiers only"),
            "{output}"
        );

        // A GCS tier without its credentials JSON.
        let output = server
            .admin_add_tier(Parameters(AdminAddTierRequest {
                tier_type: "gcs".to_string(),
                ..base
            }))
            .await;
        assert!(output.contains("gcs tiers need gcs_creds"), "{output}");

        assert!(endpoint.requests().is_empty(), "nothing was sent");
        let base = serde_json::json!({
            "tier_type": "wasabi",
            "name": "WARM",
            "endpoint": "https://s3.us-east-1.wasabisys.com",
            "tier_bucket": "cold-storage",
            "access_key": "fake-key",
            "secret_key": "fake-secret",
        });
        for (changes, expected) in [
            (
                serde_json::json!({}),
                "Wasabi tiers require a non-empty region",
            ),
            (
                serde_json::json!({"region":" "}),
                "Wasabi tiers require a non-empty region",
            ),
            (
                serde_json::json!({"tier_type":"azure","storage_class":"STANDARD"}),
                "storage_class applies to s3, rustfs, gcs tiers only",
            ),
            (
                serde_json::json!({"tier_type":"azure","azure_tenant_id":"some-tenant"}),
                "Azure tiers do not support service-principal credentials",
            ),
        ] {
            let mut request = base.clone();
            request
                .as_object_mut()
                .unwrap()
                .extend(changes.as_object().unwrap().clone());
            let request = serde_json::from_value(request).unwrap();
            let output = server.admin_add_tier(Parameters(request)).await;
            assert!(output.contains(expected), "{output}");
            assert!(endpoint.requests().is_empty(), "refusals must stay local");
        }

        let mut request = base;
        request["region"] = serde_json::json!(" us-east-1 ");
        let request = serde_json::from_value(request).unwrap();
        let output = server.admin_add_tier(Parameters(request)).await;
        assert!(output.contains("Remote tier added!"), "{output}");
        let requests = endpoint.requests();
        assert_eq!(requests.len(), 1);
        let body: serde_json::Value = serde_json::from_slice(&requests[0].body).unwrap();
        assert_eq!(body["wasabi"]["region"], "us-east-1");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_remove_tier_sends_delete_and_refuses_odd_names() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| Answer::ok("null"));
        let server = admin_server(&endpoint).await;

        let output = server
            .admin_remove_tier(Parameters(AdminRemoveTierRequest {
                tier_name: "WARM MINIO".to_string(),
                force: None,
            }))
            .await;
        assert!(output.contains("Remote tier removed!"), "{output}");
        let request = &endpoint.requests()[0];
        assert_eq!(request.method, "DELETE");
        assert_eq!(request.target, "/rustfs/admin/v3/tier/WARM%20MINIO");

        let output = server
            .admin_remove_tier(Parameters(AdminRemoveTierRequest {
                tier_name: "WARM-MINIO".to_string(),
                force: Some(true),
            }))
            .await;
        assert!(output.contains("Remote tier removed!"), "{output}");
        assert_eq!(
            endpoint.requests()[1].target,
            "/rustfs/admin/v3/tier/WARM-MINIO?force=true"
        );

        // A name that would change the route is turned away unsigned.
        for tier_name in ["../tier/HOT", "", "a?b"] {
            let output = server
                .admin_remove_tier(Parameters(AdminRemoveTierRequest {
                    tier_name: tier_name.to_string(),
                    force: None,
                }))
                .await;
            assert!(
                output.contains(&format!("Invalid tier name '{tier_name}'")),
                "{tier_name}: {output}"
            );
        }
        assert_eq!(endpoint.requests().len(), 2, "refusals sent nothing");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_set_remote_target_sends_the_minio_wire_body() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint =
            FakeS3::start(|_| Answer::ok(r#""arn:rustfs:replication:us-east-1:12345:cold""#));
        let server = admin_server(&endpoint).await;

        let output = server
            .admin_set_remote_target(Parameters(AdminSetRemoteTargetRequest {
                bucket_name: "prod-data".to_string(),
                endpoint: "https://peer.example.com:9000".to_string(),
                target_bucket: "cold-store".to_string(),
                target_type: Some("replication".to_string()),
                access_key: Some("remote-key".to_string()),
                secret_key: Some("remote-secret".to_string()),
                session_token: None,
                arn: None,
                update: None,
                secure: None,
                path: Some("auto".to_string()),
                region: None,
                bandwidth_limit: None,
                replication_sync: None,
                storage_class: None,
                skip_tls_verify: None,
                ca_cert_pem: None,
                disable_proxy: Some(true),
            }))
            .await;

        assert!(output.contains("Remote target configured!"), "{output}");
        assert!(
            output.contains("arn:rustfs:replication:us-east-1:12345:cold"),
            "{output}"
        );
        assert!(!output.contains("remote-secret"), "{output}");

        let request = &endpoint.requests()[0];
        assert_eq!(request.method, "PUT");
        assert_eq!(
            request.target,
            "/rustfs/admin/v3/set-remote-target?bucket=prod-data"
        );
        let body: serde_json::Value =
            serde_json::from_str(&request.body_text()).expect("JSON body");
        assert_eq!(body["endpoint"], "https://peer.example.com:9000");
        assert_eq!(body["targetbucket"], "cold-store");
        assert_eq!(body["type"], "replication");
        assert_eq!(body["api"], "s3v4");
        assert_eq!(body["secure"], true);
        assert_eq!(body["path"], "auto");
        assert_eq!(body["disableProxy"], true);
        assert_eq!(body["credentials"]["accessKey"], "remote-key");
        assert_eq!(body["credentials"]["secretKey"], "remote-secret");
        assert!(body.get("arn").is_none());
        assert!(body.get("region").is_none());

        // A partial update names the ARN and may leave the credentials out:
        // the server overlays only the requested groups.
        let output = server
            .admin_set_remote_target(Parameters(AdminSetRemoteTargetRequest {
                bucket_name: "prod-data".to_string(),
                endpoint: String::new(),
                target_bucket: String::new(),
                target_type: Some("ilm".to_string()),
                access_key: None,
                secret_key: None,
                session_token: None,
                arn: Some("arn:rustfs:ilm:us-east-1:12345:warm".to_string()),
                update: Some(true),
                secure: None,
                path: None,
                region: None,
                bandwidth_limit: Some(104857600),
                replication_sync: Some(true),
                storage_class: None,
                skip_tls_verify: None,
                ca_cert_pem: None,
                disable_proxy: None,
            }))
            .await;
        assert!(output.contains("Remote target configured!"), "{output}");
        let request = &endpoint.requests()[1];
        assert_eq!(
            request.target,
            "/rustfs/admin/v3/set-remote-target?bucket=prod-data&update=true&sync=true&bandwidth=true"
        );
        let body: serde_json::Value =
            serde_json::from_str(&request.body_text()).expect("JSON body");
        assert_eq!(body["type"], "ilm");
        assert_eq!(body["arn"], "arn:rustfs:ilm:us-east-1:12345:warm");
        assert_eq!(body["bandwidthlimit"], 104857600);
        assert_eq!(body["replicationSync"], true);
        assert!(body.get("credentials").is_none(), "{body}");
        assert!(body.get("endpoint").is_none(), "{body}");
        assert!(body.get("targetbucket").is_none(), "{body}");

        let request = serde_json::from_value(serde_json::json!({
            "bucket_name": "prod-data",
            "arn": "arn:rustfs:replication:us-east-1:12345:cold",
            "update": true,
            "endpoint": "https://peer.example.com:9000",
            "target_bucket": "cold-store",
            "access_key": "remote-key",
            "secret_key": "remote-secret",
            "secure": false,
            "disable_proxy": false,
            "path": "off"
        }))
        .unwrap();
        let output = server.admin_set_remote_target(Parameters(request)).await;
        assert!(output.contains("Remote target configured!"), "{output}");
        let requests = endpoint.requests();
        assert_eq!(
            requests[2].target,
            "/rustfs/admin/v3/set-remote-target?bucket=prod-data&update=true&creds=true&proxy=true&path=true"
        );
        let body: serde_json::Value = serde_json::from_slice(&requests[2].body).unwrap();
        assert_eq!(
            body["secure"], false,
            "an explicit setting overrides the scheme"
        );
        assert_eq!(body["credentials"]["accessKey"], "remote-key");
        assert_eq!(body["credentials"]["secretKey"], "remote-secret");
        assert_eq!(body["disableProxy"], false);
        assert_eq!(body["path"], "off");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_set_remote_target_refuses_undefined_shapes_before_sending() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| Answer::ok(r#""arn:rustfs:replication:x""#));
        let server = admin_server(&endpoint).await;
        let base = AdminSetRemoteTargetRequest {
            bucket_name: "prod-data".to_string(),
            endpoint: "peer.example.com:9000".to_string(),
            target_bucket: "cold-store".to_string(),
            target_type: Some("replication".to_string()),
            access_key: None,
            secret_key: None,
            session_token: None,
            arn: None,
            update: None,
            secure: None,
            path: None,
            region: None,
            bandwidth_limit: None,
            replication_sync: None,
            storage_class: None,
            skip_tls_verify: None,
            ca_cert_pem: None,
            disable_proxy: None,
        };

        // A create without the remote credentials.
        let output = server
            .admin_set_remote_target(Parameters(base.clone()))
            .await;
        assert!(output.contains("Missing remote credentials"), "{output}");

        // An update without the ARN to update.
        let output = server
            .admin_set_remote_target(Parameters(AdminSetRemoteTargetRequest {
                update: Some(true),
                ..base.clone()
            }))
            .await;
        assert!(
            output.contains("Updating a remote target needs arn"),
            "{output}"
        );

        for (change, expected) in [
            (serde_json::json!({}), "No remote target changes requested"),
            (
                serde_json::json!({"endpoint":"https://peer.example.com:9000","access_key":"k"}),
                "Missing remote credentials",
            ),
            (
                serde_json::json!({"access_key":"k","secret_key":"s"}),
                "Missing remote connection settings",
            ),
            (
                serde_json::json!({"region":"us-east-1"}),
                "creation-only settings",
            ),
        ] {
            let mut request = serde_json::json!({
                "bucket_name": "prod-data",
                "arn": "arn:rustfs:replication:us-east-1:12345:cold",
                "update": true,
            });
            request
                .as_object_mut()
                .unwrap()
                .extend(change.as_object().unwrap().clone());
            let request = serde_json::from_value(request).unwrap();
            let output = server.admin_set_remote_target(Parameters(request)).await;
            assert!(output.contains(expected), "{output}");
        }

        // A target type the server does not define.
        let output = server
            .admin_set_remote_target(Parameters(AdminSetRemoteTargetRequest {
                target_type: Some("queue".to_string()),
                ..base
            }))
            .await;
        assert!(
            output.contains("Unsupported target type 'queue'"),
            "{output}"
        );

        assert!(endpoint.requests().is_empty(), "nothing was sent");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_remove_remote_target_sends_bucket_and_arn() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| Answer::ok("null"));
        let server = admin_server(&endpoint).await;

        let output = server
            .admin_remove_remote_target(Parameters(AdminRemoveRemoteTargetRequest {
                bucket_name: "prod-data".to_string(),
                arn: "arn:rustfs:replication:us-east-1:12345:cold".to_string(),
            }))
            .await;

        assert!(output.contains("Remote target removed!"), "{output}");
        let request = &endpoint.requests()[0];
        assert_eq!(request.method, "DELETE");
        assert!(
            request
                .target
                .starts_with("/rustfs/admin/v3/remove-remote-target?"),
            "{}",
            request.target
        );
        assert_eq!(request.query("bucket"), Some("prod-data"));
        assert_eq!(
            request.query("arn"),
            Some("arn:rustfs:replication:us-east-1:12345:cold")
        );

        // An empty ARN is refused before anything is sent.
        let output = server
            .admin_remove_remote_target(Parameters(AdminRemoveRemoteTargetRequest {
                bucket_name: "prod-data".to_string(),
                arn: "  ".to_string(),
            }))
            .await;
        assert!(output.contains("Missing arn"), "{output}");
        assert_eq!(endpoint.requests().len(), 1);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_replication_reads_render_the_aggregate_answers() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|request| {
            match (
                request.method.as_str(),
                request.target.split('?').next().unwrap_or(""),
            ) {
                ("GET", "/rustfs/admin/v3/replicationmetrics") => Answer::ok(
                    serde_json::json!({
                        "Stats": {
                            "arn:rustfs:replication:us-east-1:12345:cold": {
                                "replicationCount": 12,
                                "failed": { "totals": { "count": 3, "bytes": 300 } },
                            }
                        },
                        "replicationCount": 12,
                        "completedReplicationSize": 4096,
                        "replicaCount": 1,
                        "replicaSize": 128,
                        "failed": { "totals": { "count": 3, "bytes": 300 } },
                        "queued": { "curr": { "count": 2, "bytes": 64 } },
                        "cluster_complete": true,
                        "observed_node_count": 2,
                        "expected_node_count": 2,
                    })
                    .to_string(),
                ),
                ("POST", "/rustfs/admin/v3/replication/diff") => Answer::ok(
                    serde_json::json!({
                        "Entries": [
                            { "object": "a.bin", "versionId": "m-45", "Size": 12,
                              "deletemarker": false, "rStatus": "PENDING" },
                            { "object": "b.bin", "Size": 0,
                              "deletemarker": true, "rStatus": "FAILED" }
                        ],
                        "IsTruncated": true,
                        "ScannedVersions": 240
                    })
                    .to_string(),
                ),
                ("GET", "/rustfs/admin/v3/replication/mrf") => Answer::ok(
                    serde_json::json!({
                        "Bucket": "prod-data",
                        "Targets": [
                            { "ARN": "arn:rustfs:replication:us-east-1:12345:cold",
                              "FailedCount": 3, "FailedSize": 300,
                              "DurableCount": 5, "DurableSize": 500 }
                        ],
                        "TotalFailedCount": 3,
                        "TotalFailedSize": 300,
                        "QueuedCount": 2,
                        "QueuedSize": 64,
                        "RuntimeStatsAvailable": true,
                        "DurableBacklogAvailable": true,
                        "PerTargetDurableEntriesAvailable": true,
                        "DurableCount": 5,
                        "DurableSize": 500,
                        "ClusterComplete": true,
                        "ObservedNodeCount": 2,
                        "ExpectedNodeCount": 2
                    })
                    .to_string(),
                ),
                _ => Answer::error(400, "InvalidRequest", "unexpected test operation"),
            }
        });
        let server = admin_server(&endpoint).await;

        let output = server
            .admin_replication_metrics(Parameters(AdminBucketRequest {
                bucket_name: "prod-data".to_string(),
            }))
            .await;
        assert!(
            output.contains("Replication metrics retrieved!"),
            "{output}"
        );
        assert!(
            output.contains("2 of 2 nodes (cluster complete)"),
            "{output}"
        );
        assert!(
            output.contains(
                "• arn:rustfs:replication:us-east-1:12345:cold: replicated 12, failed 3 (300 bytes)"
            ),
            "{output}"
        );

        let output = server
            .admin_replication_diff(Parameters(AdminReplicationDiffRequest {
                bucket_name: "prod-data".to_string(),
                prefix: Some("reports/".to_string()),
            }))
            .await;
        assert!(output.contains("Replication diff retrieved!"), "{output}");
        assert!(
            output.contains("• a.bin (version m-45): PENDING, 12 bytes"),
            "{output}"
        );
        assert!(
            output.contains("scan stopped at the server's version cap"),
            "{output}"
        );
        // The prefix travels in the JSON body, the aggregate flag in the query.
        let request = &endpoint.requests()[1];
        assert_eq!(request.method, "POST");
        assert_eq!(
            request.target,
            "/rustfs/admin/v3/replication/diff?bucket=prod-data&aggregate=true"
        );
        let body: serde_json::Value =
            serde_json::from_str(&request.body_text()).expect("JSON body");
        assert_eq!(body["prefix"], "reports/");

        let output = server
            .admin_replication_mrf(Parameters(AdminBucketRequest {
                bucket_name: "prod-data".to_string(),
            }))
            .await;
        assert!(
            output.contains("Replication backlog retrieved!"),
            "{output}"
        );
        assert!(output.contains("3 object(s), 300 bytes"), "{output}");
        assert!(
            output.contains("• arn:rustfs:replication:us-east-1:12345:cold: failed 3, durable 5"),
            "{output}"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_replication_diff_bounds_large_previews() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| {
            let object = "文".repeat(300);
            let entries =
                vec![serde_json::json!({"object":object,"Size":1,"rStatus":"FAILED"}); 300];
            Answer::ok(
                serde_json::json!({
                    "Entries": entries, "ScannedVersions": 450, "IsTruncated": false,
                })
                .to_string(),
            )
        });
        let server = admin_server(&endpoint).await;
        let output = server
            .admin_replication_diff(Parameters(AdminReplicationDiffRequest {
                bucket_name: "prod-data".into(),
                prefix: None,
            }))
            .await;
        assert!(output.contains("**Pending/Failed Versions:** 300"));
        assert!(output.contains("**Versions Scanned:** 450"));
        assert!(output.contains("Preview entries omitted: "));
        let (_, preview) = output.split_once("**Pending/failed versions:**\n").unwrap();
        let (lines, omitted) = preview.split_once("\nPreview entries omitted: ").unwrap();
        let omitted: usize = omitted.split('.').next().unwrap().parse().unwrap();
        assert!(lines.len() <= MAX_ADMIN_RAW_JSON_BYTES);
        assert_eq!(lines.lines().count() + omitted, 300);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_replication_mrf_reports_missing_sources_as_unknown() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|request| {
            let ledger = request.query("bucket") == Some("ledger-only");
            Answer::ok(
                serde_json::json!({
                    "Targets": [{"ARN":"target-one","FailedCount":0,"DurableCount":0}],
                    "TotalFailedCount": 0,
                    "TotalFailedSize": 0,
                    "QueuedCount": 0,
                    "QueuedSize": 0,
                    "RuntimeStatsAvailable": false,
                    "DurableBacklogAvailable": ledger,
                    "PerTargetDurableEntriesAvailable": !ledger,
                    "DurableCount": if ledger { 5 } else { 0 },
                    "DurableSize": if ledger { 500 } else { 0 },
                })
                .to_string(),
            )
        });
        let server = admin_server(&endpoint).await;
        for (bucket, total, note) in [
            (
                "ledger-only",
                "**Durable Backlog:** 5 object(s), 500 bytes",
                "cannot all be attributed",
            ),
            (
                "no-ledger",
                "**Durable Backlog:** unknown",
                "ledger is unavailable",
            ),
        ] {
            let output = server
                .admin_replication_mrf(Parameters(AdminBucketRequest {
                    bucket_name: bucket.into(),
                }))
                .await;
            for expected in [
                "**Failed:** unknown",
                "**Queued:** unknown",
                "• target-one: failed unknown, durable unknown",
                "Runtime replication statistics are unavailable",
                total,
                note,
            ] {
                assert!(output.contains(expected), "missing {expected}: {output}");
            }
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_tier_stats_preserves_unknown_inventory() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| {
            Answer::ok(
                r#"{"contractVersion":2,"tiers":[{"name":"WARM","type":"MINIO","transitionsLast24h":{"numObjects":1,"totalSize":9}}]}"#,
            )
        });
        let server = admin_server(&endpoint).await;
        let output = server
            .admin_tier_stats(Parameters(AdminTierStatsRequest { tier: None }))
            .await;
        assert!(output.contains("WARM (MINIO): stored not accounted yet (object count unknown); transitions (24h): 1 object(s), 9 bytes"), "{output}");
        assert!(!output.contains("0 object(s)"), "{output}");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_tier_stats_renders_the_contract_v2_answer() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|request| {
            assert_eq!(
                request.target, "/rustfs/admin/v3/tier-stats?tier=WARM-MINIO",
                "{}",
                request.target
            );
            Answer::ok(
                serde_json::json!({
                    "contractVersion": 2,
                    "inventory": { "status": "accounted", "updatedAt": "2026-01-01T00:00:00Z" },
                    "activity": { "status": "complete", "nodesReporting": 1, "nodesExpected": 1 },
                    "tiers": [
                        {
                            "name": "WARM-MINIO",
                            "type": "minio",
                            "inventory": { "totalSize": 1024, "numVersions": 3, "numObjects": 2 },
                            "transitionsLast24h": { "totalSize": 512, "numVersions": 1, "numObjects": 1 }
                        }
                    ]
                })
                .to_string(),
            )
        });
        let server = admin_server(&endpoint).await;

        let output = server
            .admin_tier_stats(Parameters(AdminTierStatsRequest {
                tier: Some("WARM-MINIO".to_string()),
            }))
            .await;

        assert!(output.contains("Tier statistics retrieved!"), "{output}");
        assert!(output.contains("**Contract Version:** 2"), "{output}");
        assert!(output.contains("1 of 1 nodes reporting"), "{output}");
        assert!(
            output.contains("• WARM-MINIO (minio): stored 1024 bytes across 2 object(s); transitions (24h): 1 object(s), 512 bytes"),
            "{output}"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_notification_target_tools_build_and_redact() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|request| {
            match (
                request.method.as_str(),
                request.target.split('?').next().unwrap_or(""),
            ) {
                ("PUT", "/rustfs/admin/v3/target/notify_webhook/primary-hook") => {
                    Answer::ok("null")
                }
                ("DELETE", "/rustfs/admin/v3/target/notify_kafka/legacy/reset") => {
                    Answer::ok("null")
                }
                ("DELETE", "/rustfs/admin/v3/target/notify_webhook/primary-hook/reset") => {
                    Answer::ok("null")
                }
                _ => Answer::error(400, "InvalidRequest", "unexpected test operation"),
            }
        });
        let server = admin_server(&endpoint).await;

        let mut key_values = std::collections::BTreeMap::new();
        key_values.insert(
            "endpoint".to_string(),
            "http://127.0.0.1:3000/hook".to_string(),
        );
        key_values.insert("auth_token".to_string(), "sekret-token".to_string());
        let output = server
            .admin_set_notification_target(Parameters(AdminSetTargetRequest {
                target_type: "notify_webhook".to_string(),
                target_name: "primary-hook".to_string(),
                key_values: key_values.clone(),
            }))
            .await;

        assert!(
            output.contains("Notification target configured!"),
            "{output}"
        );
        // The keys are listed, the secret values are not echoed.
        assert!(output.contains("auth_token, endpoint"), "{output}");
        assert!(!output.contains("sekret-token"), "{output}");
        assert!(!output.contains("/hook"), "{output}");
        let request = &endpoint.requests()[0];
        assert_eq!(request.method, "PUT");
        let body: serde_json::Value =
            serde_json::from_str(&request.body_text()).expect("JSON body");
        let pairs: Vec<(String, String)> = body["key_values"]
            .as_array()
            .expect("key_values array")
            .iter()
            .map(|kv| {
                (
                    kv["key"].as_str().expect("key").to_string(),
                    kv["value"].as_str().expect("value").to_string(),
                )
            })
            .collect();
        assert_eq!(
            pairs,
            vec![
                ("auth_token".to_string(), "sekret-token".to_string()),
                (
                    "endpoint".to_string(),
                    "http://127.0.0.1:3000/hook".to_string()
                ),
            ]
        );

        let output = server
            .admin_remove_notification_target(Parameters(AdminTargetNameRequest {
                target_type: "notify_kafka".to_string(),
                target_name: "legacy".to_string(),
            }))
            .await;
        assert!(output.contains("Notification target removed!"), "{output}");
        let request = &endpoint.requests()[1];
        assert_eq!(request.method, "DELETE");
        assert_eq!(
            request.target,
            "/rustfs/admin/v3/target/notify_kafka/legacy/reset"
        );

        // A path met character in the type or name is refused unsigned.
        let output = server
            .admin_remove_notification_target(Parameters(AdminTargetNameRequest {
                target_type: "notify_webhook/../../target".to_string(),
                target_name: "hook".to_string(),
            }))
            .await;
        assert!(output.contains("Invalid target type"), "{output}");
        assert_eq!(endpoint.requests().len(), 2, "refusals sent nothing");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_audit_target_tools_build_list_and_remove() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|request| {
            match (
                request.method.as_str(),
                request.target.split('?').next().unwrap_or(""),
            ) {
                ("GET", "/rustfs/admin/v3/audit/target/list") => Answer::ok(
                    serde_json::json!({
                        "audit_endpoints": [
                            {
                                "account_id": "main",
                                "service": "audit_webhook",
                                "status": "online",
                                "health_state": "online",
                                "health_reason": "reachable",
                                "source": "config"
                            },
                            {
                                "account_id": "side",
                                "service": "audit_kafka",
                                "status": "offline",
                                "health_state": "offline",
                                "health_reason": "unreachable",
                                "source": "env"
                            }
                        ]
                    })
                    .to_string(),
                ),
                ("PUT", "/rustfs/admin/v3/audit/target/audit_webhook/main") => Answer::ok("null"),
                ("DELETE", "/rustfs/admin/v3/audit/target/audit_webhook/main/reset") => {
                    Answer::ok("null")
                }
                _ => Answer::error(400, "InvalidRequest", "unexpected test operation"),
            }
        });
        let server = admin_server(&endpoint).await;

        let output = server.admin_list_audit_targets().await;
        assert!(output.contains("Audit targets listed!"), "{output}");
        assert!(output.contains("**Audit Targets:** 2"), "{output}");
        assert!(
            output.contains("• main (audit_webhook): online - reachable [config]"),
            "{output}"
        );
        assert!(
            output.contains("• side (audit_kafka): offline - unreachable [env]"),
            "{output}"
        );

        let mut key_values = std::collections::BTreeMap::new();
        key_values.insert(
            "endpoint".to_string(),
            "http://127.0.0.1:3001/audit".to_string(),
        );
        key_values.insert("auth_token".to_string(), "audit-sekret".to_string());
        let output = server
            .admin_set_audit_target(Parameters(AdminSetTargetRequest {
                target_type: "audit_webhook".to_string(),
                target_name: "main".to_string(),
                key_values,
            }))
            .await;
        assert!(output.contains("Audit target configured!"), "{output}");
        assert!(!output.contains("audit-sekret"), "{output}");
        let request = &endpoint.requests()[1];
        assert_eq!(request.method, "PUT");
        assert_eq!(
            request.target,
            "/rustfs/admin/v3/audit/target/audit_webhook/main"
        );
        let body: serde_json::Value =
            serde_json::from_str(&request.body_text()).expect("JSON body");
        assert_eq!(body["key_values"][0]["key"], "auth_token");
        assert_eq!(body["key_values"][0]["value"], "audit-sekret");

        // The removal route of the server carries the reset suffix.
        let output = server
            .admin_remove_audit_target(Parameters(AdminTargetNameRequest {
                target_type: "audit_webhook".to_string(),
                target_name: "main".to_string(),
            }))
            .await;
        assert!(output.contains("Audit target removed!"), "{output}");
        let request = &endpoint.requests()[2];
        assert_eq!(request.method, "DELETE");
        assert_eq!(
            request.target,
            "/rustfs/admin/v3/audit/target/audit_webhook/main/reset"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_site_replication_reads_reach_their_routes() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|request| match request.target.as_str() {
            "/rustfs/admin/v3/site-replication/info" => Answer::ok(
                r#"{"enabled":true,"name":"site-a","apiVersion":"v4","sites":[
                    {"name":"site-b","deploymentID":"22222222-2222-2222-2222-222222222222","endpoint":"https://peer.example.com"}],
                    "pendingOperation":{"type":"remove"}}"#,
            ),
            "/rustfs/admin/v3/site-replication/status" => Answer::ok(
                r#"{"enabled":true,"Sites":{"11111111-1111-1111-1111-111111111111":{},"22222222-2222-2222-2222-222222222222":{}},"PeerErrors":{}}"#,
            ),
            "/rustfs/admin/v3/site-replication/metainfo" => Answer::ok(
                r#"{"deploymentID":"11111111-1111-1111-1111-111111111111","buckets":{"a":{},"b":{}},"policies":{},"userInfoMap":{},"groupDescMap":{}}"#,
            ),
            "/rustfs/admin/v3/site-replication/repair/status?operation-id=11111111-1111-1111-1111-111111111111" => {
                Answer::ok(r#"{"status":"Success","mode":"execute"}"#)
            }
            _ => unreachable!("unexpected site replication request"),
        });
        let server = admin_server(&endpoint).await;

        let info = server.admin_site_replication_info().await;
        assert!(info.contains("Site replication info retrieved!"), "{info}");
        assert!(info.contains("**Enabled:** true"), "{info}");
        assert!(info.contains("**Site Name:** site-a"), "{info}");
        assert!(
            info.contains("site-b (22222222-2222-2222-2222-222222222222)"),
            "{info}"
        );
        // A pending lifecycle operation is called out, not silently shown.
        assert!(
            info.contains("lifecycle operation is still pending"),
            "{info}"
        );

        let status = server.admin_site_replication_status().await;
        assert!(
            status.contains("Site replication status retrieved!"),
            "{status}"
        );
        assert!(status.contains("**Sites:** 2"), "{status}");
        assert!(status.contains("**Peer Errors:** 0"), "{status}");
        assert!(status.contains("**Pending Operation:** none"), "{status}");

        let metainfo = server.admin_site_replication_metainfo().await;
        assert!(
            metainfo.contains("Site replication metainfo retrieved!"),
            "{metainfo}"
        );
        assert!(
            metainfo.contains("**Deployment ID:** 11111111-1111-1111-1111-111111111111"),
            "{metainfo}"
        );
        assert!(metainfo.contains("**Buckets:** 2"), "{metainfo}");
        assert!(metainfo.contains("**Users:** 0"), "{metainfo}");

        let repair_status = server
            .admin_site_replication_repair_status(Parameters(
                AdminSiteReplicationRepairStatusRequest {
                    operation_id: "11111111-1111-1111-1111-111111111111".to_string(),
                },
            ))
            .await;
        assert!(
            repair_status.contains("Site replication repair status retrieved!"),
            "{repair_status}"
        );
        assert!(
            repair_status.contains("**Status:** Success"),
            "{repair_status}"
        );

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 4, "one GET per read");
        assert_eq!(requests[0].target, "/rustfs/admin/v3/site-replication/info");
        assert_eq!(
            requests[1].target,
            "/rustfs/admin/v3/site-replication/status"
        );
        assert_eq!(
            requests[2].target,
            "/rustfs/admin/v3/site-replication/metainfo"
        );
        assert_eq!(
            requests[3].target,
            "/rustfs/admin/v3/site-replication/repair/status?operation-id=11111111-1111-1111-1111-111111111111"
        );

        // A blank operation ID is refused before anything is sent.
        let refused = server
            .admin_site_replication_repair_status(Parameters(
                AdminSiteReplicationRepairStatusRequest {
                    operation_id: "  ".to_string(),
                },
            ))
            .await;
        assert!(refused.contains("Missing operation ID"), "{refused}");
        assert_eq!(endpoint.requests().len(), 4, "nothing extra was sent");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_site_replication_resync_sends_operation_and_peer() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|request| {
            assert_eq!(request.method, "PUT", "{request:?}");
            assert_eq!(
                request.target,
                "/rustfs/admin/v3/site-replication/resync/op?operation=start"
            );
            Answer::ok(
                r#"{"op":"start","id":"33333333-3333-3333-3333-333333333333","status":"success","state":"pending","failedBuckets":0}"#,
            )
        });
        let server = admin_server(&endpoint).await;

        let output = server
            .admin_site_replication_resync(Parameters(AdminSiteReplicationResyncRequest {
                deployment_id: "22222222-2222-2222-2222-222222222222".to_string(),
                operation: "start".to_string(),
                continuation_token: None,
                limit: None,
            }))
            .await;
        assert!(
            output.contains("Site resync operation answered!"),
            "{output}"
        );
        assert!(output.contains("**State:** pending"), "{output}");
        assert_eq!(endpoint.requests().len(), 1);
        // The route reads the peer from the body by its deployment ID.
        assert_eq!(
            endpoint.requests()[0].body_text(),
            r#"{"deploymentID":"22222222-2222-2222-2222-222222222222"}"#
        );

        // Refusals happen before anything is signed or sent.
        for (deployment_id, operation) in [
            (" ", "start"),
            ("22222222-2222-2222-2222-222222222222", "restart"),
            ("22222222-2222-2222-2222-222222222222", ""),
        ] {
            let refused = server
                .admin_site_replication_resync(Parameters(AdminSiteReplicationResyncRequest {
                    deployment_id: deployment_id.to_string(),
                    operation: operation.to_string(),
                    continuation_token: None,
                    limit: None,
                }))
                .await;
            assert!(
                refused.starts_with("❌ **"),
                "{operation} / {deployment_id}: {refused}"
            );
        }
        assert_eq!(endpoint.requests().len(), 1, "nothing extra was sent");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_site_replication_resync_paginates_status() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|request| match request.target.as_str() {
            "/rustfs/admin/v3/site-replication/resync/op?operation=status" => Answer::ok(
                r#"{"op":"status","truncated":true,"nextContinuationToken":"opaque+&/%="}"#,
            ),
            "/rustfs/admin/v3/site-replication/resync/op?operation=status&continuationToken=opaque%2B%26%2F%25%3D&limit=25" => {
                Answer::ok(
                    r#"{"op":"status","truncated":false,"buckets":[{"bucket":"next-bucket"}]}"#,
                )
            }
            _ => Answer::error(400, "InvalidRequest", "unexpected test operation"),
        });
        let server = admin_server(&endpoint).await;
        let call = |operation: &str, token: Option<&str>, limit| {
            Parameters(AdminSiteReplicationResyncRequest {
                deployment_id: "22222222-2222-2222-2222-222222222222".to_string(),
                operation: operation.to_string(),
                continuation_token: token.map(str::to_string),
                limit,
            })
        };
        let first = server
            .admin_site_replication_resync(call("status", None, None))
            .await;
        assert!(
            first.contains("**Next Continuation Token:** opaque+&/%="),
            "{first}"
        );
        let next = server
            .admin_site_replication_resync(call("status", Some("opaque+&/%="), Some(25)))
            .await;
        assert!(next.contains("next-bucket"), "{next}");

        for (operation, token, limit, expected) in [
            (
                "start",
                Some("cursor"),
                None,
                "Pagination applies to resync status only",
            ),
            (
                "cancel",
                None,
                Some(25),
                "Pagination applies to resync status only",
            ),
            ("status", None, Some(0), "limit must be between 1 and 1000"),
            (
                "status",
                None,
                Some(1001),
                "limit must be between 1 and 1000",
            ),
            (
                "status",
                Some(""),
                None,
                "continuation token cannot be empty",
            ),
        ] {
            let refusal = server
                .admin_site_replication_resync(call(operation, token, limit))
                .await;
            assert!(refusal.contains(expected), "{refusal}");
        }
        let requests = endpoint.requests();
        assert_eq!(requests.len(), 2, "validation failures send nothing");
        for request in &requests {
            assert_eq!(request.method, "PUT");
            assert_eq!(
                request.body_text(),
                r#"{"deploymentID":"22222222-2222-2222-2222-222222222222"}"#
            );
        }
    }

    #[test]
    fn test_site_replication_repair_rejects_unknown_scope_fields() {
        let args = serde_json::json!({
            "mode":"execute",
            "preflight_token":"test-token",
            "operation_id":"44444444-4444-4444-4444-444444444444",
            "bucket":"other-bucket",
        });
        let result = serde_json::from_value::<AdminSiteReplicationRepairRequest>(args);
        let Err(error) = result else {
            panic!("repair accepted an unknown bucket field")
        };
        assert!(error.to_string().contains("unknown field"), "{error}");
        assert!(error.to_string().contains("bucket"), "{error}");

        let router = RustfsMcpServer::tool_router();
        let repair = router.get("admin_site_replication_repair").unwrap();
        assert_eq!(repair.input_schema["additionalProperties"], false);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_site_replication_repair_error_reports_operation_id() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint =
            FakeS3::start(|_| Answer::error(503, "ServiceUnavailable", "peer unavailable"));
        let server = admin_server(&endpoint).await;
        let id = "44444444-4444-4444-4444-444444444444";
        let output = server
            .admin_site_replication_repair(Parameters(AdminSiteReplicationRepairRequest {
                mode: "execute".into(),
                preflight_token: Some("test-token".into()),
                operation_id: Some(id.into()),
            }))
            .await;
        assert!(
            output.contains("Failed to run the site replication repair"),
            "{output}"
        );
        assert!(
            output.contains(&format!("**Operation ID:** {id}")),
            "{output}"
        );
        assert!(
            output.contains("admin_site_replication_repair_status"),
            "{output}"
        );
        let requests = endpoint.requests();
        assert_eq!(requests.len(), 1);
        let body: serde_json::Value = serde_json::from_slice(&requests[0].body).unwrap();
        assert_eq!(body["operationId"], id);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_site_replication_repair_dry_run_then_execute() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|request| {
            assert_eq!(request.method, "PUT", "{request:?}");
            assert_eq!(request.target, "/rustfs/admin/v3/site-replication/repair");
            let body: serde_json::Value =
                serde_json::from_str(&request.body_text()).expect("the repair body is JSON");
            match body["mode"].as_str() {
                Some("dry-run") => {
                    assert_eq!(body, serde_json::json!({ "mode": "dry-run" }));
                    Answer::ok(
                        r#"{"mode":"dry-run","status":"planned","preflightToken":"token-43-characters-long-aaaaaaaaaaaaaaaaaaaaa"}"#,
                    )
                }
                Some("execute") => {
                    assert_eq!(
                        body,
                        serde_json::json!({
                            "mode": "execute",
                            "preflightToken": "token-43-characters-long-aaaaaaaaaaaaaaaaaaaaa",
                            "operationId": "44444444-4444-4444-4444-444444444444",
                        })
                    );
                    Answer::ok(r#"{"status":"Partial"}"#)
                }
                other => unreachable!("unexpected repair mode {other:?}"),
            }
        });
        let server = admin_server(&endpoint).await;

        let dry_run = server
            .admin_site_replication_repair(Parameters(AdminSiteReplicationRepairRequest {
                mode: "dry-run".to_string(),
                preflight_token: None,
                operation_id: None,
            }))
            .await;
        assert!(
            dry_run.contains("Site replication repair answered!"),
            "{dry_run}"
        );
        assert!(dry_run.contains("**Status:** planned"), "{dry_run}");
        assert!(dry_run.contains("Nothing was changed yet"), "{dry_run}");

        let execute = server
            .admin_site_replication_repair(Parameters(AdminSiteReplicationRepairRequest {
                mode: "execute".to_string(),
                preflight_token: Some(
                    " token-43-characters-long-aaaaaaaaaaaaaaaaaaaaa ".to_string(),
                ),
                operation_id: Some("44444444-4444-4444-4444-444444444444".to_string()),
            }))
            .await;
        assert!(execute.contains("**Status:** Partial"), "{execute}");
        assert!(
            execute.contains("**Operation ID:** 44444444-4444-4444-4444-444444444444"),
            "{execute}"
        );

        // Refusals happen before anything is signed or sent.
        for (mode, preflight_token, operation_id, expected) in [
            ("resume", None, None, "Unsupported repair mode"),
            ("execute", None, None, "Execute needs a preflight token"),
            (
                "execute",
                Some("token"),
                None,
                "Execute needs an operation ID",
            ),
            (
                "execute",
                Some("token"),
                Some(" "),
                "Execute needs an operation ID",
            ),
            (
                "execute",
                Some("  "),
                None,
                "Execute needs a preflight token",
            ),
            ("dry-run", Some("token"), None, "takes no preflight token"),
            (
                "dry-run",
                None,
                Some("44444444-4444-4444-4444-444444444444"),
                "takes no preflight token",
            ),
        ] {
            let refused = server
                .admin_site_replication_repair(Parameters(AdminSiteReplicationRepairRequest {
                    mode: mode.to_string(),
                    preflight_token: preflight_token.map(str::to_string),
                    operation_id: operation_id.map(str::to_string),
                }))
                .await;
            assert!(
                refused.contains(expected),
                "{mode}: expected {expected} in {refused}"
            );
        }
        assert_eq!(endpoint.requests().len(), 2, "nothing extra was sent");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_export_bucket_metadata_saves_the_archive_locally() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let mut archive = vec![9; 9 * 1024 * 1024];
        archive[..4].copy_from_slice(b"PK\x03\x04");
        let endpoint = FakeS3::start({
            let archive = archive.clone();
            move |request| {
                assert_eq!(request.query("bucket"), Some("probe.bucket-1"));
                Answer::binary(archive.clone())
            }
        });
        let server = admin_server(&endpoint).await;
        let dir = tempfile::tempdir().unwrap();
        let file_path = dir.path().join("meta").join("bucket-meta.zip");

        let output = server
            .admin_export_bucket_metadata(Parameters(AdminExportBucketMetadataRequest {
                bucket_name: Some("probe.bucket-1".to_string()),
                diagnostic: Some(true),
                file_path: file_path.display().to_string(),
            }))
            .await;

        assert!(output.contains("Bucket metadata exported!"), "{output}");
        assert_eq!(
            endpoint.requests()[0].target,
            "/rustfs/admin/v3/export-bucket-metadata?bucket=probe.bucket-1&diagnostic=true"
        );
        let saved = tokio::fs::read(&file_path).await.expect("archive saved");
        assert!(saved == archive, "the full archive reaches the file");
        assert!(output.contains("meta/bucket-meta.zip"), "{output}");
        assert!(output.contains("Inspection only"), "{output}");
        assert!(output.contains("_diagnostic/"), "{output}");
        assert!(!output.contains("admin_import_bucket_metadata"), "{output}");

        let output = server
            .admin_export_bucket_metadata(Parameters(AdminExportBucketMetadataRequest {
                bucket_name: Some("probe.bucket-1".to_string()),
                diagnostic: None,
                file_path: file_path.display().to_string(),
            }))
            .await;
        assert!(output.contains("Bucket metadata exported!"), "{output}");
        assert!(
            output.contains("use admin_import_bucket_metadata"),
            "{output}"
        );
        assert!(!output.contains("Inspection only"), "{output}");
        assert_eq!(
            endpoint.requests()[1].target,
            "/rustfs/admin/v3/export-bucket-metadata?bucket=probe.bucket-1"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_import_bucket_metadata_reads_and_sends_the_local_archive() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| Answer::ok(""));
        let server = admin_server(&endpoint).await;
        let dir = tempfile::tempdir().unwrap();
        let archive_path = dir.path().join("bucket-meta.zip");
        tokio::fs::write(&archive_path, [b'P', b'K', 5, 6])
            .await
            .unwrap();

        let output = server
            .admin_import_bucket_metadata(Parameters(AdminImportBucketMetadataRequest {
                file_path: archive_path.display().to_string(),
            }))
            .await;

        assert!(output.contains("Bucket metadata imported!"), "{output}");
        let request = &endpoint.requests()[0];
        assert_eq!(request.method, "PUT");
        assert_eq!(request.target, "/rustfs/admin/v3/import-bucket-metadata");
        assert_eq!(request.header("content-type"), Some("application/zip"));
        assert_eq!(request.body, vec![b'P', b'K', 5, 6]);

        // A file that is no ZIP archive is refused before a request is sent.
        let not_zip = dir.path().join("notes.json");
        tokio::fs::write(&not_zip, b"{}").await.unwrap();
        let sent = endpoint.requests().len();
        let output = server
            .admin_import_bucket_metadata(Parameters(AdminImportBucketMetadataRequest {
                file_path: not_zip.display().to_string(),
            }))
            .await;
        assert!(output.contains("is not a ZIP archive"), "{output}");
        assert_eq!(endpoint.requests().len(), sent);
    }

    #[tokio::test]
    async fn test_admin_import_bucket_metadata_refuses_oversized_and_non_regular_files() {
        use crate::s3_client::fake_s3::{FakeS3, OK};

        let endpoint = FakeS3::start(|_| OK);
        let server = admin_server(&endpoint).await;
        let dir = tempfile::tempdir().unwrap();
        let oversized = dir.path().join("too-large.zip");
        let file = tokio::fs::File::create(&oversized).await.unwrap();
        file.set_len(100 * 1024 * 1024 + 1).await.unwrap();
        drop(file);
        let output = server
            .admin_import_bucket_metadata(Parameters(AdminImportBucketMetadataRequest {
                file_path: oversized.display().to_string(),
            }))
            .await;
        assert!(output.contains("too large"), "{output}");

        let output = server
            .admin_import_bucket_metadata(Parameters(AdminImportBucketMetadataRequest {
                file_path: dir.path().display().to_string(),
            }))
            .await;
        assert!(output.contains("not a regular archive file"), "{output}");
        #[cfg(unix)]
        {
            let output = server
                .admin_import_bucket_metadata(Parameters(AdminImportBucketMetadataRequest {
                    file_path: "/dev/null".to_string(),
                }))
                .await;
            assert!(output.contains("not a regular archive file"), "{output}");
        }
        assert!(
            endpoint.requests().is_empty(),
            "local refusals send nothing"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_recover_orphaned_bucket_names_the_incarnation() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        const INCARNATION: &str = "7b2e1c5a-9f3d-4a8b-b6c1-2e9f0a7d8e4c";
        let endpoint = FakeS3::start(|_| {
            Answer::ok(
                r#"{"bucket":"orphan","retiredIncarnationId":"7b2e1c5a-9f3d-4a8b-b6c1-2e9f0a7d8e4c"}"#,
            )
        });
        let server = admin_server(&endpoint).await;

        // A malformed incarnation id is refused before a request is signed.
        let output = server
            .admin_recover_orphaned_bucket(Parameters(AdminRecoverOrphanedBucketRequest {
                bucket_name: "orphan".to_string(),
                expected_incarnation_id: "not-a-uuid".to_string(),
            }))
            .await;
        assert!(output.contains("Invalid incarnation id"), "{output}");
        assert!(endpoint.requests().is_empty());

        let output = server
            .admin_recover_orphaned_bucket(Parameters(AdminRecoverOrphanedBucketRequest {
                bucket_name: "orphan".to_string(),
                expected_incarnation_id: INCARNATION.to_string(),
            }))
            .await;
        assert!(output.contains("Orphaned bucket recovered!"), "{output}");
        let request = &endpoint.requests()[0];
        assert_eq!(request.method, "POST");
        assert_eq!(
            request.target,
            "/rustfs/admin/v3/recover-orphaned-bucket/orphan"
        );
        assert_eq!(
            request.body_text(),
            r#"{"expectedIncarnationId":"7b2e1c5a-9f3d-4a8b-b6c1-2e9f0a7d8e4c"}"#
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_durability_and_etag_reads_render_inherit_and_default() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|request| match request.target.as_str() {
            "/rustfs/admin/v3/bucket-durability/tuned.bucket-1" => {
                Answer::ok(r#"{"bucket":"tuned.bucket-1","mode":"relaxed"}"#)
            }
            "/rustfs/admin/v3/bucket-durability/plain.bucket-1" => {
                Answer::ok(r#"{"bucket":"plain.bucket-1","mode":null}"#)
            }
            "/rustfs/admin/v3/bucket-etag/tuned.bucket-1" => {
                Answer::ok(r#"{"bucket":"tuned.bucket-1","algorithm":"xxh3"}"#)
            }
            "/rustfs/admin/v3/bucket-etag/plain.bucket-1" => {
                Answer::ok(r#"{"bucket":"plain.bucket-1","algorithm":null}"#)
            }
            other => unreachable!("unexpected target {other}"),
        });
        let server = admin_server(&endpoint).await;

        let output = server
            .admin_bucket_durability(Parameters(AdminBucketRequest {
                bucket_name: "tuned.bucket-1".to_string(),
            }))
            .await;
        assert!(output.contains("Bucket durability retrieved!"), "{output}");
        assert!(
            output.contains("**Mode:** relaxed (bucket override)"),
            "{output}"
        );

        let output = server
            .admin_bucket_durability(Parameters(AdminBucketRequest {
                bucket_name: "plain.bucket-1".to_string(),
            }))
            .await;
        assert!(
            output.contains("**Mode:** inherit (no bucket override)"),
            "{output}"
        );

        let output = server
            .admin_get_bucket_etag(Parameters(AdminBucketRequest {
                bucket_name: "tuned.bucket-1".to_string(),
            }))
            .await;
        assert!(
            output.contains("Bucket ETag algorithm retrieved!"),
            "{output}"
        );
        assert!(
            output.contains("**Algorithm:** xxh3 (bucket setting)"),
            "{output}"
        );

        let output = server
            .admin_get_bucket_etag(Parameters(AdminBucketRequest {
                bucket_name: "plain.bucket-1".to_string(),
            }))
            .await;
        assert!(
            output.contains("**Algorithm:** md5 (default, no bucket setting)"),
            "{output}"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_set_and_delete_bucket_etag() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint =
            FakeS3::start(|_| Answer::ok(r#"{"bucket":"kv-cache.bucket-1","algorithm":"xxh3"}"#));
        let server = admin_server(&endpoint).await;

        // An algorithm the server would refuse is refused locally first.
        let output = server
            .admin_set_bucket_etag(Parameters(AdminSetBucketEtagRequest {
                bucket_name: "kv-cache.bucket-1".to_string(),
                algorithm: "sha256".to_string(),
            }))
            .await;
        assert!(output.contains("Invalid ETag algorithm"), "{output}");
        assert!(endpoint.requests().is_empty());

        // The algorithm is normalized before it is sent.
        let output = server
            .admin_set_bucket_etag(Parameters(AdminSetBucketEtagRequest {
                bucket_name: "kv-cache.bucket-1".to_string(),
                algorithm: " XXH3 ".to_string(),
            }))
            .await;
        assert!(output.contains("Bucket ETag algorithm set!"), "{output}");
        let request = &endpoint.requests()[0];
        assert_eq!(request.method, "PUT");
        assert_eq!(
            request.target,
            "/rustfs/admin/v3/bucket-etag/kv-cache.bucket-1"
        );
        assert_eq!(request.body_text(), r#"{"algorithm":"xxh3"}"#);

        let output = server
            .admin_delete_bucket_etag(Parameters(AdminBucketRequest {
                bucket_name: "kv-cache.bucket-1".to_string(),
            }))
            .await;
        assert!(
            output.contains("Bucket ETag algorithm removed!"),
            "{output}"
        );
        assert_eq!(endpoint.requests()[1].method, "DELETE");
        assert_eq!(
            endpoint.requests()[1].target,
            "/rustfs/admin/v3/bucket-etag/kv-cache.bucket-1"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_on_demand_tools_cover_config_status_and_backfill() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};
        use std::collections::BTreeMap;

        let endpoint = FakeS3::start(|request| match request.target.as_str() {
            "/rustfs/admin/v3/on-demand-migration/src.bucket-1?dry-run=true" => Answer::ok(
                r#"{"bucket":"src.bucket-1","dry_run":true,"probe":{"reachable":true,"listable":false,"sample_key":null}}"#,
            ),
            "/rustfs/admin/v3/on-demand-migration/src.bucket-1/status" => Answer::ok(
                r#"{"configured":true,"enabled":true,"module_enabled":true,"provider":"aws","endpoint_host":"source.example","inflight_pulls":3,"queue_depth":7}"#,
            ),
            "/rustfs/admin/v3/on-demand-migration/src.bucket-1/backfill?op=start" => Answer::ok(
                r#"{"bucket":"src.bucket-1","job":{"job_id":"7b2e1c5a-9f3d-4a8b-b6c1-2e9f0a7d8e4c"}}"#,
            ),
            other => unreachable!("unexpected target {other}"),
        });
        let server = admin_server(&endpoint).await;

        let output = server
            .admin_on_demand_migrate(Parameters(AdminOnDemandMigrateRequest {
                bucket_name: "src.bucket-1".to_string(),
                config: [
                    ("provider".to_string(), serde_json::json!("aws")),
                    ("region".to_string(), serde_json::json!("us-east-1")),
                    ("bucket".to_string(), serde_json::json!("source")),
                ]
                .into_iter()
                .collect::<BTreeMap<_, _>>(),
                dry_run: Some(true),
            }))
            .await;
        assert!(
            output.contains("On-demand migration configured!"),
            "{output}"
        );
        assert!(
            output.contains("Dry Run:** yes (nothing saved)"),
            "{output}"
        );
        let request = &endpoint.requests()[0];
        assert_eq!(request.method, "PUT");
        assert_eq!(
            request.target,
            "/rustfs/admin/v3/on-demand-migration/src.bucket-1?dry-run=true"
        );
        assert_eq!(
            request.body_text(),
            r#"{"bucket":"source","provider":"aws","region":"us-east-1"}"#
        );

        let output = server
            .admin_on_demand_migration_status(Parameters(AdminBucketRequest {
                bucket_name: "src.bucket-1".to_string(),
            }))
            .await;
        assert!(
            output.contains("On-demand migration status retrieved!"),
            "{output}"
        );
        assert!(output.contains("**Inflight Pulls:** 3"), "{output}");

        // An operation the route does not know is refused before anything
        // is sent.
        let output = server
            .admin_on_demand_backfill(Parameters(AdminOnDemandBackfillRequest {
                bucket_name: "src.bucket-1".to_string(),
                operation: "pause".to_string(),
                prefix: None,
                skip_existing: None,
                dry_run: None,
            }))
            .await;
        assert!(output.contains("Invalid operation"), "{output}");
        assert_eq!(endpoint.requests().len(), 2);

        let output = server
            .admin_on_demand_backfill(Parameters(AdminOnDemandBackfillRequest {
                bucket_name: "src.bucket-1".to_string(),
                operation: "start".to_string(),
                prefix: Some("photos/".to_string()),
                skip_existing: Some("etag_or_size".to_string()),
                dry_run: None,
            }))
            .await;
        assert!(output.contains("Backfill started!"), "{output}");
        let request = &endpoint.requests()[2];
        assert_eq!(request.method, "POST");
        assert_eq!(
            request.target,
            "/rustfs/admin/v3/on-demand-migration/src.bucket-1/backfill?op=start"
        );
        assert_eq!(
            request.body_text(),
            r#"{"prefix":"photos/","skip_existing":"etag_or_size"}"#
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_integrity_tools_cover_readiness_inventory_and_jobs() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};
        use std::collections::BTreeMap;

        const JOB_ID: &str = "7b2e1c5a-9f3d-4a8b-b6c1-2e9f0a7d8e4c";
        let job = r#"{"id":"7b2e1c5a-9f3d-4a8b-b6c1-2e9f0a7d8e4c","state":"running"}"#;
        let endpoint = FakeS3::start(move |request| match request.target.as_str() {
            "/rustfs/admin/v3/integrity/readiness" => {
                Answer::ok(r#"{"ready":true,"activated":true}"#)
            }
            "/rustfs/admin/v3/integrity/audit.bucket-1/inventory?prefix=logs%2F&limit=5" => {
                Answer::ok(r#"{"items":[],"is_truncated":false}"#)
            }
            "/rustfs/admin/v3/integrity/audit.bucket-1/jobs" => Answer::ok(job),
            "/rustfs/admin/v3/integrity/audit.bucket-1/jobs/7b2e1c5a-9f3d-4a8b-b6c1-2e9f0a7d8e4c" => {
                Answer::ok(job)
            }
            "/rustfs/admin/v3/integrity/audit.bucket-1/jobs/7b2e1c5a-9f3d-4a8b-b6c1-2e9f0a7d8e4c/control" => {
                Answer::ok(job)
            }
            other => unreachable!("unexpected target {other}"),
        });
        let server = admin_server(&endpoint).await;

        let output = server.admin_integrity_readiness().await;
        assert!(
            output.contains("Integrity readiness retrieved!"),
            "{output}"
        );
        assert!(output.contains("**Ready:** true"), "{output}");

        let output = server
            .admin_integrity_inventory(Parameters(AdminIntegrityInventoryRequest {
                bucket_name: "audit.bucket-1".to_string(),
                prefix: Some("logs/".to_string()),
                key_marker: None,
                version_marker: None,
                limit: Some(5),
            }))
            .await;
        assert!(
            output.contains("Integrity inventory retrieved!"),
            "{output}"
        );
        assert_eq!(
            endpoint.requests()[1].target,
            "/rustfs/admin/v3/integrity/audit.bucket-1/inventory?prefix=logs%2F&limit=5"
        );

        let output = server
            .admin_integrity_job_create(Parameters(AdminIntegrityJobCreateRequest {
                bucket_name: "audit.bucket-1".to_string(),
                job: [
                    ("mode".to_string(), serde_json::json!("audit")),
                    (
                        "items".to_string(),
                        serde_json::json!([{ "key": "logs/1" }]),
                    ),
                    ("bytes_per_second".to_string(), serde_json::json!(1048576)),
                    ("max_object_bytes".to_string(), serde_json::json!(10485760)),
                ]
                .into_iter()
                .collect::<BTreeMap<_, _>>(),
            }))
            .await;
        assert!(output.contains("Integrity job created!"), "{output}");
        let request = &endpoint.requests()[2];
        assert_eq!(request.method, "POST");
        assert_eq!(
            request.target,
            "/rustfs/admin/v3/integrity/audit.bucket-1/jobs"
        );
        assert!(request.body_text().contains(r#""mode":"audit""#));

        // A job id that is no UUID is refused before anything is sent.
        let sent = endpoint.requests().len();
        let output = server
            .admin_integrity_job_status(Parameters(AdminIntegrityJobStatusRequest {
                bucket_name: "audit.bucket-1".to_string(),
                job_id: "nope".to_string(),
            }))
            .await;
        assert!(output.contains("Invalid job id"), "{output}");
        assert_eq!(endpoint.requests().len(), sent);

        let output = server
            .admin_integrity_job_status(Parameters(AdminIntegrityJobStatusRequest {
                bucket_name: "audit.bucket-1".to_string(),
                job_id: JOB_ID.to_string(),
            }))
            .await;
        assert!(
            output.contains("Integrity job status retrieved!"),
            "{output}"
        );
        assert_eq!(
            endpoint.requests()[sent].target,
            format!("/rustfs/admin/v3/integrity/audit.bucket-1/jobs/{JOB_ID}")
        );

        // A control the route does not know is refused locally.
        let sent = endpoint.requests().len();
        let output = server
            .admin_integrity_job_control(Parameters(AdminIntegrityJobControlRequest {
                bucket_name: "audit.bucket-1".to_string(),
                job_id: JOB_ID.to_string(),
                operation: "restart".to_string(),
            }))
            .await;
        assert!(output.contains("Invalid operation"), "{output}");
        assert_eq!(endpoint.requests().len(), sent);

        let output = server
            .admin_integrity_job_control(Parameters(AdminIntegrityJobControlRequest {
                bucket_name: "audit.bucket-1".to_string(),
                job_id: JOB_ID.to_string(),
                operation: "pause".to_string(),
            }))
            .await;
        assert!(output.contains("Integrity job controlled!"), "{output}");
        let request = &endpoint.requests()[sent];
        assert_eq!(request.method, "POST");
        assert_eq!(
            request.target,
            format!("/rustfs/admin/v3/integrity/audit.bucket-1/jobs/{JOB_ID}/control")
        );
        assert_eq!(request.body_text(), r#"{"operation":"pause"}"#);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_get_hourly_lifecycle_renders_the_rules() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| {
            Answer::ok(
                r#"{"version":1,"revision":"7b2e1c5a-9f3d-4a8b-b6c1-2e9f0a7d8e4c","rules":[{"id":"cache","status":"Enabled","hours":6,"filter":{"prefix":"cache/"}}]}"#,
            )
        });
        let server = admin_server(&endpoint).await;

        let output = server
            .admin_get_hourly_lifecycle(Parameters(AdminBucketRequest {
                bucket_name: "cache.bucket-1".to_string(),
            }))
            .await;

        assert!(output.contains("Hourly lifecycle retrieved!"), "{output}");
        assert!(output.contains("expires after 6 h"), "{output}");
        assert_eq!(
            endpoint.requests()[0].target,
            "/rustfs/admin/v4/buckets/cache.bucket-1/lifecycle/hourly"
        );
    }

    #[tokio::test]
    async fn test_admin_batch_job_sends_original_yaml() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint =
            FakeS3::start(|_| Answer::error(501, "NotImplemented", "batch engine unavailable"));
        let server = admin_server(&endpoint).await;
        let yaml =
            "\n# Preserve the comment and indentation\nreplicate:\n  source:\n    bucket: media\n";
        let output = server
            .admin_start_batch_job(Parameters(AdminStartBatchJobRequest {
                job_definition: yaml.to_string(),
            }))
            .await;
        assert!(output.contains("501 Not Implemented"), "{output}");
        let requests = endpoint.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, "POST");
        assert_eq!(requests[0].target, "/rustfs/admin/v3/start-job");
        assert_eq!(
            requests[0].header("content-type"),
            Some("text/plain; charset=utf-8")
        );
        assert_eq!(requests[0].body, yaml.as_bytes());
    }

    #[tokio::test]
    async fn test_admin_plugin_writes_preserve_literal_instance_separators() {
        use crate::s3_client::fake_s3::{FakeS3, OK};

        let endpoint = FakeS3::start(|_| OK);
        let server = admin_server(&endpoint).await;
        let instance = "builtin:webhook:notify:primary";
        let written = server
            .admin_add_plugin_instance(Parameters(AdminAddPluginInstanceRequest {
                instance_id: instance.to_string(),
                key_values: vec![AdminPluginKeyValue {
                    key: "enable".into(),
                    value: "on".into(),
                }],
            }))
            .await;
        assert!(written.contains("Plugin instance configured!"), "{written}");
        let removed = server
            .admin_remove_plugin_instance(Parameters(AdminPluginInstanceIdRequest {
                instance_id: instance.to_string(),
            }))
            .await;
        assert!(removed.contains("Plugin instance removed!"), "{removed}");
        let requests = endpoint.requests();
        assert_eq!(requests.len(), 2);
        for (request, method) in requests.iter().zip(["PUT", "DELETE"]) {
            assert_eq!(request.method, method);
            assert_eq!(
                request.target,
                "/rustfs/admin/v4/plugins/instances/builtin:webhook:notify:primary"
            );
        }

        for invalid in [
            "builtin:webhook",
            "builtin:webhook:invalid:primary",
            "builtin:webhook:notify:",
            "builtin:webhook:notify:two/parts",
            "builtin:webhook:notify:two%20parts",
        ] {
            let removed = server
                .admin_remove_plugin_instance(Parameters(AdminPluginInstanceIdRequest {
                    instance_id: invalid.to_string(),
                }))
                .await;
            assert!(removed.contains("Invalid plugin instance ID"), "{removed}");
        }
        let written = server
            .admin_add_plugin_instance(Parameters(AdminAddPluginInstanceRequest {
                instance_id: String::new(),
                key_values: Vec::new(),
            }))
            .await;
        assert!(written.contains("Invalid plugin instance ID"), "{written}");
        assert_eq!(endpoint.requests().len(), 2);
    }

    #[tokio::test]
    async fn test_admin_diagnostics_refuse_invalid_bucket_and_object_scopes() {
        use crate::s3_client::fake_s3::{FakeS3, OK};

        let endpoint = FakeS3::start(|_| OK);
        let server = admin_server(&endpoint).await;
        for bucket in ["", "bad/bucket"] {
            let inventory = server
                .admin_get_gateway_key_inventory(Parameters(AdminGatewayKeyInventoryRequest {
                    bucket_name: Some(bucket.to_string()),
                    max_findings: None,
                }))
                .await;
            assert!(inventory.contains("Invalid bucket name"), "{inventory}");
            let flush = server
                .admin_flush_object_data_cache(Parameters(AdminFlushObjectDataCacheRequest {
                    bucket_name: Some(bucket.to_string()),
                    object: None,
                }))
                .await;
            assert!(flush.contains("Invalid bucket name"), "{flush}");
        }
        for (bucket, key, expected) in [
            ("bad/bucket", "photo.jpg", "Invalid bucket name"),
            ("media", "", "Invalid inspect archive object key"),
            (
                "media",
                "folder/../photo.jpg",
                "Invalid inspect archive object key",
            ),
        ] {
            let inspect = server
                .admin_inspect_archive(Parameters(AdminInspectArchiveRequest {
                    bucket_name: bucket.to_string(),
                    object_key: key.to_string(),
                    public_key_pem: "test public key".into(),
                    file_path: String::new(),
                }))
                .await;
            assert!(inspect.contains(expected), "{inspect}");
        }
        let flush = server
            .admin_flush_object_data_cache(Parameters(AdminFlushObjectDataCacheRequest {
                bucket_name: Some("media".into()),
                object: Some(String::new()),
            }))
            .await;
        assert!(flush.contains("Object key cannot be empty"), "{flush}");
        assert!(
            endpoint.requests().is_empty(),
            "invalid arguments send nothing"
        );

        let inventory = server
            .admin_get_gateway_key_inventory(Parameters(AdminGatewayKeyInventoryRequest {
                bucket_name: Some("media".into()),
                max_findings: Some(15),
            }))
            .await;
        assert!(
            inventory.contains("Gateway key inventory retrieved!"),
            "{inventory}"
        );
        let flush = server
            .admin_flush_object_data_cache(Parameters(AdminFlushObjectDataCacheRequest {
                bucket_name: Some("media".into()),
                object: Some("folder/photo + draft.jpg".into()),
            }))
            .await;
        assert!(flush.contains("Object data cache flushed!"), "{flush}");
        let requests = endpoint.requests();
        assert_eq!(requests[0].query("bucket"), Some("media"));
        assert_eq!(requests[0].query("max-findings"), Some("15"));
        assert_eq!(requests[1].query("bucket"), Some("media"));
        assert_eq!(
            requests[1].query("object"),
            Some("folder/photo + draft.jpg")
        );
    }

    #[tokio::test]
    async fn test_admin_diagnostics_refuse_unscoped_handler_calls_with_an_allowlist() {
        use crate::s3_client::fake_s3::{FakeS3, OK};

        let endpoint = FakeS3::start(|_| OK);
        let server = RustfsMcpServer::new(Config {
            access_key_id: Some("key".into()),
            secret_access_key: Some("secret".into()),
            endpoint_url: Some(endpoint.endpoint().to_string()),
            enable_admin: true,
            allowed_buckets: vec!["media".into()],
            ..Config::default()
        })
        .await
        .unwrap();
        let inventory = server
            .admin_get_gateway_key_inventory(Parameters(AdminGatewayKeyInventoryRequest {
                bucket_name: None,
                max_findings: None,
            }))
            .await;
        let flush = server
            .admin_flush_object_data_cache(Parameters(AdminFlushObjectDataCacheRequest {
                bucket_name: None,
                object: None,
            }))
            .await;
        for output in [inventory, flush] {
            assert!(
                output.contains("bucket_name") && output.contains("--allowed-buckets"),
                "{output}"
            );
        }
        assert!(endpoint.requests().is_empty());
    }

    #[tokio::test]
    async fn test_admin_inspect_archive_preserves_existing_file_on_incomplete_response() {
        use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let backend = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let mut stream = BufReader::new(stream);
            let mut line = String::new();
            stream.read_line(&mut line).await.unwrap();
            assert_eq!(line, "POST /rustfs/admin/v4/inspect/archive HTTP/1.1\r\n");
            let mut size = None;
            loop {
                line.clear();
                assert_ne!(stream.read_line(&mut line).await.unwrap(), 0);
                if line == "\r\n" {
                    break;
                }
                if let Some((name, value)) = line.split_once(':')
                    && name.eq_ignore_ascii_case("content-length")
                {
                    size = Some(value.trim().parse().unwrap());
                }
            }
            let mut request = vec![0; size.unwrap()];
            stream.read_exact(&mut request).await.unwrap();
            let json: serde_json::Value = serde_json::from_slice(&request).unwrap();
            assert_eq!(json["bucket"], "media");
            assert_eq!(json["object"], "folder/photo.jpg");
            stream
                .write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 64\r\nConnection: close\r\n\r\nRFSINSP1",
                )
                .await
                .unwrap();
        });
        let server = test_admin_server(&endpoint, true).await;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("existing.rfsa");
        tokio::fs::write(&path, b"previous archive").await.unwrap();

        let output = server
            .admin_inspect_archive(Parameters(AdminInspectArchiveRequest {
                bucket_name: "media".into(),
                object_key: "folder/photo.jpg".into(),
                public_key_pem: "test public key".into(),
                file_path: path.display().to_string(),
            }))
            .await;
        backend.await.unwrap();
        assert!(
            output.contains("Failed to read the admin archive"),
            "{output}"
        );
        assert_eq!(tokio::fs::read(path).await.unwrap(), b"previous archive");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_user_status_and_secret_key_hit_their_routes() {
        use crate::s3_client::fake_s3::{FakeS3, OK};

        let endpoint = FakeS3::start(|_| OK);
        let server = admin_server(&endpoint).await;

        // An unknown status is refused before anything is signed or sent.
        let output = server
            .admin_set_user_status(Parameters(AdminSetUserStatusRequest {
                access_key: "jane".to_string(),
                status: "suspended".to_string(),
            }))
            .await;
        assert!(output.contains("Invalid status 'suspended'"), "{output}");
        assert!(endpoint.requests().is_empty());

        let output = server
            .admin_set_user_status(Parameters(AdminSetUserStatusRequest {
                access_key: "jane".to_string(),
                status: "disabled".to_string(),
            }))
            .await;
        assert!(output.contains("IAM user status set!"), "{output}");
        let request = &endpoint.requests()[0];
        assert_eq!(request.method, "PUT");
        assert_eq!(
            request.target,
            "/rustfs/admin/v3/set-user-status?accessKey=jane&status=disabled"
        );

        // A short secret is refused locally; a valid one travels in the body.
        let output = server
            .admin_set_user_secret_key(Parameters(AdminSetUserSecretKeyRequest {
                access_key: "jane".to_string(),
                secret_key: "short".to_string(),
            }))
            .await;
        assert!(output.contains("too short"), "{output}");

        let output = server
            .admin_set_user_secret_key(Parameters(AdminSetUserSecretKeyRequest {
                access_key: "jane doe".to_string(),
                secret_key: "correct-horse-battery".to_string(),
            }))
            .await;
        assert!(output.contains("secret key replaced!"), "{output}");
        let request = &endpoint.requests()[1];
        assert_eq!(request.method, "PUT");
        assert_eq!(
            request.target,
            "/rustfs/admin/v3/set-user-secret-key?accessKey=jane%20doe"
        );
        assert_eq!(
            request.body_text(),
            r#"{"secret_key":"correct-horse-battery"}"#
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_update_service_account_sends_only_the_given_fields() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| Answer::ok("null"));
        let server = admin_server(&endpoint).await;

        // Nothing given: the call is refused before anything is sent.
        let output = server
            .admin_update_service_account(Parameters(AdminUpdateServiceAccountRequest {
                access_key: "svc-1".to_string(),
                new_secret_key: None,
                new_status: None,
                new_name: None,
                new_description: None,
                new_policy: None,
            }))
            .await;
        assert!(output.contains("Nothing to update"), "{output}");
        assert!(endpoint.requests().is_empty());

        // A bad status is refused locally; a short secret likewise.
        for make_failure in [
            |req: &mut AdminUpdateServiceAccountRequest| req.new_status = Some("on".into()),
            |req: &mut AdminUpdateServiceAccountRequest| req.new_secret_key = Some("tiny".into()),
        ] {
            let mut request = AdminUpdateServiceAccountRequest {
                access_key: "svc-1".to_string(),
                new_secret_key: None,
                new_status: None,
                new_name: None,
                new_description: None,
                new_policy: None,
            };
            make_failure(&mut request);
            let output = server
                .admin_update_service_account(Parameters(request))
                .await;
            assert!(output.starts_with("❌"), "{output}");
        }
        assert!(endpoint.requests().is_empty(), "refusals send nothing");

        let output = server
            .admin_update_service_account(Parameters(AdminUpdateServiceAccountRequest {
                access_key: "svc/1".to_string(),
                new_secret_key: Some("rotated-secret-1".to_string()),
                new_status: Some("disabled".to_string()),
                new_name: None,
                new_description: Some("for the nightly job".to_string()),
                new_policy: Some(
                    [
                        ("Version".to_string(), serde_json::json!("2012-10-17")),
                        ("Statement".to_string(), serde_json::json!([])),
                    ]
                    .into_iter()
                    .collect(),
                ),
            }))
            .await;
        assert!(output.contains("Service account updated!"), "{output}");
        assert!(output.contains("rotated"), "{output}");
        assert!(output.contains("store it now"), "{output}");
        let request = &endpoint.requests()[0];
        assert_eq!(request.method, "POST");
        assert_eq!(
            request.target,
            "/rustfs/admin/v3/update-service-account?accessKey=svc%2F1"
        );
        let sent: serde_json::Value = serde_json::from_str(&request.body_text()).unwrap();
        assert_eq!(
            sent,
            serde_json::json!({
                "newSecretKey": "rotated-secret-1",
                "newStatus": "disabled",
                "newDescription": "for the nightly job",
                "newPolicy": {"Version": "2012-10-17", "Statement": []},
            })
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_service_account_reads_hit_their_routes() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|request| match request.target.as_str() {
            t if t.starts_with("/rustfs/admin/v3/info-service-account") => Answer::ok(
                r#"{"parentUser":"jane","accountStatus":"enabled","impliedPolicy":true,
                    "name":"nightly","expiration":null}"#,
            ),
            t if t.starts_with("/rustfs/admin/v3/temporary-account-info") => Answer::ok(
                r#"{"parentUser":"sts-user","accountStatus":"enabled","impliedPolicy":false,
                    "expiration":"2026-12-06T00:00:00Z"}"#,
            ),
            _ => Answer::ok(
                r#"{"accessKey":"key-1","userType":"svc","userProvider":"ldap",
                    "parentUser":"jane","accountStatus":"enabled"}"#,
            ),
        });
        let server = admin_server(&endpoint).await;
        let key = |name: &str| {
            Parameters(AdminAccessKeyRequest {
                access_key: name.to_string(),
            })
        };

        let output = server.admin_get_service_account(key("svc-1")).await;
        assert!(output.contains("Service account retrieved!"), "{output}");
        assert!(output.contains("**Parent User:** jane"), "{output}");
        assert!(output.contains("**Implied Policy:** true"), "{output}");
        assert!(output.contains("**Expiration:** none"), "{output}");

        let output = server.admin_temporary_account_info(key("sts-key")).await;
        assert!(output.contains("Temporary account retrieved!"), "{output}");
        assert!(
            output.contains("**Expiration:** \"2026-12-06T00:00:00Z\""),
            "{output}"
        );

        let output = server.admin_get_access_key(key("key-1")).await;
        assert!(output.contains("Access key retrieved!"), "{output}");
        assert!(output.contains("**Identity Type:** svc"), "{output}");
        assert!(output.contains("**Provider:** ldap"), "{output}");

        let targets: Vec<String> = endpoint
            .requests()
            .iter()
            .map(|request| request.target.clone())
            .collect();
        assert_eq!(
            targets,
            [
                "/rustfs/admin/v3/info-service-account?accessKey=svc-1",
                "/rustfs/admin/v3/temporary-account-info?accessKey=sts-key",
                "/rustfs/admin/v3/info-access-key?accessKey=key-1",
            ]
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_list_access_keys_bulk_builds_the_query_and_validates() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|request| {
            // The server answers only the key kinds the listType asks for.
            let svc = serde_json::json!([{"accessKey":"svc-a","parentUser":"alice",
                "accountStatus":"enabled","impliedPolicy":true,"expiration":null}]);
            let sts = serde_json::json!([{"accessKey":"sts-a","parentUser":"alice",
                "accountStatus":"enabled","impliedPolicy":true,
                "expiration":"2026-12-06T00:00:00Z"}]);
            let (service_accounts, sts_keys) = match request.query("listType") {
                Some("svcacc-only") => (svc, serde_json::json!([])),
                Some("sts-only") => (serde_json::json!([]), sts),
                Some("users-only") => (serde_json::json!([]), serde_json::json!([])),
                _ => (svc, sts),
            };
            Answer::ok(
                serde_json::json!({
                    "alice": {"serviceAccounts": service_accounts, "stsKeys": sts_keys},
                    "bob": {"serviceAccounts": [], "stsKeys": []},
                })
                .to_string(),
            )
        });
        let server = admin_server(&endpoint).await;
        let make = |users: Option<Vec<&str>>, all: Option<bool>, list_type: Option<&str>| {
            Parameters(AdminListAccessKeysBulkRequest {
                users: users.map(|names| names.into_iter().map(str::to_string).collect()),
                all,
                list_type: list_type.map(str::to_string),
            })
        };

        // Local refusals: a bad list type, and users combined with all.
        for request in [
            make(None, None, Some("keys")),
            make(Some(["a"].into()), Some(true), None),
        ] {
            let output = server.admin_list_access_keys_bulk(request).await;
            assert!(output.starts_with("❌"), "{output}");
        }
        assert!(endpoint.requests().is_empty(), "refusals send nothing");

        // Without arguments the server decides: no query at all.
        let output = server
            .admin_list_access_keys_bulk(make(None, None, None))
            .await;
        assert!(output.contains("Access keys listed!"), "{output}");
        assert_eq!(
            endpoint.requests()[0].target,
            "/rustfs/admin/v3/list-access-keys-bulk"
        );

        let output = server
            .admin_list_access_keys_bulk(make(
                Some(["al ice", "bob"].into()),
                None,
                Some("svcacc-only"),
            ))
            .await;
        assert!(output.contains("**Access Keys:** 1"), "{output}");
        assert!(
            output.contains("• alice / svc-a: service account"),
            "{output}"
        );
        assert!(
            !output.contains(": STS credential"),
            "the curated lines of a svcacc-only list name no STS key: {output}"
        );
        assert_eq!(
            endpoint.requests()[1].target,
            "/rustfs/admin/v3/list-access-keys-bulk?users=al%20ice&users=bob&listType=svcacc-only"
        );

        let output = server
            .admin_list_access_keys_bulk(make(None, Some(true), Some("sts-only")))
            .await;
        assert!(output.contains("**Access Keys:** 1"), "{output}");
        assert!(
            output.contains("• alice / sts-a: STS credential"),
            "{output}"
        );
        assert_eq!(
            endpoint.requests()[2].target,
            "/rustfs/admin/v3/list-access-keys-bulk?all=true&listType=sts-only"
        );

        let output = server
            .admin_list_access_keys_bulk(make(None, Some(true), Some("users-only")))
            .await;
        assert!(output.contains("**Access Keys:** 2"), "{output}");
        assert!(output.contains("• alice: IAM user"), "{output}");
        assert!(output.contains("• bob: IAM user"), "{output}");
        assert_eq!(
            endpoint.requests()[3].target,
            "/rustfs/admin/v3/list-access-keys-bulk?all=true&listType=users-only"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_group_tools_hit_their_routes() {
        use crate::s3_client::fake_s3::{FakeS3, OK};

        let endpoint = FakeS3::start(|_| OK);
        let server = admin_server(&endpoint).await;

        // A group name that cannot be a path segment is refused locally.
        for group in ["", "dev/ops", "a".repeat(257).as_str()] {
            let output = server
                .admin_remove_group(Parameters(AdminGroupRequest {
                    group: group.to_string(),
                }))
                .await;
            assert!(
                output.starts_with("❌ **Invalid group name"),
                "{group}: {output}"
            );
        }
        assert!(endpoint.requests().is_empty());

        let output = server
            .admin_remove_group(Parameters(AdminGroupRequest {
                group: "dev team".to_string(),
            }))
            .await;
        assert!(output.contains("IAM group deleted!"), "{output}");
        let request = &endpoint.requests()[0];
        assert_eq!(request.method, "DELETE");
        assert_eq!(request.target, "/rustfs/admin/v3/group/dev%20team");

        // No members named: refused before anything is sent.
        let output = server
            .admin_update_group_members(Parameters(AdminUpdateGroupMembersRequest {
                group: "dev team".to_string(),
                members: Vec::new(),
                remove: false,
            }))
            .await;
        assert!(output.contains("No members given"), "{output}");

        let output = server
            .admin_update_group_members(Parameters(AdminUpdateGroupMembersRequest {
                group: "dev team".to_string(),
                members: ["jane".to_string(), "john".to_string()].into(),
                remove: false,
            }))
            .await;
        assert!(output.contains("Group members updated!"), "{output}");
        assert!(output.contains("**Added:** jane, john"), "{output}");
        let request = &endpoint.requests()[1];
        assert_eq!(request.method, "PUT");
        assert_eq!(request.target, "/rustfs/admin/v3/update-group-members");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&request.body_text()).unwrap(),
            serde_json::json!({
                "group": "dev team",
                "members": ["jane", "john"],
                "groupStatus": "enabled",
                "isRemove": false,
            })
        );

        let output = server
            .admin_update_group_members(Parameters(AdminUpdateGroupMembersRequest {
                group: "dev team".to_string(),
                members: ["john".to_string()].into(),
                remove: true,
            }))
            .await;
        assert!(output.contains("**Removed:** john"), "{output}");
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&endpoint.requests()[2].body).unwrap()["isRemove"],
            true
        );

        // An unknown group status is refused locally.
        let output = server
            .admin_set_group_status(Parameters(AdminSetGroupStatusRequest {
                group: "dev team".to_string(),
                status: "paused".to_string(),
            }))
            .await;
        assert!(output.contains("Invalid status 'paused'"), "{output}");

        let output = server
            .admin_set_group_status(Parameters(AdminSetGroupStatusRequest {
                group: "dev team".to_string(),
                status: "disabled".to_string(),
            }))
            .await;
        assert!(output.contains("IAM group status set!"), "{output}");
        let request = &endpoint.requests()[3];
        assert_eq!(request.method, "PUT");
        assert_eq!(
            request.target,
            "/rustfs/admin/v3/set-group-status?group=dev%20team&status=disabled"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_iam_export_and_import_move_the_local_archive() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        // Exercise an export larger than the buffered admin response cap
        // and an import at the exact compressed size limit.
        let mut archive = vec![0; 10 * 1024 * 1024];
        archive[..4].copy_from_slice(b"PK\x03\x04");
        let endpoint = FakeS3::start({
            let archive = archive.clone();
            move |request| match request.method.as_str() {
                "GET" => Answer::binary(archive.clone()),
                _ => Answer::ok(
                    r#"{"skipped":{"policies":[],"users":[],"groups":[],"serviceAccounts":[]},
                        "removed":{"policies":["old"],"users":[],"groups":[],"serviceAccounts":[]},
                        "added":{"policies":["new"],"users":["jane"],"groups":[],"serviceAccounts":[]},
                        "failed":{"policies":[],"users":[]}}"#,
                ),
            }
        });
        let server = admin_server(&endpoint).await;
        let dir = tempfile::tempdir().unwrap();

        let path = dir.path().join("iam-assets.zip");
        tokio::fs::write(&path, b"previous archive").await.unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            tokio::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644))
                .await
                .unwrap();
        }
        let output = server
            .admin_export_iam(Parameters(AdminExportIamRequest {
                file_path: path.display().to_string(),
            }))
            .await;
        assert!(output.contains("IAM state exported!"), "{output}");
        assert!(output.contains("secret key"), "{output}");
        let saved = tokio::fs::read(&path).await.unwrap();
        assert!(saved == archive, "the archive reaches the file untouched");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = tokio::fs::metadata(&path)
                .await
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }

        // The import refuses anything that is not a ZIP archive, and an
        // archive larger than the server accepts, before sending.
        let not_a_zip = dir.path().join("policies.json");
        tokio::fs::write(&not_a_zip, b"{\"policies\": {}}")
            .await
            .unwrap();
        let output = server
            .admin_import_iam(Parameters(AdminImportIamRequest {
                file_path: not_a_zip.display().to_string(),
            }))
            .await;
        assert!(output.contains("is not a ZIP archive"), "{output}");
        assert_eq!(endpoint.requests().len(), 1, "refusals send nothing");

        let too_large = dir.path().join("huge.zip");
        tokio::fs::write(&too_large, vec![0u8; 10 * 1024 * 1024 + 1])
            .await
            .unwrap();
        let output = server
            .admin_import_iam(Parameters(AdminImportIamRequest {
                file_path: too_large.display().to_string(),
            }))
            .await;
        assert!(output.contains("too large"), "{output}");
        assert_eq!(endpoint.requests().len(), 1, "refusals send nothing");

        let output = server
            .admin_import_iam(Parameters(AdminImportIamRequest {
                file_path: path.display().to_string(),
            }))
            .await;
        assert!(output.contains("IAM state imported!"), "{output}");
        assert!(output.contains("**Added:** 2"), "{output}");
        assert!(output.contains("**Removed:** 1"), "{output}");
        assert_eq!(endpoint.requests()[1].method, "PUT");
        assert_eq!(endpoint.requests()[1].target, "/rustfs/admin/v3/import-iam");
        assert!(
            endpoint.requests()[1].body == archive,
            "the bytes travel as they are"
        );
    }

    #[tokio::test]
    async fn test_admin_iam_export_keeps_the_previous_archive_on_interruption() {
        use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let backend = tokio::spawn(async move {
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
                .write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 64\r\nConnection: close\r\n\r\nPK\x03\x04",
                )
                .await
                .unwrap();
        });
        let server = RustfsMcpServer::new(Config {
            endpoint_url: Some(endpoint),
            access_key_id: Some("test_key".into()),
            secret_access_key: Some("test_secret".into()),
            enable_admin: true,
            ..Config::default()
        })
        .await
        .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("iam-assets.zip");
        tokio::fs::write(&path, b"previous archive").await.unwrap();

        let output = server
            .admin_export_iam(Parameters(AdminExportIamRequest {
                file_path: path.display().to_string(),
            }))
            .await;

        backend.await.unwrap();
        assert!(
            output.contains("Failed to read the admin archive"),
            "{output}"
        );
        assert_eq!(tokio::fs::read(path).await.unwrap(), b"previous archive");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_config_kv_tools_speak_the_directive_routes() {
        use crate::s3_client::fake_s3::{Answer, FakeS3, OK};

        let endpoint = FakeS3::start(|request| {
            match (
                request.method.as_str(),
                request.query("key").unwrap_or_default(),
            ) {
                ("GET", "notify_webhook:primary") => Answer::with_headers(
                    200,
                    "notify_webhook:primary endpoint=\"http://events.local\" enable=on",
                    [("Content-Type", "text/plain; charset=utf-8")],
                ),
                ("PUT", "") | ("DELETE", "") => OK,
                _ => unreachable!("unexpected config request {request:?}"),
            }
        });
        let server = RustfsMcpServer::new(Config {
            access_key_id: Some("key".to_string()),
            secret_access_key: Some("secret".to_string()),
            endpoint_url: Some(endpoint.endpoint().to_string()),
            enable_admin: true,
            ..Config::default()
        })
        .await
        .unwrap();

        // The read sends the selector as the query parameter the handler
        // parses and renders the answer's directive lines verbatim.
        let output = server
            .admin_get_config_kv(Parameters(AdminGetConfigKvRequest {
                key: "notify_webhook:primary".to_string(),
            }))
            .await;
        assert!(output.contains("Config retrieved!"), "{output}");
        assert!(
            output.contains("notify_webhook:primary endpoint=\"http://events.local\" enable=on"),
            "{output}"
        );
        assert_eq!(
            endpoint.requests()[0].target,
            "/rustfs/admin/v3/get-config-kv?key=notify_webhook%3Aprimary"
        );

        // The write turns subsystem, target, and settings into the single
        // directive line the handler tokenizes, with values quoted and
        // escaped the way its renderer quotes them.
        let output = server
            .admin_set_config_kv(Parameters(AdminSetConfigKvRequest {
                subsystem: "notify_webhook".to_string(),
                target: Some("primary".to_string()),
                settings: [
                    ("enable".to_string(), "on".to_string()),
                    (
                        "endpoint".to_string(),
                        "http://events.local/set\"up".to_string(),
                    ),
                ]
                .into_iter()
                .collect(),
            }))
            .await;
        assert!(output.contains("Config updated!"), "{output}");
        assert!(output.contains("config history entry"), "{output}");
        let put = &endpoint.requests()[1];
        assert_eq!(put.method, "PUT");
        assert_eq!(put.target, "/rustfs/admin/v3/set-config-kv");
        assert_eq!(
            put.body_text(),
            "notify_webhook:primary enable=\"on\" endpoint=\"http://events.local/set\\\"up\""
        );
        assert_eq!(
            put.header("content-type"),
            Some("text/plain; charset=utf-8")
        );

        // Deleting named entries sends bare keys; deleting without keys
        // sends the scope alone, which reverts the whole target.
        let output = server
            .admin_delete_config_kv(Parameters(AdminDeleteConfigKvRequest {
                subsystem: "notify_webhook".to_string(),
                target: Some("primary".to_string()),
                keys: Some(vec!["endpoint".to_string(), "enable".to_string()]),
            }))
            .await;
        assert!(output.contains("Config entries deleted!"), "{output}");
        assert_eq!(endpoint.requests()[2].method, "DELETE");
        assert_eq!(
            endpoint.requests()[2].body_text(),
            "notify_webhook:primary endpoint enable"
        );

        let output = server
            .admin_delete_config_kv(Parameters(AdminDeleteConfigKvRequest {
                subsystem: "scanner".to_string(),
                target: None,
                keys: None,
            }))
            .await;
        assert!(
            output.contains("every entry is back at its default"),
            "{output}"
        );
        assert_eq!(
            endpoint.requests()[3].target,
            "/rustfs/admin/v3/del-config-kv"
        );
        assert_eq!(endpoint.requests()[3].body_text(), "scanner");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_config_kv_tools_refuse_bad_input_before_signing() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| Answer::ok("null"));
        let server = RustfsMcpServer::new(Config {
            access_key_id: Some("key".to_string()),
            secret_access_key: Some("secret".to_string()),
            endpoint_url: Some(endpoint.endpoint().to_string()),
            enable_admin: true,
            ..Config::default()
        })
        .await
        .unwrap();

        let refused = server
            .admin_get_config_kv(Parameters(AdminGetConfigKvRequest {
                key: "   ".to_string(),
            }))
            .await;
        assert!(refused.contains("Invalid config key"), "{refused}");

        let refused = server
            .admin_set_config_kv(Parameters(AdminSetConfigKvRequest {
                subsystem: "notify_webhook".to_string(),
                target: None,
                settings: std::collections::BTreeMap::new(),
            }))
            .await;
        assert!(refused.contains("No settings to apply"), "{refused}");

        for key in ["", "two words", "key=value"] {
            let refused = server
                .admin_set_config_kv(Parameters(AdminSetConfigKvRequest {
                    subsystem: "notify_webhook".to_string(),
                    target: None,
                    settings: [(key.to_string(), "v".to_string())].into_iter().collect(),
                }))
                .await;
            assert!(
                refused.contains(&format!("Invalid config key '{key}'")),
                "{refused}"
            );
            let refused = server
                .admin_delete_config_kv(Parameters(AdminDeleteConfigKvRequest {
                    subsystem: "notify_webhook".to_string(),
                    target: None,
                    keys: Some(vec![key.to_string()]),
                }))
                .await;
            assert!(
                refused.contains(&format!("Invalid config key '{key}'")),
                "{refused}"
            );
        }

        // Nothing reached the server: every refusal is local.
        assert!(endpoint.requests().is_empty(), "nothing was sent");
    }

    /// The reviewed injection shapes stay local: a crafted target, a
    /// quote-only or backslashed key, and a value with a line break are
    /// refused before anything is signed.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_config_kv_tools_refuse_injection_shapes_before_sending() {
        use crate::s3_client::fake_s3::{FakeS3, OK};

        let endpoint = FakeS3::start(|_| OK);
        let server = RustfsMcpServer::new(Config {
            access_key_id: Some("key".to_string()),
            secret_access_key: Some("secret".to_string()),
            endpoint_url: Some(endpoint.endpoint().to_string()),
            enable_admin: true,
            ..Config::default()
        })
        .await
        .unwrap();

        // A target that smuggles a second scope after a line break.
        let refused = server
            .admin_set_config_kv(Parameters(
                serde_json::from_value(serde_json::json!({
                    "subsystem": "notify_webhook",
                    "target": "primary\nnotify_webhook:backup",
                    "settings": {"enable": "on"}
                }))
                .unwrap(),
            ))
            .await;
        assert!(refused.contains("Invalid config target"), "{refused}");

        // The same smuggled scope on the delete path, where it would widen
        // a single-target deletion.
        let refused = server
            .admin_delete_config_kv(Parameters(
                serde_json::from_value(serde_json::json!({
                    "subsystem": "notify_webhook",
                    "target": "primary\nnotify_webhook:backup",
                    "keys": ["enable"]
                }))
                .unwrap(),
            ))
            .await;
        assert!(refused.contains("Invalid config target"), "{refused}");

        // A subsystem with '=' or whitespace cannot open its own directive.
        for subsystem in ["notify_webhook enable=off", "notify_webhook enable"] {
            let refused = server
                .admin_set_config_kv(Parameters(
                    serde_json::from_value(serde_json::json!({
                        "subsystem": subsystem,
                        "settings": {"enable": "on"}
                    }))
                    .unwrap(),
                ))
                .await;
            assert!(
                refused.contains("Invalid config subsystem"),
                "{subsystem}: {refused}"
            );
        }

        // A key of only quotes vanishes in the backend's tokenization and
        // would widen a key deletion to the whole target; a backslash
        // changes the key the backend reads.
        for key in ["\"\"", "en\\able", "enable on", "enable=on", ""] {
            let refused = server
                .admin_set_config_kv(Parameters(
                    serde_json::from_value(serde_json::json!({
                        "subsystem": "notify_webhook",
                        "settings": {key: "on"}
                    }))
                    .unwrap(),
                ))
                .await;
            assert!(refused.contains("Invalid config key"), "{key:?}: {refused}");

            let refused = server
                .admin_delete_config_kv(Parameters(
                    serde_json::from_value(serde_json::json!({
                        "subsystem": "notify_webhook",
                        "keys": [key]
                    }))
                    .unwrap(),
                ))
                .await;
            assert!(refused.contains("Invalid config key"), "{key:?}: {refused}");
        }

        // A value with a line break would start its own directive line.
        let refused = server
            .admin_set_config_kv(Parameters(
                serde_json::from_value(serde_json::json!({
                    "subsystem": "notify_webhook",
                    "settings": {"url": "http://one\nnotify_webhook enable=off"}
                }))
                .unwrap(),
            ))
            .await;
        assert!(refused.contains("Invalid config key"), "{refused}");

        assert!(
            endpoint.requests().is_empty(),
            "no injection shape may reach the backend"
        );
    }
    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_config_help_builds_the_query_and_lists_the_keys() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|request| {
            let answer = if request.target == "/rustfs/admin/v3/help-config-kv" {
                serde_json::json!({
                    "subSys": "",
                    "description": "",
                    "multipleTargets": false,
                    "keysHelp": [
                        {"key": "notify_webhook", "type": "", "description": "publish bucket notifications to webhook endpoints", "optional": false, "multipleTargets": true},
                        {"key": "scanner", "type": "", "description": "configure background data scanner scheduling", "optional": false, "multipleTargets": false},
                    ],
                })
            } else {
                assert_eq!(request.query("subSys"), Some("notify_webhook"));
                assert_eq!(request.query("env"), Some("true"));
                serde_json::json!({
                    "subSys": "notify_webhook",
                    "description": "publish bucket notifications to webhook endpoints",
                    "multipleTargets": true,
                    "keysHelp": [
                        {"key": "enable", "type": "on|off", "description": "enable notify_webhook target, default is 'off'", "optional": false, "multipleTargets": false},
                        {"key": "queue_dir", "type": "path", "description": "staging dir for undelivered messages", "optional": true, "multipleTargets": false},
                    ],
                })
            };
            Answer::ok(answer.to_string())
        });
        let server = RustfsMcpServer::new(Config {
            access_key_id: Some("key".to_string()),
            secret_access_key: Some("secret".to_string()),
            endpoint_url: Some(endpoint.endpoint().to_string()),
            enable_admin: true,
            ..Config::default()
        })
        .await
        .unwrap();

        // Without a subsystem the top-level help lists the subsystems.
        let output = server
            .admin_help_config_kv(Parameters(AdminHelpConfigKvRequest {
                sub_system: None,
                key: None,
                env: false,
            }))
            .await;
        assert!(output.contains("Config help retrieved!"), "{output}");
        assert!(
            output.contains("• notify_webhook: publish bucket notifications to webhook endpoints"),
            "{output}"
        );
        assert_eq!(
            endpoint.requests()[0].target,
            "/rustfs/admin/v3/help-config-kv"
        );

        // A subsystem with env=true asks for the environment variable names.
        let output = server
            .admin_help_config_kv(Parameters(AdminHelpConfigKvRequest {
                sub_system: Some("notify_webhook".to_string()),
                key: None,
                env: true,
            }))
            .await;
        assert!(output.contains("Config help retrieved!"), "{output}");
        assert!(output.contains("• enable (on|off):"), "{output}");
        assert!(output.contains("• queue_dir (path, optional):"), "{output}");
        assert_eq!(
            endpoint.requests()[1].target,
            "/rustfs/admin/v3/help-config-kv?subSys=notify_webhook&env=true"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_config_history_list_clear_and_restore() {
        use crate::s3_client::fake_s3::{Answer, FakeS3, OK};

        let endpoint = FakeS3::start(|request| {
            let path = request.target.split('?').next().unwrap_or_default();
            match path {
                "/rustfs/admin/v3/list-config-history-kv" => {
                    assert_eq!(request.query("count"), Some("2"));
                    Answer::ok(
                        serde_json::json!([
                            {"RestoreID": "id-older", "CreateTime": "2026-12-04T10:00:00Z", "Data": "notify_webhook enable=off", "DataRedacted": true},
                            {"RestoreID": "id-newer", "CreateTime": "2026-12-04T11:00:00Z", "Data": "notify_webhook enable=on", "DataRedacted": true},
                        ])
                        .to_string(),
                    )
                }
                "/rustfs/admin/v3/clear-config-history-kv" => OK,
                "/rustfs/admin/v3/restore-config-history-kv" => OK,
                _ => unreachable!("unexpected history request {request:?}"),
            }
        });
        let server = RustfsMcpServer::new(Config {
            access_key_id: Some("key".to_string()),
            secret_access_key: Some("secret".to_string()),
            endpoint_url: Some(endpoint.endpoint().to_string()),
            enable_admin: true,
            ..Config::default()
        })
        .await
        .unwrap();

        let output = server
            .admin_list_config_history(Parameters(AdminListConfigHistoryRequest { count: 2 }))
            .await;
        assert!(output.contains("Config history listed!"), "{output}");
        assert!(output.contains("**Entries:** 2"), "{output}");
        assert!(
            output.contains("• id-older (recorded 2026-12-04T10:00:00Z)"),
            "{output}"
        );
        assert!(output.contains("admin_restore_config_history"), "{output}");

        let output = server
            .admin_clear_config_history(Parameters(AdminConfigHistoryIdRequest {
                restore_id: "id-older".to_string(),
            }))
            .await;
        assert!(output.contains("Config history cleared!"), "{output}");
        assert_eq!(
            endpoint.requests()[1].target,
            "/rustfs/admin/v3/clear-config-history-kv?restoreId=id-older"
        );

        // Clearing everything is named as the point of no return it is.
        let output = server
            .admin_clear_config_history(Parameters(AdminConfigHistoryIdRequest {
                restore_id: "all".to_string(),
            }))
            .await;
        assert!(
            output.contains("Every history snapshot is gone"),
            "{output}"
        );

        // A restore PUTs the RestoreID as the query parameter, with no body.
        let output = server
            .admin_restore_config_history(Parameters(AdminConfigHistoryIdRequest {
                restore_id: "id-newer".to_string(),
            }))
            .await;
        assert!(output.contains("Config restored!"), "{output}");
        let put = &endpoint.requests()[3];
        assert_eq!(put.method, "PUT");
        assert_eq!(
            put.target,
            "/rustfs/admin/v3/restore-config-history-kv?restoreId=id-newer"
        );
        assert!(put.body.is_empty());

        // A restore takes exactly one snapshot: "all" is refused locally.
        let refused = server
            .admin_restore_config_history(Parameters(AdminConfigHistoryIdRequest {
                restore_id: "all".to_string(),
            }))
            .await;
        assert!(refused.contains("Invalid restore ID"), "{refused}");
        assert_eq!(endpoint.requests().len(), 4);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_full_config_import_refuses_an_empty_text() {
        use crate::s3_client::fake_s3::{FakeS3, OK};

        let endpoint = FakeS3::start(|request| match request.method.as_str() {
            "PUT" => OK,
            _ => unreachable!("unexpected config request {request:?}"),
        });
        let server = RustfsMcpServer::new(Config {
            access_key_id: Some("key".to_string()),
            secret_access_key: Some("secret".to_string()),
            endpoint_url: Some(endpoint.endpoint().to_string()),
            enable_admin: true,
            ..Config::default()
        })
        .await
        .unwrap();

        // The import sends the config lines as the text body, trimmed.
        let output = server
            .admin_set_config(Parameters(AdminSetConfigRequest {
                config: "notify_webhook enable=off\nscanner speed=default\n".to_string(),
            }))
            .await;
        assert!(output.contains("Server config replaced!"), "{output}");
        assert!(output.contains("**Config lines:** 2"), "{output}");
        let put = &endpoint.requests()[0];
        assert_eq!(put.method, "PUT");
        assert_eq!(put.target, "/rustfs/admin/v3/config");
        assert_eq!(
            put.body_text(),
            "notify_webhook enable=off\nscanner speed=default"
        );

        // An empty text would wipe the config to defaults: refused locally.
        let refused = server
            .admin_set_config(Parameters(AdminSetConfigRequest {
                config: "   ".to_string(),
            }))
            .await;
        assert!(refused.contains("Empty configuration"), "{refused}");
        assert_eq!(endpoint.requests().len(), 1);
    }

    #[test]
    fn test_admin_text_answer_cuts_huge_payloads() {
        let exact = RustfsMcpServer::admin_text_answer(
            "Config!",
            Vec::new(),
            &"x".repeat(MAX_ADMIN_RAW_JSON_BYTES),
        );
        assert!(exact.ends_with("```"), "{exact}");
        assert!(!exact.contains("truncated"), "{exact}");

        let truncated = RustfsMcpServer::admin_text_answer(
            "Config!",
            Vec::new(),
            &"y".repeat(MAX_ADMIN_RAW_JSON_BYTES + 1),
        );
        assert!(
            truncated.contains("The config text is truncated"),
            "{truncated}"
        );
        assert!(truncated.contains("admin_get_config_kv"), "{truncated}");

        // The cut lands inside a multibyte character here and rounds down.
        let padding = "文".repeat(MAX_ADMIN_RAW_JSON_BYTES / 3 + 10);
        let truncated = RustfsMcpServer::admin_text_answer("Config!", Vec::new(), &padding);
        assert!(
            truncated.contains("The config text is truncated"),
            "{truncated}"
        );
        let (block, _) = truncated
            .split_once("```text\n")
            .and_then(|(_, block)| block.split_once("\n```"))
            .expect("the config block is present");
        assert!(padding.starts_with(block));
        assert!(block.len() < MAX_ADMIN_RAW_JSON_BYTES);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_initiate_multipart_sets_the_object_record_up_front() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| {
            Answer::ok(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                 <InitiateMultipartUploadResult><Bucket>locked</Bucket><Key>big.bin</Key>\
                 <UploadId>upload-9</UploadId></InitiateMultipartUploadResult>",
            )
        });
        let config = Config {
            access_key_id: Some("test_key".to_string()),
            secret_access_key: Some("test_secret".to_string()),
            endpoint_url: Some(endpoint.endpoint().to_string()),
            force_path_style: true,
            ..Config::default()
        };
        let server = RustfsMcpServer::new(config).await.unwrap();

        let output = server
            .initiate_multipart_upload(Parameters(
                serde_json::from_value(serde_json::json!({
                    "bucket_name": "locked",
                    "object_key": "big.bin",
                    "checksum_algorithm": "SHA256",
                    "object_lock_mode": "COMPLIANCE",
                    "object_lock_retain_until_date": "2030-01-05T00:00:00Z",
                    "website_redirect_location": "/moved",
                }))
                .unwrap(),
            ))
            .await;
        assert!(output.contains("Upload ID:** `upload-9`"), "{output}");
        assert!(
            output.contains("completing this upload stores the version under COMPLIANCE retention"),
            "{output}"
        );
        assert!(
            output.contains("as `checksum` on each part in complete_multipart_upload"),
            "{output}"
        );

        // What belongs to the object is set when it is created.
        let request = &endpoint.requests()[0];
        assert_eq!(request.header("x-amz-checksum-algorithm"), Some("SHA256"));
        assert_eq!(request.header("x-amz-object-lock-mode"), Some("COMPLIANCE"));
        assert!(
            request
                .header("x-amz-object-lock-retain-until-date")
                .is_some(),
            "the retention date travels"
        );
        assert_eq!(
            request.header("x-amz-website-redirect-location"),
            Some("/moved")
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_multipart_sse_customer_headers_on_every_request() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};
        use serde_json::{Value, json};

        const KEY: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
        const MD5: &str = "cLyPS3KoaSFGi/joRB3OUQ==";
        const SOURCE_KEY: &str = "MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=";
        let endpoint = FakeS3::start(|request| {
            match (request.method.as_str(), request.has("uploads")) {
                ("POST", true) => Answer::ok(
                    "<InitiateMultipartUploadResult><UploadId>upload-9</UploadId></InitiateMultipartUploadResult>",
                ),
                ("PUT", _) if request.header("x-amz-copy-source").is_some() => {
                    Answer::ok("<CopyPartResult><ETag>copied</ETag></CopyPartResult>")
                }
                ("PUT", _) => Answer::with_headers(200, "", [("ETag", "uploaded")]),
                ("GET", _) if request.query("part-number-marker").is_none() => Answer::ok(
                    "<ListPartsResult><IsTruncated>true</IsTruncated><NextPartNumberMarker>1</NextPartNumberMarker><Part><PartNumber>1</PartNumber><ETag>copied</ETag></Part></ListPartsResult>",
                ),
                ("GET", _) => Answer::ok(
                    "<ListPartsResult><IsTruncated>false</IsTruncated><Part><PartNumber>2</PartNumber><ETag>uploaded</ETag></Part></ListPartsResult>",
                ),
                ("POST", false) => Answer::ok(
                    "<CompleteMultipartUploadResult><ETag>complete</ETag></CompleteMultipartUploadResult>",
                ),
                _ => Answer::error(400, "InvalidRequest", "Unexpected test operation"),
            }
        });
        let server = RustfsMcpServer::new(Config {
            access_key_id: Some("test_key".into()),
            secret_access_key: Some("test_secret".into()),
            endpoint_url: Some(endpoint.endpoint().to_string()),
            force_path_style: true,
            ..Config::default()
        })
        .await
        .unwrap();
        for name in [
            "initiate_multipart_upload",
            "upload_part",
            "upload_part_copy",
            "list_parts",
            "complete_multipart_upload",
        ] {
            let tool = server.get_tool(name).expect("multipart tool is registered");
            let properties = tool.input_schema["properties"].as_object().unwrap();
            let required = tool.input_schema["required"].as_array().unwrap();
            assert!(required.contains(&json!("bucket_name")), "{name}");
            assert!(!properties.contains_key("request"), "{name}");
            if name == "upload_part_copy" {
                for field in [
                    "copy_source_if_match",
                    "copy_source_if_none_match",
                    "copy_source_if_modified_since",
                    "copy_source_if_unmodified_since",
                ] {
                    assert!(properties.contains_key(field), "{field}");
                    assert!(!required.contains(&json!(field)), "{field}");
                }
            }
            for field in ["sse_customer_algorithm", "sse_customer_key"] {
                assert!(properties.contains_key(field), "{name}: {field}");
                assert!(!required.contains(&json!(field)), "{name}: {field}");
            }
        }
        let make = |extra: Value| {
            let mut req = json!({
                "bucket_name":"bucket", "object_key":"key", "upload_id":"upload-9",
                "sse_customer_algorithm":"AES256", "sse_customer_key":KEY,
            });
            req.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            req
        };
        let invalid = server
            .initiate_multipart_upload_sse_tool(Parameters(
                serde_json::from_value(make(json!({"sse_customer_key":"malformed-key"}))).unwrap(),
            ))
            .await;
        assert!(invalid.contains("sse_customer_key") && !invalid.contains("malformed-key"));
        assert!(endpoint.requests().is_empty());

        for field in [
            "copy_source_if_modified_since",
            "copy_source_if_unmodified_since",
        ] {
            let mut input = make(json!({
                "part_number": 1, "source_bucket": "bucket", "source_key": "source",
            }));
            input[field] = json!("yesterday");
            let failed = server
                .upload_part_copy_sse_tool(Parameters(serde_json::from_value(input).unwrap()))
                .await;
            assert!(failed.contains(&format!("Invalid {field}")), "{failed}");
            assert!(endpoint.requests().is_empty());
        }
        let init = server
            .initiate_multipart_upload_sse_tool(Parameters(
                serde_json::from_value(make(json!({}))).unwrap(),
            ))
            .await;
        assert!(init.contains("Multipart upload initiated"), "{init}");
        let copy = server.upload_part_copy_sse_tool(Parameters(serde_json::from_value(make(json!({
            "part_number":1, "source_bucket":"bucket", "source_key":"source",
            "source_version_id":"v1", "range":"0-5242879",
            "copy_source_if_match":"\"etag\"", "copy_source_if_none_match":"\"other\"",
            "copy_source_if_modified_since":"2000-01-01T00:00:00Z",
            "copy_source_if_unmodified_since":"Sat, 05 Jan 2030 00:00:00 GMT",
            "copy_source_sse_customer_algorithm":"AES256", "copy_source_sse_customer_key":SOURCE_KEY
        }))).unwrap())).await;
        assert!(copy.contains("server-side copy"), "{copy}");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("part");
        tokio::fs::write(&path, b"part").await.unwrap();
        let upload = server
            .upload_part_sse_tool(Parameters(
                serde_json::from_value(make(json!({
                    "part_number":2, "local_file_path":path,
                })))
                .unwrap(),
            ))
            .await;
        assert!(upload.contains("uploaded successfully"), "{upload}");
        let list = server
            .list_parts_sse_tool(Parameters(serde_json::from_value(make(json!({}))).unwrap()))
            .await;
        assert!(list.contains("Found 2 uploaded part(s)"), "{list}");
        assert!(list.contains("whose checksum is missing here"), "{list}");
        let complete = server
            .complete_multipart_upload_sse_tool(Parameters(
                serde_json::from_value(make(json!({"parts":[
                    {"part_number":2,"etag":"uploaded"}, {"part_number":1,"etag":"copied"}
                ]})))
                .unwrap(),
            ))
            .await;
        assert!(
            complete.contains("Multipart upload completed"),
            "{complete}"
        );
        assert!(!complete.contains("**Object Checksums:**"), "{complete}");
        for response in [init, copy, upload, list, complete] {
            assert!(!response.contains(KEY) && !response.contains(SOURCE_KEY));
        }
        let requests = endpoint.requests();
        assert_eq!(requests.len(), 6);
        assert_eq!(
            requests[1].header("x-amz-copy-source-server-side-encryption-customer-key"),
            Some(SOURCE_KEY)
        );
        for (name, value) in [
            ("x-amz-copy-source", "bucket/source?versionId=v1"),
            ("x-amz-copy-source-range", "bytes=0-5242879"),
            ("x-amz-copy-source-if-match", "\"etag\""),
            ("x-amz-copy-source-if-none-match", "\"other\""),
            (
                "x-amz-copy-source-if-modified-since",
                "Sat, 01 Jan 2000 00:00:00 GMT",
            ),
            (
                "x-amz-copy-source-if-unmodified-since",
                "Sat, 05 Jan 2030 00:00:00 GMT",
            ),
        ] {
            assert_eq!(requests[1].header(name), Some(value), "{name}");
        }
        assert_eq!(requests[4].query("part-number-marker"), Some("1"));
        for request in &requests {
            assert_eq!(
                request.header("x-amz-server-side-encryption-customer-algorithm"),
                Some("AES256")
            );
            assert_eq!(
                request.header("x-amz-server-side-encryption-customer-key"),
                Some(KEY)
            );
            assert_eq!(
                request.header("x-amz-server-side-encryption-customer-key-md5"),
                Some(MD5)
            );
            assert!(!request.body_text().contains(KEY));
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_upload_tools_report_only_returned_checksums() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        const SHA256: &str = "ungWv48Bz+pBQUDeXa4iI7ADYaOWF3qctBD/YfIAFa0=";
        let endpoint = FakeS3::start(|request| {
            assert_eq!(request.method, "PUT");
            let mut headers = vec![("ETag", "\"not-the-digest\""), ("x-amz-version-id", "v1")];
            if !request.key.ends_with("no-checksum") {
                headers.push(("x-amz-checksum-sha256", SHA256));
                headers.push(("x-amz-checksum-type", "FULL_OBJECT"));
            }
            Answer::with_headers(200, "", headers)
        });
        let server = RustfsMcpServer::new(Config {
            access_key_id: Some("key".to_string()),
            secret_access_key: Some("secret".to_string()),
            endpoint_url: Some(endpoint.endpoint().to_string()),
            ..Config::default()
        })
        .await
        .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("upload.txt");
        tokio::fs::write(&path, b"abc").await.unwrap();

        for (suffix, has_checksum) in [("checksum", true), ("no-checksum", false)] {
            let from_file = server
                .upload_file(Parameters(
                    serde_json::from_value(serde_json::json!({
                        "local_file_path": path, "bucket_name": "bucket",
                        "object_key": format!("file-{suffix}"), "checksum_algorithm": "SHA256",
                    }))
                    .unwrap(),
                ))
                .await;
            let from_content = server
                .upload_content(Parameters(
                    serde_json::from_value(serde_json::json!({
                        "content": "abc", "bucket_name": "bucket",
                        "object_key": format!("text-{suffix}"), "checksum_algorithm": "SHA256",
                    }))
                    .unwrap(),
                ))
                .await;
            for output in [from_file, from_content] {
                assert!(output.contains("uploaded successfully"), "{output}");
                assert!(output.contains("**ETag:** \"not-the-digest\""), "{output}");
                assert!(output.contains("**Version ID:** v1"), "{output}");
                assert_eq!(output.contains("**Checksums:**"), has_checksum, "{output}");
                assert_eq!(
                    output.contains(&format!("• SHA256: `{SHA256}`")),
                    has_checksum,
                    "{output}"
                );
                assert_eq!(
                    output.contains("• Type: FULL_OBJECT"),
                    has_checksum,
                    "{output}"
                );
            }
        }
        assert_eq!(endpoint.requests().len(), 4);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_small_part_answers_with_the_minimum_size_note() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| {
            Answer::with_headers(
                200,
                "",
                [
                    ("ETag", "\"small-part\""),
                    ("x-amz-checksum-crc32", "AAAAAA=="),
                    (
                        "x-amz-checksum-sha256",
                        "kIii3oFiJEV7o0hhohVqCyoBVX8H2kw0Dy7MXj/AOMw=",
                    ),
                ],
            )
        });
        let config = Config {
            access_key_id: Some("test_key".to_string()),
            secret_access_key: Some("test_secret".to_string()),
            endpoint_url: Some(endpoint.endpoint().to_string()),
            force_path_style: true,
            ..Config::default()
        };
        let server = RustfsMcpServer::new(config).await.unwrap();

        // A part under the 5 MB every other part needs: fine as the last
        // part, refused by the completion as any other. The upload named a
        // checksum algorithm, so the part carries a checksum of it.
        let part_path =
            std::env::temp_dir().join(format!("rustfs-mcp-small-part-{}", std::process::id()));
        tokio::fs::write(&part_path, b"small part").await.unwrap();
        let output = server
            .upload_part(Parameters(UploadPartRequest {
                local_file_path: part_path.to_string_lossy().into_owned(),
                bucket_name: "bucket".to_string(),
                object_key: "big.bin".to_string(),
                upload_id: "upload-9".to_string(),
                part_number: 2,
                checksum_algorithm: Some("SHA256".to_string()),
            }))
            .await;
        let _ = tokio::fs::remove_file(&part_path).await;

        assert!(output.contains("Part 2 uploaded successfully!"), "{output}");
        assert!(output.contains("**Part Checksum (SHA256):**"), "{output}");
        assert!(
            output.contains("This part is under the 5 MB minimum"),
            "{output}"
        );
        assert!(output.contains("EntityTooSmall"), "{output}");
        // The SDK computed the part's SHA256 while streaming it, and sends
        // it as a trailer of the chunked body: the digest is the one of the
        // part's bytes, which is what the storage verifies.
        let request = &endpoint.requests()[0];
        assert_eq!(
            request.header("x-amz-sdk-checksum-algorithm"),
            Some("SHA256"),
            "the algorithm travels"
        );
        assert_eq!(
            request.header("x-amz-trailer"),
            Some("x-amz-checksum-sha256"),
            "the checksum is announced as the trailer"
        );
        assert!(
            request
                .body_text()
                .contains("x-amz-checksum-sha256:kIii3oFiJEV7o0hhohVqCyoBVX8H2kw0Dy7MXj/AOMw="),
            "the trailer carries the part's digest"
        );

        // A misspelled algorithm is refused before anything is sent.
        let part_path =
            std::env::temp_dir().join(format!("rustfs-mcp-small-part-{}b", std::process::id()));
        tokio::fs::write(&part_path, b"small part").await.unwrap();
        let output = server
            .upload_part(Parameters(UploadPartRequest {
                local_file_path: part_path.to_string_lossy().into_owned(),
                bucket_name: "bucket".to_string(),
                object_key: "big.bin".to_string(),
                upload_id: "upload-9".to_string(),
                part_number: 2,
                checksum_algorithm: Some("sha256".to_string()),
            }))
            .await;
        let _ = tokio::fs::remove_file(&part_path).await;
        assert!(
            output.contains("Invalid checksum_algorithm 'sha256'"),
            "{output}"
        );
        assert_eq!(endpoint.requests().len(), 1, "nothing more was sent");
    }

    #[tokio::test]
    async fn test_copied_part_reports_ranged_size_but_no_assumed_whole_object_size() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint =
            FakeS3::start(|_| Answer::ok("<CopyPartResult><ETag>part-one</ETag></CopyPartResult>"));
        let server = RustfsMcpServer::new(Config {
            access_key_id: Some("key".into()),
            secret_access_key: Some("secret".into()),
            endpoint_url: Some(endpoint.endpoint().into()),
            ..Default::default()
        })
        .await
        .unwrap();
        for (range, size, warned) in [
            (Some("3-5242881"), Some(5_242_879), true),
            (Some("3-5242882"), Some(5_242_880), false),
            (None, None, false),
        ] {
            let request = serde_json::from_value(serde_json::json!({
                "bucket_name": "bucket",
                "object_key": "data.bin",
                "upload_id": "upload-9",
                "part_number": 1,
                "source_bucket": "bucket",
                "source_key": "source.bin",
                "range": range
            }))
            .unwrap();
            let output = server.upload_part_copy(Parameters(request)).await;
            assert!(output.contains("Part 1 uploaded successfully"), "{output}");
            if let Some(size) = size {
                assert!(
                    output.contains(&format!("**Part Size:** {size} bytes")),
                    "{output}"
                );
            } else {
                assert!(!output.contains("**Part Size:**"), "{output}");
            }
            assert_eq!(
                output.contains("under the 5 MiB minimum"),
                warned,
                "{output}"
            );
        }

        let part = server
            .s3_client
            .upload_part_copy(
                "bucket",
                "data.bin",
                "upload-9",
                2,
                "bucket",
                "source.bin",
                None,
                None,
            )
            .await
            .unwrap();
        assert_eq!(part.etag, "part-one");
        assert_eq!(part.size, None);

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 4);
        assert!(requests.iter().all(|request| request.method == "PUT"));
        assert_eq!(
            requests[0].header("x-amz-copy-source-range"),
            Some("bytes=3-5242881")
        );
        assert_eq!(
            requests[1].header("x-amz-copy-source-range"),
            Some("bytes=3-5242882")
        );
        assert_eq!(requests[2].header("x-amz-copy-source-range"), None);
        assert_eq!(requests[3].header("x-amz-copy-source-range"), None);
        assert_eq!(
            requests[3].header("x-amz-copy-source-server-side-encryption-customer-key"),
            None
        );
    }

    #[tokio::test]
    async fn test_multipart_completion_sends_destination_conditions_only_on_post() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};
        use serde_json::json;

        let endpoint = FakeS3::start(|request| {
            assert_eq!(request.method, "POST");
            if request.header("if-match") == Some("\"stale\"") {
                Answer::with_headers(412, "", [])
            } else if request.key == "conflict" {
                Answer::error(409, "ConditionalRequestConflict", "Concurrent write")
            } else {
                Answer::ok(
                    "<CompleteMultipartUploadResult><ETag>completed</ETag></CompleteMultipartUploadResult>",
                )
            }
        });
        let server = RustfsMcpServer::new(Config {
            access_key_id: Some("key".into()),
            secret_access_key: Some("secret".into()),
            endpoint_url: Some(endpoint.endpoint().to_string()),
            ..Default::default()
        })
        .await
        .unwrap();
        let tool = server.tool_router.get("complete_multipart_upload").unwrap();
        for name in ["if_match", "if_none_match"] {
            assert!(tool.input_schema["properties"].get(name).is_some());
            assert!(
                !tool.input_schema["required"]
                    .as_array()
                    .unwrap()
                    .contains(&json!(name))
            );
        }

        for (fields, expected) in [
            (json!({"if_none_match":"tag"}), "if_none_match must be"),
            (json!({"if_match":"  "}), "if_match must not be empty"),
            (json!({"if_match":"x","if_none_match":"*"}), "Set only one"),
            (json!({"if_match":"\"stale\""}), "HTTP 412"),
            (
                json!({"object_key":"conflict","if_none_match":"*"}),
                "HTTP 409",
            ),
            (
                json!({"if_match":"\"current\"","expected_checksum":{"algorithm":"CRC32C","value":"AQIDBA=="}}),
                "Multipart upload completed",
            ),
            (json!({}), "Multipart upload completed"),
        ] {
            let mut input = json!({
                "bucket_name":"bucket", "object_key":"target", "upload_id":"u1",
                "parts":[{"part_number":1,"etag":"part-etag"}],
            });
            input
                .as_object_mut()
                .unwrap()
                .extend(fields.as_object().unwrap().clone());
            let out = server
                .complete_multipart_upload_sse_tool(Parameters(
                    serde_json::from_value(input).unwrap(),
                ))
                .await;
            assert!(out.contains(expected), "{out}");
            if expected == "HTTP 409" {
                assert!(out.contains("ConditionalRequestConflict"), "{out}");
            }
        }

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 4);
        assert!(
            requests
                .iter()
                .all(|request| request.query("uploadId") == Some("u1"))
        );
        assert_eq!(requests[0].header("if-match"), Some("\"stale\""));
        assert_eq!(requests[1].header("if-none-match"), Some("*"));
        assert_eq!(requests[2].header("if-match"), Some("\"current\""));
        assert_eq!(
            requests[2].header("x-amz-checksum-crc32c"),
            Some("AQIDBA==")
        );
        assert_eq!(
            requests[2].header("x-amz-checksum-type"),
            Some("FULL_OBJECT")
        );
        assert!(requests[2].body_text().contains("<ETag>part-etag</ETag>"));
        assert_eq!(requests[3].header("if-match"), None);
        assert_eq!(requests[3].header("if-none-match"), None);
    }

    #[tokio::test]
    async fn test_multipart_full_object_checksum_tool_arguments() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};
        use serde_json::json;

        let endpoint = FakeS3::start(|request| {
            assert_eq!(request.method, "POST");
            if request.has("uploads") {
                Answer::ok(
                    "<InitiateMultipartUploadResult><UploadId>u1</UploadId></InitiateMultipartUploadResult>",
                )
            } else {
                Answer::ok(
                    "<CompleteMultipartUploadResult><ETag>completed</ETag></CompleteMultipartUploadResult>",
                )
            }
        });
        let server = RustfsMcpServer::new(Config {
            access_key_id: Some("key".into()),
            secret_access_key: Some("secret".into()),
            endpoint_url: Some(endpoint.endpoint().to_string()),
            ..Default::default()
        })
        .await
        .unwrap();

        for (kind, algorithm) in [
            ("FULL_OBJECT", None),
            ("FULL_OBJECT", Some("SHA256")),
            ("COMPOSITE", Some("CRC64NVME")),
            ("UNKNOWN", Some("CRC32")),
        ] {
            let output = server
                .initiate_multipart_upload_sse_tool(Parameters(
                    serde_json::from_value(json!({
                        "bucket_name": "bucket", "object_key": "key",
                        "checksum_type": kind, "checksum_algorithm": algorithm,
                    }))
                    .unwrap(),
                ))
                .await;
            assert!(
                output.contains("checksum_type") && output.contains("Failed"),
                "{output}"
            );
        }
        let completion = |algorithm, value| {
            json!({
                "bucket_name": "bucket", "object_key": "key", "upload_id": "u1",
                "parts": [{"part_number":1, "etag":"part", "checksum":{"algorithm":algorithm, "value":value}}],
                "expected_checksum":{"algorithm":algorithm,"value":value},
            })
        };
        for (algorithm, value) in [
            ("SHA256", "AAAAAA=="),
            ("CRC32", "!"),
            ("CRC64NVME", "AAAAAA=="),
            ("CRC32C", "AAAAAA==-2"),
        ] {
            let output = server
                .complete_multipart_upload_sse_tool(Parameters(
                    serde_json::from_value(completion(algorithm, value)).unwrap(),
                ))
                .await;
            assert!(
                output.contains("expected_checksum") && output.contains("Failed"),
                "{output}"
            );
        }
        assert!(endpoint.requests().is_empty());

        let output = server
            .initiate_multipart_upload_sse_tool(Parameters(
                serde_json::from_value(json!({
                    "bucket_name": "bucket", "object_key": "key",
                    "checksum_type": "FULL_OBJECT", "checksum_algorithm": "CRC32C",
                }))
                .unwrap(),
            ))
            .await;
        assert!(
            output.contains("Multipart upload initiated") && output.contains("expected_checksum"),
            "{output}"
        );
        for (algorithm, header, value) in [
            ("CRC32", "x-amz-checksum-crc32", "AAAAAA=="),
            ("CRC32C", "x-amz-checksum-crc32c", "AQIDBA=="),
            ("CRC64NVME", "x-amz-checksum-crc64nvme", "AQIDBAUGBwg="),
        ] {
            let mut input = completion(algorithm, value);
            input["parts"][0]["checksum"]["value"] = json!("different-part-value");
            let output = server
                .complete_multipart_upload_sse_tool(Parameters(
                    serde_json::from_value(input).unwrap(),
                ))
                .await;
            assert!(output.contains("Multipart upload completed"), "{output}");
            let requests = endpoint.requests();
            let request = requests.last().unwrap();
            assert_eq!(request.header("x-amz-checksum-type"), Some("FULL_OBJECT"));
            assert_eq!(request.header(header), Some(value));
            assert!(request.body_text().contains("different-part-value"));
            assert!(!request.body_text().contains(value));
        }
        let requests = endpoint.requests();
        assert_eq!(requests.len(), 4);
        assert_eq!(
            requests[0].header("x-amz-checksum-type"),
            Some("FULL_OBJECT")
        );
        assert_eq!(
            requests[0].header("x-amz-checksum-algorithm"),
            Some("CRC32C")
        );

        for (name, field) in [
            ("initiate_multipart_upload", "checksum_type"),
            ("complete_multipart_upload", "expected_checksum"),
        ] {
            let tool = server.tool_router.get(name).unwrap();
            assert!(
                tool.input_schema["properties"].get(field).is_some(),
                "{name}: {field}"
            );
        }
    }

    #[tokio::test]
    async fn test_complete_multipart_tool_forwards_part_checksums() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        const DIGEST: &str = "kIii3oFiJEV7o0hhohVqCyoBVX8H2kw0Dy7MXj/AOMw=";
        const LAST_DIGEST: &str = "47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=";
        const COMPOSITE: &str = "/RHEh9oMM5l0ogLnlSv24PO+X2KW9RDySOgTCV9MQZ4=-2";
        let endpoint = FakeS3::start(|request| match request.method.as_str() {
            "PUT" => Answer::ok(format!(
                "<CopyPartResult><ETag>part-one</ETag><ChecksumSHA256>{DIGEST}</ChecksumSHA256></CopyPartResult>"
            )),
            "GET" => Answer::ok(format!(
                "<ListPartsResult><IsTruncated>false</IsTruncated><Part><PartNumber>1</PartNumber><ETag>part-one</ETag><ChecksumSHA256>{DIGEST}</ChecksumSHA256></Part></ListPartsResult>"
            )),
            "POST" if request.body_text().matches("<ChecksumSHA256>").count() == 2 => {
                Answer::with_headers(
                    200,
                    format!(
                        "<CompleteMultipartUploadResult><ETag>combined</ETag><ChecksumSHA256>{COMPOSITE}</ChecksumSHA256><ChecksumType>COMPOSITE</ChecksumType></CompleteMultipartUploadResult>"
                    ),
                    [("x-amz-version-id", "assembled-version")],
                )
            }
            "POST" => Answer::error(
                400,
                "InvalidRequest",
                "The complete request must include the checksum for each part.",
            ),
            _ => unreachable!("unexpected multipart request"),
        });
        let server = RustfsMcpServer::new(Config {
            access_key_id: Some("key".into()),
            secret_access_key: Some("secret".into()),
            endpoint_url: Some(endpoint.endpoint().into()),
            ..Default::default()
        })
        .await
        .unwrap();
        let (part, checksum) = server
            .s3_client
            .upload_part_copy_with_checksum(
                "bucket",
                "data.bin",
                "upload-9",
                1,
                "bucket",
                "source.bin",
                None,
                None,
            )
            .await
            .unwrap();
        let checksum = checksum.expect("copy part returned its checksum");
        assert_eq!(checksum.value, DIGEST);
        let listed = server
            .s3_client
            .list_parts_with_checksums("bucket", "data.bin", "upload-9")
            .await
            .unwrap();
        assert_eq!(listed[0].1.as_ref(), Some(&checksum));
        let mut request = serde_json::json!({
            "bucket_name": "bucket",
            "object_key": "data.bin",
            "upload_id": "upload-9",
            "parts": [
                {"part_number": 2, "etag": "part-two"},
                {"part_number": part.part_number, "etag": part.etag, "checksum": checksum}
            ]
        });
        let output = server
            .complete_multipart_upload_tool(Parameters(
                serde_json::from_value(request.clone()).unwrap(),
            ))
            .await;
        assert!(
            output.contains("Failed to complete multipart upload"),
            "{output}"
        );
        assert!(
            output.contains("verify each part's `checksum` object"),
            "{output}"
        );

        request["parts"][0]["checksum"] =
            serde_json::json!({"algorithm": "SHA256", "value": LAST_DIGEST});
        let output = server
            .complete_multipart_upload_tool(Parameters(serde_json::from_value(request).unwrap()))
            .await;
        assert!(output.contains("Multipart upload completed"), "{output}");
        assert!(
            output.contains("**Version ID:** assembled-version"),
            "{output}"
        );
        assert!(
            output.contains(&format!("• SHA256: `{COMPOSITE}`")),
            "{output}"
        );
        assert!(output.contains("• Type: COMPOSITE"), "{output}");
        assert!(
            !output.contains(DIGEST) && !output.contains(LAST_DIGEST),
            "{output}"
        );
        let body = endpoint.requests()[3].body_text();
        let parts: Vec<_> = body.split("<Part>").skip(1).collect();
        assert_eq!(parts.len(), 2, "{body}");
        for (part, (number, etag, digest)) in parts
            .into_iter()
            .zip([(1, "part-one", DIGEST), (2, "part-two", LAST_DIGEST)])
        {
            assert!(
                part.contains(&format!("<PartNumber>{number}</PartNumber>")),
                "{part}"
            );
            assert!(part.contains(&format!("<ETag>{etag}</ETag>")), "{part}");
            assert!(
                part.contains(&format!("<ChecksumSHA256>{digest}</ChecksumSHA256>")),
                "{part}"
            );
        }
    }

    /// The legacy listing tool pages on a marker: a truncated page names
    /// the marker for the next call, and the call sends it on the wire.
    #[tokio::test]
    async fn test_list_objects_v1_tool_lists_and_pages_by_marker() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|request| {
            if request.query("marker") == Some("reports/a.txt") {
                Answer::ok(
                    "<ListBucketResult><MaxKeys>2</MaxKeys>\
                     <IsTruncated>false</IsTruncated>\
                     <Contents><Key>reports/b.txt</Key><Size>3</Size></Contents>\
                     </ListBucketResult>",
                )
            } else {
                Answer::ok(
                    "<ListBucketResult><MaxKeys>2</MaxKeys>\
                     <IsTruncated>true</IsTruncated><NextMarker>reports/a.txt</NextMarker>\
                     <Contents><Key>reports/a.txt</Key><Size>2</Size></Contents>\
                     <CommonPrefixes><Prefix>reports/2026/</Prefix></CommonPrefixes>\
                     </ListBucketResult>",
                )
            }
        });
        let server = RustfsMcpServer::new(Config {
            access_key_id: Some("key".into()),
            secret_access_key: Some("secret".into()),
            endpoint_url: Some(endpoint.endpoint().into()),
            force_path_style: true,
            ..Default::default()
        })
        .await
        .unwrap();

        let output = server
            .list_objects_v1(Parameters(
                serde_json::from_value(serde_json::json!({
                    "bucket_name": "bucket",
                    "prefix": "reports/",
                    "delimiter": "/",
                    "max_keys": 2
                }))
                .unwrap(),
            ))
            .await;
        assert!(
            output.contains("Found 1 object(s) in bucket **bucket**"),
            "{output}"
        );
        assert!(output.contains("(ListObjects V1)"), "{output}");
        assert!(output.contains("**reports/a.txt**"), "{output}");
        assert!(output.contains("reports/2026/"), "{output}");
        assert!(output.contains("marker=\"reports/a.txt\""), "{output}");

        let output = server
            .list_objects_v1(Parameters(
                serde_json::from_value(serde_json::json!({
                    "bucket_name": "bucket",
                    "marker": "reports/a.txt"
                }))
                .unwrap(),
            ))
            .await;
        assert!(output.contains("**reports/b.txt**"), "{output}");
        assert!(!output.contains("marker=\""), "{output}");

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].query("prefix"), Some("reports/"));
        assert_eq!(requests[0].query("delimiter"), Some("/"));
        assert_eq!(requests[0].query("max-keys"), Some("2"));
        assert_eq!(requests[0].query("marker"), None);
        assert_eq!(requests[1].query("marker"), Some("reports/a.txt"));
    }

    /// A truncated mixed page without `NextMarker` falls back to the
    /// lexicographically greatest returned key or prefix — a page of
    /// `a.txt` and `b/` must resume from `b/`, or the next page repeats
    /// the whole `b/` subtree.
    #[tokio::test]
    async fn test_list_objects_v1_mixed_page_without_next_marker_falls_back_to_the_greatest_entry()
    {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|request| {
            if request.query("marker") == Some("b/") {
                Answer::ok(
                    "<ListBucketResult><MaxKeys>2</MaxKeys>\
                     <IsTruncated>false</IsTruncated>\
                     <Contents><Key>c.txt</Key><Size>3</Size></Contents>\
                     </ListBucketResult>",
                )
            } else {
                // No NextMarker: the client must derive the marker itself.
                Answer::ok(
                    "<ListBucketResult><MaxKeys>2</MaxKeys>\
                     <IsTruncated>true</IsTruncated>\
                     <Contents><Key>a.txt</Key><Size>2</Size></Contents>\
                     <CommonPrefixes><Prefix>b/</Prefix></CommonPrefixes>\
                     </ListBucketResult>",
                )
            }
        });
        let server = RustfsMcpServer::new(Config {
            access_key_id: Some("key".into()),
            secret_access_key: Some("secret".into()),
            endpoint_url: Some(endpoint.endpoint().into()),
            force_path_style: true,
            ..Default::default()
        })
        .await
        .unwrap();

        let output = server
            .list_objects_v1(Parameters(
                serde_json::from_value(serde_json::json!({
                    "bucket_name": "bucket",
                    "delimiter": "/",
                    "max_keys": 2
                }))
                .unwrap(),
            ))
            .await;
        assert!(output.contains("**a.txt**"), "{output}");
        assert!(output.contains("📁 b/"), "{output}");
        // The prefix sorts after the key, so the fallback marker is `b/`.
        assert!(output.contains("marker=\"b/\""), "{output}");

        // The next call with the derived marker resumes after the `b/`
        // subtree instead of repeating it.
        let output = server
            .list_objects_v1(Parameters(
                serde_json::from_value(serde_json::json!({
                    "bucket_name": "bucket",
                    "delimiter": "/",
                    "marker": "b/"
                }))
                .unwrap(),
            ))
            .await;
        assert!(output.contains("**c.txt**"), "{output}");
        assert!(!output.contains("marker=\""), "{output}");

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].query("marker"), None);
        assert_eq!(requests[1].query("marker"), Some("b/"));
    }

    /// Percent encoding can change the sort order; compare decoded names.
    #[tokio::test]
    async fn test_list_objects_v1_encoded_fallback_compares_decoded_keys_and_prefixes() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|request| {
            if request.query("marker") == Some("文 +%20/") {
                Answer::ok(
                    "<ListBucketResult><MaxKeys>2</MaxKeys>\
                     <IsTruncated>false</IsTruncated>\
                     <Contents><Key>c.txt</Key><Size>3</Size></Contents>\
                     </ListBucketResult>",
                )
            } else {
                // No NextMarker: the client must derive the marker itself.
                Answer::ok(
                    "<ListBucketResult><MaxKeys>2</MaxKeys>\
                     <IsTruncated>true</IsTruncated><EncodingType>url</EncodingType>\
                     <Contents><Key>a.txt</Key><Size>2</Size></Contents>\
                     <CommonPrefixes><Prefix>%E6%96%87%20%2B%2520%2F</Prefix></CommonPrefixes>\
                     </ListBucketResult>",
                )
            }
        });
        let server = RustfsMcpServer::new(Config {
            access_key_id: Some("key".into()),
            secret_access_key: Some("secret".into()),
            endpoint_url: Some(endpoint.endpoint().into()),
            force_path_style: true,
            ..Default::default()
        })
        .await
        .unwrap();

        let output = server
            .list_objects_v1(Parameters(
                serde_json::from_value(serde_json::json!({
                    "bucket_name": "bucket",
                    "delimiter": "/",
                    "max_keys": 2,
                    "encoding_type": "url"
                }))
                .unwrap(),
            ))
            .await;
        assert!(output.contains("**a.txt**"), "{output}");
        assert!(output.contains("📁 文 +%20/"), "{output}");
        // The prefix sorts after the key, so the fallback marker is the decoded prefix.
        assert!(output.contains("marker=\"文 +%20/\""), "{output}");

        // The next call with the derived marker resumes after the decoded
        // subtree instead of repeating it.
        let output = server
            .list_objects_v1(Parameters(
                serde_json::from_value(serde_json::json!({
                    "bucket_name": "bucket",
                    "delimiter": "/",
                    "marker": "文 +%20/",
                    "encoding_type": "url"
                }))
                .unwrap(),
            ))
            .await;
        assert!(output.contains("**c.txt**"), "{output}");
        assert!(!output.contains("marker=\""), "{output}");

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].query("marker"), None);
        assert_eq!(requests[1].query("marker"), Some("文 +%20/"));
        assert!(
            requests
                .iter()
                .all(|r| r.query("encoding-type") == Some("url"))
        );
    }

    /// The torrent tool writes the torrent file where the caller asked,
    /// and names a requested version on the wire.
    #[tokio::test]
    async fn test_get_object_torrent_tool_writes_the_local_file() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        const TORRENT_BODY: &str = "d4:infod4:name6:doc.txtee";
        let endpoint = FakeS3::start(|request| {
            if request.key == "absent.txt" {
                Answer::error(404, "NoSuchKey", "The specified key does not exist.")
            } else {
                Answer::ok(TORRENT_BODY)
            }
        });
        let server = RustfsMcpServer::new(Config {
            access_key_id: Some("key".into()),
            secret_access_key: Some("secret".into()),
            endpoint_url: Some(endpoint.endpoint().into()),
            force_path_style: true,
            ..Default::default()
        })
        .await
        .unwrap();

        let dir = tempfile::tempdir().unwrap();
        let destination = dir.path().join("doc.txt.torrent");
        let output = server
            .get_object_torrent(Parameters(
                serde_json::from_value(serde_json::json!({
                    "bucket_name": "bucket",
                    "object_key": "doc.txt",
                    "local_path": destination.to_string_lossy()
                }))
                .unwrap(),
            ))
            .await;
        assert!(
            output.contains("**Torrent file fetched successfully!**"),
            "{output}"
        );
        assert!(output.contains("s3://bucket/doc.txt"), "{output}");
        assert_eq!(
            std::fs::read(&destination).unwrap(),
            TORRENT_BODY.as_bytes()
        );

        let versioned = dir.path().join("versioned.torrent");
        let output = server
            .get_object_torrent(Parameters(
                serde_json::from_value(serde_json::json!({
                    "bucket_name": "bucket",
                    "object_key": "doc.txt",
                    "version_id": "version 1",
                    "local_path": versioned.to_string_lossy()
                }))
                .unwrap(),
            ))
            .await;
        assert!(
            output.contains("the torrent of version `version 1`"),
            "{output}"
        );
        assert_eq!(endpoint.requests()[1].query("versionId"), Some("version 1"));

        // A torrent 404 can also come from RustFS for an existing object;
        // it must not clobber a destination file or imply the key is absent.
        let output = server
            .get_object_torrent(Parameters(
                serde_json::from_value(serde_json::json!({
                    "bucket_name": "bucket",
                    "object_key": "absent.txt",
                    "local_path": destination.to_string_lossy()
                }))
                .unwrap(),
            ))
            .await;
        assert!(
            output.contains("**Failed to fetch the torrent file from S3**"),
            "{output}"
        );
        assert!(
            output.contains("RustFS returns 404 NoSuchKey even when the object exists"),
            "{output}"
        );
        assert_eq!(std::fs::read(destination).unwrap(), TORRENT_BODY.as_bytes());
    }

    /// `head_object` reports the checksums of a version when the read asks
    /// for them (`checksum_mode`), and asks with the mode header.
    #[tokio::test]
    async fn test_head_object_tool_reports_checksums_when_asked() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|request| {
            if request.key == "type-only.txt" {
                Answer::with_headers(200, "", vec![("x-amz-checksum-type", "FULL_OBJECT")])
            } else if request.header("x-amz-checksum-mode") == Some("ENABLED") {
                Answer::with_headers(
                    200,
                    "",
                    vec![
                        ("etag", "\"checksummed\""),
                        ("x-amz-checksum-crc32", "zzZZ1w=="),
                        (
                            "x-amz-checksum-sha256",
                            "zqI91Lh+iwDRn7nMqu+T6XNTxzU+IHDzuvBa6zmV3/Q=",
                        ),
                        ("x-amz-checksum-md5", "CY9rzUYh03PK3k6DJie09g=="),
                        ("x-amz-checksum-xxhash3", "Z2dhYWFhYWE="),
                        ("x-amz-checksum-xxhash64", "YWFhYWFhYWE="),
                        ("x-amz-checksum-xxhash128", "YWFhYWFhYWFhYWFhYWFhYQ=="),
                        ("x-amz-checksum-type", "COMPOSITE"),
                    ],
                )
            } else {
                Answer::with_headers(200, "", vec![("etag", "\"plain\"")])
            }
        });
        let server = RustfsMcpServer::new(Config {
            access_key_id: Some("key".into()),
            secret_access_key: Some("secret".into()),
            endpoint_url: Some(endpoint.endpoint().into()),
            force_path_style: true,
            ..Default::default()
        })
        .await
        .unwrap();

        let output = server
            .head_object(Parameters(
                serde_json::from_value(serde_json::json!({
                    "bucket_name": "bucket",
                    "object_key": "doc.txt",
                    "checksum_mode": true
                }))
                .unwrap(),
            ))
            .await;
        assert!(output.contains("**Checksums:**"), "{output}");
        assert!(output.contains("• CRC32: `zzZZ1w==`"), "{output}");
        assert!(
            output.contains("• SHA256: `zqI91Lh+iwDRn7nMqu+T6XNTxzU+IHDzuvBa6zmV3/Q=`"),
            "{output}"
        );
        assert!(output.contains("• Type: COMPOSITE"), "{output}");
        assert!(
            output.contains("• MD5: `CY9rzUYh03PK3k6DJie09g==`"),
            "{output}"
        );
        assert!(output.contains("• XXHASH3: `Z2dhYWFhYWE=`"), "{output}");
        assert!(output.contains("• XXHASH64: `YWFhYWFhYWE=`"), "{output}");
        assert!(
            output.contains("• XXHASH128: `YWFhYWFhYWFhYWFhYWFhYQ==`"),
            "{output}"
        );

        let output = server
            .head_object(Parameters(
                serde_json::from_value(serde_json::json!({
                    "bucket_name": "bucket",
                    "object_key": "doc.txt"
                }))
                .unwrap(),
            ))
            .await;
        assert!(!output.contains("Checksums:"), "{output}");

        let output = server
            .head_object(Parameters(
                serde_json::from_value(serde_json::json!({
                    "bucket_name": "bucket",
                    "object_key": "type-only.txt",
                    "version_id": "v1",
                    "checksum_mode": true
                }))
                .unwrap(),
            ))
            .await;
        assert!(output.contains("• Type: FULL_OBJECT"), "{output}");
        assert!(
            !output.contains("• MD5:") && !output.contains("• XXHASH"),
            "{output}"
        );

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 3);
        assert_eq!(requests[2].query("versionId"), Some("v1"));
        assert_eq!(
            endpoint.requests()[0].header("x-amz-checksum-mode"),
            Some("ENABLED")
        );
        assert!(
            endpoint.requests()[1]
                .header("x-amz-checksum-mode")
                .is_none()
        );
    }

    #[test]
    fn test_admin_change_own_password_request_redacts_secrets_in_debug() {
        let req = AdminChangeOwnPasswordRequest {
            current_secret_key: "super-old-secret-123".to_string(),
            new_secret_key: "brand-new-secret-456".to_string(),
        };
        let shown = format!("{req:?}");
        assert!(!shown.contains("super-old-secret-123"), "{shown}");
        assert!(!shown.contains("brand-new-secret-456"), "{shown}");
        assert!(shown.contains("[redacted]"), "{shown}");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_is_admin_hits_v3_is_admin_and_formats_response() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|req| {
            assert_eq!(req.method, "GET");
            assert_eq!(req.target, "/rustfs/admin/v3/is-admin");
            Answer::ok(
                r#"{"is_admin":true,"access_key":"rootadmin","message":"User is an administrator"}"#,
            )
        });
        let server = admin_server(&endpoint).await;

        let output = server.admin_is_admin().await;
        assert!(output.contains("Admin status retrieved!"), "{output}");
        assert!(output.contains("**Is Admin:** true"), "{output}");
        assert!(output.contains("**Access Key:** rootadmin"), "{output}");
        assert!(
            output.contains("**Message:** User is an administrator"),
            "{output}"
        );
        assert_eq!(endpoint.requests().len(), 1);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_evaluate_account_permissions_validates_and_sends_camel_case_wire_body() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| {
            Answer::ok(
                r#"{"results":[{"id":"read","decision":"allowed"},{"id":"write","decision":"denied"},{"id":"discover","decision":"unknown","potential":true}]}"#,
            )
        });
        let server = admin_server(&endpoint).await;

        // Empty checks list is refused locally.
        let output = server
            .admin_evaluate_account_permissions(Parameters(
                AdminEvaluateAccountPermissionsRequest { checks: Vec::new() },
            ))
            .await;
        assert!(output.contains("between 1 and 128"), "{output}");

        // Duplicate check IDs are refused locally.
        let dup_check = |id: &str, action: &str| AdminPermissionCheck {
            id: id.to_string(),
            action: action.to_string(),
            bucket: None,
            object: None,
            version_id: None,
            key_id: None,
            prefix: None,
            retain_until_date: None,
            retention_mode: None,
            legal_hold_status: None,
            request_tags: None,
            auth_type: None,
            copy_source: None,
            if_match: None,
            if_none_match: None,
            operation: None,
        };
        let output = server
            .admin_evaluate_account_permissions(Parameters(
                AdminEvaluateAccountPermissionsRequest {
                    checks: vec![
                        dup_check("c1", "s3:GetObject"),
                        dup_check("c1", "s3:PutObject"),
                    ],
                },
            ))
            .await;
        assert!(output.contains("unique, non-empty `id`"), "{output}");

        // Wildcard action is refused locally.
        let output = server
            .admin_evaluate_account_permissions(Parameters(
                AdminEvaluateAccountPermissionsRequest {
                    checks: vec![dup_check("wild", "s3:*")],
                },
            ))
            .await;
        assert!(output.contains("without wildcards"), "{output}");
        assert!(endpoint.requests().is_empty());

        // Valid request serializes camelCase wire fields and summarizes counts.
        let mut tags = std::collections::BTreeMap::new();
        tags.insert("env".to_string(), "prod".to_string());
        let output = server
            .admin_evaluate_account_permissions(Parameters(
                AdminEvaluateAccountPermissionsRequest {
                    checks: vec![AdminPermissionCheck {
                        id: "copy-check".to_string(),
                        action: "s3:PutObject".to_string(),
                        bucket: Some("dest-bucket".to_string()),
                        object: Some("logs/app.log".to_string()),
                        version_id: None,
                        key_id: None,
                        prefix: None,
                        retain_until_date: None,
                        retention_mode: None,
                        legal_hold_status: None,
                        request_tags: Some(tags),
                        auth_type: Some("REST-HEADER".to_string()),
                        copy_source: Some(AdminPermissionCopySource {
                            bucket: "src-bucket".to_string(),
                            object: "raw/app.log".to_string(),
                            version_id: Some("v1".to_string()),
                        }),
                        if_match: Some("\"etag1\"".to_string()),
                        if_none_match: Some("*".to_string()),
                        operation: Some("CopyObject".to_string()),
                    }],
                },
            ))
            .await;
        assert!(
            output.contains("Account permissions evaluated!"),
            "{output}"
        );
        assert!(output.contains("**Checks Evaluated:** 3"), "{output}");
        assert!(output.contains("**Allowed:** 1"), "{output}");
        assert!(output.contains("**Denied:** 1"), "{output}");
        assert!(output.contains("**Unknown:** 1"), "{output}");

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, "POST");
        assert_eq!(requests[0].target, "/rustfs/admin/v4/account/permissions");
        let sent: serde_json::Value = serde_json::from_str(&requests[0].body_text()).unwrap();
        let check = &sent["checks"][0];
        assert_eq!(check["id"], "copy-check");
        assert_eq!(check["action"], "s3:PutObject");
        assert_eq!(check["bucket"], "dest-bucket");
        assert_eq!(check["object"], "logs/app.log");
        assert_eq!(check["requestTags"]["env"], "prod");
        assert_eq!(check["authType"], "REST-HEADER");
        assert_eq!(check["copySource"]["bucket"], "src-bucket");
        assert_eq!(check["copySource"]["object"], "raw/app.log");
        assert_eq!(check["copySource"]["versionId"], "v1");
        assert_eq!(check["ifMatch"], "\"etag1\"");
        assert_eq!(check["ifNoneMatch"], "*");
        assert_eq!(check["operation"], "CopyObject");
        assert!(check.get("versionId").is_none());
        assert!(check.get("keyId").is_none());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_change_own_password_validates_locally_and_posts_json() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| Answer::ok(r#"{"sessions_revoked":2}"#));
        let server = admin_server(&endpoint).await;

        // Empty current secret is refused locally.
        let output = server
            .admin_change_own_password(Parameters(AdminChangeOwnPasswordRequest {
                current_secret_key: String::new(),
                new_secret_key: "new-secret-key-123".to_string(),
            }))
            .await;
        assert!(output.contains("current secret key"), "{output}");

        // Too-short new secret is refused locally.
        let output = server
            .admin_change_own_password(Parameters(AdminChangeOwnPasswordRequest {
                current_secret_key: "old-secret-key-123".to_string(),
                new_secret_key: "short".to_string(),
            }))
            .await;
        assert!(output.contains("too short"), "{output}");

        // Identical secrets are refused locally.
        let output = server
            .admin_change_own_password(Parameters(AdminChangeOwnPasswordRequest {
                current_secret_key: "same-secret-key-123".to_string(),
                new_secret_key: "same-secret-key-123".to_string(),
            }))
            .await;
        assert!(output.contains("must differ"), "{output}");
        assert!(endpoint.requests().is_empty());

        // Valid rotation sends POST /rustfs/admin/v3/account/password and never echoes secrets.
        let output = server
            .admin_change_own_password(Parameters(AdminChangeOwnPasswordRequest {
                current_secret_key: "old-secret-key-123".to_string(),
                new_secret_key: "new-secret-key-456".to_string(),
            }))
            .await;
        assert!(output.contains("Account password changed!"), "{output}");
        assert!(output.contains("**Sessions Revoked:** 2"), "{output}");
        assert!(!output.contains("old-secret-key-123"), "{output}");
        assert!(!output.contains("new-secret-key-456"), "{output}");

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, "POST");
        assert_eq!(requests[0].target, "/rustfs/admin/v3/account/password");
        assert_eq!(
            requests[0].body_text(),
            r#"{"current_secret_key":"old-secret-key-123","new_secret_key":"new-secret-key-456"}"#
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_mfa_tools_cover_account_status_user_status_and_reset() {
        use crate::s3_client::fake_s3::{Answer, FakeS3, OK};

        let endpoint = FakeS3::start(|req| match (req.method.as_str(), req.target.as_str()) {
            ("GET", "/rustfs/admin/v3/account/mfa") => Answer::ok(
                r#"{"enabled":true,"pending":false,"algorithm":"SHA1","digits":6,"period_seconds":30,"activated_at":"2026-04-01T10:00:00Z","recovery_codes_remaining":8,"enrollment_available":true}"#,
            ),
            ("GET", "/rustfs/admin/v3/user/mfa?accessKey=jane%20doe") => Answer::ok(
                r#"{"access_key":"jane doe","enabled":true,"activated_at":"2026-04-02T12:00:00Z","recovery_codes_remaining":5}"#,
            ),
            ("DELETE", "/rustfs/admin/v3/user/mfa?accessKey=jane%20doe") => OK,
            _ => Answer::error(404, "NotFound", "unexpected route"),
        });
        let server = admin_server(&endpoint).await;

        let output = server.admin_get_account_mfa().await;
        assert!(output.contains("Account MFA status retrieved!"), "{output}");
        assert!(output.contains("**Enabled:** true"), "{output}");
        assert!(output.contains("**Pending:** false"), "{output}");
        assert!(
            output.contains("**Recovery Codes Remaining:** 8"),
            "{output}"
        );
        assert!(
            output.contains("**Enrollment Available:** true"),
            "{output}"
        );
        assert!(
            output.contains("**Activated At:** 2026-04-01T10:00:00Z"),
            "{output}"
        );

        // Blank access keys are refused locally for both user MFA tools.
        let output = server
            .admin_get_user_mfa(Parameters(AdminAccessKeyRequest {
                access_key: "   ".to_string(),
            }))
            .await;
        assert!(output.contains("non-empty `access_key`"), "{output}");

        let output = server
            .admin_reset_user_mfa(Parameters(AdminAccessKeyRequest {
                access_key: String::new(),
            }))
            .await;
        assert!(output.contains("non-empty `access_key`"), "{output}");

        let output = server
            .admin_get_user_mfa(Parameters(AdminAccessKeyRequest {
                access_key: "jane doe".to_string(),
            }))
            .await;
        assert!(output.contains("User MFA status retrieved!"), "{output}");
        assert!(output.contains("**Access Key:** jane doe"), "{output}");
        assert!(output.contains("**Enabled:** true"), "{output}");
        assert!(
            output.contains("**Recovery Codes Remaining:** 5"),
            "{output}"
        );

        let output = server
            .admin_reset_user_mfa(Parameters(AdminAccessKeyRequest {
                access_key: "jane doe".to_string(),
            }))
            .await;
        assert!(output.contains("User MFA reset!"), "{output}");
        assert!(output.contains("**Access Key:** jane doe"), "{output}");

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 3);
        assert_eq!(requests[0].method, "GET");
        assert_eq!(requests[0].target, "/rustfs/admin/v3/account/mfa");
        assert_eq!(requests[1].method, "GET");
        assert_eq!(
            requests[1].target,
            "/rustfs/admin/v3/user/mfa?accessKey=jane%20doe"
        );
        assert_eq!(requests[2].method, "DELETE");
        assert_eq!(
            requests[2].target,
            "/rustfs/admin/v3/user/mfa?accessKey=jane%20doe"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_get_config_exports_redacted_text() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| {
            Answer::ok(
                "notify_webhook:primary auth_token=*redacted* endpoint=https://hooks.example\n\
                 scanner speed=default\n",
            )
        });
        let server = admin_server(&endpoint).await;

        let out = server.admin_get_config().await;
        assert!(out.contains("Server config retrieved!"), "{out}");
        assert!(out.contains("**Config lines:** 2"), "{out}");
        assert!(out.contains("**Redaction:**"), "{out}");
        assert!(out.contains("scanner speed=default"), "{out}");

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, "GET");
        assert_eq!(requests[0].target, "/rustfs/admin/v3/config");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_bucket_durability_set_and_delete() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|req| match req.method.as_str() {
            "PUT" => Answer::ok(r#"{"bucket":"logs","mode":"relaxed"}"#),
            "DELETE" => Answer::ok(r#"{"bucket":"logs","mode":null}"#),
            _ => Answer::ok("{}"),
        });
        let server = admin_server(&endpoint).await;

        let bad = server
            .admin_set_bucket_durability(Parameters(AdminSetBucketDurabilityRequest {
                bucket_name: "logs".into(),
                mode: "legacy-off".into(),
            }))
            .await;
        assert!(bad.contains("Invalid durability mode"), "{bad}");
        assert!(endpoint.requests().is_empty());

        let set_out = server
            .admin_set_bucket_durability(Parameters(AdminSetBucketDurabilityRequest {
                bucket_name: "logs".into(),
                mode: " RELAXED ".into(),
            }))
            .await;
        assert!(
            set_out.contains("Bucket durability override set!"),
            "{set_out}"
        );
        assert!(set_out.contains("relaxed (bucket override)"), "{set_out}");

        let del_out = server
            .admin_delete_bucket_durability(Parameters(AdminBucketRequest {
                bucket_name: "logs".into(),
            }))
            .await;
        assert!(
            del_out.contains("Bucket durability override cleared!"),
            "{del_out}"
        );

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].method, "PUT");
        assert_eq!(
            requests[0].target,
            "/rustfs/admin/v3/bucket-durability/logs"
        );
        let body: serde_json::Value = serde_json::from_slice(&requests[0].body).unwrap();
        assert_eq!(body, serde_json::json!({ "mode": "relaxed" }));
        assert_eq!(requests[1].method, "DELETE");
        assert_eq!(
            requests[1].target,
            "/rustfs/admin/v3/bucket-durability/logs"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_put_hourly_lifecycle_sends_signed_if_match_and_validates() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| {
            Answer::ok(
                r#"{"version":1,"revision":"22222222-2222-2222-2222-222222222222","rules":[{"id":"cache","status":"Enabled","hours":6,"filter":{"prefix":"tmp/"}}]}"#,
            )
        });
        let server = admin_server(&endpoint).await;

        let bad_rev = server
            .admin_put_hourly_lifecycle(Parameters(AdminPutHourlyLifecycleRequest {
                bucket_name: "cache".into(),
                expected_revision: "not-a-uuid".into(),
                rules: vec![],
            }))
            .await;
        assert!(bad_rev.contains("Invalid expected_revision"), "{bad_rev}");

        let bad_hours = server
            .admin_put_hourly_lifecycle(Parameters(AdminPutHourlyLifecycleRequest {
                bucket_name: "cache".into(),
                expected_revision: "11111111-1111-1111-1111-111111111111".into(),
                rules: vec![AdminHourlyLifecycleRuleInput {
                    id: "r1".into(),
                    status: "Enabled".into(),
                    hours: 0,
                    prefix: None,
                    tags: None,
                    object_size_greater_than: None,
                    object_size_less_than: None,
                }],
            }))
            .await;
        assert!(bad_hours.contains("Invalid hours 0"), "{bad_hours}");
        assert!(endpoint.requests().is_empty());

        let out = server
            .admin_put_hourly_lifecycle(Parameters(AdminPutHourlyLifecycleRequest {
                bucket_name: "cache".into(),
                expected_revision: "\"11111111-1111-1111-1111-111111111111\"".into(),
                rules: vec![AdminHourlyLifecycleRuleInput {
                    id: "cache".into(),
                    status: "enabled".into(),
                    hours: 6,
                    prefix: Some("tmp/".into()),
                    tags: Some(vec![AdminHourlyLifecycleTagInput {
                        key: "env".into(),
                        value: "dev".into(),
                    }]),
                    object_size_greater_than: Some(1024),
                    object_size_less_than: None,
                }],
            }))
            .await;
        assert!(out.contains("Hourly lifecycle updated!"), "{out}");
        assert!(
            out.contains("22222222-2222-2222-2222-222222222222"),
            "{out}"
        );

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, "PUT");
        assert_eq!(
            requests[0].target,
            "/rustfs/admin/v4/buckets/cache/lifecycle/hourly"
        );
        assert_eq!(
            requests[0].header("if-match"),
            Some("\"11111111-1111-1111-1111-111111111111\"")
        );
        let auth = requests[0].header("authorization").unwrap();
        assert!(auth.contains("if-match"), "if-match must be signed: {auth}");
        let body: serde_json::Value = serde_json::from_slice(&requests[0].body).unwrap();
        assert_eq!(body["version"], 1);
        assert_eq!(body["rules"][0]["status"], "Enabled");
        assert_eq!(body["rules"][0]["filter"]["prefix"], "tmp/");
        assert_eq!(body["rules"][0]["filter"]["objectSizeGreaterThan"], 1024);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_tier_parity_tools_routes_bodies_and_validation() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|req| {
            let path = req.target.split('?').next().unwrap_or("");
            match (req.method.as_str(), path) {
                ("GET", "/rustfs/admin/v3/tier/COLD-S3") => {
                    Answer::ok(r#"{"name":"COLD-S3","type":"s3"}"#)
                }
                ("POST", "/rustfs/admin/v3/tier/COLD-S3") => Answer::ok(""),
                ("GET", "/rustfs/admin/v3/tier/COLD-S3/deletion-check") => {
                    Answer::ok(r#"{"tier":"COLD-S3","can_delete":true}"#)
                }
                ("POST", "/rustfs/admin/v3/tier/COLD-S3/cleanup-retry") => Answer::with_headers(
                    202,
                    r#"{"tier":"COLD-S3","queued":true}"#,
                    [("content-type", "application/json")],
                ),
                ("POST", "/rustfs/admin/v3/tier/clear") => Answer::ok(""),
                _ => Answer::ok("{}"),
            }
        });
        let server = admin_server(&endpoint).await;

        let get_out = server
            .admin_get_tier(Parameters(AdminTierNameRequest {
                tier_name: "COLD-S3".into(),
            }))
            .await;
        assert!(
            get_out.contains("Remote tier verified and retrieved!"),
            "{get_out}"
        );

        // Validation: empty edit_tier and partial Azure SP are refused locally.
        let empty_edit = server
            .admin_edit_tier(Parameters(AdminEditTierRequest {
                tier_name: "COLD-S3".into(),
                access_key: None,
                secret_key: None,
                aws_role: None,
                aws_role_web_identity_token_file: None,
                aws_role_arn: None,
                azure_tenant_id: None,
                azure_client_id: None,
                azure_client_secret: None,
                creds_json_base64: None,
            }))
            .await;
        assert!(
            empty_edit.contains("No tier credentials provided"),
            "{empty_edit}"
        );

        let partial_az = server
            .admin_edit_tier(Parameters(AdminEditTierRequest {
                tier_name: "COLD-S3".into(),
                access_key: None,
                secret_key: None,
                aws_role: None,
                aws_role_web_identity_token_file: None,
                aws_role_arn: None,
                azure_tenant_id: Some("tenant".into()),
                azure_client_id: None,
                azure_client_secret: None,
                creds_json_base64: None,
            }))
            .await;
        assert!(
            partial_az.contains("Incomplete Azure Service Principal"),
            "{partial_az}"
        );

        let edit_out = server
            .admin_edit_tier(Parameters(AdminEditTierRequest {
                tier_name: "COLD-S3".into(),
                access_key: Some("AKIA-NEW".into()),
                secret_key: Some("SUPER-SECRET-TIER-KEY".into()),
                aws_role: None,
                aws_role_web_identity_token_file: None,
                aws_role_arn: None,
                azure_tenant_id: None,
                azure_client_id: None,
                azure_client_secret: None,
                creds_json_base64: None,
            }))
            .await;
        assert!(
            edit_out.contains("Remote tier credentials updated!"),
            "{edit_out}"
        );
        assert!(
            !edit_out.contains("SUPER-SECRET-TIER-KEY"),
            "secret must never be echoed: {edit_out}"
        );

        let check_out = server
            .admin_tier_deletion_check(Parameters(AdminTierNameRequest {
                tier_name: "COLD-S3".into(),
            }))
            .await;
        assert!(
            check_out.contains("Tier deletion check completed!"),
            "{check_out}"
        );

        let retry_out = server
            .admin_tier_cleanup_retry(Parameters(AdminTierNameRequest {
                tier_name: "COLD-S3".into(),
            }))
            .await;
        assert!(
            retry_out.contains("Tier cleanup retry accepted!"),
            "{retry_out}"
        );

        let bad_clear = server
            .admin_tier_clear(Parameters(AdminTierClearRequest {
                confirmation_token: "  ".into(),
                force: Some(true),
            }))
            .await;
        assert!(
            bad_clear.contains("Missing confirmation_token"),
            "{bad_clear}"
        );

        let clear_out = server
            .admin_tier_clear(Parameters(AdminTierClearRequest {
                confirmation_token: "TOKEN123".into(),
                force: Some(true),
            }))
            .await;
        assert!(
            clear_out.contains("All remote tiers cleared!"),
            "{clear_out}"
        );

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 5);
        assert_eq!(requests[0].method, "GET");
        assert_eq!(requests[0].target, "/rustfs/admin/v3/tier/COLD-S3");
        assert_eq!(requests[1].method, "POST");
        assert_eq!(requests[1].target, "/rustfs/admin/v3/tier/COLD-S3");
        let edit_body: serde_json::Value = serde_json::from_slice(&requests[1].body).unwrap();
        assert_eq!(edit_body["access"], "AKIA-NEW");
        assert_eq!(edit_body["secret"], "SUPER-SECRET-TIER-KEY");
        assert_eq!(requests[2].method, "GET");
        assert_eq!(
            requests[2].target,
            "/rustfs/admin/v3/tier/COLD-S3/deletion-check"
        );
        assert_eq!(requests[3].method, "POST");
        assert_eq!(
            requests[3].target,
            "/rustfs/admin/v3/tier/COLD-S3/cleanup-retry"
        );
        assert_eq!(requests[4].method, "POST");
        assert_eq!(
            requests[4].target,
            "/rustfs/admin/v3/tier/clear?rand=TOKEN123&force=true"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_quota_check_migration_and_notification_subscriptions() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|req| match req.target.split('?').next().unwrap_or("") {
            "/rustfs/admin/v3/quota-check/media" => Answer::ok(
                r#"{"bucket":"media","operation_type":"PUT","operation_size":4096,"allowed":true,"current_usage":1024,"quota_limit":10240,"remaining_quota":9216}"#,
            ),
            "/rustfs/admin/v3/quota-migration" => Answer::ok(
                r#"{"target_reservation_protocol":2,"migrated":1,"already_durable":2,"no_quota":0,"skipped":0,"failed":0,"buckets":[]}"#,
            ),
            "/rustfs/admin/v3/target/notify_webhook/primary/subscriptions" => Answer::ok(
                r#"[{"bucket":"media","id":"sub-1","events":["s3:ObjectCreated:*"],"prefix":"uploads/","suffix":null}]"#,
            ),
            _ => Answer::ok("{}"),
        });
        let server = admin_server(&endpoint).await;

        let bad_op = server
            .admin_quota_check(Parameters(AdminQuotaCheckRequest {
                bucket_name: "media".into(),
                operation_type: "HEAD".into(),
                operation_size: 100,
            }))
            .await;
        assert!(bad_op.contains("Invalid quota check operation"), "{bad_op}");
        assert!(endpoint.requests().is_empty());

        let check_out = server
            .admin_quota_check(Parameters(AdminQuotaCheckRequest {
                bucket_name: "media".into(),
                operation_type: "put".into(),
                operation_size: 4096,
            }))
            .await;
        assert!(
            check_out.contains("Bucket quota check completed!"),
            "{check_out}"
        );
        assert!(check_out.contains("**Allowed:** true"), "{check_out}");

        let mig_out = server.admin_quota_migration().await;
        assert!(
            mig_out.contains("Quota protocol migration completed!"),
            "{mig_out}"
        );
        assert!(mig_out.contains("**Migrated:** 1"), "{mig_out}");

        let sub_out = server
            .admin_list_notification_subscriptions(Parameters(AdminTargetNameRequest {
                target_type: "notify_webhook".into(),
                target_name: "primary".into(),
            }))
            .await;
        assert!(
            sub_out.contains("Notification target subscriptions listed!"),
            "{sub_out}"
        );
        assert!(
            sub_out.contains("media (id sub-1): s3:ObjectCreated:*"),
            "{sub_out}"
        );

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 3);
        assert_eq!(requests[0].method, "POST");
        assert_eq!(requests[0].target, "/rustfs/admin/v3/quota-check/media");
        let body: serde_json::Value = serde_json::from_slice(&requests[0].body).unwrap();
        assert_eq!(
            body,
            serde_json::json!({ "operation_type": "PUT", "operation_size": 4096 })
        );
        assert_eq!(requests[1].method, "POST");
        assert_eq!(requests[1].target, "/rustfs/admin/v3/quota-migration");
        assert_eq!(requests[2].method, "GET");
        assert_eq!(
            requests[2].target,
            "/rustfs/admin/v3/target/notify_webhook/primary/subscriptions"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_admin_tls_version_extensions_and_diagnostics_parity() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|req| match req.target.split('?').next().unwrap_or("") {
            "/rustfs/admin/v3/tls/certificate" => Answer::ok(
                r#"{"schema_version":"rustfs.tls-publish/v1alpha1","resource_id":"server-default","issuance_id":"11111111-1111-1111-1111-111111111111","target_revision":"rev-2","certificate_fingerprint":"aa:bb","not_after_unix":1900000000,"observed_certificate_fingerprint":"aa:bb"}"#,
            ),
            "/rustfs/admin/v3/version-check" => Answer::ok(
                r#"{"current_version":"1.0.6","latest_version":"1.0.7","update_available":true}"#,
            ),
            "/rustfs/admin/v4/extensions/instances" => Answer::ok(
                r#"{"instances":[{"id":"builtin:webhook:notify:primary","extension_id":"builtin:webhook","status":"online"}],"truncated":false,"next_marker":null}"#,
            ),
            "/rustfs/admin/v3/top/locks" => Answer::ok(
                r#"{"total":1,"truncated":false,"locks":[{"resource":"logs/a.txt","bucket":"logs","object":"a.txt","type":"WRITE","owner":"node-1","holder_count":1,"priority":"NORMAL","elapsed_secs":12,"ttl_secs":30}]}"#,
            ),
            "/rustfs/admin/v3/force-unlock" => Answer::ok(
                r#"{"results":[{"resource":"logs/a.txt","released_owners":1}],"total_released":1}"#,
            ),
            "/rustfs/admin/v3/obdinfo" => Answer::ok(
                r#"{"version":"1.0.6","os":{"os":"linux","arch":"x86_64","hostname":"node-1"},"cpu":{"usage_percent":5.5},"memory":{"used_bytes":100,"total_bytes":1000},"drives":[]}"#,
            ),
            "/rustfs/admin/v3/speedtest" => {
                Answer::ok(r#"{"kind":"object","measured":false,"capability_note":"use drive"}"#)
            }
            "/rustfs/admin/v3/speedtest/drive" => Answer::ok(
                r#"{"kind":"drive","measured":true,"aggregate_read_throughput_bytes_per_sec":1000.0,"aggregate_write_throughput_bytes_per_sec":800.0,"drives":[]}"#,
            ),
            _ => Answer::ok("{}"),
        });
        let server = admin_server(&endpoint).await;

        // Validation errors send no HTTP requests.
        let bad_tls = server
            .admin_publish_tls_certificate(Parameters(AdminPublishTlsCertificateRequest {
                expected_target_revision: "rev-1".into(),
                issuance_id: "00000000-0000-0000-0000-000000000000".into(),
                certificate_pem: "CERT".into(),
                private_key_pem: "KEY".into(),
                schema_version: None,
                resource_id: None,
            }))
            .await;
        assert!(bad_tls.contains("Invalid issuance_id"), "{bad_tls}");

        let bad_locks = server
            .admin_top_locks(Parameters(AdminTopLocksRequest { count: Some(0) }))
            .await;
        assert!(bad_locks.contains("Invalid lock count"), "{bad_locks}");

        let bad_unlock = server
            .admin_force_unlock(Parameters(AdminForceUnlockRequest { resources: vec![] }))
            .await;
        assert!(
            bad_unlock.contains("No lock resources specified"),
            "{bad_unlock}"
        );

        let bad_speed = server
            .admin_speedtest(Parameters(AdminSpeedtestRequest {
                mode: Some("bogus".into()),
            }))
            .await;
        assert!(bad_speed.contains("Invalid speedtest mode"), "{bad_speed}");
        assert!(endpoint.requests().is_empty());

        // Happy paths.
        let tls_out = server
            .admin_publish_tls_certificate(Parameters(AdminPublishTlsCertificateRequest {
                expected_target_revision: "rev-1".into(),
                issuance_id: "11111111-1111-1111-1111-111111111111".into(),
                certificate_pem: "-----BEGIN CERTIFICATE-----\nCERT\n-----END CERTIFICATE-----"
                    .into(),
                private_key_pem: "SUPER-SECRET-TLS-PRIVATE-KEY".into(),
                schema_version: None,
                resource_id: None,
            }))
            .await;
        assert!(tls_out.contains("TLS certificate published!"), "{tls_out}");
        assert!(
            !tls_out.contains("SUPER-SECRET-TLS-PRIVATE-KEY"),
            "private key must never be echoed: {tls_out}"
        );

        let ver_out = server.admin_version_check().await;
        assert!(ver_out.contains("Version check retrieved!"), "{ver_out}");
        assert!(ver_out.contains("**Update Available:** true"), "{ver_out}");

        let ext_out = server
            .admin_list_extension_instances(Parameters(AdminListPluginInstancesRequest {
                domain: Some("notify".into()),
                service: Some("webhook".into()),
                status: None,
                source: None,
                diagnostic_code: None,
                enabled: Some(true),
                q: None,
                limit: Some(10),
                marker: None,
            }))
            .await;
        assert!(ext_out.contains("Extension instances listed!"), "{ext_out}");
        assert!(
            ext_out.contains("builtin:webhook:notify:primary (builtin:webhook): online"),
            "{ext_out}"
        );

        let locks_out = server
            .admin_top_locks(Parameters(AdminTopLocksRequest { count: Some(25) }))
            .await;
        assert!(locks_out.contains("Top locks retrieved!"), "{locks_out}");
        assert!(locks_out.contains("logs/a.txt (WRITE"), "{locks_out}");

        let unlock_out = server
            .admin_force_unlock(Parameters(AdminForceUnlockRequest {
                resources: vec!["/logs/a.txt".into()],
            }))
            .await;
        assert!(
            unlock_out.contains("Force-unlock completed!"),
            "{unlock_out}"
        );
        assert!(
            unlock_out.contains("**Total Released Owners:** 1"),
            "{unlock_out}"
        );

        let obd_out = server.admin_obd_info().await;
        assert!(obd_out.contains("OBD info retrieved!"), "{obd_out}");

        let speed_default = server
            .admin_speedtest(Parameters(AdminSpeedtestRequest { mode: None }))
            .await;
        assert!(
            speed_default.contains("Speedtest completed!"),
            "{speed_default}"
        );
        assert!(
            speed_default.contains("**Kind:** object"),
            "{speed_default}"
        );

        let speed_drive = server
            .admin_speedtest(Parameters(AdminSpeedtestRequest {
                mode: Some("drive".into()),
            }))
            .await;
        assert!(speed_drive.contains("**Kind:** drive"), "{speed_drive}");
        assert!(speed_drive.contains("**Measured:** true"), "{speed_drive}");

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 8);
        assert_eq!(requests[0].method, "POST");
        assert_eq!(requests[0].target, "/rustfs/admin/v3/tls/certificate");
        let tls_body: serde_json::Value = serde_json::from_slice(&requests[0].body).unwrap();
        assert_eq!(tls_body["schema_version"], "rustfs.tls-publish/v1alpha1");
        assert_eq!(tls_body["resource_id"], "server-default");
        assert_eq!(requests[1].method, "GET");
        assert_eq!(requests[1].target, "/rustfs/admin/v3/version-check");
        assert_eq!(requests[2].method, "GET");
        assert_eq!(
            requests[2].target,
            "/rustfs/admin/v4/extensions/instances?domain=notify&service=webhook&enabled=true&limit=10"
        );
        assert_eq!(requests[3].method, "GET");
        assert_eq!(requests[3].target, "/rustfs/admin/v3/top/locks?count=25");
        assert_eq!(requests[4].method, "POST");
        assert_eq!(requests[4].target, "/rustfs/admin/v3/force-unlock");
        let unlock_body: serde_json::Value = serde_json::from_slice(&requests[4].body).unwrap();
        assert_eq!(
            unlock_body,
            serde_json::json!({ "resources": ["logs/a.txt"] })
        );
        assert_eq!(requests[5].method, "GET");
        assert_eq!(requests[5].target, "/rustfs/admin/v3/obdinfo");
        assert_eq!(requests[6].method, "POST");
        assert_eq!(requests[6].target, "/rustfs/admin/v3/speedtest");
        assert_eq!(requests[7].method, "POST");
        assert_eq!(requests[7].target, "/rustfs/admin/v3/speedtest/drive");
    }
}
