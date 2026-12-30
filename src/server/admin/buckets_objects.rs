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

use super::{
    append_query_bool, append_query_opt, append_query_u32, insert_opt_str, insert_opt_val,
    request_id_or_new, strip_prefix_segment,
};
use crate::admin_client::AdminClient;
use crate::server::RustfsMcpServer;
use crate::server::requests::{
    AdminBucketNameRequest, AdminCheckVectorKeysRequest, AdminClearBucketSettingRequest,
    AdminCreateIntegrityJobRequest, AdminCreateObjectDeletionRequest,
    AdminCreateObjectTransferRequest, AdminDeleteBucketRequest, AdminGetBucketSettingsRequest,
    AdminGetKvOverviewRequest, AdminGetLegacyReplicaMetadataRequest,
    AdminInspectObjectMetadataRequest, AdminListObjectEntriesRequest, AdminModifyObjectTagsRequest,
    AdminProvisionBucketRequest, AdminQueryVectorsByKeyRequest,
    AdminRemoveBucketLifecycleRuleRequest, AdminRemoveBucketNotificationRuleRequest,
    AdminRemoveBucketReplicationRuleRequest, AdminRepairLegacyReplicaMetadataRequest,
    AdminRepairReplicaMetadataRequest, AdminRepairReplicaTagsRequest,
    AdminResumeBucketProvisioningRequest, AdminSaveBucketLifecycleRuleRequest,
    AdminSaveBucketNotificationRuleRequest, AdminSaveBucketReplicationRuleRequest,
    AdminSearchObjectVersionsRequest, AdminUpdateBucketSettingsRequest,
    AdminVerifyKvEntryReadRequest,
};
use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use serde_json::{Map, Value, json};

#[tool_router(router = admin_buckets_objects_router, vis = "pub(super)")]
impl RustfsMcpServer {
    #[tool(
        description = "Admin V5: provision a bucket with versioning, Object Lock, optional retention and initial quota atomically (POST /buckets:provision). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_provision_bucket(
        &self,
        Parameters(req): Parameters<AdminProvisionBucketRequest>,
    ) -> String {
        let request_id = request_id_or_new(req.request_id);
        let mut body = Map::new();
        body.insert("bucket".into(), Value::String(req.bucket_name.clone()));
        body.insert("versioning".into(), Value::Bool(req.versioning));
        body.insert("objectLock".into(), Value::Bool(req.object_lock));
        insert_opt_val(&mut body, "retention", req.retention);
        insert_opt_val(&mut body, "quota", req.quota);
        body.insert("requestId".into(), Value::String(request_id));
        self.admin_call(
            "POST",
            "buckets:provision",
            Some(&Value::Object(body)),
            false,
            "Bucket provisioning submitted",
            "Failed to provision bucket",
            vec![("Bucket", req.bucket_name)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: resume an interrupted bucket provisioning setup (POST /bucketSetups/{setup}:resume). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_resume_bucket_provisioning(
        &self,
        Parameters(req): Parameters<AdminResumeBucketProvisioningRequest>,
    ) -> String {
        let id = match strip_prefix_segment(&req.setup_id, "bucketSetups/") {
            Ok(id) => id,
            Err(e) => return Self::admin_error("Failed to resume bucket provisioning", e),
        };
        let request_id = request_id_or_new(req.request_id);
        self.admin_call(
            "POST",
            &format!("bucketSetups/{id}:resume"),
            Some(&json!({"etag": req.etag, "requestId": request_id})),
            false,
            "Bucket provisioning resume submitted",
            "Failed to resume bucket provisioning",
            vec![("Setup", req.setup_id)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: conditionally delete a bucket using its ETag (DELETE /buckets/{bucket}). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_delete_bucket(
        &self,
        Parameters(req): Parameters<AdminDeleteBucketRequest>,
    ) -> String {
        let bucket = match AdminClient::segment(&req.bucket_name) {
            Ok(b) => b,
            Err(e) => return Self::admin_error("Failed to delete bucket", e),
        };
        let mut path = AdminClient::query(&format!("buckets/{bucket}"), "etag", &req.etag);
        append_query_opt(&mut path, "requestId", req.request_id.as_deref());
        self.admin_call(
            "DELETE",
            &path,
            None,
            true,
            "Bucket deleted",
            "Failed to delete bucket",
            vec![("Bucket", req.bucket_name)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: inspect unified bucket settings (policy, encryption, CORS, tags, Object Lock, versioning, quota) (GET /buckets/{bucket}/settings). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_get_bucket_settings(
        &self,
        Parameters(req): Parameters<AdminGetBucketSettingsRequest>,
    ) -> String {
        let bucket = match AdminClient::segment(&req.bucket_name) {
            Ok(b) => b,
            Err(e) => return Self::admin_error("Failed to get bucket settings", e),
        };
        let mut path = format!("buckets/{bucket}/settings");
        append_query_opt(&mut path, "view", req.view.as_deref());
        append_query_opt(&mut path, "sections", req.sections.as_deref());
        self.admin_call(
            "GET",
            &path,
            None,
            false,
            "Bucket settings retrieved",
            "Failed to get bucket settings",
            vec![("Bucket", req.bucket_name)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: conditionally update a bucket setting section (PATCH /buckets/{bucket}/settings). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_update_bucket_settings(
        &self,
        Parameters(req): Parameters<AdminUpdateBucketSettingsRequest>,
    ) -> String {
        let bucket = match AdminClient::segment(&req.bucket_name) {
            Ok(b) => b,
            Err(e) => return Self::admin_error("Failed to update bucket settings", e),
        };
        let mut path = AdminClient::query(
            &format!("buckets/{bucket}/settings"),
            "updateMask",
            &req.update_mask,
        );
        append_query_opt(&mut path, "requestId", req.request_id.as_deref());
        self.admin_call(
            "PATCH",
            &path,
            Some(&req.body),
            false,
            "Bucket settings updated",
            "Failed to update bucket settings",
            vec![("Bucket", req.bucket_name)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: conditionally clear a bucket setting section (POST /buckets/{bucket}/settings:clear). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_clear_bucket_setting(
        &self,
        Parameters(req): Parameters<AdminClearBucketSettingRequest>,
    ) -> String {
        let bucket = match AdminClient::segment(&req.bucket_name) {
            Ok(b) => b,
            Err(e) => return Self::admin_error("Failed to clear bucket setting", e),
        };
        self.admin_call(
            "POST",
            &format!("buckets/{bucket}/settings:clear"),
            Some(&req.body),
            false,
            "Bucket setting cleared",
            "Failed to clear bucket setting",
            vec![("Bucket", req.bucket_name)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: inspect unified bucket lifecycle (standard + hourly rules and tier choices) (GET /buckets/{bucket}/lifecycle). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_get_bucket_lifecycle(
        &self,
        Parameters(req): Parameters<AdminBucketNameRequest>,
    ) -> String {
        let bucket = match AdminClient::segment(&req.bucket_name) {
            Ok(b) => b,
            Err(e) => return Self::admin_error("Failed to get bucket lifecycle", e),
        };
        self.admin_call(
            "GET",
            &format!("buckets/{bucket}/lifecycle"),
            None,
            false,
            "Bucket lifecycle retrieved",
            "Failed to get bucket lifecycle",
            vec![("Bucket", req.bucket_name)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: create or update a standard or hourly lifecycle rule (POST /buckets/{bucket}/lifecycle:saveRule). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_save_bucket_lifecycle_rule(
        &self,
        Parameters(req): Parameters<AdminSaveBucketLifecycleRuleRequest>,
    ) -> String {
        let bucket = match AdminClient::segment(&req.bucket_name) {
            Ok(b) => b,
            Err(e) => return Self::admin_error("Failed to save lifecycle rule", e),
        };
        let mut body = Map::new();
        body.insert("kind".into(), Value::String(req.kind));
        body.insert("intent".into(), Value::String(req.intent));
        insert_opt_str(&mut body, "ruleId", req.rule_id);
        body.insert("etag".into(), Value::String(req.etag));
        body.insert("rule".into(), req.rule);
        insert_opt_str(&mut body, "requestId", req.request_id);
        self.admin_call(
            "POST",
            &format!("buckets/{bucket}/lifecycle:saveRule"),
            Some(&Value::Object(body)),
            false,
            "Bucket lifecycle rule saved",
            "Failed to save lifecycle rule",
            vec![("Bucket", req.bucket_name)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: remove a standard or hourly lifecycle rule (POST /buckets/{bucket}/lifecycle:removeRule). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_remove_bucket_lifecycle_rule(
        &self,
        Parameters(req): Parameters<AdminRemoveBucketLifecycleRuleRequest>,
    ) -> String {
        let bucket = match AdminClient::segment(&req.bucket_name) {
            Ok(b) => b,
            Err(e) => return Self::admin_error("Failed to remove lifecycle rule", e),
        };
        let mut body = Map::new();
        body.insert("kind".into(), Value::String(req.kind));
        body.insert("ruleId".into(), Value::String(req.rule_id.clone()));
        body.insert("etag".into(), Value::String(req.etag));
        insert_opt_str(&mut body, "requestId", req.request_id);
        self.admin_call(
            "POST",
            &format!("buckets/{bucket}/lifecycle:removeRule"),
            Some(&Value::Object(body)),
            false,
            "Bucket lifecycle rule removed",
            "Failed to remove lifecycle rule",
            vec![("Bucket", req.bucket_name), ("Rule ID", req.rule_id)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: inspect bucket notification subscriptions and available targets (GET /buckets/{bucket}/notifications). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_get_bucket_notifications(
        &self,
        Parameters(req): Parameters<AdminBucketNameRequest>,
    ) -> String {
        let bucket = match AdminClient::segment(&req.bucket_name) {
            Ok(b) => b,
            Err(e) => return Self::admin_error("Failed to get bucket notifications", e),
        };
        self.admin_call(
            "GET",
            &format!("buckets/{bucket}/notifications"),
            None,
            false,
            "Bucket notifications retrieved",
            "Failed to get bucket notifications",
            vec![("Bucket", req.bucket_name)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: create or update a bucket notification rule (POST /buckets/{bucket}/notifications:saveRule). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_save_bucket_notification_rule(
        &self,
        Parameters(req): Parameters<AdminSaveBucketNotificationRuleRequest>,
    ) -> String {
        let bucket = match AdminClient::segment(&req.bucket_name) {
            Ok(b) => b,
            Err(e) => return Self::admin_error("Failed to save notification rule", e),
        };
        let mut body = Map::new();
        body.insert("intent".into(), Value::String(req.intent));
        insert_opt_str(&mut body, "ruleId", req.rule_id);
        body.insert("etag".into(), Value::String(req.etag));
        body.insert("rule".into(), req.rule);
        self.admin_call(
            "POST",
            &format!("buckets/{bucket}/notifications:saveRule"),
            Some(&Value::Object(body)),
            false,
            "Bucket notification rule saved",
            "Failed to save notification rule",
            vec![("Bucket", req.bucket_name)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: remove a bucket notification rule (POST /buckets/{bucket}/notifications:removeRule). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_remove_bucket_notification_rule(
        &self,
        Parameters(req): Parameters<AdminRemoveBucketNotificationRuleRequest>,
    ) -> String {
        let bucket = match AdminClient::segment(&req.bucket_name) {
            Ok(b) => b,
            Err(e) => return Self::admin_error("Failed to remove notification rule", e),
        };
        self.admin_call(
            "POST",
            &format!("buckets/{bucket}/notifications:removeRule"),
            Some(&json!({"ruleId": req.rule_id, "etag": req.etag})),
            false,
            "Bucket notification rule removed",
            "Failed to remove notification rule",
            vec![("Bucket", req.bucket_name), ("Rule ID", req.rule_id)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: inspect bucket replication rules, targets, and capabilities (GET /buckets/{bucket}/replication). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_get_bucket_replication(
        &self,
        Parameters(req): Parameters<AdminBucketNameRequest>,
    ) -> String {
        let bucket = match AdminClient::segment(&req.bucket_name) {
            Ok(b) => b,
            Err(e) => return Self::admin_error("Failed to get bucket replication", e),
        };
        self.admin_call(
            "GET",
            &format!("buckets/{bucket}/replication"),
            None,
            false,
            "Bucket replication retrieved",
            "Failed to get bucket replication",
            vec![("Bucket", req.bucket_name)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: create or update a bucket replication rule (POST /buckets/{bucket}/replication:saveRule). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_save_bucket_replication_rule(
        &self,
        Parameters(req): Parameters<AdminSaveBucketReplicationRuleRequest>,
    ) -> String {
        let bucket = match AdminClient::segment(&req.bucket_name) {
            Ok(b) => b,
            Err(e) => return Self::admin_error("Failed to save replication rule", e),
        };
        let request_id = request_id_or_new(req.request_id);
        let mut body = Map::new();
        body.insert("intent".into(), Value::String(req.intent));
        body.insert("requestId".into(), Value::String(request_id));
        body.insert("etag".into(), Value::String(req.etag));
        insert_opt_str(&mut body, "ruleId", req.rule_id);
        body.insert("rule".into(), req.rule);
        body.insert("destination".into(), req.destination);
        self.admin_call(
            "POST",
            &format!("buckets/{bucket}/replication:saveRule"),
            Some(&Value::Object(body)),
            false,
            "Bucket replication rule save submitted",
            "Failed to save replication rule",
            vec![("Bucket", req.bucket_name)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: remove a bucket replication rule (POST /buckets/{bucket}/replication:removeRule). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_remove_bucket_replication_rule(
        &self,
        Parameters(req): Parameters<AdminRemoveBucketReplicationRuleRequest>,
    ) -> String {
        let bucket = match AdminClient::segment(&req.bucket_name) {
            Ok(b) => b,
            Err(e) => return Self::admin_error("Failed to remove replication rule", e),
        };
        let mut body = Map::new();
        body.insert("ruleId".into(), Value::String(req.rule_id.clone()));
        body.insert("etag".into(), Value::String(req.etag));
        insert_opt_str(&mut body, "requestId", req.request_id);
        self.admin_call(
            "POST",
            &format!("buckets/{bucket}/replication:removeRule"),
            Some(&Value::Object(body)),
            false,
            "Bucket replication rule removed",
            "Failed to remove replication rule",
            vec![("Bucket", req.bucket_name), ("Rule ID", req.rule_id)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: create a bucket integrity job by mode/prefix/version (POST /buckets/{bucket}/integrityJobs). Requires --enable-admin",
        annotations(destructive_hint = false, idempotent_hint = false)
    )]
    pub async fn admin_create_integrity_job(
        &self,
        Parameters(req): Parameters<AdminCreateIntegrityJobRequest>,
    ) -> String {
        let bucket = match AdminClient::segment(&req.bucket_name) {
            Ok(b) => b,
            Err(e) => return Self::admin_error("Failed to create integrity job", e),
        };
        let mut path = format!("buckets/{bucket}/integrityJobs");
        append_query_opt(&mut path, "requestId", req.request_id.as_deref());
        let mut body = Map::new();
        body.insert("mode".into(), Value::String(req.mode.clone()));
        insert_opt_str(&mut body, "prefix", req.prefix);
        insert_opt_str(&mut body, "versionId", req.version_id);
        self.admin_call(
            "POST",
            &path,
            Some(&Value::Object(body)),
            false,
            "Integrity job created",
            "Failed to create integrity job",
            vec![("Bucket", req.bucket_name), ("Mode", req.mode)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: inspect KV bucket engine binding, placement, and optional sample keys (GET /buckets/{bucket}/kvOverview). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_get_kv_overview(
        &self,
        Parameters(req): Parameters<AdminGetKvOverviewRequest>,
    ) -> String {
        let bucket = match AdminClient::segment(&req.bucket_name) {
            Ok(b) => b,
            Err(e) => return Self::admin_error("Failed to get KV overview", e),
        };
        let mut path = format!("buckets/{bucket}/kvOverview");
        append_query_bool(&mut path, "includeSample", req.include_sample);
        self.admin_call(
            "GET",
            &path,
            None,
            false,
            "KV overview retrieved",
            "Failed to get KV overview",
            vec![("Bucket", req.bucket_name)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: verify reading a specific KV entry under its binding ETag (POST /buckets/{bucket}/kvEntries:verifyRead). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_verify_kv_entry_read(
        &self,
        Parameters(req): Parameters<AdminVerifyKvEntryReadRequest>,
    ) -> String {
        let bucket = match AdminClient::segment(&req.bucket_name) {
            Ok(b) => b,
            Err(e) => return Self::admin_error("Failed to verify KV entry read", e),
        };
        self.admin_call(
            "POST",
            &format!("buckets/{bucket}/kvEntries:verifyRead"),
            Some(&json!({"key": req.key, "bindingEtag": req.binding_etag})),
            false,
            "KV entry read verified",
            "Failed to verify KV entry read",
            vec![("Bucket", req.bucket_name), ("Key", req.key)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: list object entries in a bucket via the Admin V5 browser surface (GET /buckets/{bucket}/objectEntries). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_list_object_entries(
        &self,
        Parameters(req): Parameters<AdminListObjectEntriesRequest>,
    ) -> String {
        let bucket = match AdminClient::segment(&req.bucket_name) {
            Ok(b) => b,
            Err(e) => return Self::admin_error("Failed to list object entries", e),
        };
        let mut path = format!("buckets/{bucket}/objectEntries");
        append_query_opt(&mut path, "prefix", req.prefix.as_deref());
        append_query_opt(&mut path, "delimiter", req.delimiter.as_deref());
        append_query_opt(&mut path, "deletedView", req.deleted_view.as_deref());
        append_query_opt(&mut path, "search", req.search.as_deref());
        append_query_u32(&mut path, "pageSize", req.page_size);
        append_query_opt(&mut path, "pageToken", req.page_token.as_deref());
        self.admin_call(
            "GET",
            &path,
            None,
            false,
            "Object entries listed",
            "Failed to list object entries",
            vec![("Bucket", req.bucket_name)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: search versions of a specific object (POST /buckets/{bucket}/objectVersions:search). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_search_object_versions(
        &self,
        Parameters(req): Parameters<AdminSearchObjectVersionsRequest>,
    ) -> String {
        let bucket = match AdminClient::segment(&req.bucket_name) {
            Ok(b) => b,
            Err(e) => return Self::admin_error("Failed to search object versions", e),
        };
        let mut body = Map::new();
        body.insert("object".into(), Value::String(req.object.clone()));
        if let Some(size) = req.page_size {
            body.insert("pageSize".into(), json!(size));
        }
        insert_opt_str(&mut body, "pageToken", req.page_token);
        self.admin_call(
            "POST",
            &format!("buckets/{bucket}/objectVersions:search"),
            Some(&Value::Object(body)),
            false,
            "Object versions listed",
            "Failed to search object versions",
            vec![("Bucket", req.bucket_name), ("Object", req.object)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: inspect an object's metadata, tags, retention, and legal hold in one call (POST /buckets/{bucket}/objects:inspect). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_inspect_object_metadata(
        &self,
        Parameters(req): Parameters<AdminInspectObjectMetadataRequest>,
    ) -> String {
        let bucket = match AdminClient::segment(&req.bucket_name) {
            Ok(b) => b,
            Err(e) => return Self::admin_error("Failed to inspect object", e),
        };
        let mut body = Map::new();
        body.insert("object".into(), Value::String(req.object.clone()));
        insert_opt_str(&mut body, "versionId", req.version_id);
        self.admin_call(
            "POST",
            &format!("buckets/{bucket}/objects:inspect"),
            Some(&Value::Object(body)),
            false,
            "Object inspected",
            "Failed to inspect object",
            vec![("Bucket", req.bucket_name), ("Object", req.object)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: conditionally upsert or remove tags on an object (POST /buckets/{bucket}/objects:modifyTags). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_modify_object_tags(
        &self,
        Parameters(req): Parameters<AdminModifyObjectTagsRequest>,
    ) -> String {
        let bucket = match AdminClient::segment(&req.bucket_name) {
            Ok(b) => b,
            Err(e) => return Self::admin_error("Failed to modify object tags", e),
        };
        let mut body = Map::new();
        body.insert("object".into(), Value::String(req.object.clone()));
        insert_opt_str(&mut body, "versionId", req.version_id);
        body.insert("etag".into(), Value::String(req.etag));
        if let Some(upsert) = req.upsert {
            body.insert("upsert".into(), json!(upsert));
        }
        if let Some(remove) = req.remove {
            body.insert("remove".into(), json!(remove));
        }
        insert_opt_str(&mut body, "requestId", req.request_id);
        self.admin_call(
            "POST",
            &format!("buckets/{bucket}/objects:modifyTags"),
            Some(&Value::Object(body)),
            false,
            "Object tags modified",
            "Failed to modify object tags",
            vec![("Bucket", req.bucket_name), ("Object", req.object)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: submit an exact, prefix, or selection object deletion operation (POST /buckets/{bucket}/objectDeletions). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_create_object_deletion(
        &self,
        Parameters(req): Parameters<AdminCreateObjectDeletionRequest>,
    ) -> String {
        let bucket = match AdminClient::segment(&req.bucket_name) {
            Ok(b) => b,
            Err(e) => return Self::admin_error("Failed to create object deletion", e),
        };
        let request_id = request_id_or_new(req.request_id);
        let path = AdminClient::query(
            &format!("buckets/{bucket}/objectDeletions"),
            "requestId",
            &request_id,
        );
        self.admin_call(
            "POST",
            &path,
            Some(&req.body),
            false,
            "Object deletion submitted",
            "Failed to create object deletion",
            vec![("Bucket", req.bucket_name), ("Request ID", request_id)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: submit a server-side COPY or MOVE object transfer operation (POST /objectTransfers). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_create_object_transfer(
        &self,
        Parameters(req): Parameters<AdminCreateObjectTransferRequest>,
    ) -> String {
        let request_id = request_id_or_new(req.request_id);
        let path = AdminClient::query("objectTransfers", "requestId", &request_id);
        let mut source = Map::new();
        source.insert("bucket".into(), Value::String(req.source_bucket.clone()));
        source.insert("object".into(), Value::String(req.source_object.clone()));
        insert_opt_str(&mut source, "versionId", req.source_version_id);
        let mut body = Map::new();
        body.insert("source".into(), Value::Object(source));
        body.insert(
            "destination".into(),
            json!({"bucket": req.destination_bucket, "object": req.destination_object}),
        );
        body.insert("mode".into(), Value::String(req.mode.clone()));
        insert_opt_str(
            &mut body,
            "expectedSourceContentEtag",
            req.expected_source_content_etag,
        );
        self.admin_call(
            "POST",
            &path,
            Some(&Value::Object(body)),
            false,
            "Object transfer submitted",
            "Failed to create object transfer",
            vec![
                (
                    "Source",
                    format!("{}/{}", req.source_bucket, req.source_object),
                ),
                (
                    "Destination",
                    format!("{}/{}", req.destination_bucket, req.destination_object),
                ),
                ("Mode", req.mode),
            ],
        )
        .await
    }

    #[tool(
        description = "Admin V5: scan a bucket/prefix for legacy replica metadata needing repair and obtain a planId + etag (GET /legacyReplicaMetadata). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_get_legacy_replica_metadata(
        &self,
        Parameters(req): Parameters<AdminGetLegacyReplicaMetadataRequest>,
    ) -> String {
        let mut path = AdminClient::query("legacyReplicaMetadata", "bucket", &req.bucket_name);
        append_query_opt(&mut path, "prefix", req.prefix.as_deref());
        self.admin_call(
            "GET",
            &path,
            None,
            false,
            "Legacy replica metadata plan retrieved",
            "Failed to get legacy replica metadata",
            vec![("Bucket", req.bucket_name)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: validate or execute a legacy replica metadata repair plan (POST /legacyReplicaMetadata:repair). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_repair_legacy_replica_metadata(
        &self,
        Parameters(req): Parameters<AdminRepairLegacyReplicaMetadataRequest>,
    ) -> String {
        let mut body = Map::new();
        body.insert("planId".into(), Value::String(req.plan_id.clone()));
        body.insert("etag".into(), Value::String(req.etag));
        body.insert("validateOnly".into(), Value::Bool(req.validate_only));
        insert_opt_str(&mut body, "requestId", req.request_id);
        self.admin_call(
            "POST",
            "legacyReplicaMetadata:repair",
            Some(&Value::Object(body)),
            false,
            "Legacy replica metadata repair submitted",
            "Failed to repair legacy replica metadata",
            vec![("Plan ID", req.plan_id)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: repair exact-version replica metadata using verified evidence (POST /buckets/{bucket}:repairReplicaMetadata). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_repair_replica_metadata(
        &self,
        Parameters(req): Parameters<AdminRepairReplicaMetadataRequest>,
    ) -> String {
        let bucket = match AdminClient::segment(&req.bucket_name) {
            Ok(b) => b,
            Err(e) => return Self::admin_error("Failed to repair replica metadata", e),
        };
        let mut body = Map::new();
        body.insert("object".into(), Value::String(req.object.clone()));
        body.insert("versionId".into(), Value::String(req.version_id.clone()));
        body.insert("expectedDigest".into(), Value::String(req.expected_digest));
        body.insert("metadata".into(), req.metadata);
        body.insert("reason".into(), Value::String(req.reason));
        insert_opt_str(&mut body, "requestId", req.request_id);
        self.admin_call(
            "POST",
            &format!("buckets/{bucket}:repairReplicaMetadata"),
            Some(&Value::Object(body)),
            false,
            "Replica metadata repair submitted",
            "Failed to repair replica metadata",
            vec![("Bucket", req.bucket_name), ("Object", req.object)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: repair exact-version replica tags using an expected digest (POST /buckets/{bucket}:repairReplicaTags). Requires --enable-admin",
        annotations(destructive_hint = true, idempotent_hint = false)
    )]
    pub async fn admin_repair_replica_tags(
        &self,
        Parameters(req): Parameters<AdminRepairReplicaTagsRequest>,
    ) -> String {
        let bucket = match AdminClient::segment(&req.bucket_name) {
            Ok(b) => b,
            Err(e) => return Self::admin_error("Failed to repair replica tags", e),
        };
        let mut body = Map::new();
        body.insert("object".into(), Value::String(req.object.clone()));
        body.insert("versionId".into(), Value::String(req.version_id.clone()));
        body.insert("expectedDigest".into(), Value::String(req.expected_digest));
        body.insert("tags".into(), json!(req.tags));
        insert_opt_str(&mut body, "requestId", req.request_id);
        self.admin_call(
            "POST",
            &format!("buckets/{bucket}:repairReplicaTags"),
            Some(&Value::Object(body)),
            false,
            "Replica tags repair submitted",
            "Failed to repair replica tags",
            vec![("Bucket", req.bucket_name), ("Object", req.object)],
        )
        .await
    }

    #[tool(
        description = "Admin V5: check whether vector keys exist in a vector index (POST /vectorBuckets/{vectorBucket}/indexes/{index}/vectors:checkKeys). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_check_vector_keys(
        &self,
        Parameters(req): Parameters<AdminCheckVectorKeysRequest>,
    ) -> String {
        let bucket = match AdminClient::segment(&req.vector_bucket_name) {
            Ok(b) => b,
            Err(e) => return Self::admin_error("Failed to check vector keys", e),
        };
        let index = match AdminClient::segment(&req.index_name) {
            Ok(i) => i,
            Err(e) => return Self::admin_error("Failed to check vector keys", e),
        };
        self.admin_call(
            "POST",
            &format!("vectorBuckets/{bucket}/indexes/{index}/vectors:checkKeys"),
            Some(&json!({"keys": req.keys})),
            false,
            "Vector keys checked",
            "Failed to check vector keys",
            vec![
                ("Vector Bucket", req.vector_bucket_name),
                ("Index", req.index_name),
            ],
        )
        .await
    }

    #[tool(
        description = "Admin V5: query nearest neighbors by an existing vector key in a vector index (POST /vectorBuckets/{vectorBucket}/indexes/{index}/vectors:queryByKey). Requires --enable-admin",
        annotations(read_only_hint = true, idempotent_hint = true)
    )]
    pub async fn admin_query_vectors_by_key(
        &self,
        Parameters(req): Parameters<AdminQueryVectorsByKeyRequest>,
    ) -> String {
        let bucket = match AdminClient::segment(&req.vector_bucket_name) {
            Ok(b) => b,
            Err(e) => return Self::admin_error("Failed to query vectors by key", e),
        };
        let index = match AdminClient::segment(&req.index_name) {
            Ok(i) => i,
            Err(e) => return Self::admin_error("Failed to query vectors by key", e),
        };
        let mut body = Map::new();
        body.insert("key".into(), Value::String(req.key.clone()));
        body.insert("topK".into(), json!(req.top_k));
        insert_opt_val(&mut body, "filter", req.filter);
        insert_opt_val(&mut body, "text", req.text);
        if let Some(v) = req.return_metadata {
            body.insert("returnMetadata".into(), Value::Bool(v));
        }
        if let Some(v) = req.page_size {
            body.insert("pageSize".into(), json!(v));
        }
        insert_opt_str(&mut body, "pageToken", req.page_token);
        self.admin_call(
            "POST",
            &format!("vectorBuckets/{bucket}/indexes/{index}/vectors:queryByKey"),
            Some(&Value::Object(body)),
            false,
            "Vector query by key completed",
            "Failed to query vectors by key",
            vec![
                ("Vector Bucket", req.vector_bucket_name),
                ("Index", req.index_name),
                ("Key", req.key),
            ],
        )
        .await
    }
}
