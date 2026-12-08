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

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Request payload for adding a remote storage tier (an ILM transition destination).
#[derive(Serialize, Deserialize, JsonSchema, Clone)]
pub struct AdminAddTierRequest {
    #[schemars(
        description = "Remote tier type: minio, s3, r2, wasabi, rustfs, aliyun, tencent, huaweicloud, azure, or gcs"
    )]
    pub tier_type: String,
    #[schemars(description = "Tier name; the server requires an UPPERCASE name, e.g. WARM-MINIO")]
    pub name: String,
    #[schemars(
        description = "Endpoint of the remote storage service, e.g. https://s3.amazonaws.com"
    )]
    pub endpoint: String,
    #[schemars(
        description = "Bucket on the remote storage service that receives the transitioned objects"
    )]
    pub tier_bucket: String,
    #[serde(default)]
    #[schemars(
        description = "Access key of the remote storage credentials; required for every type except gcs"
    )]
    pub access_key: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Secret key of the remote storage credentials; required for every type except gcs and never echoed back"
    )]
    pub secret_key: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional prefix under which the transitioned objects are stored on the remote service"
    )]
    pub prefix: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Region of the remote storage service. Required for Wasabi tiers; optional for other providers"
    )]
    pub region: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional storage class on the remote service (s3, rustfs, and gcs tiers). Leave unset for Azure"
    )]
    pub storage_class: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "gcs tiers only: the service-account credentials JSON, used instead of the access/secret key pair; never echoed back"
    )]
    pub gcs_creds: Option<String>,
    #[serde(default)]
    #[schemars(description = "Azure service-principal tenant ID is unsupported. Leave unset")]
    pub azure_tenant_id: Option<String>,
    #[serde(default)]
    #[schemars(description = "Azure service-principal client ID is unsupported. Leave unset")]
    pub azure_client_id: Option<String>,
    #[serde(default)]
    #[schemars(description = "Azure service-principal client secret is unsupported. Leave unset")]
    pub azure_client_secret: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Skip the server-side reference checks, e.g. add a tier whose remote backend is not empty (default false)"
    )]
    pub force: Option<bool>,
}

/// Request payload for removing a remote storage tier.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminRemoveTierRequest {
    #[schemars(description = "Name of the tier to remove, e.g. WARM-MINIO")]
    pub tier_name: String,
    #[serde(default)]
    #[schemars(
        description = "Skip the server-side reference checks, e.g. remove a tier still named by a lifecycle rule (default false)"
    )]
    pub force: Option<bool>,
}

/// Request payload for reading the tier statistics.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminTierStatsRequest {
    #[serde(default)]
    #[schemars(description = "Optional tier name to scope the answer to, e.g. WARM-MINIO")]
    pub tier: Option<String>,
}

/// Request payload naming one remote storage tier.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminTierNameRequest {
    #[schemars(description = "Name of the remote tier (e.g. COLD-S3)")]
    pub tier_name: String,
}

/// Request payload for rotating/updating credentials of an existing remote tier.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminEditTierRequest {
    #[schemars(description = "Name of the existing remote tier to update (e.g. COLD-S3)")]
    pub tier_name: String,
    #[serde(default)]
    #[schemars(
        description = "New access key (S3-compatible, Wasabi, MinIO, RustFS, Aliyun, Tencent, Huawei Cloud, R2, or Azure account name)"
    )]
    pub access_key: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "New secret key (or Azure account key). Sent once and never echoed back"
    )]
    pub secret_key: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Base64-encoded GCS service account JSON credentials (sent once and never echoed back)"
    )]
    pub creds_json_base64: Option<String>,
}

/// Request payload for clearing all remote storage tiers.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminTierClearRequest {
    #[schemars(
        description = "Server confirmation token required by POST /rustfs/admin/v3/tier/clear (sent as the 'rand' query parameter)"
    )]
    pub confirmation_token: String,
    #[serde(default)]
    #[schemars(
        description = "Set true to force-clear tiers even when referenced by lifecycle rules"
    )]
    pub force: Option<bool>,
}
