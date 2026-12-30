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

use super::{append_query_opt, insert_opt_str, insert_opt_val, request_id_or_new};
use crate::admin_client::AdminClient;
use crate::server::RustfsMcpServer;
use crate::server::requests::{
    AdminBatchIamRequest, AdminCreateServiceAccountRequest, AdminDisableAccountMfaRequest,
    AdminEnrollAccountMfaRequest, AdminGetAccountUsageRequest, AdminIssuePluginAttemptRequest,
    AdminMfaCodeRequest, AdminSetUserAccessRequest,
};
use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use serde_json::{Map, Value, json};

#[tool_router(router = admin_account_iam_router, vis = "pub(super)")]
impl RustfsMcpServer {
    #[tool(
        description = "Admin V5: inspect the authenticated account's storage usage summary or detail (GET /account/usage). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_get_account_usage(
        &self,
        Parameters(req): Parameters<AdminGetAccountUsageRequest>,
    ) -> String {
        let mut path = "account/usage".to_owned();
        append_query_opt(&mut path, "view", req.view.as_deref());
        self.admin_call(
            "GET",
            &path,
            None,
            false,
            "Account usage retrieved",
            "Failed to get account usage",
            vec![],
        )
        .await
    }

    #[tool(
        description = "Admin V5: start an MFA verification challenge for the authenticated account (POST /account:beginMfaChallenge). Requires --enable-admin",
        annotations(destructive_hint = false, idempotent_hint = false)
    )]
    pub async fn admin_begin_mfa_challenge(&self) -> String {
        self.admin_call(
            "POST",
            "account:beginMfaChallenge",
            Some(&json!({})),
            false,
            "MFA challenge started",
            "Failed to begin MFA challenge",
            vec![],
        )
        .await
    }

    #[tool(
        description = "Admin V5: enroll or replace TOTP MFA for the authenticated account (POST /account/mfa:enroll). Omit credentials for initial enrollment; provide both current_secret_key and code to replace an active factor. Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_enroll_account_mfa(
        &self,
        Parameters(req): Parameters<AdminEnrollAccountMfaRequest>,
    ) -> String {
        let mut body = Map::new();
        insert_opt_str(&mut body, "currentSecretKey", req.current_secret_key);
        insert_opt_str(&mut body, "code", req.code);
        self.admin_call(
            "POST",
            "account/mfa:enroll",
            Some(&Value::Object(body)),
            false,
            "Account MFA enrollment initiated",
            "Failed to enroll account MFA",
            vec![],
        )
        .await
    }

    #[tool(
        description = "Admin V5: activate pending MFA enrollment with a TOTP code and receive recovery codes (POST /account/mfa:activate). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_activate_account_mfa(
        &self,
        Parameters(req): Parameters<AdminMfaCodeRequest>,
    ) -> String {
        self.admin_call(
            "POST",
            "account/mfa:activate",
            Some(&json!({"code": req.code})),
            false,
            "Account MFA activated",
            "Failed to activate account MFA",
            vec![],
        )
        .await
    }

    #[tool(
        description = "Admin V5: disable MFA for the authenticated account using current secret key and MFA code (POST /account/mfa:disable). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_disable_account_mfa(
        &self,
        Parameters(req): Parameters<AdminDisableAccountMfaRequest>,
    ) -> String {
        self.admin_call(
            "POST",
            "account/mfa:disable",
            Some(&json!({
                "currentSecretKey": req.current_secret_key,
                "code": req.code,
            })),
            true,
            "Account MFA disabled",
            "Failed to disable account MFA",
            vec![],
        )
        .await
    }

    #[tool(
        description = "Admin V5: regenerate MFA recovery codes for the authenticated account (POST /account/mfa:regenerateRecoveryCodes). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_regenerate_mfa_recovery_codes(
        &self,
        Parameters(req): Parameters<AdminMfaCodeRequest>,
    ) -> String {
        self.admin_call(
            "POST",
            "account/mfa:regenerateRecoveryCodes",
            Some(&json!({"code": req.code})),
            false,
            "MFA recovery codes regenerated",
            "Failed to regenerate MFA recovery codes",
            vec![],
        )
        .await
    }

    #[tool(
        description = "Admin V5: inspect active OIDC runtime provider status and restart requirement (GET /oidcRuntime). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_get_oidc_runtime(&self) -> String {
        self.admin_call(
            "GET",
            "oidcRuntime",
            None,
            false,
            "OIDC runtime status retrieved",
            "Failed to get OIDC runtime",
            vec![],
        )
        .await
    }

    #[tool(
        description = "Admin V5: atomically update a user's direct policies and group memberships (POST /users/{user}:setAccess). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_set_user_access(
        &self,
        Parameters(req): Parameters<AdminSetUserAccessRequest>,
    ) -> String {
        let user = match AdminClient::segment(&req.user) {
            Ok(u) => u,
            Err(e) => return Self::admin_error("Failed to set user access", e),
        };
        let mut body = Map::new();
        body.insert("etag".into(), Value::String(req.etag));
        if let Some(policies) = req.policies {
            body.insert("policies".into(), json!(policies));
        }
        if let Some(add_groups) = req.add_groups {
            body.insert("addGroups".into(), json!(add_groups));
        }
        if let Some(remove_groups) = req.remove_groups {
            body.insert("removeGroups".into(), json!(remove_groups));
        }
        insert_opt_str(&mut body, "requestId", req.request_id);
        self.admin_call(
            "POST",
            &format!("users/{user}:setAccess"),
            Some(&Value::Object(body)),
            false,
            "User access updated",
            "Failed to set user access",
            vec![("User", req.user)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: batch-delete users with per-user ETags (POST /users:batchDelete). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_batch_delete_users(
        &self,
        Parameters(req): Parameters<AdminBatchIamRequest>,
    ) -> String {
        let request_id = request_id_or_new(req.request_id);
        self.admin_call(
            "POST",
            "users:batchDelete",
            Some(&json!({"requestId": request_id, "requests": req.requests})),
            false,
            "Batch user deletion submitted",
            "Failed to batch delete users",
            vec![("Request ID", request_id)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: batch-modify group members across groups (POST /groups:batchModifyMembers). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_batch_modify_group_members(
        &self,
        Parameters(req): Parameters<AdminBatchIamRequest>,
    ) -> String {
        let request_id = request_id_or_new(req.request_id);
        self.admin_call(
            "POST",
            "groups:batchModifyMembers",
            Some(&json!({"requestId": request_id, "requests": req.requests})),
            false,
            "Batch group member modification submitted",
            "Failed to batch modify group members",
            vec![("Request ID", request_id)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: batch-replace policy bindings across principals (POST /policyBindings:batchReplace). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_batch_replace_policy_bindings(
        &self,
        Parameters(req): Parameters<AdminBatchIamRequest>,
    ) -> String {
        let request_id = request_id_or_new(req.request_id);
        self.admin_call(
            "POST",
            "policyBindings:batchReplace",
            Some(&json!({"requestId": request_id, "requests": req.requests})),
            false,
            "Batch policy binding replacement submitted",
            "Failed to batch replace policy bindings",
            vec![("Request ID", request_id)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: create a service account with an explicit secret key and optional access key/expiration (POST /serviceAccounts). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_create_service_account(
        &self,
        Parameters(req): Parameters<AdminCreateServiceAccountRequest>,
    ) -> String {
        let mut path = "serviceAccounts".to_owned();
        append_query_opt(&mut path, "requestId", req.request_id.as_deref());
        let mut body = Map::new();
        body.insert("parent".into(), Value::String(req.parent.clone()));
        body.insert("secretKey".into(), Value::String(req.secret_key));
        insert_opt_str(&mut body, "accessKey", req.access_key);
        insert_opt_val(&mut body, "policy", req.policy);
        insert_opt_str(&mut body, "expireTime", req.expire_time);
        insert_opt_str(&mut body, "displayName", req.display_name);
        insert_opt_str(&mut body, "description", req.description);
        self.admin_call(
            "POST",
            &path,
            Some(&Value::Object(body)),
            false,
            "Service account created",
            "Failed to create service account",
            vec![("Parent", req.parent)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: batch-delete service accounts with per-account ETags (POST /serviceAccounts:batchDelete). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_batch_delete_service_accounts(
        &self,
        Parameters(req): Parameters<AdminBatchIamRequest>,
    ) -> String {
        let request_id = request_id_or_new(req.request_id);
        self.admin_call(
            "POST",
            "serviceAccounts:batchDelete",
            Some(&json!({"requestId": request_id, "requests": req.requests})),
            false,
            "Batch service account deletion submitted",
            "Failed to batch delete service accounts",
            vec![("Request ID", request_id)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: issue short-lived attempt credentials for a plugin delegation run (POST /pluginDelegations/{delegation}:issueAttempt). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_issue_plugin_attempt(
        &self,
        Parameters(req): Parameters<AdminIssuePluginAttemptRequest>,
    ) -> String {
        let id = match AdminClient::segment(&req.delegation_id) {
            Ok(id) => id,
            Err(e) => return Self::admin_error("Failed to issue plugin attempt", e),
        };
        let body = json!({
            "tenant": req.tenant,
            "runId": req.run_id,
            "attemptId": req.attempt_id,
            "revision": req.revision,
            "deployment": req.deployment,
            "input": req.input,
            "outputBucket": req.output_bucket,
            "outputPrefix": req.output_prefix,
            "ttl": req.ttl,
        });
        self.admin_call(
            "POST",
            &format!("pluginDelegations/{id}:issueAttempt"),
            Some(&body),
            false,
            "Plugin attempt credentials issued",
            "Failed to issue plugin attempt",
            vec![("Delegation", req.delegation_id)],
        )
        .await
    }
}
