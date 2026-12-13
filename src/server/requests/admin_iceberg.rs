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

/// Request payload for listing the deployment's table buckets: the S3
/// buckets are enumerated and each is probed through the admin table-catalog
/// API, and the buckets whose table-bucket metadata is enabled are listed.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminListTableBucketsRequest {
    #[serde(default)]
    #[schemars(description = "Only table buckets whose name starts with this prefix")]
    pub prefix: Option<String>,
    #[serde(default)]
    #[schemars(description = "At most this many table buckets in the answer, 1-1000")]
    pub max_buckets: Option<i32>,
}

/// Request payload for reading the Iceberg REST Catalog configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergGetConfigRequest {
    #[serde(default)]
    #[schemars(
        description = "Optional warehouse (table bucket) name to include as the catalog prefix in defaults"
    )]
    pub warehouse: Option<String>,
}

/// Request payload naming one Iceberg warehouse (table bucket).
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergWarehouseRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
}

/// Request payload for disabling or cleaning up an Iceberg warehouse (table bucket).
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergDeleteWarehouseRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[serde(default)]
    #[schemars(
        description = "Set true to also remove empty table-catalog metadata objects before disabling the warehouse (default: false)"
    )]
    pub cleanup: Option<bool>,
}

/// Request payload for listing Iceberg namespaces in a warehouse.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergListNamespacesRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[serde(default)]
    #[schemars(
        description = "Optional parent namespace to list direct children under (dot-separated or unit-separator-delimited, e.g. 'analytics' or 'analytics.daily')"
    )]
    pub parent: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Continuation token from a previous list response. Pass an empty string for the first page with the default page size"
    )]
    pub page_token: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional page size (positive integer, max 1000)")]
    pub page_size: Option<usize>,
}

/// Request payload for creating an Iceberg namespace.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergCreateNamespaceRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Non-empty list of namespace levels, e.g. ['analytics'] or ['analytics', 'daily']"
    )]
    pub namespace: Vec<String>,
    #[serde(default)]
    #[schemars(description = "Optional key-value properties to store on the namespace")]
    pub properties: Option<std::collections::BTreeMap<String, String>>,
}

/// Request payload naming one Iceberg namespace.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergNamespaceRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f', e.g. 'analytics.daily')"
    )]
    pub namespace: String,
}

/// Request payload for updating or removing Iceberg namespace properties.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergUpdateNamespacePropertiesRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[serde(default)]
    #[schemars(description = "Optional property keys to remove from the namespace")]
    pub removals: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(description = "Optional key-value properties to insert or overwrite")]
    pub updates: Option<std::collections::BTreeMap<String, String>>,
}

/// Request payload for listing Iceberg tables in a namespace.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergListTablesRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[serde(default)]
    #[schemars(
        description = "Continuation token from a previous list response. Pass an empty string for the first page with the default page size"
    )]
    pub page_token: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional page size (positive integer, max 1000)")]
    pub page_size: Option<usize>,
}

/// Request payload for creating an Iceberg table.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergCreateTableRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the table to create")]
    pub name: String,
    #[schemars(description = "Iceberg table schema as a JSON object")]
    pub schema: serde_json::Value,
    #[serde(default)]
    #[schemars(description = "Optional custom s3:// table location inside the warehouse")]
    pub location: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional Iceberg partition-spec JSON object")]
    pub partition_spec: Option<serde_json::Value>,
    #[serde(default)]
    #[schemars(description = "Optional Iceberg write-order (sort order) JSON object")]
    pub write_order: Option<serde_json::Value>,
    #[serde(default)]
    #[schemars(
        description = "Set true to stage table creation without publishing to the catalog (default: false)"
    )]
    pub stage_create: Option<bool>,
    #[serde(default)]
    #[schemars(description = "Optional key-value table properties")]
    pub properties: Option<std::collections::BTreeMap<String, String>>,
    #[serde(default)]
    #[schemars(
        description = "Optional 36-character hyphenated UUID for retrying this same request. Sent as Iceberg REST Idempotency-Key. Use only when the catalog config advertises idempotency-key-lifetime, and reuse it only for the same request within that lifetime."
    )]
    pub idempotency_key: Option<String>,
}

/// Request payload for loading an Iceberg table's metadata.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergGetTableRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the table")]
    pub table: String,
    #[serde(default)]
    #[schemars(
        description = "Optional snapshot filter: 'all' (default, return all snapshots) or 'refs' (only snapshots referenced by refs or current-snapshot-id)"
    )]
    pub snapshots: Option<String>,
}

/// Request payload for committing updates to an Iceberg table.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergCommitTableRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the table")]
    pub table: String,
    #[serde(default)]
    #[schemars(
        description = "Iceberg REST commit requirements (array of requirement objects); sent as [] if omitted on standard commits"
    )]
    pub requirements: Option<Vec<serde_json::Value>>,
    #[serde(default)]
    #[schemars(
        description = "Iceberg REST commit updates (array of update objects); sent as [] if omitted on standard commits"
    )]
    pub updates: Option<Vec<serde_json::Value>>,
    #[serde(default)]
    #[schemars(description = "Optional caller-supplied commit identifier")]
    pub commit_id: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional idempotency key for retrying a commit safely")]
    pub idempotency_key: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional commit operation label")]
    pub operation: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional expected version token for optimistic concurrency")]
    pub expected_version_token: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional expected current metadata-location")]
    pub expected_metadata_location: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional new metadata-location for a legacy pointer commit (mutually exclusive with non-empty requirements/updates)"
    )]
    pub new_metadata_location: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional writer identifier recorded with the commit")]
    pub writer: Option<String>,
}

/// Request payload for deleting an Iceberg table.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergDeleteTableRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the table to drop")]
    pub table: String,
    #[serde(default)]
    #[schemars(
        description = "Optional purgeRequested flag (RustFS currently rejects purgeRequested=true with 406)"
    )]
    pub purge_requested: Option<bool>,
}

/// Request payload for renaming an Iceberg table within a warehouse.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergRenameTableRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(description = "Source namespace levels, e.g. ['analytics']")]
    pub source_namespace: Vec<String>,
    #[schemars(description = "Current name of the table")]
    pub source_table: String,
    #[schemars(description = "Destination namespace levels, e.g. ['archive']")]
    pub destination_namespace: Vec<String>,
    #[schemars(description = "New name of the table")]
    pub destination_table: String,
}

/// Request payload for registering an existing Iceberg table metadata file.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergRegisterTableRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the table to register")]
    pub name: String,
    #[schemars(description = "s3:// URI of the existing Iceberg metadata JSON file")]
    pub metadata_location: String,
    #[serde(default)]
    #[schemars(
        description = "Optional overwrite flag. The RustFS registration endpoint supports false or omission"
    )]
    pub overwrite: Option<bool>,
}

/// Request payload for listing Iceberg views in a namespace.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergListViewsRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[serde(default)]
    #[schemars(
        description = "Continuation token from a previous list response. Pass an empty string for the first page with the default page size"
    )]
    pub page_token: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional page size (positive integer, max 1000)")]
    pub page_size: Option<usize>,
}

/// Request payload for creating an Iceberg view.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergCreateViewRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the view to create")]
    pub name: String,
    #[schemars(description = "Iceberg view schema as a JSON object")]
    pub schema: serde_json::Value,
    #[schemars(description = "Initial Iceberg view-version JSON object")]
    pub view_version: serde_json::Value,
    #[serde(default)]
    #[schemars(description = "Optional custom s3:// view location inside the warehouse")]
    pub location: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional key-value view properties")]
    pub properties: Option<std::collections::BTreeMap<String, String>>,
    #[serde(default)]
    #[schemars(
        description = "Optional 36-character hyphenated UUID for retrying this same request. Sent as Iceberg REST Idempotency-Key. Use only when the catalog config advertises idempotency-key-lifetime, and reuse it only for the same request within that lifetime."
    )]
    pub idempotency_key: Option<String>,
}

/// Request payload naming one Iceberg view.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergViewRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the view")]
    pub view: String,
}

/// Request payload naming one Iceberg table.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergTableRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the table")]
    pub table: String,
}

// A missing field uses the default. Any supplied value must be an integer.
fn deserialize_iceberg_expected_snapshot_id<'de, D>(
    deserializer: D,
) -> Result<Option<i64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    i64::deserialize(deserializer).map(Some)
}

/// Request payload for creating or updating an Iceberg table branch or tag ref.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergPutTableRefRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the table")]
    pub table: String,
    #[schemars(description = "Name of the branch or tag reference")]
    pub ref_name: String,
    #[schemars(description = "Target Iceberg snapshot ID for the reference")]
    pub snapshot_id: i64,
    #[schemars(description = "Reference type: 'branch' or 'tag'")]
    pub ref_type: String,
    #[serde(
        default,
        deserialize_with = "deserialize_iceberg_expected_snapshot_id",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(
        with = "i64",
        description = "Expected current snapshot ID for compare-and-swap. Omit to skip the snapshot ID condition. To require an absent reference, use admin_iceberg_commit_table with an assert-ref-snapshot-id requirement and a null snapshot-id."
    )]
    pub expected_snapshot_id: Option<i64>,
    #[serde(default)]
    #[schemars(description = "Optional minimum number of snapshots to keep on a branch")]
    pub min_snapshots_to_keep: Option<i64>,
    #[serde(default)]
    #[schemars(description = "Optional maximum snapshot age in milliseconds on a branch")]
    pub max_snapshot_age_ms: Option<i64>,
    #[serde(default)]
    #[schemars(description = "Optional maximum reference age in milliseconds")]
    pub max_ref_age_ms: Option<i64>,
    #[serde(default)]
    #[schemars(description = "Optional caller-supplied commit identifier")]
    pub commit_id: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional idempotency key")]
    pub idempotency_key: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional writer identifier")]
    pub writer: Option<String>,
}

/// Request payload for deleting an Iceberg table branch or tag ref.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergDeleteTableRefRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the table")]
    pub table: String,
    #[schemars(description = "Name of the branch or tag reference to delete")]
    pub ref_name: String,
    #[serde(
        default,
        deserialize_with = "deserialize_iceberg_expected_snapshot_id",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(
        with = "i64",
        description = "Expected current snapshot ID for compare-and-swap. Omit to skip the snapshot ID condition."
    )]
    pub expected_snapshot_id: Option<i64>,
    #[serde(default)]
    #[schemars(description = "Optional force flag (default: false)")]
    pub force: Option<bool>,
    #[serde(default)]
    #[schemars(description = "Optional caller-supplied commit identifier")]
    pub commit_id: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional idempotency key")]
    pub idempotency_key: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional writer identifier")]
    pub writer: Option<String>,
}

/// Request payload for updating an Iceberg table's maintenance configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergPutTableMaintenanceConfigRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the table")]
    pub table: String,
    #[schemars(
        description = "TableMaintenanceConfig JSON object validated by RustFS (e.g. snapshot_expiration, compaction, metadata_cleanup settings)"
    )]
    pub config: std::collections::BTreeMap<String, serde_json::Value>,
}

/// Request payload for reading a warehouse's table-catalog directory status.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergTableDirectoryStatusRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
}

/// Request payload for creating a warehouse-level Iceberg catalog backup.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergCreateCatalogBackupRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[serde(default)]
    #[schemars(
        description = "Optional ETag of the source snapshot the backup must still carry; the server refuses the backup when the snapshot changed"
    )]
    pub expected_snapshot_etag: Option<String>,
}

/// Request payload for exporting an Iceberg catalog backup artifact to a local file.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergExportCatalogBackupRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Backup ID from admin_iceberg_create_catalog_backup whose artifact to export"
    )]
    pub backup_id: String,
    #[schemars(
        description = "Local path where the backup artifact (JSON, at most 64 MiB) is written atomically (replaces an existing file)"
    )]
    pub file_path: String,
}

/// Request payload for importing a local Iceberg catalog backup artifact into a warehouse.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergImportCatalogBackupRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Local path of the backup artifact (JSON, at most 64 MiB) previously saved by admin_iceberg_export_catalog_backup"
    )]
    pub file_path: String,
}

/// Request payload for staging one object of an Iceberg catalog backup from a local file.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergPrepareCatalogBackupObjectRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Backup ID from admin_iceberg_create_catalog_backup the object belongs to"
    )]
    pub backup_id: String,
    #[schemars(
        description = "Object path inside the backup, exactly as the artifact names it (e.g. a metadata JSON path)"
    )]
    pub object: String,
    #[schemars(
        description = "Local path of the object's content (at most 16 MiB); the file bytes are Base64-encoded into the request"
    )]
    pub file_path: String,
}

/// Request payload for restoring a warehouse's live catalog from an Iceberg catalog backup.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergRestoreCatalogBackupRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Backup ID from admin_iceberg_create_catalog_backup or admin_iceberg_import_catalog_backup to restore"
    )]
    pub backup_id: String,
    #[serde(default)]
    #[schemars(
        description = "Optional caller-chosen id (at most 128 characters) that makes restore retries idempotent: repeating the restore with the same restore_id answers ALREADY_RESTORED instead of overwriting again"
    )]
    pub restore_id: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional ETag the live catalog snapshot must still carry; the server refuses the restore when the catalog changed underneath"
    )]
    pub expected_snapshot_etag: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Set true to replace a live catalog that differs from the backup (default: false). Destructive: the restore overwrites the warehouse's live catalog entries"
    )]
    pub allow_replace: Option<bool>,
    #[schemars(
        description = "Confirmation: repeat the warehouse name exactly. Refused locally when it does not match 'warehouse'"
    )]
    pub confirm_table_bucket: String,
}

/// Request payload for backfilling a warehouse's table-catalog index.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergBackfillWarehouseIndexRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
}

/// Request payload for rolling an Iceberg table's metadata pointer back to a
/// previously known metadata location. Destructive to the pointer only: no
/// table data is deleted.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergRollbackTableCatalogRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the table")]
    pub table: String,
    #[schemars(
        description = "s3:// URI of the table metadata JSON file the pointer rolls back to (the target of a previous commit)"
    )]
    pub metadata_location: String,
    #[schemars(
        description = "Version token of the metadata location to roll back to, as an earlier table load or commit reported it"
    )]
    pub version_token: String,
    #[serde(default)]
    #[schemars(description = "Optional caller-supplied commit identifier")]
    pub commit_id: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional 36-character hyphenated UUID sent as the Iceberg REST Idempotency-Key header and idempotency-key body field so retrying this same rollback is safe"
    )]
    pub idempotency_key: Option<String>,
}

/// Request payload for compare-and-swap setting an Iceberg table's
/// metadata-location pointer. The server refuses the write with 409 when the
/// version token no longer names the table's current metadata location.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergSetTableMetadataLocationRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the table")]
    pub table: String,
    #[schemars(description = "s3:// URI of the table metadata JSON file to point the table at")]
    pub metadata_location: String,
    #[schemars(
        description = "Version token the table must still carry for the write to apply (compare-and-swap)"
    )]
    pub version_token: String,
    #[serde(default)]
    #[schemars(description = "Optional caller-supplied commit identifier")]
    pub commit_id: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional 36-character hyphenated UUID sent as the Iceberg REST Idempotency-Key header and idempotency-key body field. Reusing one key with different content is refused with 409 COMMIT_FAILED"
    )]
    pub idempotency_key: Option<String>,
}

/// Request payload for configuring the external catalog bridge of an Iceberg
/// table (Polaris, Glue, DLF, or Hive Metastore).
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergPutExternalCatalogBridgeRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the table")]
    pub table: String,
    #[schemars(
        description = "External catalog kind: 'polaris', 'glue', 'dlf', or 'hive-metastore'"
    )]
    pub catalog: String,
    #[serde(default)]
    #[schemars(
        description = "Optional identifier of the table in the external catalog (at most 512 characters, no '/', '\\', or control characters)"
    )]
    pub external_catalog_id: Option<String>,
    #[schemars(
        description = "Namespace of the table in the external catalog (at most 512 characters, no '/', '\\', or control characters)"
    )]
    pub external_namespace: String,
    #[schemars(
        description = "Table name in the external catalog (at most 512 characters, no '/', '\\', or control characters)"
    )]
    pub external_table: String,
    #[serde(default)]
    #[schemars(
        description = "Optional 36-character hyphenated UUID of the table in the external catalog"
    )]
    pub external_table_uuid: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional s3:// URI of the metadata JSON the bridge starts from")]
    pub metadata_location: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional version token of the external table's metadata")]
    pub external_version_token: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional policy mode: 'rustfs-authoritative', 'rustfs-table-credentials', or 'manual'"
    )]
    pub policy_mode: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional credential mode: 'rustfs-authoritative', 'rustfs-table-credentials', or 'manual'"
    )]
    pub credential_mode: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional sync mode: 'rustfs-authoritative', 'rustfs-table-credentials', or 'manual'"
    )]
    pub sync_mode: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional key-value bridge properties")]
    pub properties: Option<std::collections::BTreeMap<String, String>>,
}

/// Request payload for syncing an Iceberg table with its external catalog
/// bridge: point the table at metadata the external catalog knows. With both
/// expected-* values given the server commits compare-and-swap against the
/// current pointer; with both absent the server registers the table.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergSyncExternalCatalogRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the table")]
    pub table: String,
    #[schemars(
        description = "External catalog kind: 'polaris', 'glue', 'dlf', or 'hive-metastore'"
    )]
    pub catalog: String,
    #[schemars(
        description = "Namespace of the table in the external catalog (at most 512 characters, no '/', '\\', or control characters)"
    )]
    pub external_namespace: String,
    #[schemars(
        description = "Table name in the external catalog (at most 512 characters, no '/', '\\', or control characters)"
    )]
    pub external_table: String,
    #[schemars(description = "s3:// URI of the metadata JSON file to sync the table to")]
    pub metadata_location: String,
    #[serde(default)]
    #[schemars(
        description = "Optional 36-character hyphenated UUID of the table in the external catalog"
    )]
    pub external_table_uuid: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional identifier of the table in the external catalog (at most 512 characters)"
    )]
    pub external_catalog_id: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional version token of the external table's metadata")]
    pub external_version_token: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional current version token for a compare-and-swap sync commit. Must be given together with expected_metadata_location, or both omitted for a registration sync"
    )]
    pub expected_version_token: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional current metadata-location for a compare-and-swap sync commit. Must be given together with expected_version_token, or both omitted for a registration sync"
    )]
    pub expected_metadata_location: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional caller-supplied commit identifier")]
    pub commit_id: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional 36-character hyphenated UUID sent as the Iceberg REST Idempotency-Key header and idempotency-key body field"
    )]
    pub idempotency_key: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional policy mode: 'rustfs-authoritative', 'rustfs-table-credentials', or 'manual'"
    )]
    pub policy_mode: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional credential mode: 'rustfs-authoritative', 'rustfs-table-credentials', or 'manual'"
    )]
    pub credential_mode: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional rollback strategy name the bridge records for the sync")]
    pub rollback_strategy: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional key-value bridge properties")]
    pub properties: Option<std::collections::BTreeMap<String, String>>,
}

/// Request payload for loading the storage credentials an Iceberg REST client
/// uses to read and write one table. The answer carries live secrets.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergTableCredentialsRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the table")]
    pub table: String,
}

/// Request payload for running (or planning) an Iceberg table's metadata
/// maintenance. Without a committing or deleting flag the tool returns the
/// server's dry-run plan only.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergRunTableMaintenanceRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the table")]
    pub table: String,
    #[serde(default)]
    #[schemars(
        description = "Number of recent metadata files to retain beyond the plan (default: 0)"
    )]
    pub retain_recent_metadata_files: Option<usize>,
    #[serde(default)]
    #[schemars(
        description = "Set true to delete the files the plan names (default: false; needs confirm: true)"
    )]
    pub delete: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Optional snapshot-expiration plan as a JSON object validated by RustFS; both keys are required and no other key is accepted (e.g. {\"min-snapshots-to-keep\": 1, \"max-snapshot-age-ms\": 86400000})"
    )]
    pub snapshot_expiration: Option<serde_json::Value>,
    #[serde(default)]
    #[schemars(
        description = "Set true to commit the snapshot-expiration plan (default: false; needs confirm: true)"
    )]
    pub commit_snapshot_expiration: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Optional compaction plan as a JSON object validated by RustFS; all four keys are required and no other key is accepted (e.g. {\"target-file-size-bytes\": 134217728, \"small-file-threshold-bytes\": 16777216, \"min-input-files\": 4, \"max-rewrite-bytes-per-job\": 536870912})"
    )]
    pub compaction: Option<serde_json::Value>,
    #[serde(default)]
    #[schemars(
        description = "Set true to commit the compaction plan; requires compaction (default: false; needs confirm: true)"
    )]
    pub commit_compaction: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Set true when delete, commit_snapshot_expiration, or commit_compaction is true. Refused locally otherwise"
    )]
    pub confirm: Option<bool>,
}

/// Request payload for reading one Iceberg table metadata maintenance job
/// report. The job is a job UUID or the alias 'current' or 'latest'.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AdminIcebergGetTableMaintenanceJobRequest {
    #[schemars(description = "Name of the S3 bucket acting as the Iceberg warehouse")]
    pub warehouse: String,
    #[schemars(
        description = "Namespace name (single level like 'analytics', or nested levels separated by '.' or '\\u001f')"
    )]
    pub namespace: String,
    #[schemars(description = "Name of the table")]
    pub table: String,
    #[schemars(
        description = "Maintenance job UUID, or the alias 'current' or 'latest' for the most recent job"
    )]
    pub job: String,
}
