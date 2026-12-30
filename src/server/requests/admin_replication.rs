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

/// Request payload for pointing a bucket's replication at a remote target.
#[derive(Serialize, Deserialize, JsonSchema, Clone)]
pub struct AdminSetRemoteTargetRequest {
    #[schemars(description = "Name of the local source bucket that replicates into the target")]
    pub bucket_name: String,
    #[serde(default)]
    #[schemars(
        description = "Remote endpoint, e.g. https://peer.example.com:9000. Required on creation and when replacing the connection"
    )]
    pub endpoint: String,
    #[serde(default)]
    #[schemars(
        description = "Remote destination bucket. Required on creation and when replacing the connection"
    )]
    pub target_bucket: String,
    #[schemars(
        description = "What the target serves: replication (bucket replication destination, default) or ilm (lifecycle transition destination)"
    )]
    pub target_type: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Remote access key. Required on creation and when replacing the connection"
    )]
    pub access_key: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Remote secret key. Required on creation and when replacing the connection; never echoed back"
    )]
    pub secret_key: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional session token of the remote credentials")]
    pub session_token: Option<String>,
    #[serde(default)]
    #[schemars(description = "ARN of the target to update; required when update is true")]
    pub arn: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Update the target named by arn. Omit all connection fields for a sync, proxy, bandwidth, or path-only update. Changing the connection requires its endpoint, target bucket, access key and secret key (default false)"
    )]
    pub update: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Connect over HTTPS. When omitted, defaults to true for an https:// endpoint and false otherwise"
    )]
    pub secure: Option<bool>,
    #[serde(default)]
    #[schemars(description = "Optional proxy path style of the remote endpoint: auto, on, or off")]
    pub path: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional region of the remote deployment (creation only)")]
    pub region: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional replication bandwidth limit in bytes per second")]
    pub bandwidth_limit: Option<i64>,
    #[serde(default)]
    #[schemars(
        description = "Synchronous replication: answer the write only after the remote copy exists (default false)"
    )]
    pub replication_sync: Option<bool>,
    #[serde(default)]
    #[schemars(description = "Optional storage class used for the remote writes (creation only)")]
    pub storage_class: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Skip the remote TLS certificate verification (HTTPS targets only, default false)"
    )]
    pub skip_tls_verify: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Optional PEM bundle of a private CA to trust for the remote TLS connection (HTTPS targets only)"
    )]
    pub ca_cert_pem: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Do not proxy GET/HEAD reads for missing objects from this target (default false)"
    )]
    pub disable_proxy: Option<bool>,
}

/// Request payload for removing a bucket's remote replication target.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminRemoveRemoteTargetRequest {
    #[schemars(description = "Name of the local source bucket the target belongs to")]
    pub bucket_name: String,
    #[schemars(
        description = "ARN of the remote target to remove, as admin_set_remote_target or admin_list_remote_targets reported it"
    )]
    pub arn: String,
}

/// Request payload for a replication diff.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminReplicationDiffRequest {
    #[schemars(description = "Name of the replicated bucket")]
    pub bucket_name: String,
    #[serde(default)]
    #[schemars(description = "Optional prefix to narrow the scan to, e.g. reports/2026/")]
    pub prefix: Option<String>,
}

/// Request payload naming one site-replication repair operation or site status query.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSiteReplicationRepairStatusRequest {
    #[serde(default)]
    #[schemars(
        description = "Optional operation ID (a UUID) of a specific repair to look up. Omit to query the canonical V5 siteReplication/repairStatus resource."
    )]
    pub operation_id: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional site resource name filter (e.g. 'replicationSites/<uuid>') when querying siteReplication/repairStatus."
    )]
    pub site: Option<String>,
}

/// Request payload for one site-replication resync operation against a peer.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSiteReplicationResyncRequest {
    #[schemars(
        description = "Deployment ID of the peer site to resynchronize against (see admin_site_replication_info); resyncing to this site itself is refused"
    )]
    pub deployment_id: String,
    #[schemars(
        description = "Resync operation: 'start' resynchronizes every bucket of this site to the peer, 'cancel' stops an active resync, 'status' reports the current resync"
    )]
    pub operation: String,
    #[serde(default)]
    #[schemars(
        description = "Opaque nextContinuationToken from the previous resync status page (status only)"
    )]
    pub continuation_token: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Maximum bucket outcomes per status page (1–1000; server default: 100)"
    )]
    pub limit: Option<u16>,
}

/// Request payload for the site-replication repair workflow.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminSiteReplicationRepairRequest {
    #[schemars(
        description = "'dry-run' plans the repair and reports a preflight token without changing anything, or 'execute' repairs the metadata after a dry-run"
    )]
    pub mode: String,
    #[serde(default)]
    #[schemars(
        description = "Preflight token from the dry-run answer (required for 'execute'; not accepted by 'dry-run')"
    )]
    pub preflight_token: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Caller-generated UUID required for execute. Keep it for admin_site_replication_repair_status if the response is lost; omit for dry-run"
    )]
    pub operation_id: Option<String>,
}

/// One site entry in a site-replication add request.
#[derive(Serialize, Deserialize, JsonSchema, Clone)]
pub struct AdminSiteReplicationPeerSite {
    #[schemars(description = "The peer's dedicated RustFS management endpoint URL")]
    pub admin_endpoint: String,
    #[serde(default)]
    #[schemars(description = "Human-readable site name, e.g. 'site-a'")]
    pub name: String,
    #[schemars(
        description = "Site endpoint URL, e.g. 'https://site-b.example.com:9000' (sent as 'endpoints' on the wire)"
    )]
    pub endpoint: String,
    #[serde(default)]
    #[schemars(
        description = "Admin access key for this peer site (required for remote sites; omit for the local site)"
    )]
    pub access_key: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Admin secret key for this peer site (required for remote sites; omit for the local site)"
    )]
    pub secret_key: Option<String>,
    #[serde(default)]
    #[schemars(description = "Skip TLS certificate verification when connecting to this peer")]
    pub skip_tls_verify: bool,
    #[serde(default)]
    #[schemars(
        description = "Custom CA certificate PEM bundle used to verify this peer's TLS certificate"
    )]
    pub ca_cert_pem: Option<String>,
}

impl std::fmt::Debug for AdminSiteReplicationPeerSite {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdminSiteReplicationPeerSite")
            .field("name", &self.name)
            .field("endpoint", &self.endpoint)
            .field(
                "access_key",
                &self.access_key.as_ref().map(|_| "[redacted]"),
            )
            .field(
                "secret_key",
                &self.secret_key.as_ref().map(|_| "[redacted]"),
            )
            .field("skip_tls_verify", &self.skip_tls_verify)
            .field(
                "has_custom_ca",
                &self
                    .ca_cert_pem
                    .as_deref()
                    .is_some_and(|pem| !pem.trim().is_empty()),
            )
            .finish()
    }
}

/// Request payload for adding sites to site replication.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSiteReplicationAddRequest {
    #[schemars(
        description = "Peer sites to configure for site replication (at least one remote site with credentials; the server injects the local site if omitted)"
    )]
    pub sites: Vec<AdminSiteReplicationPeerSite>,
    #[serde(default)]
    #[schemars(
        description = "Enable ILM expiry rule replication across the added sites (default false)"
    )]
    pub replicate_ilm_expiry: bool,
}

impl std::fmt::Debug for AdminSiteReplicationAddRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdminSiteReplicationAddRequest")
            .field("sites", &self.sites)
            .field("replicate_ilm_expiry", &self.replicate_ilm_expiry)
            .finish()
    }
}

/// Request payload for editing an existing site-replication peer configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSiteReplicationEditRequest {
    #[serde(default)]
    #[schemars(
        description = "Deployment ID of the existing peer. Required when changing its endpoint"
    )]
    pub deployment_id: Option<String>,
    #[serde(default)]
    #[schemars(description = "Updated site name (omitting preserves the stored name)")]
    pub name: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Current site endpoint if deployment_id is omitted. With deployment_id, this may be the new endpoint"
    )]
    pub endpoint: Option<String>,
    #[serde(default)]
    #[schemars(description = "Sync state override for this peer: 'enable' or 'disable'")]
    pub sync: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Default per-bucket replication bandwidth limit in bytes/sec (0 disables throttling)"
    )]
    pub default_bandwidth_limit: Option<u64>,
    #[serde(default)]
    #[schemars(description = "Object naming mode for this peer")]
    pub object_naming_mode: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Override TLS verification skip for this peer (omit to preserve current setting)"
    )]
    pub skip_tls_verify: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Override custom CA certificate PEM bundle for this peer (omit to preserve current setting)"
    )]
    pub ca_cert_pem: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Cluster-wide ILM expiry replication toggle: true enables, false disables, omit leaves unchanged"
    )]
    pub ilm_expiry_replication: Option<bool>,
}

impl std::fmt::Debug for AdminSiteReplicationEditRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdminSiteReplicationEditRequest")
            .field("deployment_id", &self.deployment_id)
            .field("name", &self.name)
            .field("endpoint", &self.endpoint)
            .field("sync", &self.sync)
            .field("default_bandwidth_limit", &self.default_bandwidth_limit)
            .field("object_naming_mode", &self.object_naming_mode)
            .field("skip_tls_verify", &self.skip_tls_verify)
            .field(
                "ca_cert_pem",
                &self.ca_cert_pem.as_ref().map(|_| "[redacted]"),
            )
            .field("ilm_expiry_replication", &self.ilm_expiry_replication)
            .finish()
    }
}

/// Request payload for removing sites from site replication (legacy v1 or durable v2).
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminSiteReplicationRemoveRequest {
    #[serde(default)]
    #[schemars(description = "Use 'dry-run' before 'execute' for durable removal.")]
    pub mode: Option<String>,
    #[serde(default)]
    #[schemars(description = "Site names to remove from replication")]
    pub sites: Vec<String>,
    #[serde(default)]
    #[schemars(description = "Remove all sites from site replication (default false)")]
    pub all: bool,
    #[serde(default)]
    #[schemars(
        description = "Sites to mark as decommissioned during durable remove-v2 (only valid when mode is set)"
    )]
    pub decommissioned_sites: Vec<String>,
    #[serde(default)]
    #[schemars(
        description = "Operation ID from the dry-run answer (required for mode 'execute'; only valid for remove-v2)"
    )]
    pub operation_id: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Preflight token from the dry-run answer (required for mode 'execute'; not accepted by 'dry-run')"
    )]
    pub preflight_token: Option<String>,
}

/// Request payload for checking durable site-replication removal v2 capabilities.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSiteReplicationRemoveCapabilitiesRequest {
    #[serde(default)]
    #[schemars(
        description = "Set true to query only the receiving node instead of probing every node in the local site (default false)"
    )]
    pub local: bool,
}

/// One peer entry in a direct site-replication state edit request.
#[derive(Serialize, Deserialize, JsonSchema, Clone)]
pub struct AdminSiteReplicationStatePeer {
    #[serde(default)]
    #[schemars(
        description = "Site endpoint URL. Required for a new deployment. Omit to use the current endpoint for an existing deployment"
    )]
    pub endpoint: String,
    #[serde(default)]
    #[schemars(description = "Human-readable site name for a new deployment entry")]
    pub name: String,
    #[serde(default)]
    #[schemars(description = "Deployment ID (defaults to the map key when omitted)")]
    pub deployment_id: String,
    #[serde(default)]
    #[schemars(description = "Sync state for a new deployment entry: enable or disable")]
    pub sync: Option<String>,
    #[schemars(description = "Required ILM expiry replication setting for this deployment")]
    pub replicate_ilm_expiry: bool,
    #[serde(default)]
    #[schemars(description = "Object naming mode for a new deployment entry")]
    pub object_naming_mode: Option<String>,
    #[serde(default)]
    #[schemars(description = "Skip TLS verification for a new deployment entry")]
    pub skip_tls_verify: bool,
    #[serde(default)]
    #[schemars(description = "Custom CA certificate PEM bundle for a new deployment entry")]
    pub ca_cert_pem: Option<String>,
}

impl std::fmt::Debug for AdminSiteReplicationStatePeer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdminSiteReplicationStatePeer")
            .field("endpoint", &self.endpoint)
            .field("name", &self.name)
            .field("deployment_id", &self.deployment_id)
            .field("sync", &self.sync)
            .field("replicate_ilm_expiry", &self.replicate_ilm_expiry)
            .field("object_naming_mode", &self.object_naming_mode)
            .field("skip_tls_verify", &self.skip_tls_verify)
            .field(
                "ca_cert_pem",
                &self.ca_cert_pem.as_ref().map(|_| "[redacted]"),
            )
            .finish()
    }
}

/// Request payload for directly editing the site-replication state map.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminSiteReplicationStateEditRequest {
    #[schemars(
        description = "Map of deployment IDs to explicit ILM expiry settings. Existing peers update only that flag; use admin_site_replication_edit for other settings"
    )]
    pub peers: std::collections::BTreeMap<String, AdminSiteReplicationStatePeer>,
    #[schemars(description = "Exact topology etag from admin_site_replication_info")]
    pub etag: String,
    #[schemars(description = "Human-readable reason for changing the per-peer flags")]
    pub reason: String,
}

impl std::fmt::Debug for AdminSiteReplicationStateEditRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdminSiteReplicationStateEditRequest")
            .field("peers", &self.peers)
            .field("etag", &self.etag)
            .finish()
    }
}
