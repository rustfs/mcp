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

fn status(s: &str) -> Result<&'static str> {
    match s {
        "enabled" => Ok("enable"),
        "disabled" => Ok("disable"),
        _ => bail!("Invalid account status"),
    }
}

fn user(mut row: Value) -> Value {
    for (field, target, prefix) in [
        ("policies", "policyName", "policies/"),
        ("groupNames", "memberOf", "groups/"),
    ] {
        if let Some(items) = row[field].as_array() {
            let names: Vec<_> = items
                .iter()
                .filter_map(Value::as_str)
                .map(|s| s.strip_prefix(prefix).unwrap_or(s))
                .collect();
            row[target] = if target == "policyName" {
                json!(names.join(","))
            } else {
                json!(names)
            };
        }
    }
    row
}

fn account(mut row: Value) -> Value {
    if let Some(parent) = row["parent"].as_str() {
        row["parentUser"] = json!(parent.strip_prefix("users/").unwrap_or(parent));
    }
    if let Some(enabled) = row["enabled"].as_bool() {
        row["accountStatus"] = json!(if enabled { "enabled" } else { "disabled" });
    }
    alias(
        row,
        &[
            ("expireTime", "expiration"),
            ("displayName", "name"),
            ("kind", "userType"),
            ("provider", "userProvider"),
        ],
    )
}

impl AdminClient {
    async fn bindings(&self, t: &Tool<'_>) -> Result<Value> {
        let b = &t.body;
        let (principal, policies, action) = if t.route == "set-user-or-group-policy" {
            let kind = if t.required("isGroup")? == "true" {
                "groups"
            } else {
                "users"
            };
            let names = t
                .required("policyName")?
                .split(',')
                .map(|s| format!("policies/{s}"))
                .collect::<Vec<_>>();
            (
                format!("{kind}/{}", t.required("userOrGroup")?),
                names,
                "replace",
            )
        } else {
            let principal = if let Some(group) = b["group"].as_str() {
                format!("groups/{group}")
            } else {
                format!("users/{}", text(b, "user")?)
            };
            let policies = b["policies"]
                .as_array()
                .context("Missing policies")?
                .iter()
                .filter_map(Value::as_str)
                .map(|s| format!("policies/{s}"))
                .collect();
            (
                principal,
                policies,
                t.route.rsplit('/').next().unwrap_or_default(),
            )
        };
        ensure!(
            matches!(action, "replace" | "attach" | "detach"),
            "Invalid policy action"
        );
        let before = self
            .post("policyBindings:search", json!({"principals":[principal]}))
            .await?;
        let row = &before["policyBindings"][0];
        ensure!(
            row["principal"] == principal,
            "Missing requested policy binding"
        );
        let mut result = self
            .post(
                &format!("policyBindings:{action}"),
                json!({"principal":principal,"policies":policies,"etag":text(row,"etag")?}),
            )
            .await?;
        let previous = row["policies"]
            .as_array()
            .context("Missing current policy list")?;
        if action != "replace" {
            result[if action == "attach" {
                "policiesAttached"
            } else {
                "policiesDetached"
            }] = json!(
                policies
                    .iter()
                    .filter(|p| previous.iter().any(|v| v == *p) == (action == "detach"))
                    .filter_map(|p| p.strip_prefix("policies/"))
                    .collect::<Vec<_>>()
            );
        }
        Ok(result)
    }

    async fn update_group_members(&self, body: &Value) -> Result<Value> {
        let group = text(body, "group")?;
        let path = format!("groups/{}", segment(group)?);
        let remove = body["isRemove"] == true;
        let members = body["members"]
            .as_array()
            .filter(|members| !members.is_empty())
            .context("Missing group members")?
            .iter()
            .map(|member| {
                let user = member.as_str().context("Invalid group member")?;
                segment(user)?;
                Ok(format!("users/{user}"))
            })
            .collect::<Result<Vec<_>>>()?;
        let Some(row) = self.lookup(&path).await? else {
            ensure!(!remove, "Group not found");
            return self
                .post(
                    &query("groups", "groupId", group),
                    json!({"members": members}),
                )
                .await;
        };
        let action = if remove {
            "removeMembers"
        } else {
            "addMembers"
        };
        self.post(
            &format!("{path}:{action}"),
            json!({"etag": text(&row, "etag")?, "members": members}),
        )
        .await
    }

    pub(super) async fn iam(&self, t: &Tool<'_>) -> Result<Value> {
        let b = &t.body;
        match t.route {
            "revoke-tokens/openid" => {
                let mut body=json!({"reason":t.required("reason")?,"requestId":uuid::Uuid::new_v4().to_string()});
                if let Some(user)=t.param("user"){
                    segment(&user)?;
                    body["principal"]=format!("users/{user}").into();
                }
                self.action(&format!("identityProviders/oidc:{}", t.id("providerId")?), "revokeTokens", body).await
            }
            "account/info"|"account/mfa"|"is-admin"=>{
                let endpoint=match t.route{"account/info"=>"account","is-admin"=>"account/adminStatus",_=>"account/mfa"};
                Ok(alias(self.read(endpoint).await?,&[("accessKey","access_key"),("identityType","identity_type"),("isAdmin","is_admin"),("memberOf","member_of"),("activatedAt","activated_at"),("remainingCodes","recovery_codes_remaining")]))
            }
            "account/password"=>Ok(alias(self.post("account:changePassword",json!({"currentSecretKey":b["current_secret_key"],"newSecretKey":b["new_secret_key"]})).await?,&[("sessionsRevoked","sessions_revoked")])),
            "account/permissions"=>{
                let mut out=self.post("account:checkPermissions",b.clone()).await?;
                for item in out["results"].as_array_mut().context("Missing permission results")?{
                    item["decision"]=text(item,"decision")?.to_ascii_lowercase().into();
                }
                Ok(out)
            }
            "user/mfa"=>{
                let name=format!("users/{}",t.id("accessKey")?);
                if t.method=="GET"{return Ok(alias(self.read(&format!("{name}/mfa")).await?,&[("activatedAt","activated_at")]))}
                let etag=self.etag(&format!("{name}/mfa")).await?;
                self.post(&format!("{name}:resetMfa"),json!({"etag":etag,"reason":"MCP admin_reset_user_mfa"})).await
            }
            "list-users"|"list-canned-policies"|"groups"=>{
                let collection=match t.route{"list-users"=>"users","groups"=>"groups",_=>"policies"};
                let rows=self.pages(collection,collection).await?;
                let mut out=json!({});
                let mut names=Vec::new();
                for row in rows{
                    let name=child(&row,collection)?.to_owned();
                    if collection=="groups"{names.push(name)}else{out[&name]=user(row);}
                }
                Ok(if collection=="groups"{json!(names)}else{out})
            }
            "user-info"=>Ok(user(self.read(&format!("users/{}?view=DETAIL",t.id("accessKey")?)).await?)),
            "remove-user"=>self.delete(&format!("users/{}",t.id("accessKey")?)).await,
            "set-user-secret-key"=>self.action(&format!("users/{}",t.id("accessKey")?),"resetSecret",json!({"newSecretKey":b["secret_key"]})).await,
            "set-user-status"=>self.action(&format!("users/{}",t.id("accessKey")?),status(&t.required("status")?)?,json!({})).await,
            "add-user"=>{
                ensure!(b["status"]=="enabled","Admin V5 only creates enabled users. No user was created.");
                self.post(&query("users","userId",&t.required("accessKey")?),json!({"secretKey":b["secretKey"]})).await
            }
            "group"=>Ok(alias(self.read(&format!("groups/{}",t.id("group")?)).await?,&[("status","groupStatus"),("policies","policy")])),
            "set-group-status"=> self.action(&format!("groups/{}",t.id("group")?),status(&t.required("status")?)?,json!({})).await,
            "update-group-members" => self.update_group_members(b).await,
            route if route.starts_with("group/")=>self.delete(&format!("groups/{}",&route[6..])).await,
            "info-canned-policy"=>self.read(&format!("policies/{}",t.id("name")?)).await,
            "remove-canned-policy"=>self.delete(&format!("policies/{}",t.id("name")?)).await,
            "add-canned-policy"=>{
                let path=format!("policies/{}",t.id("name")?);
                if let Some(prior)=self.lookup(&path).await?{
                    self.patch(&path,"document",json!({"name":text(&prior,"name")?,"etag":text(&prior,"etag")?,"document":b})).await
                }else{self.post(&query("policies","policyId",&t.required("name")?),json!({"document":b})).await}
            }
            "set-user-or-group-policy"|"idp/builtin/policy/attach"|"idp/builtin/policy/detach"=>self.bindings(t).await,
            "list-service-accounts"=>{
                let path=t.param("user").map(|u|query("serviceAccounts","parent",&format!("users/{u}"))).unwrap_or_else(||"serviceAccounts".into());
                Ok(json!({"accounts":self.pages(&path,"serviceAccounts").await?.into_iter().map(account).collect::<Vec<_>>()}))
            }
            "add-service-account"=>{
                let user=if let Some(id)=b["targetUser"].as_str(){id.to_owned()}else{text(&self.read("account").await?,"accessKey")?.to_owned()};
                let mut body=json!({"parent":format!("users/{user}")});
                for (old,new) in [("name","displayName"),("policy","policy"),("description","description")]{
                    if let Some(field)=b.get(old){body[new]=field.clone();}
                }
                let answer=self.post("serviceAccounts:issue",body).await?;
                Ok(json!({"credentials":{"accessKey":text(&answer["serviceAccount"],"accessKey")?,"secretKey":text(&answer,"secretKey")?}}))
            }
            "delete-service-account"=>self.delete(&format!("serviceAccounts/{}",t.id("accessKey")?)).await,
            "update-service-account"=>{
                let path=format!("serviceAccounts/{}",t.id("accessKey")?);
                if let Some(secret)=b.get("newSecretKey"){
                    ensure!(b.as_object().is_some_and(|m|m.len()==1),"Secret rotation must be submitted separately from other service account changes");
                    return self.action(&path,"rotateSecret",json!({"newSecretKey":secret})).await
                }
                let current=self.read(&path).await?;
                let mut body=json!({"name":text(&current,"name")?,"etag":text(&current,"etag")?});
                let mut fields=Vec::new();
                for (old,new) in [("newStatus","enabled"),("newDescription","description"),("newName","displayName"),("newPolicy","policy")]{
                    if let Some(field)=b.get(old){fields.push(new);body[new]=if new=="enabled"{json!(field=="enabled")}else{field.clone()};}
                }
                self.patch(&path,&fields.join(","),body).await
            }
            "info-service-account"|"temporary-account-info"|"info-access-key"=>{
                let resource=match t.route{"info-service-account"=>"serviceAccounts","temporary-account-info"=>"temporaryAccounts",_=>"accessKeys"};
                Ok(account(self.read(&format!("{resource}/{}",t.id("accessKey")?)).await?))
            }
            _=>self.identity(t).await,
        }
    }
}

impl AdminClient {
    async fn search(&self, path: &str, mut body: Value, field: &str) -> Result<Vec<Value>> {
        let mut rows = Vec::new();
        let mut seen = HashSet::new();
        let mut remaining = MAX_BODY;
        loop {
            let (mut page, page_bytes) = self.v5_with_size("POST", path, Some(&body)).await?;
            remaining = remaining
                .checked_sub(page_bytes)
                .context("Combined Admin V5 pages exceed the response limit")?;
            rows.append(
                page[field]
                    .as_array_mut()
                    .context("Missing search results")?,
            );
            let Some(token) = page.get("nextPageToken") else {
                return Ok(rows);
            };
            let token = token.as_str().context("Invalid search token")?;
            if token.is_empty() {
                return Ok(rows);
            }
            ensure!(
                seen.len() < 1024 && seen.insert(token.to_owned()),
                "Repeated or excessive search pagination"
            );
            body["pageToken"] = token.into();
        }
    }

    async fn identity(&self, t: &Tool<'_>) -> Result<Value> {
        let parts = t.route.split('/').collect::<Vec<_>>();
        let b = &t.body;
        match parts.as_slice() {
            ["list-access-keys-bulk"]
            | ["idp", _, "list-access-keys-bulk" | "list-access-keys"] => {
                let provider = parts.get(1).copied().unwrap_or("builtin");
                let principals = url::form_urlencoded::parse(t.query.as_bytes())
                    .filter(|(k, _)| k == "users" || k == "userDN")
                    .map(|(_, v)| v.into_owned())
                    .collect::<Vec<_>>();
                let kind = t.param("listType").unwrap_or_else(|| "all".into());
                let mut out = json!({});
                if kind == "users-only"
                    && provider == "builtin"
                    && t.param("all").as_deref() == Some("true")
                {
                    for row in self.pages("users", "users").await? {
                        out[child(&row, "users")?] = json!({});
                    }
                    return Ok(out);
                }
                let keys = if principals.is_empty() && t.param("all").is_none() {
                    self.pages(&query("accessKeys", "provider", provider), "accessKeys")
                        .await?
                } else {
                    self.search(
                        "accessKeys:search",
                        json!({"provider":provider,"principals":principals}),
                        "accessKeys",
                    )
                    .await?
                };
                for key in keys {
                    let user = text(&key, "parent")?.to_owned();
                    if out.get(&user).is_none() {
                        out[&user] = json!({"serviceAccounts":[],"stsKeys":[]});
                    }
                    let field = match text(&key, "kind")? {
                        "STS" if kind == "all" || kind == "sts-only" => "stsKeys",
                        "SERVICE_ACCOUNT" if kind == "all" || kind == "svcacc-only" => {
                            "serviceAccounts"
                        }
                        _ => continue,
                    };
                    let id = child(&key, "accessKeys")?.to_owned();
                    let mut value = key;
                    value["accessKey"] = id.into();
                    out[&user][field]
                        .as_array_mut()
                        .context("Invalid key list")?
                        .push(value);
                }
                if t.route == "idp/ldap/list-access-keys" {
                    return Ok(out
                        .as_object_mut()
                        .and_then(|obj| obj.values_mut().next())
                        .map(Value::take)
                        .unwrap_or_else(|| json!({"serviceAccounts":[],"stsKeys":[]})));
                }
                Ok(out)
            }
            ["idp", provider, "policy-entities"] => {
                let mut request = json!({"provider":provider});
                let mut principals = vec![];
                let mut policies = vec![];
                for (k, v) in url::form_urlencoded::parse(t.query.as_bytes()) {
                    match k.as_ref() {
                        "user" | "group" => principals.push(format!("{k}s/{v}")),
                        "policy" => policies.push(format!("policies/{v}")),
                        _ => return Err(t.unsupported()),
                    }
                }
                if !principals.is_empty() {
                    request["principals"] = json!(principals);
                }
                if !policies.is_empty() {
                    request["policies"] = json!(policies);
                }
                let values = self
                    .search("policyBindings:search", request, "policyBindings")
                    .await?;
                let mut users = vec![];
                let mut groups = vec![];
                let mut policies = std::collections::BTreeMap::new();
                for binding in values {
                    let principal = text(&binding, "principal")?;
                    let (kind, name) = principal
                        .split_once('/')
                        .context("Missing principal type")?;
                    ensure!(
                        matches!(kind, "users" | "groups"),
                        "Unexpected principal type"
                    );
                    let mut names = vec![];
                    for policy in binding["policies"].as_array().context("Missing policies")? {
                        let id = policy
                            .as_str()
                            .and_then(|s| s.strip_prefix("policies/"))
                            .context("Missing policy id")?;
                        names.push(id);
                        let mapping = policies
                            .entry(id.to_owned())
                            .or_insert_with(|| json!({"policy":id,"users":[],"groups":[]}));
                        mapping[kind]
                            .as_array_mut()
                            .context("Missing binding list")?
                            .push(json!(name));
                    }
                    if kind == "users" {
                        users.push(json!({"user":name,"policies":names}));
                    } else {
                        groups.push(json!({"group":name,"policies":names}));
                    }
                }
                Ok(
                    json!({"userMappings":users,"groupMappings":groups,"policyMappings":policies.into_values().collect::<Vec<_>>()}),
                )
            }
            ["oidc", "providers" | "config"] | ["idp-config", _] => {
                let kind = if parts[1] == "ldap" { "LDAP" } else { "OIDC" };
                let rows = self
                    .pages(
                        &query("identityProviders", "providerType", kind),
                        "identityProviders",
                    )
                    .await?;
                if t.route == "oidc/providers" {
                    let visible=rows.iter().filter(|v|v["enabled"]==true && v["settings"]["hideFromUi"]!=true).map(|v|json!({"provider_id":v["name"].as_str().and_then(|s|s.strip_prefix("identityProviders/oidc:")),"display_name":v["settings"]["displayName"]})).collect::<Vec<_>>();
                    return Ok(json!(visible));
                }
                Ok(if parts[0] == "oidc" {
                    json!({"providers":rows})
                } else {
                    json!({"idp":rows})
                })
            }
            ["oidc", "config", _] | ["idp-config", _, _] | ["oidc", "validate"] => {
                let id = parts.get(2).copied().unwrap_or_default();
                let kind = if parts[1] == "ldap" { "ldap" } else { "oidc" };
                let path = format!("identityProviders/{kind}:{id}");
                if t.method == "GET" {
                    return self.read(&path).await;
                }
                if kind == "ldap" {
                    return Err(t.unsupported());
                }
                if t.method == "DELETE" {
                    return self.delete(&path).await;
                }
                let mut settings = json!({});
                let mut request = json!({});
                for (k, v) in b.as_object().context("Missing provider settings")? {
                    match k.as_str() {
                        "client_secret" | "clientSecret" => request["credentials"] = v.clone(),
                        "provider_id" => {}
                        _ => {
                            let mut name = String::new();
                            for (n, part) in k.split('_').enumerate() {
                                let mut chars = part.chars();
                                if n > 0
                                    && let Some(c) = chars.next()
                                {
                                    name.push(c.to_ascii_uppercase());
                                }
                                name.extend(chars);
                            }
                            settings[name] = v.clone();
                        }
                    }
                }
                request["settings"] = settings;
                if parts[1] == "validate" {
                    request["providerType"] = "OIDC".into();
                    return self.post("identityProviders:validate", request).await;
                }
                if let Some(current) = self.lookup(&path).await? {
                    request["name"] = text(&current, "name")?.into();
                    request["etag"] = text(&current, "etag")?.into();
                    let mut mask = vec!["settings"];
                    if request.get("credentials").is_some() {
                        mask.push("credentials");
                    }
                    if let Some(enabled) = request["settings"]
                        .as_object_mut()
                        .and_then(|m| m.remove("enabled"))
                    {
                        request["enabled"] = enabled;
                        mask.push("enabled");
                    }
                    self.patch(&path, &mask.join(","), request).await
                } else {
                    request["providerType"] = "OIDC".into();
                    self.post(&query("identityProviders", "providerId", id), request)
                        .await
                }
            }
            _ => Err(t.unsupported()),
        }
    }
}
