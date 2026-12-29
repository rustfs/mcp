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

/// Request payload for setting the module switches.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSetModuleSwitchesRequest {
    #[schemars(description = "Whether the event notification module is enabled")]
    pub notify_enabled: bool,
    #[schemars(description = "Whether the audit module is enabled")]
    pub audit_enabled: bool,
}

/// Request payload for setting the deployment-wide storage-unit preference.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSetStorageUnitsRequest {
    #[schemars(
        description = "Capacity display unit for the whole deployment: \"binary\" (1024-based, KiB/MiB/GiB) or \"decimal\" (1000-based, kB/MB/GB)"
    )]
    pub mode: String,
}

/// Request payload naming one server config subsystem (with an optional
/// target) for a read.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminGetConfigKvRequest {
    #[schemars(
        description = "Subsystem to read, optionally with a named target: \"notify_webhook\" or \"notify_webhook:primary\" (the default target when no :target is given); admin_help_config_kv lists the subsystems"
    )]
    pub key: String,
}

/// Request payload for setting server config entries of one subsystem.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSetConfigKvRequest {
    #[schemars(
        description = "Subsystem to change, e.g. notify_webhook or scanner; unknown subsystems or keys are refused"
    )]
    pub subsystem: String,
    #[serde(default)]
    #[schemars(
        description = "Named target of a multi-target subsystem, e.g. primary to change notify_webhook:primary (default: the subsystem's default target)"
    )]
    pub target: Option<String>,
    #[schemars(
        description = "Entries to set as key/value pairs, e.g. {\"enable\": \"on\", \"endpoint\": \"http://host:8080/rustfs\"}; values are sent as quoted strings, existing entries with the same key are replaced"
    )]
    pub settings: std::collections::BTreeMap<String, String>,
}

/// Request payload for deleting server config entries.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminDeleteConfigKvRequest {
    #[schemars(description = "Subsystem to change, e.g. notify_webhook")]
    pub subsystem: String,
    #[serde(default)]
    #[schemars(
        description = "Named target of a multi-target subsystem (default: the subsystem's default target)"
    )]
    pub target: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Keys to delete from the target; omit or send an empty list to delete the whole target, every entry it has included"
    )]
    pub keys: Option<Vec<String>>,
}

/// Request payload for the config help read.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminHelpConfigKvRequest {
    #[serde(default)]
    #[schemars(
        description = "Subsystem to describe, e.g. notify_webhook (default: list the subsystems this server takes)"
    )]
    pub sub_system: Option<String>,
    #[serde(default)]
    #[schemars(description = "Single key of the subsystem to describe (needs sub_system)")]
    pub key: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Set true to name the RUSTFS_... environment variables the entries map to instead of the config keys"
    )]
    pub env: bool,
}

/// Request payload for listing the server config history.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminListConfigHistoryRequest {
    #[serde(default = "default_config_history_count")]
    #[schemars(description = "How many of the most recent entries to return (default: 10)")]
    pub count: u32,
}

fn default_config_history_count() -> u32 {
    10
}

/// Request payload naming one server config history entry.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminConfigHistoryIdRequest {
    #[schemars(
        description = "RestoreID of the history entry, from admin_list_config_history; admin_clear_config_history also takes \"all\" for every entry"
    )]
    pub restore_id: String,
}

/// Request payload for importing server configuration directives.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSetConfigRequest {
    #[schemars(
        description = "One configuration directive per line, e.g. scanner cycle=61. Omitted ordinary settings reset to defaults. RustFS preserves notification and audit targets and LDAP settings. Omit those sections and never submit *redacted* placeholders."
    )]
    pub config: String,
}

/// Request payload naming a notification or audit target instance.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminTargetNameRequest {
    #[schemars(
        description = "Target type: notify_webhook, notify_amqp, notify_kafka, notify_mqtt, notify_mysql, notify_nats, notify_postgres, notify_redis, or notify_pulsar (audit targets use the audit_ prefix: audit_webhook, audit_kafka, audit_mqtt, audit_amqp, audit_nats, audit_pulsar)"
    )]
    pub target_type: String,
    #[schemars(description = "Name of the target instance, e.g. primary-hook")]
    pub target_name: String,
}

/// Request payload for configuring a notification or audit target instance.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSetTargetRequest {
    #[schemars(
        description = "Target type: notify_webhook, notify_amqp, notify_kafka, notify_mqtt, notify_mysql, notify_nats, notify_postgres, notify_redis, or notify_pulsar (audit targets use the audit_ prefix: audit_webhook, audit_kafka, audit_mqtt, audit_amqp, audit_nats, audit_pulsar)"
    )]
    pub target_type: String,
    #[schemars(
        description = "Name of the target instance to create or replace, e.g. primary-hook"
    )]
    pub target_name: String,
    #[schemars(
        description = "Configuration of the target as key/value pairs, e.g. {\"endpoint\": \"http://127.0.0.1:3000/hook\", \"auth_token\": \"...\"}; the server enables the target and validates the keys. Values are sent to the server once and are not echoed back"
    )]
    pub key_values: std::collections::BTreeMap<String, String>,
}

/// Request payload for publishing a TLS server certificate and private key.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminPublishTlsCertificateRequest {
    #[schemars(
        description = "Expected target_revision from admin_list_tls_certificates for optimistic concurrency"
    )]
    pub expected_target_revision: String,
    #[schemars(description = "Non-nil UUID identifying this certificate issuance")]
    pub issuance_id: String,
    #[schemars(description = "PEM-encoded leaf certificate (and optional chain)")]
    pub certificate_pem: String,
    #[schemars(
        description = "PEM-encoded private key matching the leaf certificate (sent once and never echoed back)"
    )]
    pub private_key_pem: String,
    #[serde(default)]
    #[schemars(
        description = "Publication schema version (defaults to 'rustfs.tls-publish/v1alpha1')"
    )]
    pub schema_version: Option<String>,
    #[serde(default)]
    #[schemars(description = "Target resource ID (defaults to 'server-default')")]
    pub resource_id: Option<String>,
}

/// Request payload for enumerating the longest-held namespace locks.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminTopLocksRequest {
    #[serde(default)]
    #[schemars(description = "Maximum number of held locks to return, 1-10000 (default 1000)")]
    pub count: Option<u32>,
}

/// Request payload for force-releasing namespace locks.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminForceUnlockRequest {
    #[schemars(
        description = "Non-empty list of lock resources to force-release, each as 'bucket/object' or a bucket-only name"
    )]
    pub resources: Vec<String>,
}

/// Request payload for running an admin speedtest.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminSpeedtestRequest {
    #[serde(default)]
    #[schemars(
        description = "Specify drive for live per-drive throughput or net for the inter-node network probe"
    )]
    pub mode: Option<String>,
}
