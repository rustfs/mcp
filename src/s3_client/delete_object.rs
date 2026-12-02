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
use tracing::info;

use super::S3Client;

impl S3Client {
    /// Delete a single object, optionally by version ID.
    pub async fn delete_object(
        &self,
        bucket_name: &str,
        object_key: &str,
        version_id: Option<&str>,
        bypass_governance_retention: bool,
    ) -> Result<()> {
        info!("Deleting object: s3://{}/{}", bucket_name, object_key);

        let mut request = self
            .client
            .delete_object()
            .bucket(bucket_name)
            .key(object_key);

        if bypass_governance_retention {
            request = request.bypass_governance_retention(true);
        }

        if let Some(version_id) = version_id {
            request = request.version_id(version_id);
        }

        request.send().await.context(format!(
            "Failed to delete object s3://{bucket_name}/{object_key}"
        ))?;

        info!(
            "Object '{}' deleted successfully from bucket '{}'",
            object_key, bucket_name
        );
        Ok(())
    }
}

#[cfg(test)]
mod backend_tests {
    use super::*;
    use crate::s3_client::fake_s3::{Answer, FakeS3, OK};

    #[tokio::test(flavor = "multi_thread")]
    async fn test_delete_sends_the_bypass_flag_and_version() {
        let endpoint = FakeS3::start(|_| OK);
        let client = S3Client::for_endpoint(endpoint.endpoint());

        client
            .delete_object("locked", "doc.txt", Some("v1"), true)
            .await
            .unwrap();
        client
            .delete_object("locked", "doc.txt", None, false)
            .await
            .unwrap();

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].method, "DELETE");
        assert_eq!(requests[0].query("versionId"), Some("v1"));
        assert_eq!(
            requests[0].header("x-amz-bypass-governance-retention"),
            Some("true")
        );
        assert_eq!(
            requests[1].header("x-amz-bypass-governance-retention"),
            None
        );
        assert_eq!(requests[1].query("versionId"), None);
    }
}
