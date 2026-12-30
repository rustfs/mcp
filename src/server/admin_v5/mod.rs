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

//! Native Admin V5 MCP tools covering the complete RustFS Admin V5 OpenAPI
//! contract directly via `AdminClient::v5_*` without legacy `tool:` shims.

use super::RustfsMcpServer;
use crate::admin_client::AdminClient;
use rmcp::handler::server::router::tool::ToolRouter;
use serde_json::{Map, Value};

mod account_iam;
mod buckets_objects;
mod cluster_ops;
mod config_site;
mod heal_scanner;

pub(super) fn append_query_opt(path: &mut String, key: &str, value: Option<&str>) {
    if let Some(val) = value.filter(|v| !v.is_empty()) {
        *path = AdminClient::v5_query(path, key, val);
    }
}

pub(super) fn append_query_u32(path: &mut String, key: &str, value: Option<u32>) {
    if let Some(val) = value {
        *path = AdminClient::v5_query(path, key, &val.to_string());
    }
}

pub(super) fn append_query_bool(path: &mut String, key: &str, value: Option<bool>) {
    if let Some(val) = value {
        *path = AdminClient::v5_query(path, key, if val { "true" } else { "false" });
    }
}

pub(super) fn insert_opt_str(map: &mut Map<String, Value>, key: &str, value: Option<String>) {
    if let Some(v) = value {
        map.insert(key.to_owned(), Value::String(v));
    }
}

pub(super) fn insert_opt_val(map: &mut Map<String, Value>, key: &str, value: Option<Value>) {
    if let Some(v) = value {
        map.insert(key.to_owned(), v);
    }
}

pub(super) fn request_id_or_new(raw: Option<String>) -> String {
    raw.filter(|s| !s.is_empty())
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string())
}

pub(super) fn strip_prefix_segment(raw: &str, prefix: &str) -> anyhow::Result<String> {
    let trimmed = raw.strip_prefix(prefix).unwrap_or(raw);
    AdminClient::v5_segment(trimmed)
}

impl RustfsMcpServer {
    /// Combined router for all native Admin V5 tools.
    pub(super) fn admin_v5_tool_router() -> ToolRouter<Self> {
        Self::admin_v5_account_iam_router()
            + Self::admin_v5_cluster_ops_router()
            + Self::admin_v5_heal_scanner_router()
            + Self::admin_v5_config_site_router()
            + Self::admin_v5_buckets_objects_router()
    }

    pub(super) async fn v5_get_answer(
        &self,
        path: &str,
        ok_title: &str,
        err_label: &str,
        fields: Vec<(&'static str, String)>,
    ) -> String {
        let admin = match self.admin() {
            Ok(a) => a,
            Err(e) => return Self::admin_error(err_label, e),
        };
        match admin.v5_get(path).await {
            Ok(v) => Self::admin_json_answer(ok_title, fields, &v),
            Err(e) => Self::admin_error(err_label, e),
        }
    }

    pub(super) async fn v5_post_answer(
        &self,
        path: &str,
        body: &Value,
        ok_title: &str,
        err_label: &str,
        fields: Vec<(&'static str, String)>,
    ) -> String {
        let admin = match self.admin() {
            Ok(a) => a,
            Err(e) => return Self::admin_error(err_label, e),
        };
        match admin.v5_post(path, body).await {
            Ok(v) => Self::admin_json_answer(ok_title, fields, &v),
            Err(e) => Self::admin_error(err_label, e),
        }
    }

    pub(super) async fn v5_put_answer(
        &self,
        path: &str,
        body: &Value,
        ok_title: &str,
        err_label: &str,
        fields: Vec<(&'static str, String)>,
    ) -> String {
        let admin = match self.admin() {
            Ok(a) => a,
            Err(e) => return Self::admin_error(err_label, e),
        };
        match admin.v5_put(path, body).await {
            Ok(v) => Self::admin_json_answer(ok_title, fields, &v),
            Err(e) => Self::admin_error(err_label, e),
        }
    }

    pub(super) async fn v5_patch_answer(
        &self,
        path: &str,
        body: &Value,
        ok_title: &str,
        err_label: &str,
        fields: Vec<(&'static str, String)>,
    ) -> String {
        let admin = match self.admin() {
            Ok(a) => a,
            Err(e) => return Self::admin_error(err_label, e),
        };
        match admin.v5_patch(path, body).await {
            Ok(v) => Self::admin_json_answer(ok_title, fields, &v),
            Err(e) => Self::admin_error(err_label, e),
        }
    }

    pub(super) async fn v5_delete_answer(
        &self,
        path: &str,
        ok_title: &str,
        err_label: &str,
        fields: Vec<(&'static str, String)>,
    ) -> String {
        let admin = match self.admin() {
            Ok(a) => a,
            Err(e) => return Self::admin_error(err_label, e),
        };
        match admin.v5_delete(path).await {
            Ok(v) => Self::admin_json_answer(ok_title, fields, &v),
            Err(e) => Self::admin_error(err_label, e),
        }
    }
}
