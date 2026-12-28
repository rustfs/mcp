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

//! Local bundles and uploaded archives use independent V5 resources and confirmation rules.
use super::*;

fn plan_id(value: &Value) -> Result<&str> {
    let id = value.as_str().context("Missing local restore plan ID")?;
    ensure!(
        crate::admin_client::is_lowercase_sha256(id),
        "Invalid local restore plan ID"
    );
    Ok(id)
}

// The tool renderer includes JSON. Never forward the raw report, configuration,
// external dependency details or unrecognized provider fields.
fn preview(value: &Value, generation: Option<u64>) -> Result<Value> {
    let report = &value["report"];
    for field in ["blockers", "conflicts", "externalMismatches"] {
        let entries = report[field]
            .as_array()
            .context("Incomplete KMS local restore report")?;
        ensure!(
            entries.is_empty(),
            "Local restore validation failed: {} {field}. No restore was requested.",
            entries.len()
        );
    }
    let id = plan_id(&value["planId"])?;
    let backup = text(report, "backupId")?;
    let mut changes = vec![
        json!({"field":"confirmBackupId","message":backup}),
        json!({"field":"confirmConflictPolicy","message":"restore-into-empty-target"}),
    ];
    if let Some(generation) = generation {
        changes.push(json!({"field":"observedGeneration","message":generation.to_string()}));
    }
    Ok(json!({"valid":true,"planId":id,"changes":changes,
        "targetDeploymentIdentity":text(report,"targetDeploymentIdentity")?,
        "configIdentical":value["configComparison"]["identical"].as_bool()}))
}

fn generation(value: &Value) -> Result<&str> {
    let raw = text(value, "snapshotGeneration")?;
    ensure!(
        raw.parse::<u64>().is_ok_and(|n| n.to_string() == raw),
        "Invalid KMS snapshot generation"
    );
    Ok(raw)
}

impl AdminClient {
    pub(super) async fn local_kms(&self, t: &Tool<'_>) -> Result<Value> {
        let b = &t.body;
        let post_path =
            |path: &str| -> Result<String> { Ok(query(path, "requestId", &request_id(b)?)) };
        match t.route {
            "kms/local/backup" if t.method == "GET" => {
                let v = self.read("kms/localBackupStatus").await?;
                Ok(json!({
                    "service_status":text(&v,"serviceStatus")?,
                    "backend":v["backend"].as_str(),
                    "responsibility":v["responsibility"].as_str(),
                    "export_supported":v["exportSupported"].as_bool().context("Missing local export status")?,
                    "deployment_identity":v["deploymentIdentity"].as_str(),
                    "backup_root":v["backupRoot"].as_str(),
                    "backup_kek_configured":v["backupKekConfigured"].as_bool().context("Missing local KEK status")?,
                    "backup_kek_id":v["backupKekId"].as_str(),
                    "backup_kek_version":v["backupKekVersion"].as_u64(),
                    "target_key_dir":v["targetKeyDir"].as_str(),
                    "unavailable_reason":v["unavailableReason"].as_str().map(|_| "Local backup unavailable")
                }))
            }
            "kms/local/backup" => {
                let mut body = json!({});
                if let Some(id) = b.get("backup_id") {
                    body["backupId"] = id.clone();
                }
                let v = self.post(&post_path("kmsLocalBackups")?, body).await?;
                let id = text(&v, "backupId")?;
                ensure!(
                    b.get("backup_id").is_none_or(|name| name == id),
                    "Unexpected local KMS backup ID"
                );
                Ok(json!({"backup_id":id,"snapshot_generation":generation(&v)?,
                    "deployment_identity":text(&v,"deploymentIdentity")?,
                    "artifact_count":v["artifactCount"].as_u64().context("Missing local artifact count")?,
                    "manifest_digest":text(&v,"manifestDigest")?,
                    "backup_kek_id":text(&v,"backupKekId")?,
                    "backup_kek_version":v["backupKekVersion"].as_u64(),
                    "sanitized_config_included":v["sanitizedConfigIncluded"].as_bool()}))
            }
            "kms/local/restore/dry-run" | "kms/local/restore" => {
                let mut body = json!({"bundle":text(b,"bundle")?});
                let observed = b["observed_generation"].as_u64();
                if let Some(n) = observed {
                    body["observedGeneration"] = n.to_string().into();
                }
                if t.route.ends_with("dry-run") {
                    let v = self.post("kmsLocalRestores:validate", body).await?;
                    return preview(&v, observed);
                }
                ensure!(
                    b["confirm_conflict_policy"] == "restore-into-empty-target",
                    "Local restore requires restore-into-empty-target confirmation"
                );
                let confirmed = text(b, "confirm_backup_id")?;
                body["confirmBackupId"] = confirmed.into();
                body["confirmConflictPolicy"] = b["confirm_conflict_policy"].clone();
                body["planId"] = plan_id(&b["plan_id"])?.into();
                let v = self.post(&post_path("kmsLocalRestores")?, body).await?;
                ensure!(
                    v["backupId"] == confirmed,
                    "Unexpected local KMS restore ID"
                );
                let keys = v["restoredKeyIds"]
                    .as_array()
                    .context("Missing restored key list")?;
                ensure!(
                    keys.iter().all(Value::is_string),
                    "Invalid restored key list"
                );
                Ok(
                    json!({"backup_id":confirmed,"snapshot_generation":generation(&v)?,
                    "restored_key_ids":keys,"resumed":v["resumed"].as_bool(),"salt_restored":v["saltRestored"].as_bool()}),
                )
            }
            "kms/local/restore/abort" => {
                ensure!(
                    b.get("restore_id").is_none() && b.get("etag").is_none(),
                    "Local rollback cannot use an archive restore ID or etag"
                );
                let dir = text(b, "confirm_target_key_dir")?;
                let v = self
                    .post(
                        &post_path("kmsLocalRestores:abort")?,
                        json!({"confirmTargetKeyDir":dir}),
                    )
                    .await?;
                ensure!(
                    v["aborted"] == true && v["targetKeyDir"] == dir,
                    "Local KMS rollback was not confirmed"
                );
                Ok(json!({"target_key_dir":dir,"aborted":true}))
            }
            _ => Err(t.unsupported()),
        }
    }
}
