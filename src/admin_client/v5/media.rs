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

use super::*;
use sha2::{Digest, Sha256};

pub(in crate::admin_client) struct Download {
    pub path: String,
    pub media_type: &'static str,
    pub expected: Option<(u64, String)>,
}

impl AdminClient {
    pub(crate) async fn recovery_export(&self, name: &str) -> Result<String> {
        let id = name
            .strip_prefix("artifacts/recovery-record-")
            .context("Invalid recovery artifact")?;
        ensure!(
            super::super::is_uuid_string(id),
            "Invalid recovery artifact ID"
        );
        let artifact = self.read(name).await?;
        ensure!(artifact["name"] == name, "Mismatched recovery artifact");
        let bytes = self.json_artifact(&artifact, 128 * 1024).await?;
        Ok(String::from_utf8(bytes)?)
    }

    pub(super) async fn json_artifact(&self, artifact: &Value, limit: usize) -> Result<Vec<u8>> {
        let id = segment(child(artifact, "artifacts")?)?;
        let size = text(artifact, "sizeBytes")?.parse::<usize>()?;
        let digest = text(artifact, "sha256")?;
        ensure!(
            artifact["mediaType"] == "application/json"
                && size > 0
                && size <= limit
                && super::super::is_lowercase_sha256(digest),
            "Invalid JSON artifact metadata"
        );
        let (_, bytes) = self
            .send_signed(
                "GET",
                &format!("/rustfs/admin/media/v5/artifacts/{id}"),
                "application/octet-stream",
                &[],
                vec![],
            )
            .await?;
        ensure!(
            bytes.len() == size && super::super::digest_hex(&Sha256::digest(&bytes)) == digest,
            "Artifact size or digest mismatch"
        );
        Ok(bytes)
    }

    pub(super) async fn upload(
        &self,
        purpose: &str,
        target: &str,
        bytes: Vec<u8>,
    ) -> Result<String> {
        let sha = super::super::digest_hex(&Sha256::digest(&bytes));
        let size = bytes.len().to_string();
        let binding = json!({"purpose":purpose,"target":target,"sizeBytes":size,"sha256":sha});
        let reserved = self.post("uploads", binding).await?;
        ensure!(
            reserved["purpose"] == purpose
                && reserved["target"] == target
                && reserved["sizeBytes"] == size
                && reserved["sha256"] == sha
                && reserved["state"] == "PENDING",
            "Incorrect upload reservation"
        );
        let id = segment(child(&reserved, "uploads")?)?;
        let (parts, raw) = self
            .send_signed(
                "PUT",
                &format!("/rustfs/admin/media/v5/uploads/{id}"),
                "application/octet-stream",
                &[],
                bytes,
            )
            .await?;
        let receipt = Self::parse_json_answer(&parts, &raw)?;
        ensure!(
            receipt["name"] == reserved["name"]
                && receipt["state"] == "READY"
                && receipt["sizeBytes"] == size
                && receipt["sha256"] == sha,
            "Upload receipt mismatch"
        );
        Ok(text(&reserved, "name")?.into())
    }

    pub(in crate::admin_client) async fn import_archive(
        &self,
        path: &str,
        bytes: Vec<u8>,
    ) -> Result<Value> {
        let (purpose, target) = match path {
            "tool:import-iam" => ("IAM_IMPORT", "iamImports"),
            "tool:import-bucket-metadata" => ("BUCKET_METADATA_IMPORT", "bucketMetadataImports"),
            _ => bail!("Unknown archive purpose"),
        };
        let upload = self.upload(purpose, target, bytes).await?;
        let preview = self
            .post(
                &format!("{target}?requestId={}", uuid::Uuid::new_v4()),
                json!({"upload":upload,"validateOnly":true}),
            )
            .await?;
        let result = &preview["response"];
        ensure!(
            preview["done"] == true
                && preview["metadata"]["validateOnly"] == true
                && result["failed"] == "0"
                && result["unconfirmed"] == "0",
            "Archive validation failed. The import was not submitted."
        );
        let plan = text(result, "planId")?;
        self.post(
            &format!("{target}?requestId={}", uuid::Uuid::new_v4()),
            json!({"upload":upload,"validateOnly":false,"planId":plan}),
        )
        .await
    }

    pub(in crate::admin_client) async fn download(
        &self,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Download> {
        let (route, params) = path.split_once('?').unwrap_or((path, ""));
        let (operation, media_type) = match route {
            "tool:export-iam" => (self.post("iamExports", json!({})).await?, "application/zip"),
            "tool:export-bucket-metadata" => {
                let mut buckets = vec![];
                for (key, value) in url::form_urlencoded::parse(params.as_bytes()) {
                    ensure!(
                        key == "bucket",
                        "V5 exports do not support diagnostic metadata"
                    );
                    buckets.push(value.into_owned());
                }
                if buckets.is_empty() {
                    for row in self.pages("bucketSummaries", "bucketSummaries").await? {
                        buckets.push(text(&row, "bucket")?.to_owned());
                    }
                }
                (
                    self.post("bucketMetadataExports", json!({"buckets":buckets}))
                        .await?,
                    "application/zip",
                )
            }
            "tool:inspect/archive" => {
                let b = body.context("Missing inspection request")?;
                let key = self
                    .upload(
                        "INSPECTION_PUBLIC_KEY",
                        "inspectionArchives",
                        text(b, "public_key_pem")?.as_bytes().to_vec(),
                    )
                    .await?;
                (self.post("inspectionArchives",json!({"encryptionKeyRef":key,"targets":[{"bucket":b["bucket"],"object":b["object"]}]})).await?,"application/vnd.rustfs.inspect-archive.v1")
            }
            "tool:inspect-data" => {
                return Ok(Download {
                    path: format!("/rustfs/admin/media/v5/inspectData?{params}"),
                    media_type: "application/octet-stream",
                    expected: None,
                });
            }
            _ if route.starts_with("tool:object-zip-downloads/") => {
                let id = route
                    .rsplit('/')
                    .next()
                    .and_then(|s| s.strip_suffix(".zip"))
                    .context("Invalid download name")?;
                ensure!(
                    super::super::is_uuid_string(id),
                    "Invalid ZIP ticket identifier"
                );
                return Ok(Download {
                    path: format!("/rustfs/admin/media/v5/objectZipDownloads/{id}.zip?{params}"),
                    media_type: "application/zip",
                    expected: None,
                });
            }
            _ => bail!("Unsupported Admin V5 download"),
        };
        let artifact = &operation["response"];
        ensure!(
            operation["done"] == true && artifact["mediaType"] == media_type,
            "Unexpected archive receipt"
        );
        let id = segment(child(artifact, "artifacts")?)?;
        let size = text(artifact, "sizeBytes")?.parse()?;
        let hash = text(artifact, "sha256")?;
        ensure!(
            super::super::is_lowercase_sha256(hash),
            "Invalid archive digest"
        );
        Ok(Download {
            path: format!("/rustfs/admin/media/v5/artifacts/{id}"),
            media_type,
            expected: Some((size, hash.into())),
        })
    }
}
