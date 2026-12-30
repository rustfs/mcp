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
    AdminAcceptHealUnverifiedRiskRequest, AdminCancelHealJobRequest,
    AdminDiscardDeleteResidueRequest, AdminGetDeleteResidueRequest, AdminGetHealJobRequest,
    AdminGetHealSummaryRequest, AdminHealResponsibilityActionRequest,
    AdminInspectDeleteResidueRequest, AdminListDeleteResiduesRequest,
    AdminListNodeHealResponsibilitiesRequest, AdminUpdateScannerConfigRequest,
};
use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use serde_json::{Map, Value, json};

#[tool_router(router = admin_heal_scanner_router, vis = "pub(super)")]
impl RustfsMcpServer {
    #[tool(
        description = "Admin V5: inspect cluster heal summary and pending/unreachable counts (GET /healSummary). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_get_heal_summary(
        &self,
        Parameters(req): Parameters<AdminGetHealSummaryRequest>,
    ) -> String {
        let mut path = "healSummary".to_owned();
        append_query_opt(&mut path, "view", req.view.as_deref());
        self.admin_call(
            "GET",
            &path,
            None,
            false,
            "Heal summary retrieved",
            "Failed to get heal summary",
            vec![],
        )
        .await
    }

    #[tool(
        description = "Admin V5: inspect a heal job and paginate its findings (GET /healJobs/{job}). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_get_heal_job(
        &self,
        Parameters(req): Parameters<AdminGetHealJobRequest>,
    ) -> String {
        let id = match strip_prefix_segment(&req.job_id, "healJobs/") {
            Ok(id) => id,
            Err(e) => return Self::admin_error("Failed to get heal job", e),
        };
        let mut path = format!("healJobs/{id}");
        append_query_u32(&mut path, "pageSize", req.page_size);
        append_query_opt(&mut path, "pageToken", req.page_token.as_deref());
        self.admin_call(
            "GET",
            &path,
            None,
            false,
            "Heal job retrieved",
            "Failed to get heal job",
            vec![("Job", req.job_id)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: cancel a running heal job (POST /healJobs/{job}:cancel). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_cancel_heal_job(
        &self,
        Parameters(req): Parameters<AdminCancelHealJobRequest>,
    ) -> String {
        let id = match strip_prefix_segment(&req.job_id, "healJobs/") {
            Ok(id) => id,
            Err(e) => return Self::admin_error("Failed to cancel heal job", e),
        };
        let mut body = Map::new();
        body.insert("etag".into(), Value::String(req.etag));
        insert_opt_str(&mut body, "requestId", req.request_id);
        self.admin_call(
            "POST",
            &format!("healJobs/{id}:cancel"),
            Some(&Value::Object(body)),
            false,
            "Heal job cancellation requested",
            "Failed to cancel heal job",
            vec![("Job", req.job_id)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: list heal responsibilities owned by a specific node (GET /nodes/{node}/healResponsibilities). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_list_node_heal_responsibilities(
        &self,
        Parameters(req): Parameters<AdminListNodeHealResponsibilitiesRequest>,
    ) -> String {
        let node = match strip_prefix_segment(&req.node, "nodes/") {
            Ok(n) => n,
            Err(e) => return Self::admin_error("Failed to list node heal responsibilities", e),
        };
        let mut path = format!("nodes/{node}/healResponsibilities");
        append_query_opt(&mut path, "filter", req.filter.as_deref());
        append_query_u32(&mut path, "pageSize", req.page_size);
        append_query_opt(&mut path, "pageToken", req.page_token.as_deref());
        self.admin_call(
            "GET",
            &path,
            None,
            false,
            "Node heal responsibilities listed",
            "Failed to list node heal responsibilities",
            vec![("Node", req.node)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: refresh a top-level heal responsibility (POST /healResponsibilities/{responsibility}:refresh). Requires --enable-admin",
        annotations(destructive_hint = false, idempotent_hint = false)
    )]
    pub async fn admin_refresh_heal_responsibility(
        &self,
        Parameters(req): Parameters<AdminHealResponsibilityActionRequest>,
    ) -> String {
        self.heal_responsibility_action(
            req,
            "refresh",
            "Heal responsibility refreshed",
            "Failed to refresh heal responsibility",
        )
        .await
    }

    #[tool(
        description = "Admin V5: recheck a top-level heal responsibility (POST /healResponsibilities/{responsibility}:recheck). Requires --enable-admin",
        annotations(destructive_hint = false, idempotent_hint = false)
    )]
    pub async fn admin_recheck_heal_responsibility(
        &self,
        Parameters(req): Parameters<AdminHealResponsibilityActionRequest>,
    ) -> String {
        self.heal_responsibility_action(
            req,
            "recheck",
            "Heal responsibility rechecked",
            "Failed to recheck heal responsibility",
        )
        .await
    }

    async fn heal_responsibility_action(
        &self,
        req: AdminHealResponsibilityActionRequest,
        action: &str,
        ok_title: &str,
        err_label: &str,
    ) -> String {
        let id = match strip_prefix_segment(&req.responsibility_id, "healResponsibilities/") {
            Ok(id) => id,
            Err(e) => return Self::admin_error(err_label, e),
        };
        let mut body = Map::new();
        body.insert(
            "expectedRevision".into(),
            Value::String(req.expected_revision),
        );
        body.insert(
            "expectedBucketIncarnationId".into(),
            Value::String(req.expected_bucket_incarnation_id),
        );
        insert_opt_str(&mut body, "requestId", req.request_id);
        self.admin_call(
            "POST",
            &format!("healResponsibilities/{id}:{action}"),
            Some(&Value::Object(body)),
            false,
            ok_title,
            err_label,
            vec![("Responsibility", req.responsibility_id)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: accept unverified data risk on a top-level heal responsibility (POST /healResponsibilities/{responsibility}:acceptUnverifiedRisk). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_accept_heal_unverified_risk(
        &self,
        Parameters(req): Parameters<AdminAcceptHealUnverifiedRiskRequest>,
    ) -> String {
        let id = match strip_prefix_segment(&req.responsibility_id, "healResponsibilities/") {
            Ok(id) => id,
            Err(e) => return Self::admin_error("Failed to accept heal unverified risk", e),
        };
        let mut body = Map::new();
        body.insert(
            "expectedRevision".into(),
            Value::String(req.expected_revision),
        );
        body.insert(
            "expectedBucketIncarnationId".into(),
            Value::String(req.expected_bucket_incarnation_id),
        );
        body.insert(
            "acknowledgeUnverifiedDataRisk".into(),
            Value::Bool(req.acknowledge_unverified_data_risk),
        );
        if let Some(v) = req.acknowledge_unknown_source_incarnation {
            body.insert("acknowledgeUnknownSourceIncarnation".into(), Value::Bool(v));
        }
        if let Some(v) = req.acknowledge_bucket_incarnation_mismatch {
            body.insert(
                "acknowledgeBucketIncarnationMismatch".into(),
                Value::Bool(v),
            );
        }
        body.insert("reason".into(), Value::String(req.reason));
        body.insert("reference".into(), Value::String(req.reference));
        insert_opt_str(&mut body, "requestId", req.request_id);
        self.admin_call(
            "POST",
            &format!("healResponsibilities/{id}:acceptUnverifiedRisk"),
            Some(&Value::Object(body)),
            false,
            "Heal unverified risk accepted",
            "Failed to accept heal unverified risk",
            vec![("Responsibility", req.responsibility_id)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: inspect delete residue for a specific object on a pool/set (GET /deleteResidueInspection). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_inspect_delete_residue(
        &self,
        Parameters(req): Parameters<AdminInspectDeleteResidueRequest>,
    ) -> String {
        let mut path = "deleteResidueInspection".to_owned();
        AdminClient::push_query(&mut path, "bucket", &req.bucket_name);
        AdminClient::push_query(&mut path, "object", &req.object);
        AdminClient::push_query(&mut path, "pool", &req.pool.to_string());
        AdminClient::push_query(&mut path, "set", &req.set.to_string());
        self.admin_call(
            "GET",
            &path,
            None,
            false,
            "Delete residue inspected",
            "Failed to inspect delete residue",
            vec![("Bucket", req.bucket_name), ("Object", req.object)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: list delete residue inventory records (GET /deleteResidues). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_list_delete_residues(
        &self,
        Parameters(req): Parameters<AdminListDeleteResiduesRequest>,
    ) -> String {
        let mut path = "deleteResidues".to_owned();
        append_query_opt(&mut path, "bucket", req.bucket_name.as_deref());
        append_query_opt(&mut path, "filter", req.filter.as_deref());
        append_query_opt(&mut path, "view", req.view.as_deref());
        append_query_u32(&mut path, "pageSize", req.page_size);
        append_query_opt(&mut path, "pageToken", req.page_token.as_deref());
        append_query_opt(&mut path, "cursor", req.cursor.as_deref());
        append_query_u32(&mut path, "limit", req.limit);
        self.admin_call(
            "GET",
            &path,
            None,
            false,
            "Delete residues listed",
            "Failed to list delete residues",
            vec![],
        )
        .await
    }

    #[tool(
        description = "Admin V5: inspect a single delete residue record (GET /deleteResidues/{residue}). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_get_delete_residue(
        &self,
        Parameters(req): Parameters<AdminGetDeleteResidueRequest>,
    ) -> String {
        let id = match strip_prefix_segment(&req.residue_id, "deleteResidues/") {
            Ok(id) => id,
            Err(e) => return Self::admin_error("Failed to get delete residue", e),
        };
        self.admin_call(
            "GET",
            &format!("deleteResidues/{id}"),
            None,
            false,
            "Delete residue retrieved",
            "Failed to get delete residue",
            vec![("Residue", req.residue_id)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: discard an eligible delete residue record using its reviewed fingerprint (POST /deleteResidues/{residue}:discard). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_discard_delete_residue(
        &self,
        Parameters(req): Parameters<AdminDiscardDeleteResidueRequest>,
    ) -> String {
        let id = match strip_prefix_segment(&req.residue_id, "deleteResidues/") {
            Ok(id) => id,
            Err(e) => return Self::admin_error("Failed to discard delete residue", e),
        };
        let mut path = format!("deleteResidues/{id}:discard");
        append_query_opt(&mut path, "view", req.view.as_deref());
        let mut body = Map::new();
        body.insert(
            "expectedFingerprint".into(),
            Value::String(req.expected_fingerprint),
        );
        insert_opt_str(&mut body, "requestId", req.request_id);
        self.admin_call(
            "POST",
            &path,
            Some(&Value::Object(body)),
            false,
            "Delete residue discarded",
            "Failed to discard delete residue",
            vec![("Residue", req.residue_id)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: inspect effective scanner configuration and update permissions (GET /scanner/config). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_get_scanner_config(&self) -> String {
        self.admin_call(
            "GET",
            "scanner/config",
            None,
            false,
            "Scanner configuration retrieved",
            "Failed to get scanner config",
            vec![],
        )
        .await
    }

    #[tool(
        description = "Admin V5: update live scanner configuration (PUT /scanner/config). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_update_scanner_config(
        &self,
        Parameters(req): Parameters<AdminUpdateScannerConfigRequest>,
    ) -> String {
        let mut body = Map::new();
        insert_opt_str(&mut body, "speed", req.speed);
        if let Some(v) = req.max_concurrent_set_scans {
            body.insert("max_concurrent_set_scans".into(), json!(v));
        }
        if let Some(v) = req.max_concurrent_disk_scans {
            body.insert("max_concurrent_disk_scans".into(), json!(v));
        }
        if let Some(v) = req.walkers_per_disk {
            body.insert("walkers_per_disk".into(), json!(v));
        }
        insert_opt_str(&mut body, "disk_io_budget_iops", req.disk_io_budget_iops);
        insert_opt_str(
            &mut body,
            "disk_io_budget_bytes_per_sec",
            req.disk_io_budget_bytes_per_sec,
        );
        self.admin_call(
            "PUT",
            "scanner/config",
            Some(&Value::Object(body)),
            false,
            "Scanner configuration updated",
            "Failed to update scanner config",
            vec![],
        )
        .await
    }

    #[tool(
        description = "Admin V5: inspect live scanner progress, ETA, and checkpoint across nodes (GET /scanner/progress). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_get_scanner_progress(&self) -> String {
        self.admin_call(
            "GET",
            "scanner/progress",
            None,
            false,
            "Scanner progress retrieved",
            "Failed to get scanner progress",
            vec![],
        )
        .await
    }
}
