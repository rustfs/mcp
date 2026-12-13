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

/// Request payload for reading the replication metrics of a bucket through
/// the S3-shaped bucket subresource (an ordinary S3 request, not an admin
/// call).
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminReplicationMetricsRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[serde(default)]
    #[schemars(
        description = "Optional metrics answer version: \"1\" or \"2\" (default \"2\", which adds the runtime fields the server reports). Anything else is refused before a request is sent"
    )]
    pub metrics_version: Option<String>,
}

/// Request payload for reading the resync (replication reset) state of a
/// bucket's remote targets.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminReplicationResetStatusRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[serde(default)]
    #[schemars(
        description = "Optional replication target ARN, e.g. \"arn:rustfs:replication::<deployment-id>:<bucket>\": only that target's reset state is reported"
    )]
    pub arn: Option<String>,
}

/// Request payload for starting a replication reset (resync) of a bucket's
/// remote targets: the server re-copies the objects the targets are missing
/// in a background job.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminReplicationResetRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[serde(default)]
    #[schemars(
        description = "Optional replication target ARN to reset. Required by the server when several resettable targets exist on the bucket"
    )]
    pub arn: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional duration, e.g. \"24h\": skip object versions last modified within it, so only older (usually already-missing) versions are re-copied"
    )]
    pub older_than: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional reset id (a UUID) to continue a previous reset instead of starting a new one"
    )]
    pub reset_id: Option<String>,
}

/// Request payload for checking the replication health of a bucket. The
/// server performs real probe writes against every remote target, so the
/// request must carry `confirm: true`.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminReplicationCheckRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[serde(default)]
    #[schemars(
        description = "Must be true: the check makes the server write probe objects through every configured remote target (and the bucket needs versioning enabled). Refused before anything is sent otherwise"
    )]
    pub confirm: bool,
}

/// Request payload for listening to a bucket's live event stream (an S3
/// ListenBucketNotification request) and collecting a bounded sample of the
/// events it serves.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminListenBucketNotificationsRequest {
    #[schemars(description = "Name of the S3 bucket to listen on")]
    pub bucket_name: String,
    #[schemars(
        description = "Event names to listen for, e.g. \"s3:ObjectCreated:*\" or \"s3:ObjectRemoved:*\"; every name travels as its own events parameter. The stream never ends by itself, so the collection below bounds it"
    )]
    pub events: Vec<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional key prefix filter: only events for matching object keys are served"
    )]
    pub prefix: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional key suffix filter: only events for matching object keys are served"
    )]
    pub suffix: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional collection window in seconds, 1-30 (default 10). The server keeps the stream open forever; the tool stops reading after the window"
    )]
    pub duration_secs: Option<u64>,
    #[serde(default)]
    #[schemars(
        description = "Optional maximum number of events to collect, 1-500 (default 100); the collection also stops when the cap is reached and says so"
    )]
    pub max_events: Option<usize>,
}
