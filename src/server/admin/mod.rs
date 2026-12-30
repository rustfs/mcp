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

//! Modular Admin API MCP tools calling `AdminClient` directly.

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
        AdminClient::push_query(path, key, val);
    }
}

pub(super) fn append_query_u32(path: &mut String, key: &str, value: Option<u32>) {
    if let Some(val) = value {
        AdminClient::push_query(path, key, &val.to_string());
    }
}

pub(super) fn append_query_bool(path: &mut String, key: &str, value: Option<bool>) {
    if let Some(val) = value {
        AdminClient::push_query(path, key, if val { "true" } else { "false" });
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
    AdminClient::segment(trimmed)
}

/// Format an `Operation` receipt's outcome fields (`Operation`, `Done`, `State`)
/// honestly so pending, completed, and failed receipts are never misrepresented.
pub(super) fn operation_receipt_fields(value: &Value) -> Vec<(&'static str, String)> {
    let mut fields = Vec::new();
    if let Some(name) = value["name"].as_str() {
        fields.push(("Operation", name.to_owned()));
    }
    if let Some(done) = value["done"].as_bool() {
        fields.push(("Done", done.to_string()));
    }
    if let Some(state) = value["metadata"]["state"].as_str() {
        fields.push(("State", state.to_owned()));
    }
    fields
}

impl RustfsMcpServer {
    /// Combined router for the modular Admin API tools.
    pub(super) fn admin_tool_router() -> ToolRouter<Self> {
        Self::admin_account_iam_router()
            + Self::admin_cluster_ops_router()
            + Self::admin_heal_scanner_router()
            + Self::admin_config_site_router()
            + Self::admin_buckets_objects_router()
    }

    /// Execute one Admin API request and format its JSON answer.
    #[allow(clippy::too_many_arguments)]
    pub(super) async fn admin_call(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
        allow_empty: bool,
        ok_title: &str,
        err_label: &str,
        mut fields: Vec<(&'static str, String)>,
    ) -> String {
        let admin = match self.admin() {
            Ok(a) => a,
            Err(e) => return Self::admin_error(err_label, e),
        };
        match admin.admin_request(method, path, body, allow_empty).await {
            Ok(v) => {
                if v["done"].is_boolean()
                    && v["name"]
                        .as_str()
                        .is_some_and(|n| n.starts_with("operations/"))
                {
                    fields.extend(operation_receipt_fields(&v));
                }
                let title = if v["done"] == false {
                    format!("{ok_title} (pending)")
                } else {
                    ok_title.to_owned()
                };
                Self::admin_json_answer(&title, fields, &v)
            }
            Err(e) => Self::admin_error(err_label, e),
        }
    }
}
