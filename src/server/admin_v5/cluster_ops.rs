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

use super::{append_query_opt, append_query_u32, insert_opt_str, strip_prefix_segment};
use crate::admin_client::AdminClient;
use crate::server::RustfsMcpServer;
use crate::server::requests::{
    AdminArtifactIdRequest, AdminCreateDiagnosticReportRequest, AdminCreateProfileRequest,
    AdminDeleteUploadRequest, AdminGetPoolRequest, AdminGetTopLocksRequest,
    AdminImportServerLicenseRequest, AdminListOperationResultsRequest, AdminListOperationsRequest,
    AdminNodeControlRequest, AdminObservationQueryRequest, AdminOperationIdRequest,
    AdminStopProfileRequest, AdminUploadIdRequest,
};
use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use serde_json::{Map, Value, json};

#[tool_router(router = admin_v5_cluster_ops_router, vis = "pub(super)")]
impl RustfsMcpServer {
    #[tool(
        description = "Admin V5: list long-running Admin V5 operations (GET /operations). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_list_operations(
        &self,
        Parameters(req): Parameters<AdminListOperationsRequest>,
    ) -> String {
        let mut path = "operations".to_owned();
        append_query_opt(&mut path, "target", req.target.as_deref());
        append_query_opt(&mut path, "filter", req.filter.as_deref());
        append_query_u32(&mut path, "pageSize", req.page_size);
        append_query_opt(&mut path, "pageToken", req.page_token.as_deref());
        self.v5_get_answer(
            &path,
            "Operations listed",
            "Failed to list operations",
            vec![],
        )
        .await
    }

    #[tool(
        description = "Admin V5: get the status and receipt of a long-running operation (GET /operations/{operation}). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_get_operation(
        &self,
        Parameters(req): Parameters<AdminOperationIdRequest>,
    ) -> String {
        let id = match strip_prefix_segment(&req.operation_id, "operations/") {
            Ok(id) => id,
            Err(e) => return Self::admin_error("Failed to get operation", e),
        };
        self.v5_get_answer(
            &format!("operations/{id}"),
            "Operation retrieved",
            "Failed to get operation",
            vec![("Operation", req.operation_id)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: list per-item results for a batch or multi-item operation (GET /operations/{operation}/results). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_list_operation_results(
        &self,
        Parameters(req): Parameters<AdminListOperationResultsRequest>,
    ) -> String {
        let id = match strip_prefix_segment(&req.operation_id, "operations/") {
            Ok(id) => id,
            Err(e) => return Self::admin_error("Failed to list operation results", e),
        };
        let mut path = format!("operations/{id}/results");
        append_query_opt(&mut path, "filter", req.filter.as_deref());
        append_query_u32(&mut path, "pageSize", req.page_size);
        append_query_opt(&mut path, "pageToken", req.page_token.as_deref());
        self.v5_get_answer(
            &path,
            "Operation results listed",
            "Failed to list operation results",
            vec![("Operation", req.operation_id)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: cancel an in-flight long-running operation (POST /operations/{operation}:cancel). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_cancel_operation(
        &self,
        Parameters(req): Parameters<AdminOperationIdRequest>,
    ) -> String {
        let id = match strip_prefix_segment(&req.operation_id, "operations/") {
            Ok(id) => id,
            Err(e) => return Self::admin_error("Failed to cancel operation", e),
        };
        self.v5_post_answer(
            &format!("operations/{id}:cancel"),
            &json!({}),
            "Operation cancellation requested",
            "Failed to cancel operation",
            vec![("Operation", req.operation_id)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: freeze a cluster node for maintenance (POST /nodes/{node}:freeze). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_freeze_node(
        &self,
        Parameters(req): Parameters<AdminNodeControlRequest>,
    ) -> String {
        self.node_control_action(
            req,
            "freeze",
            "Node freeze requested",
            "Failed to freeze node",
        )
        .await
    }

    #[tool(
        description = "Admin V5: unfreeze a frozen cluster node (POST /nodes/{node}:unfreeze). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_unfreeze_node(
        &self,
        Parameters(req): Parameters<AdminNodeControlRequest>,
    ) -> String {
        self.node_control_action(
            req,
            "unfreeze",
            "Node unfreeze requested",
            "Failed to unfreeze node",
        )
        .await
    }

    #[tool(
        description = "Admin V5: restart a cluster node (POST /nodes/{node}:restart). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_restart_node(
        &self,
        Parameters(req): Parameters<AdminNodeControlRequest>,
    ) -> String {
        self.node_control_action(
            req,
            "restart",
            "Node restart requested",
            "Failed to restart node",
        )
        .await
    }

    #[tool(
        description = "Admin V5: stop a cluster node (POST /nodes/{node}:stop). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_stop_node(
        &self,
        Parameters(req): Parameters<AdminNodeControlRequest>,
    ) -> String {
        self.node_control_action(req, "stop", "Node stop requested", "Failed to stop node")
            .await
    }

    async fn node_control_action(
        &self,
        req: AdminNodeControlRequest,
        action: &str,
        ok_title: &str,
        err_label: &str,
    ) -> String {
        let node = match strip_prefix_segment(&req.node, "nodes/") {
            Ok(n) => n,
            Err(e) => return Self::admin_error(err_label, e),
        };
        let mut body = Map::new();
        body.insert("etag".into(), Value::String(req.etag));
        body.insert("reason".into(), Value::String(req.reason));
        insert_opt_str(&mut body, "requestId", req.request_id);
        self.v5_post_answer(
            &format!("nodes/{node}:{action}"),
            &Value::Object(body),
            ok_title,
            err_label,
            vec![("Node", req.node)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: inspect server profiling status (GET /profilingStatus). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_get_profiling_status(&self) -> String {
        self.v5_get_answer(
            "profilingStatus",
            "Profiling status retrieved",
            "Failed to get profiling status",
            vec![],
        )
        .await
    }

    #[tool(
        description = "Admin V5: start a profiling session (POST /profiles). Requires --enable-admin",
        annotations(destructive_hint = false, idempotent_hint = false)
    )]
    pub async fn admin_create_profile(
        &self,
        Parameters(req): Parameters<AdminCreateProfileRequest>,
    ) -> String {
        let mut path = "profiles".to_owned();
        append_query_opt(&mut path, "requestId", req.request_id.as_deref());
        let body = json!({"kind": req.kind, "duration": req.duration});
        self.v5_post_answer(
            &path,
            &body,
            "Profile session started",
            "Failed to create profile",
            vec![("Kind", req.kind), ("Duration", req.duration)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: stop an active profiling session (POST /profiles/{profile}:stop). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_stop_profile(
        &self,
        Parameters(req): Parameters<AdminStopProfileRequest>,
    ) -> String {
        let id = match strip_prefix_segment(&req.profile_id, "profiles/") {
            Ok(id) => id,
            Err(e) => return Self::admin_error("Failed to stop profile", e),
        };
        let mut body = Map::new();
        body.insert("etag".into(), Value::String(req.etag));
        insert_opt_str(&mut body, "requestId", req.request_id);
        self.v5_post_answer(
            &format!("profiles/{id}:stop"),
            &Value::Object(body),
            "Profile stop requested",
            "Failed to stop profile",
            vec![("Profile", req.profile_id)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: inspect the installed server license status (GET /serverLicense). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_get_server_license(&self) -> String {
        self.v5_get_answer(
            "serverLicense",
            "Server license retrieved",
            "Failed to get server license",
            vec![],
        )
        .await
    }

    #[tool(
        description = "Admin V5: import a signed server license (POST /serverLicense:import). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_import_server_license(
        &self,
        Parameters(req): Parameters<AdminImportServerLicenseRequest>,
    ) -> String {
        self.v5_post_answer(
            "serverLicense:import",
            &json!({"license": req.license}),
            "Server license imported",
            "Failed to import server license",
            vec![],
        )
        .await
    }

    #[tool(
        description = "Admin V5: create a diagnostic report operation (POST /diagnosticReports). Requires --enable-admin",
        annotations(destructive_hint = false, idempotent_hint = false)
    )]
    pub async fn admin_create_diagnostic_report(
        &self,
        Parameters(req): Parameters<AdminCreateDiagnosticReportRequest>,
    ) -> String {
        let mut path = "diagnosticReports".to_owned();
        append_query_opt(&mut path, "requestId", req.request_id.as_deref());
        let mut body = Map::new();
        body.insert("sections".into(), json!(req.sections));
        insert_opt_str(&mut body, "duration", req.duration);
        self.v5_post_answer(
            &path,
            &Value::Object(body),
            "Diagnostic report requested",
            "Failed to create diagnostic report",
            vec![],
        )
        .await
    }

    #[tool(
        description = "Admin V5: query structured server log entries (GET /logEntries). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_list_log_entries(
        &self,
        Parameters(req): Parameters<AdminObservationQueryRequest>,
    ) -> String {
        let mut path = "logEntries".to_owned();
        append_query_opt(&mut path, "startTime", req.start_time.as_deref());
        append_query_opt(&mut path, "endTime", req.end_time.as_deref());
        append_query_opt(&mut path, "filter", req.filter.as_deref());
        append_query_u32(&mut path, "pageSize", req.page_size);
        append_query_opt(&mut path, "pageToken", req.page_token.as_deref());
        self.v5_get_answer(
            &path,
            "Log entries retrieved",
            "Failed to list log entries",
            vec![],
        )
        .await
    }

    #[tool(
        description = "Admin V5: query structured metric samples (GET /metricSamples). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_list_metric_samples(
        &self,
        Parameters(req): Parameters<AdminObservationQueryRequest>,
    ) -> String {
        let mut path = "metricSamples".to_owned();
        append_query_opt(&mut path, "startTime", req.start_time.as_deref());
        append_query_opt(&mut path, "endTime", req.end_time.as_deref());
        append_query_opt(&mut path, "filter", req.filter.as_deref());
        append_query_u32(&mut path, "pageSize", req.page_size);
        append_query_opt(&mut path, "pageToken", req.page_token.as_deref());
        self.v5_get_answer(
            &path,
            "Metric samples retrieved",
            "Failed to list metric samples",
            vec![],
        )
        .await
    }

    #[tool(
        description = "Admin V5: inspect top held locks via the dedicated V5 endpoint (GET /topLocks). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_get_top_locks(
        &self,
        Parameters(req): Parameters<AdminGetTopLocksRequest>,
    ) -> String {
        let mut path = "topLocks".to_owned();
        append_query_u32(&mut path, "count", req.count);
        self.v5_get_answer(
            &path,
            "Top locks retrieved",
            "Failed to get top locks",
            vec![],
        )
        .await
    }

    #[tool(
        description = "Admin V5: inspect a single storage pool by its stable pool ID (GET /pools/{pool}). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_get_pool(&self, Parameters(req): Parameters<AdminGetPoolRequest>) -> String {
        let id = match strip_prefix_segment(&req.pool_id, "pools/") {
            Ok(id) => id,
            Err(e) => return Self::admin_error("Failed to get pool", e),
        };
        self.v5_get_answer(
            &format!("pools/{id}"),
            "Pool retrieved",
            "Failed to get pool",
            vec![("Pool", req.pool_id)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: inspect a staged admin upload reservation (GET /uploads/{upload}). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_get_upload(
        &self,
        Parameters(req): Parameters<AdminUploadIdRequest>,
    ) -> String {
        let id = match strip_prefix_segment(&req.upload_id, "uploads/") {
            Ok(id) => id,
            Err(e) => return Self::admin_error("Failed to get upload", e),
        };
        self.v5_get_answer(
            &format!("uploads/{id}"),
            "Upload metadata retrieved",
            "Failed to get upload",
            vec![("Upload", req.upload_id)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: delete a staged admin upload reservation (DELETE /uploads/{upload}). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_delete_upload(
        &self,
        Parameters(req): Parameters<AdminDeleteUploadRequest>,
    ) -> String {
        let id = match strip_prefix_segment(&req.upload_id, "uploads/") {
            Ok(id) => id,
            Err(e) => return Self::admin_error("Failed to delete upload", e),
        };
        let mut path = AdminClient::v5_query(&format!("uploads/{id}"), "etag", &req.etag);
        append_query_opt(&mut path, "requestId", req.request_id.as_deref());
        self.v5_delete_answer(
            &path,
            "Upload deleted",
            "Failed to delete upload",
            vec![("Upload", req.upload_id)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: inspect metadata for a generated admin artifact (GET /artifacts/{artifact}). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_get_artifact(
        &self,
        Parameters(req): Parameters<AdminArtifactIdRequest>,
    ) -> String {
        let id = match strip_prefix_segment(&req.artifact_id, "artifacts/") {
            Ok(id) => id,
            Err(e) => return Self::admin_error("Failed to get artifact", e),
        };
        self.v5_get_answer(
            &format!("artifacts/{id}"),
            "Artifact metadata retrieved",
            "Failed to get artifact",
            vec![("Artifact", req.artifact_id)],
        )
        .await
    }
}
