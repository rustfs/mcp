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

use super::super::BoundedLines;
use super::*;
use std::time::Duration;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use tokio::time::{Instant, sleep_until, timeout_at};

impl AdminClient {
    pub(in crate::admin_client) async fn observations(
        &self,
        path: &str,
        window: Duration,
        max_lines: usize,
        mut bytes: u64,
    ) -> Result<BoundedLines> {
        let (route, params) = path.split_once('?').unwrap_or((path, ""));
        let params = url::form_urlencoded::parse(params.as_bytes()).collect::<Vec<_>>();
        ensure!(route == "tool:trace", "Unknown observation tool");
        let mut path = "traceEntries".to_owned();
        for (key, value) in params {
            ensure!(
                key == "filter",
                "V5 traces are HTTP observations. Heal and scanner event filters are unavailable."
            );
            path = query(&path, "filter", &value);
        }
        path = query(
            &path,
            "startTime",
            &OffsetDateTime::now_utc().format(&Rfc3339)?,
        );
        let start = Instant::now();
        let deadline = start + window;
        sleep_until(start + window.saturating_sub(Duration::from_secs(2))).await;
        let mut out = BoundedLines {
            lines: Vec::new(),
            stop_reason: None,
        };
        let mut seen = HashSet::new();
        let mut target = path.clone();
        loop {
            let page = match timeout_at(deadline, self.read(&target)).await {
                Ok(result) => result?,
                Err(_) => {
                    out.stop_reason = Some("the collection deadline stopped it");
                    break;
                }
            };
            if page.get("gap").is_some() {
                out.stop_reason = Some("the server reported an observation gap");
            }
            for record in page["traceEntries"]
                .as_array()
                .context("Missing trace entries")?
            {
                if out.lines.len() >= max_lines {
                    out.stop_reason = Some("the record cap stopped the collection");
                    return Ok(out);
                }
                let line = serde_json::to_string(record)?;
                let Some(left) = bytes.checked_sub(line.len() as u64 + 1) else {
                    out.stop_reason = Some("the byte cap stopped the collection");
                    return Ok(out);
                };
                bytes = left;
                out.lines.push(line);
            }
            let Some(token) = page.get("nextPageToken") else {
                break;
            };
            let token = token.as_str().context("Invalid trace continuation token")?;
            if token.is_empty() {
                break;
            }
            ensure!(
                seen.len() < 1024 && seen.insert(token.to_owned()),
                "Repeated or excessive trace pagination"
            );
            target = query(&path, "pageToken", token);
        }
        Ok(out)
    }
}
