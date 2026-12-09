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

use anyhow::{Context, Result};
use aws_sdk_s3::types::{Delete, ObjectIdentifier};
use serde::{Deserialize, Serialize};
use tracing::{debug, info};

use super::S3Client;

/// Per-key failure inside a batch delete response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteObjectsError {
    pub key: String,
    pub message: String,
}

/// Result payload for batch object deletion.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteObjectsResult {
    pub bucket: String,
    pub deleted: Vec<String>,
    pub errors: Vec<DeleteObjectsError>,
}

impl S3Client {
    /// Delete up to 1,000 objects in a single batch request.
    pub async fn delete_objects(
        &self,
        bucket_name: &str,
        object_keys: &[String],
        bypass_governance_retention: bool,
    ) -> Result<DeleteObjectsResult> {
        info!(
            "Batch deleting {} objects from bucket '{}'",
            object_keys.len(),
            bucket_name
        );

        if object_keys.is_empty() {
            anyhow::bail!("No object keys provided for batch deletion");
        }
        if object_keys.len() > 1000 {
            anyhow::bail!(
                "Cannot delete more than 1000 objects in a single request (got {}); \
                 split the list into smaller batches",
                object_keys.len()
            );
        }

        let identifiers = object_keys
            .iter()
            .map(|key| ObjectIdentifier::builder().key(key).build())
            .collect::<std::result::Result<Vec<_>, _>>()
            .context("Failed to build object identifiers")?;

        let delete = Delete::builder()
            .set_objects(Some(identifiers))
            .build()
            .context("Failed to build batch delete request")?;

        let mut request = self
            .client
            .delete_objects()
            .bucket(bucket_name)
            .delete(delete);

        if bypass_governance_retention {
            request = request.bypass_governance_retention(true);
        }

        let response = request.send().await.context(format!(
            "Failed to batch delete objects in bucket '{bucket_name}'"
        ))?;

        let deleted: Vec<String> = response
            .deleted()
            .iter()
            .filter_map(|d| d.key())
            .map(|k| k.to_string())
            .collect();

        let errors: Vec<DeleteObjectsError> = response
            .errors()
            .iter()
            .map(|e| {
                let message = match (e.code(), e.message()) {
                    (Some(code), Some(msg)) if !code.is_empty() && !msg.is_empty() => {
                        format!("{code}: {msg}")
                    }
                    (_, Some(msg)) if !msg.is_empty() => msg.to_string(),
                    (Some(code), _) if !code.is_empty() => code.to_string(),
                    _ => "unknown error".to_string(),
                };
                DeleteObjectsError {
                    key: e.key().unwrap_or("unknown").to_string(),
                    message,
                }
            })
            .collect();

        debug!(
            "Batch delete completed: {} deleted, {} errors",
            deleted.len(),
            errors.len()
        );

        Ok(DeleteObjectsResult {
            bucket: bucket_name.to_string(),
            deleted,
            errors,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_delete_objects_result_serialization() {
        let result = DeleteObjectsResult {
            bucket: "test-bucket".to_string(),
            deleted: vec!["a.txt".to_string(), "b.txt".to_string()],
            errors: vec![DeleteObjectsError {
                key: "locked.txt".to_string(),
                message: "Access Denied".to_string(),
            }],
        };

        let json = serde_json::to_string(&result).unwrap();
        let deserialized: DeleteObjectsResult = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.bucket, "test-bucket");
        assert_eq!(deserialized.deleted.len(), 2);
        assert_eq!(deserialized.errors.len(), 1);
        assert_eq!(deserialized.errors[0].key, "locked.txt");
    }
}

#[cfg(test)]
mod backend_tests {
    use super::*;
    use crate::s3_client::fake_s3::{Answer, FakeS3};

    #[tokio::test(flavor = "multi_thread")]
    async fn test_delete_objects_sends_bypass_header_only_when_requested() {
        let endpoint = FakeS3::start(|_| {
            Answer::ok("<DeleteResult><Deleted><Key>a.txt</Key></Deleted></DeleteResult>")
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());
        let keys = vec!["a.txt".to_string()];

        client.delete_objects("bucket", &keys, false).await.unwrap();
        client.delete_objects("bucket", &keys, true).await.unwrap();

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 2);
        assert_eq!(
            requests[0].header("x-amz-bypass-governance-retention"),
            None
        );
        assert_eq!(
            requests[1].header("x-amz-bypass-governance-retention"),
            Some("true")
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_delete_objects_preserves_error_code_when_message_is_absent() {
        let endpoint = FakeS3::start(|_| {
            Answer::ok(
                "<DeleteResult>\
                 <Error><Key>k1</Key><Code>AccessDenied</Code></Error>\
                 <Error><Key>k2</Key><Code>AccessDenied</Code><Message>Object is locked</Message></Error>\
                 </DeleteResult>",
            )
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());
        let result = client
            .delete_objects("bucket", &["k1".into(), "k2".into()], false)
            .await
            .unwrap();
        assert_eq!(result.errors.len(), 2);
        assert_eq!(result.errors[0].message, "AccessDenied");
        assert_eq!(result.errors[1].message, "AccessDenied: Object is locked");
    }
}
