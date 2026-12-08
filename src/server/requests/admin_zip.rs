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

/// Request payload for creating a tokenized multi-object ZIP download job.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminCreateObjectZipDownloadRequest {
    #[schemars(description = "Name of the S3 bucket to package objects from")]
    pub bucket_name: String,
    #[serde(default)]
    #[schemars(
        description = "Optional base prefix stripped from ZIP entry names; also listed when both objects and prefixes are empty"
    )]
    pub prefix: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional list of explicit object keys in bucket_name to include")]
    pub objects: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(
        description = "Optional list of key prefixes in bucket_name to recursively include"
    )]
    pub prefixes: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(
        description = "Optional filename for the ZIP Content-Disposition header (defaults to download.zip)"
    )]
    pub filename: Option<String>,
}

/// Request payload for downloading a tokenized multi-object ZIP archive to a local file.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminDownloadObjectZipRequest {
    #[schemars(
        description = "Download ID from the download_url returned by admin_create_object_zip_download (the segment before .zip)"
    )]
    pub download_id: String,
    #[schemars(
        description = "Encrypted download token from the token query parameter of download_url"
    )]
    pub token: String,
    #[schemars(
        description = "Local path where the ZIP archive will be written atomically (replaces an existing file)"
    )]
    pub file_path: String,
}
