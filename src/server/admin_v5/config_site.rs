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

use super::{append_query_opt, insert_opt_str, insert_opt_val, strip_prefix_segment};
use crate::admin_client::AdminClient;
use crate::server::RustfsMcpServer;
use crate::server::requests::{
    AdminCancelTierMutationRequest, AdminGetConfigSectionRequest, AdminGetSiteAdminEndpointRequest,
    AdminGetSiteRepairStatusV5Request, AdminGetTierMutationRequest, AdminKmsUpdateConfigRequest,
    AdminRegisterSiteAdminEndpointRequest, AdminResetConfigSectionRequest,
    AdminTestSiteNetworkRequest, AdminUpdateConfigSectionRequest, AdminUpdateConfigurationRequest,
};
use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use serde_json::{Map, Value, json};

#[tool_router(router = admin_v5_config_site_router, vis = "pub(super)")]
impl RustfsMcpServer {
    #[tool(
        description = "Admin V5: inspect a single structured configuration section (GET /configSections/{section}). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_get_config_section(
        &self,
        Parameters(req): Parameters<AdminGetConfigSectionRequest>,
    ) -> String {
        let id = match strip_prefix_segment(&req.section, "configSections/") {
            Ok(id) => id,
            Err(e) => return Self::admin_error("Failed to get config section", e),
        };
        self.v5_get_answer(
            &format!("configSections/{id}"),
            "Configuration section retrieved",
            "Failed to get config section",
            vec![("Section", req.section)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: conditionally update a structured configuration section (PATCH /configSections/{section}). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_update_config_section(
        &self,
        Parameters(req): Parameters<AdminUpdateConfigSectionRequest>,
    ) -> String {
        let raw_id = req
            .section
            .strip_prefix("configSections/")
            .unwrap_or(&req.section);
        let id = match AdminClient::v5_segment(raw_id) {
            Ok(id) => id,
            Err(e) => return Self::admin_error("Failed to update config section", e),
        };
        let mut path = AdminClient::v5_query(
            &format!("configSections/{id}"),
            "updateMask",
            &req.update_mask,
        );
        append_query_opt(&mut path, "requestId", req.request_id.as_deref());
        let mut body = Map::new();
        body.insert(
            "name".into(),
            Value::String(format!("configSections/{raw_id}")),
        );
        body.insert("etag".into(), Value::String(req.etag));
        insert_opt_val(&mut body, "values", req.values);
        insert_opt_val(&mut body, "secrets", req.secrets);
        self.v5_patch_answer(
            &path,
            &Value::Object(body),
            "Configuration section updated",
            "Failed to update config section",
            vec![("Section", req.section)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: reset specific keys in a configuration section to defaults (POST /configSections/{section}:reset). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_reset_config_section(
        &self,
        Parameters(req): Parameters<AdminResetConfigSectionRequest>,
    ) -> String {
        let id = match strip_prefix_segment(&req.section, "configSections/") {
            Ok(id) => id,
            Err(e) => return Self::admin_error("Failed to reset config section", e),
        };
        let mut body = Map::new();
        body.insert("etag".into(), Value::String(req.etag));
        body.insert("keys".into(), json!(req.keys));
        insert_opt_str(&mut body, "requestId", req.request_id);
        self.v5_post_answer(
            &format!("configSections/{id}:reset"),
            &Value::Object(body),
            "Configuration section keys reset",
            "Failed to reset config section",
            vec![("Section", req.section)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: conditionally update multiple configuration sections atomically (PATCH /configuration). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_update_configuration(
        &self,
        Parameters(req): Parameters<AdminUpdateConfigurationRequest>,
    ) -> String {
        let mut path = AdminClient::v5_query("configuration", "updateMask", &req.update_mask);
        append_query_opt(&mut path, "requestId", req.request_id.as_deref());
        let body = json!({
            "name": "configuration",
            "etag": req.etag,
            "sections": req.sections,
        });
        self.v5_patch_answer(
            &path,
            &body,
            "Configuration updated",
            "Failed to update configuration",
            vec![],
        )
        .await
    }

    #[tool(
        description = "Admin V5: update the KMS default key conditionally (PATCH /kms/config). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_kms_update_config(
        &self,
        Parameters(req): Parameters<AdminKmsUpdateConfigRequest>,
    ) -> String {
        let mask = req.update_mask.as_deref().unwrap_or("defaultKey");
        let mut path = AdminClient::v5_query("kms/config", "updateMask", mask);
        append_query_opt(&mut path, "requestId", req.request_id.as_deref());
        let body = json!({
            "name": "kms/config",
            "etag": req.etag,
            "defaultKey": req.default_key,
        });
        self.v5_patch_answer(
            &path,
            &body,
            "KMS configuration updated",
            "Failed to update KMS config",
            vec![("Default Key", req.default_key)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: inspect a tier mutation record (GET /tiers/{tier}/mutations/{mutation}). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_get_tier_mutation(
        &self,
        Parameters(req): Parameters<AdminGetTierMutationRequest>,
    ) -> String {
        let tier = match AdminClient::v5_segment(&req.tier) {
            Ok(t) => t,
            Err(e) => return Self::admin_error("Failed to get tier mutation", e),
        };
        let mutation = match AdminClient::v5_segment(&req.mutation_id) {
            Ok(m) => m,
            Err(e) => return Self::admin_error("Failed to get tier mutation", e),
        };
        self.v5_get_answer(
            &format!("tiers/{tier}/mutations/{mutation}"),
            "Tier mutation retrieved",
            "Failed to get tier mutation",
            vec![("Tier", req.tier), ("Mutation", req.mutation_id)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: cancel an in-flight tier mutation (POST /tiers/{tier}/mutations/{mutation}:cancel). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_cancel_tier_mutation(
        &self,
        Parameters(req): Parameters<AdminCancelTierMutationRequest>,
    ) -> String {
        let tier = match AdminClient::v5_segment(&req.tier) {
            Ok(t) => t,
            Err(e) => return Self::admin_error("Failed to cancel tier mutation", e),
        };
        let mutation = match AdminClient::v5_segment(&req.mutation_id) {
            Ok(m) => m,
            Err(e) => return Self::admin_error("Failed to cancel tier mutation", e),
        };
        let mut body = Map::new();
        body.insert("etag".into(), Value::String(req.etag));
        insert_opt_str(&mut body, "requestId", req.request_id);
        self.v5_post_answer(
            &format!("tiers/{tier}/mutations/{mutation}:cancel"),
            &Value::Object(body),
            "Tier mutation cancellation requested",
            "Failed to cancel tier mutation",
            vec![("Tier", req.tier), ("Mutation", req.mutation_id)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: inspect the registered admin endpoint for a site-replication peer (GET /siteReplication/adminEndpoint). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_get_site_admin_endpoint(
        &self,
        Parameters(req): Parameters<AdminGetSiteAdminEndpointRequest>,
    ) -> String {
        let path = AdminClient::v5_query(
            "siteReplication/adminEndpoint",
            "deploymentId",
            &req.deployment_id,
        );
        self.v5_get_answer(
            &path,
            "Site admin endpoint retrieved",
            "Failed to get site admin endpoint",
            vec![("Deployment ID", req.deployment_id)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: register or update the admin listener endpoint for a site-replication peer (PUT /siteReplication/adminEndpoint). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_register_site_admin_endpoint(
        &self,
        Parameters(req): Parameters<AdminRegisterSiteAdminEndpointRequest>,
    ) -> String {
        let mut body = Map::new();
        body.insert("dataEndpoint".into(), Value::String(req.data_endpoint));
        body.insert("adminEndpoint".into(), Value::String(req.admin_endpoint));
        insert_opt_str(&mut body, "dataCaCertPem", req.data_ca_cert_pem);
        insert_opt_str(&mut body, "adminCaCertPem", req.admin_ca_cert_pem);
        body.insert("accessKey".into(), Value::String(req.access_key));
        body.insert("secretKey".into(), Value::String(req.secret_key));
        body.insert(
            "expectedDeploymentId".into(),
            Value::String(req.expected_deployment_id.clone()),
        );
        body.insert("expectedRevision".into(), json!(req.expected_revision));
        self.v5_put_answer(
            "siteReplication/adminEndpoint",
            &Value::Object(body),
            "Site admin endpoint registered",
            "Failed to register site admin endpoint",
            vec![("Deployment ID", req.expected_deployment_id)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: inspect site-replication repair status via the dedicated V5 resource (GET /siteReplication/repairStatus). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_get_site_replication_repair_status(
        &self,
        Parameters(req): Parameters<AdminGetSiteRepairStatusV5Request>,
    ) -> String {
        let mut path = "siteReplication/repairStatus".to_owned();
        append_query_opt(&mut path, "site", req.site.as_deref());
        self.v5_get_answer(
            &path,
            "Site replication repair status retrieved",
            "Failed to get site replication repair status",
            vec![],
        )
        .await
    }

    #[tool(
        description = "Admin V5: run a network connectivity and throughput test across replication sites (POST /siteReplication:testNetwork). Requires --enable-admin",
        annotations(destructive_hint = false, idempotent_hint = false)
    )]
    pub async fn admin_test_site_network(
        &self,
        Parameters(req): Parameters<AdminTestSiteNetworkRequest>,
    ) -> String {
        let mut body = Map::new();
        body.insert("sites".into(), json!(req.sites));
        body.insert("duration".into(), Value::String(req.duration.clone()));
        insert_opt_str(&mut body, "requestId", req.request_id);
        self.v5_post_answer(
            "siteReplication:testNetwork",
            &Value::Object(body),
            "Site network test started",
            "Failed to test site network",
            vec![("Duration", req.duration)],
        )
        .await
    }
}
