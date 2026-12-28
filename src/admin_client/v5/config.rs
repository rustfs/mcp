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

impl AdminClient {
    async fn write_directives(&self, mode: &str, directives: &str) -> Result<Value> {
        let path = "configuration/directives";
        let etag = self.etag(path).await?;
        self.v5(
            "PUT",
            path,
            Some(&json!({"mode":mode,"etag":etag,"directives":directives,"requestId":uuid::Uuid::new_v4().to_string()})),
        )
        .await
    }
    pub(crate) async fn update_section(&self, scope: &str, values: &Value) -> Result<Value> {
        let mut directives = scope.to_owned();
        for (key, value) in values.as_object().context("Missing config fields")? {
            let escaped = value
                .as_str()
                .context("Expected a text configuration value")?
                .replace('\\', "\\\\")
                .replace('"', "\\\"");
            directives.push_str(&format!(r#" {key}="{escaped}""#));
        }
        self.write_directives("SET", &directives).await
    }
    pub(super) async fn config(&self, t: &Tool<'_>) -> Result<Value> {
        match t.route {
            "get-config-kv" => {
                self.read(&query(
                    "configuration/directives",
                    "key",
                    &t.required("key")?,
                ))
                .await
            }
            "config" if t.method == "GET" => self.read("configuration/directives").await,
            "config" | "del-config-kv" => {
                self.write_directives(
                    if t.route == "config" {
                        "REPLACE"
                    } else {
                        "DELETE"
                    },
                    t.body.as_str().context("Missing directives")?,
                )
                .await
            }
            "help-config-kv" => {
                let Some(scope) = t.param("subSys") else {
                    let configuration = self.read("configuration").await?;
                    let mut schemas = std::collections::BTreeSet::new();
                    for section in configuration["sections"]
                        .as_array()
                        .context("Missing configuration sections")?
                    {
                        schemas.insert(
                            child(section, "configSections")?
                                .split(':')
                                .next()
                                .unwrap_or_default(),
                        );
                    }
                    return Ok(json!({"subsystems":schemas}));
                };
                let mut schema = self
                    .read(&format!("configSchemas/{}", segment(&scope)?))
                    .await?;
                if let Some(key) = t.param("key") {
                    schema["fields"]
                        .as_array_mut()
                        .context("Missing config schema")?
                        .retain(|f| f["key"] == key);
                }
                schema["subSys"] = scope.into();
                schema["keysHelp"] = schema["fields"].take();
                Ok(schema)
            }
            "list-config-history-kv" => {
                let mut list = self.pages("configRevisions", "configRevisions").await?;
                let count = t.required("count")?.parse::<usize>()?;
                if count != 0 {
                    list.truncate(count);
                }
                for row in &mut list {
                    row["RestoreID"] = child(row, "configRevisions")?.into();
                    row["CreateTime"] = row["createTime"].clone();
                }
                Ok(json!(list))
            }
            "clear-config-history-kv" => {
                let id = t.required("restoreId")?;
                let etag = self.etag("configuration").await?;
                let revisions = if id == "all" {
                    self.pages("configRevisions", "configRevisions")
                        .await?
                        .into_iter()
                        .map(|r| text(&r, "name").map(str::to_owned))
                        .collect::<Result<Vec<_>>>()?
                } else {
                    vec![format!("configRevisions/{}", segment(&id)?)]
                };
                ensure!(
                    !revisions.is_empty() && revisions.len() <= 100,
                    "Select 1–100 configuration revisions per purge"
                );
                self.post(
                    "configRevisions:purge",
                    json!({"etag":etag,"confirm":true,"revisions":revisions}),
                )
                .await
            }
            "restore-config-history-kv" => {
                let target = format!("configRevisions/{}:restore", t.id("restoreId")?);
                self.post(
                    &target,
                    json!({"etag":self.etag("configuration").await?,"validateOnly":false}),
                )
                .await
            }
            _ => Err(t.unsupported()),
        }
    }
}
