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

fn remote_sites(topology: &Value) -> Result<Vec<String>> {
    let local = text(topology, "localSite")?;
    let mut remote = Vec::new();
    let mut found = false;
    for site in topology["sites"]
        .as_array()
        .context("Missing replication sites")?
    {
        let name = text(site, "name")?;
        child(site, "replicationSites")?;
        if name == local {
            found = true;
        } else {
            remote.push(name.to_owned());
        }
    }
    ensure!(found && !remote.is_empty(), "No identified remote sites");
    Ok(remote)
}

impl AdminClient {
    pub(super) async fn replication_target(&self, t: &Tool<'_>) -> Result<Value> {
        if t.route == "list-remote-targets" {
            let buckets = self
                .pages("bucketSummaries?view=CATALOG", "bucketSummaries")
                .await?;
            let mut targets = Vec::new();
            let mut remaining = MAX_BODY;
            for bucket in buckets {
                let name = segment(child(&bucket, "buckets")?)?;
                let rows = self
                    .pages(
                        &format!("buckets/{name}/replicationTargets"),
                        "replicationTargets",
                    )
                    .await?;
                remaining = remaining
                    .checked_sub(serde_json::to_vec(&rows)?.len())
                    .context("Replication targets exceed the response limit")?;
                for mut row in rows {
                    row["endpoint"] = text(&row["source"], "endpoint")?.into();
                    row["targetBucket"] = text(&row["source"], "bucket")?.into();
                    targets.push(row);
                }
            }
            return Ok(Value::Array(targets));
        }
        let b = &t.body;
        let parent = format!("buckets/{}/replicationTargets", t.id("bucket")?);
        let delete = t.route == "remove-remote-target";
        let mut body = json!({});
        let mut mask = Vec::new();
        if !delete {
            ensure!(
                b["type"] == "replication",
                "V5 remote targets require replication type"
            );
            if let Some(host) = b["endpoint"].as_str() {
                let scheme = if b["secure"] == true { "https" } else { "http" };
                let endpoint = if host.contains("://") {
                    ensure!(
                        host.starts_with(&format!("{scheme}://")),
                        "Conflicting target TLS settings"
                    );
                    host.to_owned()
                } else {
                    format!("{scheme}://{host}")
                };
                let mut source =
                    json!({"provider":"S3","endpoint":endpoint,"bucket":text(b,"targetbucket")?});
                if let Some(region) = b.get("region") {
                    source["region"] = region.clone();
                }
                body["source"] = source;
                body["credentials"] = b["credentials"].clone();
                mask.extend(["source", "credentials"]);
            }
            let mut options = json!({});
            for (from, to) in [
                ("bandwidthlimit", "bandwidthLimit"),
                ("storageclass", "storageClass"),
                ("replicationSync", "replicationSync"),
                ("disableProxy", "disableProxy"),
                ("skipTlsVerify", "skipTlsVerify"),
                ("caCertPem", "caCertPem"),
                ("path", "path"),
            ] {
                if let Some(value) = b.get(from) {
                    options[to] = value.clone();
                }
            }
            if options != json!({}) {
                body["options"] = options;
                mask.push("options");
            }
            if t.param("update").is_none() {
                return self.post(&parent, body).await;
            }
        }
        let arn = if delete {
            t.required("arn")?
        } else {
            text(b, "arn")?.to_owned()
        };
        let path = format!("{parent}/{}", segment(&arn)?);
        let mut rows = self
            .pages(&parent, "replicationTargets")
            .await?
            .into_iter()
            .filter(|r| r["arn"] == arn);
        let prior = rows.next().context("Replication target not found")?;
        ensure!(
            rows.next().is_none() && child(&prior, &parent)? == arn,
            "Ambiguous replication target"
        );
        let etag = text(&prior, "etag")?;
        if delete {
            return self.v5("DELETE", &query(&path, "etag", etag), None).await;
        }
        body["name"] = prior["name"].clone();
        body["etag"] = etag.into();
        self.patch(&path, &mask.join(","), body).await
    }

    pub(super) async fn sites(&self, t: &Tool<'_>) -> Result<Value> {
        let b = &t.body;
        match t.route {
            "site-replication/info" => self.read("siteReplication").await,
            "site-replication/status" => self.collection("siteReplication/status", "drift").await,
            "site-replication/metainfo" => self.read("siteReplication/metadata").await,
            "site-replication/remove-v2/capabilities" if t.query.is_empty() => {
                self.read("siteReplication/removalCapabilities").await
            }
            "site-replication/repair/status" => {
                self.read(&format!(
                    "operations/repair-site-replication-{}",
                    t.id("operation-id")?
                ))
                .await
            }
            "site-replication/resync/op" => {
                let peer = text(b, "deploymentID")?;
                segment(peer)?;
                let site = format!("replicationSites/{peer}");
                let op = t.required("operation")?;
                if op == "start" {
                    return self.post("siteResyncs", json!({"site":site})).await;
                }
                let health = self
                    .read(&query("siteReplication/status", "site", &site))
                    .await?;
                let target = health["peers"]
                    .as_array()
                    .and_then(|rows| rows.iter().find(|r| r["site"] == site))
                    .context("No matching peer")?;
                let id = text(target, "resync")?
                    .strip_prefix("siteResyncs/")
                    .context("Missing peer resync ID")?;
                let mut path = format!("siteResyncs/{}", segment(id)?);
                for (old, new) in [("continuationToken", "pageToken"), ("limit", "pageSize")] {
                    if let Some(v) = t.param(old) {
                        path = query(&path, new, &v);
                    }
                }
                let result = self.read(&path).await?;
                ensure!(
                    result["site"] == site && result["name"] == target["resync"],
                    "Resync peer changed"
                );
                if op == "cancel" {
                    return self
                        .post(
                            &format!("{path}:cancel"),
                            json!({"etag":text(&result,"etag")?}),
                        )
                        .await;
                }
                Ok(alias(result, &[("nextPageToken", "continuationToken")]))
            }
            "site-replication/add" => {
                ensure!(
                    t.query.is_empty(),
                    "Add sites and edit expiry replication separately on V5"
                );
                let mut sites = Vec::new();
                for site in b.as_array().context("Missing sites")? {
                    ensure!(
                        site["skipTlsVerify"] != true,
                        "V5 requires verified site TLS"
                    );
                    let mut creds = json!({"accessKey":text(site,"accessKey")?,"secretKey":text(site,"secretKey")?});
                    if let Some(ca) = site["caCertPem"].as_str().filter(|ca| !ca.is_empty()) {
                        creds["dataCaCertPem"] = ca.into();
                    }
                    sites.push(json!({"displayName":text(site,"name")?,"s3Endpoint":text(site,"endpoints")?,"adminEndpoint":text(site,"adminEndpoint")?,"credentials":creds}));
                }
                self.action(
                    "siteReplication",
                    "addSites",
                    json!({"sites":sites,"requestId":uuid::Uuid::new_v4().to_string()}),
                )
                .await
            }
            "site-replication/state/edit" => {
                let mut request = b.clone();
                request["requestId"] = uuid::Uuid::new_v4().to_string().into();
                let result = self.post("siteReplication:editState", request).await?;
                ensure!(
                    result["name"] == "siteReplication" && result["etag"].is_string(),
                    "Site update outcome is unknown. Check the topology before retrying."
                );
                Ok(result)
            }
            "site-replication/edit" if b != &json!({}) => {
                let name = text(b, "name")?;
                let path = format!(
                    "replicationSites/{}",
                    segment(child(b, "replicationSites")?)?
                );
                let mask = ["displayName", "s3Endpoint", "options"]
                    .into_iter()
                    .filter(|k| b.get(*k).is_some())
                    .collect::<Vec<_>>();
                ensure!(
                    !mask.is_empty() && t.query.is_empty(),
                    "Change the global ILM setting separately from peer settings"
                );
                let result = self.patch(&path, &mask.join(","), b.clone()).await?;
                ensure!(
                    result["name"] == name && result["etag"].is_string(),
                    "Peer update outcome is unknown. Inspect the site before retrying."
                );
                Ok(result)
            }
            "site-replication/edit" if b == &json!({}) => {
                let enabled = match t.query {
                    "enableILMExpiryReplication=true" => true,
                    "disableILMExpiryReplication=true" => false,
                    _ => return Err(t.unsupported()),
                };
                self.patch("siteReplication","replicateIlmExpiry",json!({"name":"siteReplication","etag":self.etag("siteReplication").await?,"replicateIlmExpiry":enabled})).await
            }
            "site-replication/rotate-svc-acct"
            | "site-replication/repair"
            | "site-replication/remove-v2" => {
                let topology = self.read("siteReplication").await?;
                let etag = text(&topology, "etag")?;
                let mut sites = remote_sites(&topology)?;
                let id = uuid::Uuid::new_v4().to_string();
                if t.route.ends_with("rotate-svc-acct") {
                    return self
                        .post(
                            "siteReplication:rotateServiceAccount",
                            json!({"sites":sites,"etag":etag,"requestId":id}),
                        )
                        .await;
                }
                let preview = b["mode"] == "dry-run";
                if t.route.ends_with("repair") {
                    ensure!(
                        preview || b["preflightToken"] == etag,
                        "Site topology changed. Review a new dry run."
                    );
                    let mut result=self.post("siteReplication:repair",json!({"sites":sites,"validateOnly":preview,"requestId":b["operationId"].as_str().unwrap_or(&id)})).await?;
                    if preview {
                        result["preflightToken"] = etag.into();
                    }
                    return Ok(result);
                }
                ensure!(
                    b["decommissionedSites"]
                        .as_array()
                        .is_none_or(Vec::is_empty),
                    "Decommissioned-site overrides are unavailable"
                );
                if b["all"] != true {
                    let selected = b["sites"]
                        .as_array()
                        .context("Missing sites")?
                        .iter()
                        .map(|site| {
                            let raw = site.as_str().context("Invalid site")?;
                            let name = format!(
                                "replicationSites/{}",
                                raw.strip_prefix("replicationSites/").unwrap_or(raw)
                            );
                            ensure!(
                                sites.contains(&name),
                                "Select an exact remote deployment ID"
                            );
                            Ok(name)
                        })
                        .collect::<Result<Vec<_>>>()?;
                    sites = selected;
                }
                let mut request = json!({"sites":sites,"etag":etag,"validateOnly":preview,"requestId":b["operationId"].as_str().unwrap_or(&id)});
                if !preview {
                    request["planId"] = text(b, "preflightToken")?.into();
                }
                let mut result = self.post("siteReplication:removeSites", request).await?;
                if preview {
                    result["preflightToken"] = text(&result["response"], "planId")?.into();
                    result["operationId"] = uuid::Uuid::new_v4().to_string().into();
                }
                Ok(result)
            }
            _ => Err(t.unsupported()),
        }
    }
}
