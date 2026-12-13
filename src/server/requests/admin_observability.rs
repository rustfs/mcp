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

/// Request payload for collecting a bounded sample of the live realtime
/// metrics stream. The server emits exactly one frame per interval tick and
/// ends the stream by itself; this MCP tool refuses calls whose window
/// would run longer than a minute.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminRealtimeMetricsRequest {
    #[serde(default)]
    #[schemars(
        description = "Comma-separated host names to scope the collection to (default: every host)"
    )]
    pub hosts: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Comma-separated drive paths to scope the collection to (default: every drive)"
    )]
    pub disks: Option<String>,
    #[serde(default)]
    #[schemars(description = "Seconds between the sampled frames, 1-30 (default 3)")]
    pub interval_secs: Option<u64>,
    #[serde(default)]
    #[schemars(
        description = "Number of frames to collect, one per interval tick, 1-120; samples times interval_secs must stay within 60 seconds (default 1)"
    )]
    pub samples: Option<u32>,
    #[serde(default)]
    #[schemars(description = "Set true to add a per-drive breakdown to every frame")]
    pub by_disk: Option<bool>,
    #[serde(default)]
    #[schemars(description = "Set true to add a per-host breakdown to every frame")]
    pub by_host: Option<bool>,
}

/// Request payload for collecting a bounded sample of the server trace
/// stream (an infinite NDJSON stream the MCP tool cuts off by deadline and
/// record cap; the server only carries heal and scanner events on it).
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminTraceRequest {
    #[serde(default)]
    #[schemars(
        description = "Trace class to stream: heal, scanner, or all (default all; the server only carries heal and scanner events)"
    )]
    pub kind: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Regular expression the streamed records must match (passed to the server as filter=)"
    )]
    pub filter: Option<String>,
    #[serde(default)]
    #[schemars(description = "How long to read the stream, 1-30 seconds (default 10)")]
    pub duration_secs: Option<u64>,
    #[serde(default)]
    #[schemars(description = "Record cap that stops the collection early, 1-2000 (default 500)")]
    pub max_records: Option<usize>,
}
