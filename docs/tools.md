# RustFS MCP Server — Complete Tools Reference (342 Tools)

<p>
  <a href="../README.md">← Back to README (English)</a> ·
  <a href="./i18n/README.zh-CN.md">简体中文</a> ·
  <a href="./i18n/README.fr.md">Français</a> ·
  <a href="./i18n/README.de.md">Deutsch</a> ·
  <a href="./i18n/README.ja.md">日本語</a> ·
  <a href="./i18n/README.ko.md">한국어</a> ·
  <a href="./i18n/README.pt.md">Português</a> ·
  <a href="./i18n/README.es.md">Español</a> ·
  <a href="./i18n/README.ar.md">العربية</a>
</p>

This reference documents all **342 tools** (84 S3-compatible, 258 admin) exposed by `rustfs-mcp`, including every parameter, safety warning, and backend behavior note across **RustFS**, **AWS S3**, and **MinIO**.

## MCP Tool Safety Annotations

Every tool carries MCP tool annotations that clients can use to decide which calls need confirmation. Tools that only read (`list_*`, `head_*`, `get_*`) set `readOnlyHint`. Tools that overwrite or delete data set `destructiveHint`, and tools that can be repeated safely set `idempotentHint`. Upload, copy, and delete tools do not claim idempotency: with bucket versioning enabled, a repeated call adds another object version or delete marker. `get_object` is deliberately not marked read-only because its `download` mode writes to the local file system. `get_object_torrent` is not marked read-only for the same reason: it writes a caller-chosen local file and can replace an existing one, so a server started with `--read-only` refuses it.

On top of the annotations, the server enforces its own guardrails at every call: `--read-only` hides and refuses everything that changes the storage, `--allowed-buckets` hides the credential tools and holds every bucket argument to its list, and `--denied-tools` hides and refuses the named tools individually (for turning single tools, such as the admin writes, off in a read-write server). A tool that any of these hides disappears from `tools/list` and `tools/get`, and a call to one fails with an error naming the tool and the option to drop.

## Categories

- **[Bucket Management & Inspection](#bucket-management--inspection)** (5): [`list_buckets`](#list_buckets), [`create_bucket`](#create_bucket), [`delete_bucket`](#delete_bucket), [`head_bucket`](#head_bucket), [`get_bucket_location`](#get_bucket_location)
- **[Object Operations & Inspection](#object-operations--inspection)** (15): [`list_objects`](#list_objects), [`list_objects_v1`](#list_objects_v1), [`get_object`](#get_object), [`get_object_torrent`](#get_object_torrent), [`upload_file`](#upload_file), [`upload_content`](#upload_content), [`copy_object`](#copy_object), [`head_object`](#head_object), [`get_object_attributes`](#get_object_attributes), [`restore_object`](#restore_object), [`select_object_content`](#select_object_content), [`presigned_url`](#presigned_url), [`presigned_post`](#presigned_post), [`delete_object`](#delete_object), [`delete_objects`](#delete_objects)
- **[Multipart Uploads & Server-Side Assembly](#multipart-uploads--server-side-assembly)** (7): [`initiate_multipart_upload`](#initiate_multipart_upload), [`upload_part`](#upload_part), [`upload_part_copy`](#upload_part_copy), [`list_parts`](#list_parts), [`list_multipart_uploads`](#list_multipart_uploads), [`complete_multipart_upload`](#complete_multipart_upload), [`abort_multipart_upload`](#abort_multipart_upload)
- **[Versioning](#versioning)** (4): [`get_bucket_versioning`](#get_bucket_versioning), [`put_bucket_versioning`](#put_bucket_versioning), [`list_object_versions`](#list_object_versions), [`delete_object_versions`](#delete_object_versions)
- **[Object Lock (WORM Retention & Legal Hold)](#object-lock-worm-retention--legal-hold)** (6): [`get_bucket_lock_configuration`](#get_bucket_lock_configuration), [`put_bucket_lock_configuration`](#put_bucket_lock_configuration), [`get_object_retention`](#get_object_retention), [`put_object_retention`](#put_object_retention), [`get_object_legal_hold`](#get_object_legal_hold), [`put_object_legal_hold`](#put_object_legal_hold)
- **[Bucket Lifecycle](#bucket-lifecycle)** (3): [`get_bucket_lifecycle`](#get_bucket_lifecycle), [`put_bucket_lifecycle`](#put_bucket_lifecycle), [`delete_bucket_lifecycle`](#delete_bucket_lifecycle)
- **[Cross-Bucket Replication](#cross-bucket-replication)** (3): [`get_bucket_replication`](#get_bucket_replication), [`put_bucket_replication`](#put_bucket_replication), [`delete_bucket_replication`](#delete_bucket_replication)
- **[Access Control (Bucket Policies & ACLs)](#access-control-bucket-policies--acls)** (11): [`get_bucket_policy`](#get_bucket_policy), [`put_bucket_policy`](#put_bucket_policy), [`delete_bucket_policy`](#delete_bucket_policy), [`get_bucket_policy_status`](#get_bucket_policy_status), [`get_public_access_block`](#get_public_access_block), [`put_public_access_block`](#put_public_access_block), [`delete_public_access_block`](#delete_public_access_block), [`get_bucket_acl`](#get_bucket_acl), [`put_bucket_acl`](#put_bucket_acl), [`get_object_acl`](#get_object_acl), [`put_object_acl`](#put_object_acl)
- **[Server-Side Encryption](#server-side-encryption)** (3): [`get_bucket_encryption`](#get_bucket_encryption), [`put_bucket_encryption`](#put_bucket_encryption), [`delete_bucket_encryption`](#delete_bucket_encryption)
- **[Bucket & Object Tagging](#bucket--object-tagging)** (6): [`get_bucket_tagging`](#get_bucket_tagging), [`put_bucket_tagging`](#put_bucket_tagging), [`delete_bucket_tagging`](#delete_bucket_tagging), [`get_object_tagging`](#get_object_tagging), [`put_object_tagging`](#put_object_tagging), [`delete_object_tagging`](#delete_object_tagging)
- **[CORS](#cors)** (3): [`get_bucket_cors`](#get_bucket_cors), [`put_bucket_cors`](#put_bucket_cors), [`delete_bucket_cors`](#delete_bucket_cors)
- **[Event Notifications](#event-notifications)** (3): [`get_bucket_notification`](#get_bucket_notification), [`put_bucket_notification`](#put_bucket_notification), [`delete_bucket_notification`](#delete_bucket_notification)
- **[Server Access Logging](#server-access-logging)** (3): [`get_bucket_logging`](#get_bucket_logging), [`put_bucket_logging`](#put_bucket_logging), [`delete_bucket_logging`](#delete_bucket_logging)
- **[Static Website Hosting](#static-website-hosting)** (3): [`get_bucket_website`](#get_bucket_website), [`put_bucket_website`](#put_bucket_website), [`delete_bucket_website`](#delete_bucket_website)
- **[Request Payment](#request-payment)** (2): [`get_bucket_request_payment`](#get_bucket_request_payment), [`put_bucket_request_payment`](#put_bucket_request_payment)
- **[Transfer Acceleration](#transfer-acceleration)** (2): [`get_bucket_accelerate_configuration`](#get_bucket_accelerate_configuration), [`put_bucket_accelerate_configuration`](#put_bucket_accelerate_configuration)
- **[Bucket Ownership Controls](#bucket-ownership-controls)** (3): [`get_bucket_ownership_controls`](#get_bucket_ownership_controls), [`put_bucket_ownership_controls`](#put_bucket_ownership_controls), [`delete_bucket_ownership_controls`](#delete_bucket_ownership_controls)
- **[Temporary Credentials (STS)](#temporary-credentials-sts)** (2): [`assume_role`](#assume_role), [`assume_role_with_web_identity`](#assume_role_with_web_identity)
- **[Admin (RustFS, behind --enable-admin)](#admin-rustfs-behind---enable-admin)** (6): [`admin_server_info`](#admin_server_info), [`admin_storage_info`](#admin_storage_info), [`admin_cluster_usage`](#admin_cluster_usage), [`admin_runtime_capabilities`](#admin_runtime_capabilities), [`admin_bucket_usage`](#admin_bucket_usage), [`admin_account_info`](#admin_account_info)
- **[Admin IAM (RustFS, behind --enable-admin)](#admin-iam-rustfs-behind---enable-admin)** (26): [`admin_list_users`](#admin_list_users), [`admin_get_user`](#admin_get_user), [`admin_add_user`](#admin_add_user), [`admin_delete_user`](#admin_delete_user), [`admin_set_user_status`](#admin_set_user_status), [`admin_set_user_secret_key`](#admin_set_user_secret_key), [`admin_set_user_policy`](#admin_set_user_policy), [`admin_list_groups`](#admin_list_groups), [`admin_get_group`](#admin_get_group), [`admin_update_group_members`](#admin_update_group_members), [`admin_set_group_status`](#admin_set_group_status), [`admin_remove_group`](#admin_remove_group), [`admin_list_policies`](#admin_list_policies), [`admin_get_policy`](#admin_get_policy), [`admin_add_policy`](#admin_add_policy), [`admin_delete_policy`](#admin_delete_policy), [`admin_add_service_account`](#admin_add_service_account), [`admin_update_service_account`](#admin_update_service_account), [`admin_list_service_accounts`](#admin_list_service_accounts), [`admin_get_service_account`](#admin_get_service_account), [`admin_delete_service_account`](#admin_delete_service_account), [`admin_temporary_account_info`](#admin_temporary_account_info), [`admin_get_access_key`](#admin_get_access_key), [`admin_list_access_keys_bulk`](#admin_list_access_keys_bulk), [`admin_export_iam`](#admin_export_iam), [`admin_import_iam`](#admin_import_iam)
- **[Admin Bucket Management (RustFS, behind --enable-admin)](#admin-bucket-management-rustfs-behind---enable-admin)** (8): [`admin_get_bucket_quota`](#admin_get_bucket_quota), [`admin_set_bucket_quota`](#admin_set_bucket_quota), [`admin_delete_bucket_quota`](#admin_delete_bucket_quota), [`admin_bucket_quota_stats`](#admin_bucket_quota_stats), [`admin_list_remote_targets`](#admin_list_remote_targets), [`admin_list_notification_targets`](#admin_list_notification_targets), [`admin_list_notification_arns`](#admin_list_notification_arns), [`admin_list_tiers`](#admin_list_tiers)
- **[Admin Bucket Operations (RustFS, behind --enable-admin)](#admin-bucket-operations-rustfs-behind---enable-admin)** (16): [`admin_export_bucket_metadata`](#admin_export_bucket_metadata), [`admin_import_bucket_metadata`](#admin_import_bucket_metadata), [`admin_recover_orphaned_bucket`](#admin_recover_orphaned_bucket), [`admin_bucket_durability`](#admin_bucket_durability), [`admin_get_bucket_etag`](#admin_get_bucket_etag), [`admin_set_bucket_etag`](#admin_set_bucket_etag), [`admin_delete_bucket_etag`](#admin_delete_bucket_etag), [`admin_on_demand_migrate`](#admin_on_demand_migrate), [`admin_on_demand_migration_status`](#admin_on_demand_migration_status), [`admin_on_demand_backfill`](#admin_on_demand_backfill), [`admin_integrity_readiness`](#admin_integrity_readiness), [`admin_integrity_inventory`](#admin_integrity_inventory), [`admin_integrity_job_create`](#admin_integrity_job_create), [`admin_integrity_job_status`](#admin_integrity_job_status), [`admin_integrity_job_control`](#admin_integrity_job_control), [`admin_get_hourly_lifecycle`](#admin_get_hourly_lifecycle)
- **[Admin Diagnostics, Plugins & Batch Jobs (RustFS, behind --enable-admin)](#admin-diagnostics-plugins--batch-jobs-rustfs-behind---enable-admin)** (20): [`admin_get_cluster_snapshot`](#admin_get_cluster_snapshot), [`admin_start_batch_job`](#admin_start_batch_job), [`admin_list_batch_jobs`](#admin_list_batch_jobs), [`admin_get_batch_job_status`](#admin_get_batch_job_status), [`admin_get_batch_job_definition`](#admin_get_batch_job_definition), [`admin_cancel_batch_job`](#admin_cancel_batch_job), [`admin_get_module_switches`](#admin_get_module_switches), [`admin_set_module_switches`](#admin_set_module_switches), [`admin_get_extensions_catalog`](#admin_get_extensions_catalog), [`admin_get_plugins_catalog`](#admin_get_plugins_catalog), [`admin_list_plugin_instances`](#admin_list_plugin_instances), [`admin_add_plugin_instance`](#admin_add_plugin_instance), [`admin_remove_plugin_instance`](#admin_remove_plugin_instance), [`admin_get_gateway_key_inventory`](#admin_get_gateway_key_inventory), [`admin_inspect_archive`](#admin_inspect_archive), [`admin_get_health_info`](#admin_get_health_info), [`admin_get_object_data_cache`](#admin_get_object_data_cache), [`admin_flush_object_data_cache`](#admin_flush_object_data_cache), [`admin_get_tls_debug`](#admin_get_tls_debug), [`admin_list_tls_certificates`](#admin_list_tls_certificates)
- **[Admin Ops — Heal, Rebalance & Pools (RustFS, behind --enable-admin)](#admin-ops--heal-rebalance--pools-rustfs-behind---enable-admin)** (15): [`admin_heal`](#admin_heal), [`admin_background_heal_status`](#admin_background_heal_status), [`admin_heal_mrf`](#admin_heal_mrf), [`admin_heal_mrf_responsibilities`](#admin_heal_mrf_responsibilities), [`admin_heal_replacement_recovery_status`](#admin_heal_replacement_recovery_status), [`admin_rebalance_start`](#admin_rebalance_start), [`admin_rebalance_status`](#admin_rebalance_status), [`admin_rebalance_stop`](#admin_rebalance_stop), [`admin_pools_list`](#admin_pools_list), [`admin_pools_status`](#admin_pools_status), [`admin_pools_maintenance_status`](#admin_pools_maintenance_status), [`admin_pools_maintenance_enter`](#admin_pools_maintenance_enter), [`admin_pools_maintenance_exit`](#admin_pools_maintenance_exit), [`admin_pools_config_check`](#admin_pools_config_check), [`admin_pools_preflight`](#admin_pools_preflight)
- **[Admin Remote Tiers & Targets (RustFS, behind --enable-admin)](#admin-remote-tiers--targets-rustfs-behind---enable-admin)** (13): [`admin_add_tier`](#admin_add_tier), [`admin_remove_tier`](#admin_remove_tier), [`admin_tier_stats`](#admin_tier_stats), [`admin_set_remote_target`](#admin_set_remote_target), [`admin_remove_remote_target`](#admin_remove_remote_target), [`admin_replication_metrics`](#admin_replication_metrics), [`admin_replication_diff`](#admin_replication_diff), [`admin_replication_mrf`](#admin_replication_mrf), [`admin_set_notification_target`](#admin_set_notification_target), [`admin_remove_notification_target`](#admin_remove_notification_target), [`admin_list_audit_targets`](#admin_list_audit_targets), [`admin_set_audit_target`](#admin_set_audit_target), [`admin_remove_audit_target`](#admin_remove_audit_target)
- **[Admin Site Replication (RustFS, behind --enable-admin)](#admin-site-replication-rustfs-behind---enable-admin)** (6): [`admin_site_replication_info`](#admin_site_replication_info), [`admin_site_replication_status`](#admin_site_replication_status), [`admin_site_replication_metainfo`](#admin_site_replication_metainfo), [`admin_site_replication_repair_status`](#admin_site_replication_repair_status), [`admin_site_replication_resync`](#admin_site_replication_resync), [`admin_site_replication_repair`](#admin_site_replication_repair)
- **[Admin Config (RustFS, behind --enable-admin)](#admin-config-rustfs-behind---enable-admin)** (8): [`admin_get_config_kv`](#admin_get_config_kv), [`admin_set_config_kv`](#admin_set_config_kv), [`admin_delete_config_kv`](#admin_delete_config_kv), [`admin_help_config_kv`](#admin_help_config_kv), [`admin_list_config_history`](#admin_list_config_history), [`admin_clear_config_history`](#admin_clear_config_history), [`admin_restore_config_history`](#admin_restore_config_history), [`admin_set_config`](#admin_set_config)
- **[Admin KMS (RustFS, behind --enable-admin)](#admin-kms-rustfs-behind---enable-admin)** (15): [`admin_kms_status`](#admin_kms_status), [`admin_kms_describe_key`](#admin_kms_describe_key), [`admin_kms_key_status`](#admin_kms_key_status), [`admin_list_kms_keys`](#admin_list_kms_keys), [`admin_get_kms_key`](#admin_get_kms_key), [`admin_kms_create_key`](#admin_kms_create_key), [`admin_kms_generate_data_key`](#admin_kms_generate_data_key), [`admin_kms_delete_key`](#admin_kms_delete_key), [`admin_kms_cancel_key_deletion`](#admin_kms_cancel_key_deletion), [`admin_kms_enable_key`](#admin_kms_enable_key), [`admin_kms_disable_key`](#admin_kms_disable_key), [`admin_kms_rotate_key`](#admin_kms_rotate_key), [`admin_kms_tag_key`](#admin_kms_tag_key), [`admin_kms_untag_key`](#admin_kms_untag_key), [`admin_kms_update_key_description`](#admin_kms_update_key_description)

---

## Bucket Management & Inspection

### `list_buckets`

List S3 buckets accessible with the configured credentials, with optional prefix/region filtering and pagination. A truncated page returns `next_continuation_token` for fetching the next page.

**Parameters:**

- `prefix` (string, optional): Only buckets whose names begin with this prefix are listed
- `max_buckets` (integer, optional): Maximum number of buckets to return per page (1-10000)
- `continuation_token` (string, optional): Token from a previous truncated response's `next_continuation_token`
- `bucket_region` (string, optional): Only buckets in this region are listed when supported by the backend

The MCP client applies the name prefix even when the backend ignores it. RustFS currently returns an unpaginated bucket list and does not apply the region filter. On backends that paginate, a page can contain no matching buckets and still return a continuation token.

### `create_bucket`

Create a new S3 bucket with the specified name, optionally with Object Lock enabled.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket to create
- `object_lock_enabled` (boolean, optional): Create the bucket with Object Lock enabled, which also turns on versioning. Object Lock can only be enabled when the bucket is created and cannot be turned off afterwards (default: false)

### `delete_bucket`

Delete an existing S3 bucket with the specified name. If the bucket is not empty, the deletion will fail — delete all objects (and their versions) in the bucket before calling this tool.

**WARNING: This operation will permanently delete the bucket!**

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket to delete

### `head_bucket`

Check that a bucket exists and is accessible with the configured credentials. Reports the bucket's region when the storage backend provides it.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket to check

### `get_bucket_location`

Get the region a bucket lives in.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

---

## Object Operations & Inspection

### `list_objects`

List objects in an S3 bucket with optional prefix filtering, directory-style browsing, and pagination.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `prefix` (string, optional): Prefix to filter objects
- `delimiter` (string, optional): Character to group keys by (e.g. `/` for directory browsing; matching prefixes are returned as Directories)
- `max_keys` (number, optional): Maximum keys per page, 1-1000 (default: 1000)
- `continuation_token` (string, optional): Token from a truncated response to fetch the next page
- `start_after` (string, optional): Key to start listing after (ignored when a continuation token is provided)
- `encoding_type` (string, optional): `url` requests URL encoding for keys with characters XML cannot carry. Keys and common prefixes are decoded when the response declares URL encoding. Continuation tokens remain opaque.
- `fetch_owner` (boolean, optional): Name each object's owner in the listing (default: false)

### `list_objects_v1`

List objects in an S3 bucket with the legacy ListObjects V1 API: optional prefix filtering, directory-style browsing, and marker pagination. Prefer `list_objects` unless a client or a backend integration requires the V1 wire format.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `prefix` (string, optional): Prefix to filter objects
- `delimiter` (string, optional): Character to group keys by (e.g. `/` for directory browsing; matching prefixes are returned as Directories)
- `max_keys` (number, optional): Maximum keys per page, 1-1000 (default: 1000)
- `marker` (string, optional): Key to start listing after — the marker of the previous page (default: the start of the listing)
- `encoding_type` (string, optional): `url` requests URL encoding on the backend. MCP decodes keys, common prefixes, and the returned marker only when the backend declares URL encoding. Use the returned marker with the same encoding option to continue.

The V1 listing pages on a key `marker` instead of the V2 continuation token. A truncated page reports the next marker: the backend's `NextMarker` when it sends one (it only does with a `delimiter`), or the last returned key or prefix otherwise. The V1 answer names every object's owner, which is reported in the listing.

### `get_object`

Retrieve an object from S3 with two operation modes: read content directly or download to a file. Supports byte-range partial reads and conditional reads.

Download mode streams to a temporary file next to the destination and replaces the destination after the body is fully read and any SDK-supported checksum is verified. The destination directory must be writable.

**Parameters:**

- `bucket_name` (string): Source S3 bucket
- `object_key` (string): S3 object key
- `version_id` (string, optional): Version ID for versioned objects
- `part_number` (number, optional): Part number (1-10000; anything else fails locally) to read one part of a multipart object instead of the whole object (both modes). Mutually exclusive with `range`: a part read cannot also carry a byte range, and the combination is refused locally before anything is sent
- `range` (string, optional): One byte range to read — `bytes=0-1023`, `bytes=1024-` (to the end), or `bytes=-1024` (the last 1024 bytes); partial read in both modes; mutually exclusive with `part_number`. Anything else (no `bytes=`, several ranges, a last byte before the first) fails locally
- `if_match` (string, optional): ETag or wildcard; succeeds only if the object's ETag matches (both modes)
- `if_none_match` (string, optional): ETag or wildcard; succeeds only if the object's ETag differs (both modes)
- `if_modified_since` (string, optional): Timestamp — ISO 8601 (`2030-01-05T00:00:00Z`) or the HTTP date the listings report as `Last Modified` (`Sat, 05 Jan 2030 00:00:00 GMT`), so a listed timestamp can be echoed back as it is; succeeds only if the object was modified after this time (both modes). A failed condition is reported as "not modified" rather than as a bare error
- `if_unmodified_since` (string, optional): Timestamp in the same two spellings; succeeds only if the object was not modified after this time (both modes; a failed condition is reported as "precondition failed")
- `mode` (string, optional): Operation mode - "read" (default) returns content directly, "download" saves to local file
- `local_path` (string, optional): Local file path (required when mode is "download")
- `max_content_size` (number, optional): Maximum content size in bytes for read mode (default: 1MB, at most 100MB). A larger object fails with a size error instead of flooding the caller; download mode takes objects of any size
- `response_content_type` (string, optional): Override the GET response `Content-Type` without modifying the object
- `response_content_language` (string, optional): Override the GET response `Content-Language`
- `response_expires` (string, optional): Override the GET response `Expires` header using ISO 8601 or an HTTP date
- `response_cache_control` (string, optional): Override the GET response `Cache-Control`
- `response_content_disposition` (string, optional): Override the GET response `Content-Disposition`
- `response_content_encoding` (string, optional): Override the GET response `Content-Encoding`
- `checksum_mode` (boolean, optional): Request the stored checksum so the SDK can verify the response when supported (both modes, default false). For a successful full-object read or download, MCP shows the checksum values and type that S3 returns, if any. A composite checksum combines the part checksums; it is not a direct hash of the returned bytes. MCP does not display checksums for byte-range or part-number reads
- `sse_customer_algorithm` (string, optional): `AES256` (exact spelling); goes together with `sse_customer_key` (both modes; half-specified pairs and non-`AES256` algorithms fail locally)
- `sse_customer_key` (string, optional): The base64-encoded 32-byte key an SSE-C-encrypted object was written with; the key's MD5 is computed locally and a bad key fails before the request (both modes)

### `get_object_torrent`

Fetch the BitTorrent file of an S3 object (GetObjectTorrent) and write it to a local path. The torrent file carries the metadata a BitTorrent client needs to fetch the object's data from the storage backend's seeders and peers; it contains no object data itself. Like download mode, the file is staged next to the destination and only published once the body has been read completely. The tool replaces an existing file at `local_path` and is therefore not read-only: a server started with `--read-only` refuses it, and the annotations warn that it overwrites.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `object_key` (string): S3 object key
- `version_id` (string, optional): Version ID to fetch the torrent of a specific version (default: the current version); travels as the `versionId` subresource of the request
- `local_path` (string): Local file path the torrent file is written to

Requires a backend that serves torrents, credentials with `s3:GetObjectTorrent` permission, and a writable local directory. RustFS registers the operation but does not serve torrent files: it returns `404 NoSuchKey` even for an existing object. Use `head_object` to check object existence separately or `get_object` to download the object itself.

### `upload_file`

Upload a local file to S3 with automatic MIME type detection.

The upload receipt includes the Base64 checksums and checksum type from the PutObject response when the backend returns them, separately from the ETag. If the response omits the digest, use `head_object` with `checksum_mode: true` and the returned version ID, if available.

**Parameters:**

- `local_file_path` (string): Path to the local file
- `bucket_name` (string): Target S3 bucket
- `object_key` (string): S3 object key (destination path)
- `content_type` (string, optional): Content type (auto-detected if not provided)
- `storage_class` (string, optional): S3 storage class (RustFS accepts `STANDARD` and `REDUCED_REDUNDANCY` on writes and answers `InvalidStorageClass` for anything else — archive classes belong to lifecycle transitions, which restore_object can retrieve from)
- `cache_control` (string, optional): Cache control header
- `metadata` (object, optional): User metadata key-value pairs (`x-amz-meta-*`)
- `server_side_encryption` (string, optional): Server-side encryption: `AES256`, `aws:kms`, or `aws:kms:dsse` (exact spelling, case-sensitive; anything else fails locally). Not together with the SSE-C pair: a request names either the server-managed encryption or a customer key
- `kms_key_id` (string, optional): KMS key ID to encrypt the object with (requires `server_side_encryption` of `aws:kms` or `aws:kms:dsse`)
- `tagging` (string, optional): URL-encoded `key=value` tag set to store on the object (e.g. `tier=critical&env=prod`; a set that is not made of such pairs fails locally)
- `content_disposition` (string, optional): Content disposition header
- `content_encoding` (string, optional): Content encoding header (e.g. gzip)
- `content_language` (string, optional): Content language header (e.g. en-US)
- `if_match` (string, optional): ETag; replaces the object only if its ETag matches (`412 PreconditionFailed` otherwise)
- `if_none_match` (string, optional): `*` creates the object only if no object exists at that key (`412 PreconditionFailed` otherwise)
- `checksum_algorithm` (string, optional): Checksum the object is stored with; the tool computes the value: `CRC32`, `CRC32C`, `SHA1`, `SHA256`, `CRC64NVME` (exact spelling, case-sensitive). `head_object` and `get_object` report it when asked (RustFS stores it when the value travels with the request)
- `sse_customer_algorithm` (string, optional): `AES256` (exact spelling); `sse_customer_key` goes with it
- `sse_customer_key` (string, optional): A base64-encoded 32-byte SSE-C key whose MD5 the tool computes locally; reads of the object need the same key (TLS is the S3 requirement; RustFS also answers SSE-C over plain HTTP and only warns)
- `object_lock_mode` (string, optional): Retention stored with the version, `GOVERNANCE` or `COMPLIANCE`; pairs with `object_lock_retain_until_date` and needs a bucket with Object Lock enabled (`create_bucket` with `object_lock_enabled`)
- `object_lock_retain_until_date` (string, optional): ISO 8601 or HTTP-date moment until which the version stays retained (requires `object_lock_mode`); the storage refuses a moment in the past, judged by its own clock
- `object_lock_legal_hold_status` (string, optional): Legal hold stored with the version, `ON` or `OFF`
- `website_redirect_location` (string, optional): Serves a redirect from the object when it is requested through the bucket's website endpoint (e.g. `/another-key`)
- `expires` (string, optional): `Expires` header served with the object, as an ISO 8601 timestamp or an HTTP date (e.g. `Sat, 05 Jan 2030 00:00:00 GMT`); a value that parses as neither fails the upload instead of being dropped

### `upload_content`

Upload text content held in memory — notes, JSON, code — straight to S3 without creating a local file. Creates or replaces the object. The content type is detected from the object key's extension and falls back to `text/plain`.

The upload receipt includes the Base64 checksums and checksum type from the PutObject response when the backend returns them, separately from the ETag. If the response omits the digest, use `head_object` with `checksum_mode: true` and the returned version ID, if available.

**Parameters:**

- `content` (string): Text to store as the object body (up to 5 MB)
- `bucket_name` (string): Target S3 bucket
- `object_key` (string): S3 object key (destination path)
- `content_type` (string, optional): Content type (detected from the object key extension, falling back to `text/plain`)
- `storage_class` (string, optional): S3 storage class (RustFS accepts `STANDARD` and `REDUCED_REDUNDANCY` on writes and answers `InvalidStorageClass` for anything else — archive classes belong to lifecycle transitions, which restore_object can retrieve from)
- `cache_control` (string, optional): Cache control header
- `metadata` (object, optional): User metadata key-value pairs (`x-amz-meta-*`)
- `server_side_encryption` (string, optional): Server-side encryption: `AES256`, `aws:kms`, or `aws:kms:dsse` (exact spelling, case-sensitive; anything else fails locally). Not together with the SSE-C pair: a request names either the server-managed encryption or a customer key
- `kms_key_id` (string, optional): KMS key ID to encrypt the object with (requires `server_side_encryption` of `aws:kms` or `aws:kms:dsse`)
- `tagging` (string, optional): URL-encoded `key=value` tag set to store on the object (e.g. `tier=critical&env=prod`; a set that is not made of such pairs fails locally)
- `content_disposition` (string, optional): Content disposition header
- `content_encoding` (string, optional): Content encoding header (e.g. gzip)
- `content_language` (string, optional): Content language header (e.g. en-US)
- `if_match` (string, optional): ETag; replaces the object only if its ETag matches (`412 PreconditionFailed` otherwise)
- `if_none_match` (string, optional): `*` creates the object only if no object exists at that key (`412 PreconditionFailed` otherwise)
- `checksum_algorithm` (string, optional): Checksum the object is stored with; the tool computes the value: `CRC32`, `CRC32C`, `SHA1`, `SHA256`, `CRC64NVME` (exact spelling, case-sensitive). `head_object` and `get_object` report it when asked (RustFS stores it when the value travels with the request)
- `sse_customer_algorithm` (string, optional): `AES256` (exact spelling); `sse_customer_key` goes with it
- `sse_customer_key` (string, optional): A base64-encoded 32-byte SSE-C key whose MD5 the tool computes locally; reads of the object need the same key (TLS is the S3 requirement; RustFS also answers SSE-C over plain HTTP and only warns)
- `object_lock_mode` (string, optional): Retention stored with the version, `GOVERNANCE` or `COMPLIANCE`; pairs with `object_lock_retain_until_date` and needs a bucket with Object Lock enabled (`create_bucket` with `object_lock_enabled`)
- `object_lock_retain_until_date` (string, optional): ISO 8601 or HTTP-date moment until which the version stays retained (requires `object_lock_mode`); the storage refuses a moment in the past, judged by its own clock
- `object_lock_legal_hold_status` (string, optional): Legal hold stored with the version, `ON` or `OFF`
- `website_redirect_location` (string, optional): Serves a redirect from the object when it is requested through the bucket's website endpoint (e.g. `/another-key`)
- `expires` (string, optional): `Expires` header served with the object, as an ISO 8601 timestamp or an HTTP date (e.g. `Sat, 05 Jan 2030 00:00:00 GMT`); a value that parses as neither fails the upload instead of being dropped

Use `upload_file` for content larger than 5 MB or for binary data.

### `copy_object`

Copy an object server-side within the same bucket or across buckets, without downloading or uploading data through the client.

**Parameters:**

- `source_bucket` (string): Name of the source S3 bucket
- `source_key` (string): Source S3 object key
- `destination_bucket` (string): Name of the destination S3 bucket
- `destination_key` (string): Destination S3 object key
- `checksum_algorithm` (string, optional): Destination checksum algorithm: `CRC32`, `CRC32C`, `CRC64NVME`, `MD5`, `SHA1`, `SHA256`, `SHA512`, `XXHASH3`, `XXHASH64`, or `XXHASH128` (exact spelling). Omit it to preserve the source checksum when present.
- `content_type` (string, optional): Content type override (source headers and user metadata are preserved unless overridden)
- `storage_class` (string, optional): S3 storage class override, which does not affect metadata (RustFS accepts `STANDARD` and `REDUCED_REDUNDANCY` on copies and answers `InvalidStorageClass` for anything else)
- `cache_control` (string, optional): Cache control header override (source headers and user metadata are preserved unless overridden)
- `source_version_id` (string, optional): Version ID of the source object; copies that specific version instead of the latest one (find version IDs with `list_object_versions`)
- `metadata` (object, optional): User metadata key-value pairs to store on the copy instead of the source's metadata (applied with `REPLACE` metadata directive)
- `content_disposition` (string, optional): Content disposition header override (e.g. `attachment; filename=x`)
- `content_encoding` (string, optional): Content encoding header override (e.g. `gzip`)
- `content_language` (string, optional): Content language header override (e.g. `en-US`)
- `copy_source_if_match` (string, optional): Copy only if the source object's ETag matches (`412 PreconditionFailed` otherwise)
- `copy_source_if_none_match` (string, optional): Copy only if the source object's ETag differs (`412 PreconditionFailed` otherwise)
- `copy_source_if_modified_since` (string, optional): Copy only if the source object was modified after this moment — an ISO 8601 timestamp (`2030-01-05T00:00:00Z`) or the HTTP date the listings report (`Sat, 05 Jan 2030 00:00:00 GMT`); `412 PreconditionFailed` otherwise, and a value that parses as neither fails locally
- `copy_source_if_unmodified_since` (string, optional): Copy only if the source object was not modified after this moment — the same two spellings; `412 PreconditionFailed` otherwise, and a value that parses as neither fails locally
- `server_side_encryption` (string, optional): Server-side encryption of the copy (`AES256`, `aws:kms`, `aws:kms:dsse` — exact spelling, case-sensitive; anything else fails locally)
- `kms_key_id` (string, optional): KMS key ID to encrypt the copy with (requires `server_side_encryption` of `aws:kms` or `aws:kms:dsse`; RustFS additionally needs a configured and running KMS service)
- `tagging` (string, optional): URL-encoded `key=value` tag set to store on the copy (e.g. `tier=critical&env=prod`; a set that is not made of such pairs fails locally); requires `tagging_directive` of `REPLACE`
- `tagging_directive` (string, optional): Whether the copy keeps the source tags (`COPY`, the S3 default) or replaces them (`REPLACE`); a tag set can only be stored with `REPLACE`
- `sse_customer_algorithm` (string, optional): Store the copy with SSE-C: `AES256` (exact spelling); goes together with `sse_customer_key`, and neither goes together with `server_side_encryption` or `kms_key_id` (RustFS: "a request may name a server-managed encryption algorithm or a customer-provided key, not both"). The answer reports the copy as `AES256 (SSE-C)`
- `sse_customer_key` (string, optional): The base64-encoded 32-byte customer key the copy is stored with; its MD5 is computed locally and a malformed key fails before the request
- `copy_source_sse_customer_algorithm` (string, optional): Read an SSE-C-encrypted source object: `AES256` (exact spelling); goes together with `copy_source_sse_customer_key` — a source written with a customer key answers `400` without the pair. It can travel with `server_side_encryption`: it decrypts what is read and does not choose how the copy is stored
- `copy_source_sse_customer_key` (string, optional): The base64-encoded 32-byte key the source object was written with. A copy that overrides metadata reads the source's metadata first, with this key

The response reports the Base64 checksum values and checksum type (`FULL_OBJECT` or `COMPOSITE`) when the storage backend returns them. The ETag is separate. Copy validates the checksum algorithm, encryption and SSE-C pairs, tag pairs and directives, and conditional timestamps before sending a request. Destination SSE-C requires a customer key by itself. Source SSE-C can be used with server-managed destination encryption.

### `head_object`

Retrieve metadata (size, ETag, content type, storage class, server-side encryption, version, user metadata, Object Lock retention and legal hold, restore state) for an S3 object without downloading its content. The read can name a part of a multipart object and can carry RFC 7232 conditional reads: a failed condition comes back as `304 Not Modified` or `412 PreconditionFailed`.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `object_key` (string): S3 object key
- `version_id` (string, optional): Version ID for versioned objects
- `part_number` (number, optional): Part number (1-10000; anything else fails locally) to read the metadata of one part of a multipart object; the answer reports the part and `parts_count` when the storage backend provides them (AWS S3 does, RustFS does not)
- `checksum_mode` (boolean, optional): Ask the storage backend to report the checksums the version was stored with (`x-amz-checksum-mode: ENABLED`, default false); the answer lists every reported checksum (CRC32, CRC32C, CRC64NVME, SHA1, SHA256, SHA512, MD5, XXHASH3, XXHASH64, XXHASH128 — the Base64 values of the `x-amz-checksum-*` headers) and the `checksum_type` (how part-level checksums combine into the object-level one) when the backend provides them
- `if_match` (string, optional): ETag; succeeds only if the object's ETag matches (`412 PreconditionFailed` otherwise)
- `if_none_match` (string, optional): ETag or wildcard; succeeds only if the object's ETag differs (`304 Not Modified` on a match)
- `if_modified_since` (string, optional): Timestamp in ISO 8601 (`2030-01-05T00:00:00Z`) or as the HTTP date the listings report (`Sat, 05 Jan 2030 00:00:00 GMT`); succeeds only if the object was modified after this time (`304` otherwise)
- `if_unmodified_since` (string, optional): Timestamp in the same two spellings; succeeds only if the object was not modified after this time (`412` otherwise)
- `sse_customer_algorithm` (string, optional): `AES256` (exact spelling); goes together with `sse_customer_key` to read an object written with a customer key — such an object answers `400` without the pair, on RustFS as on AWS S3 (half-specified pairs and non-`AES256` algorithms fail locally)
- `sse_customer_key` (string, optional): The base64-encoded 32-byte key the object was written with; the key's MD5 is computed locally and travels with the request (the backends refuse a pair without it). The answer reports the algorithm and that MD5

### `get_object_attributes`

Get the attributes of an object version without downloading its content: ETag, the checksums it was stored with, the parts it was assembled from, storage class, and size.

**RustFS 1.0.7:** For copies using `MD5`, `XXHASH3`, `XXHASH64`, or `XXHASH128`, `GetObjectAttributes` can return an empty checksum element even though the checksum is stored. Use `head_object` with `checksum_mode: true` and the same version ID to read it.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `object_key` (string): S3 object key
- `version_id` (string, optional): Version ID to read the attributes of a specific version (default: the current version)
- `sse_customer_algorithm` (string, optional): `AES256` for an SSE-C object; provide together with `sse_customer_key`
- `sse_customer_key` (string, optional): The object's base64-encoded 32-byte customer key. The tool computes its MD5 locally and uses the pair on every page. Use an HTTPS endpoint for SSE-C.

Reports the checksums the storage backend recorded for the object (uploads through this server send a CRC32 checksum by default; a `COMPOSITE` value combines the part checksums and validates the whole object) and the part details it reports, including each part's size and its own Base64 checksum values when present. These are checksums of a completed object version, not the in-progress upload parts returned by `list_parts`. RustFS 1.0.7 can repeat the object-level composite checksum in each part's field; MCP labels that value rather than presenting it as an independent part checksum. MCP follows the backend's pagination markers and pins the requested or reported version when known. Invalid markers, missing continuation pages, or conflicting version IDs return an error instead of a partial listing. Some backends may still omit the part list on the initial read, even for multipart objects.

### `restore_object`

Request the restore of an archived object version: the storage backend retrieves the archived copy in the background and keeps it readable for the given number of days, after which only the archive remains. Requesting the restore again refreshes the expiry of an already-restored copy. An object that was never archived answers `InvalidObjectState`, and one already being restored answers `RestoreAlreadyInProgress`.

`days` is validated locally first (at least 1; RustFS and AWS S3 reject non-positive values), and the retrieval tier is sent inside `GlacierJobParameters` (AWS S3 enforces it; RustFS accepts the request without applying a tier). RustFS answers the restore with `200 OK` once it has queued the retrieval; AWS S3 answers `202 Accepted` and `200 OK` when the copy is already restored. `head_object` reports the restore state of an archived version — whether the retrieve is still running and until when the retrieved copy stays available — read from the `x-amz-restore` header when the storage backend sends it.

**WARNING: The retrieval bills per retrieved GiB on AWS S3, and the tiers trade speed for cost — check the tier before restoring large archives!**

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `object_key` (string): S3 object key of the archived object
- `version_id` (string, optional): Version ID of the archived version to restore
- `days` (integer): How many days the retrieved copy stays readable (at least 1)
- `tier` (string, optional): Retrieval tier: `"Expedited"` (minutes on AWS S3 Glacier Flexible Retrieval / Intelligent-Tiering Archive, archives up to 250 MB, most expensive), `"Standard"` (hours, the default), or `"Bulk"` (half a day or more, cheapest)

### `select_object_content`

Run a SQL query against an object on the storage backend, without downloading it: the query reads CSV, JSON, and Parquet objects (optionally gzip or bzip2 compressed) server-side and returns only the records the expression produced. RustFS and MinIO support S3 Select; AWS S3 has deprecated the service for new customers.

The parameters are validated locally before anything is sent (non-empty SQL expression, valid formats, an output cap between 1024 and 5242880 bytes, and a complete `scan_range_start` + `scan_range_end` pair for uncompressed CSV only). The options have to match the object's format as well: a compressed Parquet object (RustFS answers it with `InvalidRequestParameter`), `csv_field_delimiter` / `csv_file_header_info` on a JSON or Parquet object, and `json_type` on a CSV or Parquet object (which RustFS silently ignores) fail locally. Records that pass the cap are cut off on a valid UTF-8 boundary and reported as truncated, with the note suggesting a narrower expression, a higher `max_output_bytes`, or a scan range. An answer whose event stream ends without its `End` event — the storage backend cutting it short — is reported as an error rather than as a query that returned what it sent. The answer includes what the query touched (`bytes_scanned` / `bytes_processed` / `bytes_returned`).

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `object_key` (string): S3 object key to query
- `expression` (string): SQL expression, e.g. `SELECT * FROM S3Object s WHERE s._1 > 100` (CSV columns are `s._1`, `s._2`, ... — with a header row, the column names)
- `input_format` (string): Format the object is stored in: `"csv"`, `"json"`, or `"parquet"`
- `input_compression` (string, optional): Compression the object is stored with: `"none"` (the default), `"gzip"`, or `"bzip2"`; Parquet objects are never compressed, so anything but `"none"` fails locally for them
- `csv_field_delimiter` (string, optional): CSV only (refused for the other formats): character separating the fields of a row (default `,`)
- `csv_file_header_info` (string, optional): CSV only (refused for the other formats): `"use"` names the columns (the default), `"none"` means no header row, `"ignore"` skips it (case-insensitive)
- `json_type` (string, optional): JSON only (refused for the other formats): `"lines"` (one JSON value per line, the default) or `"document"`
- `output_format` (string, optional): `"csv"` or `"json"` (default: what the object is stored in, CSV for Parquet)
- `scan_range_start` / `scan_range_end` (integer, optional): Uncompressed CSV only: first/last byte of the range the query scans (must be provided together)
- `max_output_bytes` (integer, optional): Cap on the records the tool keeps, in bytes (1024-5242880, default 1048576)
- `sse_customer_algorithm` (string, optional): `AES256` for an SSE-C object; provide together with `sse_customer_key`
- `sse_customer_key` (string, optional): The object's base64-encoded 32-byte customer key. The tool computes its MD5 locally. Use an HTTPS endpoint for SSE-C.

### `presigned_url`

Generate a time-limited presigned URL for an S3 object, allowing download or upload without embedding AWS credentials in the client.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `object_key` (string): S3 object key
- `method` (string, optional): Operation the URL grants - `"get"` (download, default) or `"put"` (upload)
- `expires_in_secs` (number, optional): URL validity in seconds, 1-604800 (default: 3600)
- `version_id` (string, optional): `get` only: sign a download of a specific object version
- `content_type` (string, optional): `put` only: bind the URL to uploads that send this exact `Content-Type` header (included in the printed `curl` example)
- `response_content_type` (string, optional): `get` only: override the `Content-Type` header returned on download without modifying the object
- `response_content_disposition` (string, optional): `get` only: override the `Content-Disposition` header returned on download (e.g. `attachment; filename=report.pdf`)

**WARNING: Anyone holding the URL can perform the granted operation until it expires — share it carefully!**

### `presigned_post`

Generate a presigned S3 POST policy for browser form uploads: the client posts a multipart form (the returned fields plus the file) to the returned action URL, uploading an object directly without embedding AWS credentials in the client. The policy and its SigV4 signature are computed locally from the configured credentials — no request is sent, so generation works offline. Like `presigned_url`, the tool grants access and is hidden under `--read-only`.

Give exactly one destination: `key` pins the object the upload lands at, `key_prefix` allows any key under a prefix (the form's `key` field then carries `prefix${filename}`, which the browser expands to the uploaded file's name). When the server was started with `--session-token`, the token is bound into the policy and the form fields, so the policy is unusable without it. The policy expires at the ISO 8601 moment the answer reports; the form fields must be sent unchanged or the signature check fails.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `key` (string, optional): Exact destination key the upload lands at; give `key` or `key_prefix`, not both
- `key_prefix` (string, optional): Destination prefix: the upload may land at any key under it; give `key` or `key_prefix`, not both
- `content_type` (string, optional): Content-Type the upload must send; the policy binds the form to exactly this type
- `content_length_min` / `content_length_max` (integer, optional): Smallest / largest upload size in bytes the policy accepts; given together (S3 refuses the range request otherwise), with min not exceeding max
- `expires_in_secs` (number, optional): Policy validity in seconds, 1-604800 (default: 3600)

The answer carries the form action URL (addressed like every other request: buckets of custom endpoints ride on the path, the AWS default uses path style for dotted buckets or when `--force-path-style` is set), the field table (`key`, `Content-Type` when bound, `policy`, `x-amz-algorithm`, `x-amz-credential`, `x-amz-date`, `x-amz-security-token` when configured, `x-amz-signature`), and a curl example with literal `--form-string` values and the file field last. Presigned POST requires HTTPS for remote endpoints and accepts plain HTTP at a loopback IP for local development.

**RustFS compatibility:** RustFS 1.0.6 and 1.0.7 reject browser form uploads signed with temporary STS credentials when the session token is supplied only in the form. MCP already includes `x-amz-security-token` in both the signed policy and the form. Use a RustFS build containing the Gateway fix for STS browser uploads; it is on the 1.1.0 release branch, and no 1.0.x backport is planned. See [RustFS #9730](https://github.com/rustfs/rustfs/issues/9730#issuecomment-7460928597).

**WARNING: Anyone holding these form fields can upload under this policy until it expires — share it carefully!**

### `delete_object`

Permanently delete a single object from an S3 bucket, optionally a specific version for versioned objects.

**WARNING: This operation cannot be undone!**

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `object_key` (string): S3 object key to delete
- `version_id` (string, optional): Version ID for versioned objects
- `bypass_governance_retention` (boolean, optional): Delete a GOVERNANCE-retained version even before its retention expires; needs `s3:BypassGovernanceRetention` and does not touch COMPLIANCE retention (default false)

### `delete_objects`

Permanently delete multiple objects (up to 1,000 per request) from an S3 bucket in a single batch call, reporting per-key failures.

**WARNING: This operation cannot be undone!**

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `object_keys` (string[]): Object keys to delete (max 1000)
- `bypass_governance_retention` (boolean, optional): Delete GOVERNANCE-retained versions even before their retention expires; needs `s3:BypassGovernanceRetention` and does not touch COMPLIANCE retention (default false)

---

## Multipart Uploads & Server-Side Assembly

### `initiate_multipart_upload`

Start a multipart upload for a large file and get an upload ID for the subsequent part tools. What belongs to the object as a whole — its headers, its server-side encryption, its tags, its checksum algorithm, its Object Lock record — is set here, when the object is created, and applies once the upload is completed. For SSE-C, provide the same destination key and algorithm when starting, uploading or copying parts, and completing. Provide them to `list_parts` if the backend requires them. SSE-C multipart requests require HTTPS. Local testing can use HTTP with a loopback IP such as `127.0.0.1` or `[::1]`. This applies to both keys on multipart copies. Amazon S3 also requires SSE-C to be enabled on the bucket.

**Parameters:**

- `bucket_name` (string): Target S3 bucket
- `object_key` (string): S3 object key (destination path)
- `content_type` (string, optional): Content type of the final object
- `storage_class` (string, optional): S3 storage class (RustFS accepts `STANDARD` and `REDUCED_REDUNDANCY` on writes and answers `InvalidStorageClass` for anything else — archive classes belong to lifecycle transitions, which restore_object can retrieve from)
- `cache_control` (string, optional): Cache control header
- `metadata` (object, optional): User metadata key-value pairs (x-amz-meta-*)
- `server_side_encryption` (string, optional): Server-side encryption applied to every part and the final object: `AES256`, `aws:kms`, or `aws:kms:dsse` (exact spelling, case-sensitive)
- `kms_key_id` (string, optional): KMS key to encrypt with when `server_side_encryption` is `aws:kms` or `aws:kms:dsse`
- `tagging` (string, optional): URL-encoded `key=value` tag set to store on the object once it is assembled (e.g. `tier=critical&env=prod`; a set that is not made of such pairs fails locally)
- `content_disposition` (string, optional): Content disposition header of the final object (e.g. `attachment; filename=x`)
- `content_encoding` (string, optional): Content encoding header of the final object (e.g. `gzip`)
- `content_language` (string, optional): Content language header of the final object (e.g. `en-US`)
- `checksum_algorithm` (string, optional): One of `CRC32`, `CRC32C`, `SHA1`, `SHA256`, or `CRC64NVME` (case-sensitive). Pass the same algorithm to each `upload_part` call. The backend computes the checksum for `upload_part_copy`. Record each returned checksum with its part number and ETag, then include it as `checksum` in `complete_multipart_upload` for composite-checksum uploads such as `SHA256` on Amazon S3.
- `checksum_type` (string, optional): `FULL_OBJECT` with CRC32, CRC32C, or CRC64NVME; `COMPOSITE` with CRC32, CRC32C, SHA1, or SHA256. Set `checksum_algorithm` explicitly when using this option. Omit the type to keep the backend's default
- `object_lock_mode` (string, optional): Retention stored with the completed version, `GOVERNANCE` or `COMPLIANCE`; pairs with `object_lock_retain_until_date` and needs a bucket with Object Lock enabled — the answer spells out that completing the upload locks the version
- `object_lock_retain_until_date` (string, optional): ISO 8601 or HTTP-date moment until which the version stays retained (requires `object_lock_mode`; the storage refuses a moment in the past)
- `object_lock_legal_hold_status` (string, optional): Legal hold stored with the completed version, `ON` or `OFF`
- `website_redirect_location` (string, optional): Redirect served from the object when it is requested through the bucket's website endpoint (e.g. `/another-key`)
- `expires` (string, optional): `Expires` header served with the object, as an ISO 8601 timestamp or an HTTP date
- `sse_customer_algorithm` (string, optional): `AES256` for the SSE-C destination; provide together with `sse_customer_key`
- `sse_customer_key` (string, optional): The destination's base64-encoded 32-byte customer key; its MD5 is computed locally

### `upload_part`

Upload a local file as a single multipart part (part numbers 1-10000). Each part (except the last) must be at least 5 MB. An uploaded part under that size is accepted and answered with a note: fine as the last part of the upload, refused by `complete_multipart_upload` (`EntityTooSmall`) as any other part.

**Parameters:**

- `local_file_path` (string): Path to the local part file (the whole file is sent as one part)
- `bucket_name` (string): Target S3 bucket
- `object_key` (string): S3 object key of the final object
- `upload_id` (string): Upload ID from initiate_multipart_upload
- `part_number` (number): Part number, 1-10000
- `checksum_algorithm` (string, optional): Checksum algorithm of this part, the tool computing the value while it streams the file: `CRC32`, `CRC32C`, `SHA1`, `SHA256`, or `CRC64NVME` (exact spelling, case-sensitive). Use the algorithm named by `initiate_multipart_upload` on every part. Leave it out for an upload that named none. On RustFS main with [#9953](https://github.com/rustfs/rustfs/pull/9953), a missing or different algorithm returns HTTP 400 `InvalidRequest`, and a digest mismatch returns HTTP 400 `BadDigest`. Older builds can return `InternalError` for a missing checksum
- `sse_customer_algorithm` (string, optional): `AES256` for the SSE-C destination; provide together with `sse_customer_key`
- `sse_customer_key` (string, optional): The destination's base64-encoded 32-byte customer key; its MD5 is computed locally

### `upload_part_copy`

Upload one part of a multipart upload by copying an existing object server-side. The part is either the whole source object or an inclusive byte range (`range` as `"<start>-<end>"`). Record the returned ETag and any checksum for `complete_multipart_upload`. Each part except the last must cover at least 5 MiB. A ranged copy reports its byte count and warns when it falls below that minimum.

**Parameters:**

- `bucket_name` (string): Target S3 bucket
- `object_key` (string): S3 object key of the final object
- `upload_id` (string): Upload ID from initiate_multipart_upload
- `part_number` (number): Part number, 1-10000
- `source_bucket` (string): Name of the source S3 bucket
- `source_key` (string): Key of the source object to copy
- `source_version_id` (string, optional): Version ID of the source object; copies that specific version instead of the latest one
- `range` (string, optional): Byte range of the source object to copy as `"<start>-<end>"` (zero-based, inclusive byte offsets, e.g. `0-5242879` for the first 5 MB); omit it to copy the whole source object
- `copy_source_if_match` (string, optional): Copy only if the selected source ETag matches
- `copy_source_if_none_match` (string, optional): Copy only if the selected source ETag differs
- `copy_source_if_modified_since` (string, optional): Copy only if the selected source was modified after this ISO 8601 or HTTP date
- `copy_source_if_unmodified_since` (string, optional): Copy only if the selected source was not modified after this ISO 8601 or HTTP date
- `copy_source_sse_customer_algorithm` (string, optional): Read an SSE-C-encrypted source object: `AES256` (exact spelling); goes together with `copy_source_sse_customer_key`
- `copy_source_sse_customer_key` (string, optional): The base64-encoded 32-byte key the source object was written with; a source under a customer key answers `400` without the pair, and a half-specified pair fails locally
- `sse_customer_algorithm` (string, optional): `AES256` for the SSE-C destination; provide together with `sse_customer_key`
- `sse_customer_key` (string, optional): The destination's base64-encoded 32-byte customer key; its MD5 is computed locally

Use the same `source_version_id` on every part when versioning is available, or reuse the original ETag with `copy_source_if_match` to detect an ETag change. These conditions apply to the source, not the destination. If the source condition fails, stop instead of combining parts from different revisions. The backend decides how combined conditions are evaluated.

### `list_parts`

List the parts uploaded so far, including each part's ETag and checksum when the backend reports one.

Some backends, including RustFS 1.0.7 for SSE-C uploads, can omit part checksums from this listing. For composite-checksum uploads, keep the digests from `upload_part` and `upload_part_copy` for completion.

**Parameters:**

- `bucket_name` (string): Target S3 bucket
- `object_key` (string): S3 object key of the final object
- `upload_id` (string): Upload ID from initiate_multipart_upload
- `sse_customer_algorithm` (string, optional): `AES256` for the SSE-C destination; provide together with `sse_customer_key`
- `sse_customer_key` (string, optional): The destination's base64-encoded 32-byte customer key; its MD5 is computed locally

### `list_multipart_uploads`

List the in-progress multipart uploads of a bucket — the uploads started with `initiate_multipart_upload` that are not yet completed or aborted — with optional prefix filtering, directory-style browsing, and pagination. Each entry carries the upload ID used by `upload_part`, `upload_part_copy`, `list_parts`, `complete_multipart_upload`, and `abort_multipart_upload`. Unfinished uploads keep consuming storage: cancel the ones you no longer need with `abort_multipart_upload`.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `prefix` (string, optional): Prefix to filter the keys of in-progress uploads
- `delimiter` (string, optional): Character to group keys by (e.g. `/` for directory browsing; matching prefixes are returned as Directories)
- `max_uploads` (number, optional): Maximum uploads per page, 1-1000 (default: 1000)
- `key_marker` (string, optional): Key marker from a truncated response to fetch the next page
- `upload_id_marker` (string, optional): Upload ID marker from a truncated response (used together with `key_marker`)
- `encoding_type` (string, optional): `url` requests URL encoding for keys with characters XML cannot carry. If the backend declares URL encoding, MCP decodes keys, common prefixes, and the next key marker. Upload IDs and upload ID markers remain unchanged. Reuse the returned markers as shown and keep the same encoding option on the next page.

### `complete_multipart_upload`

Assemble the uploaded parts into the final object. Parts are sorted by part number automatically.

The receipt includes the assembled object's checksum values and checksum type when the backend returns them. These are not the individual part checksums. If the response omits the checksum, use `head_object` with `checksum_mode: true`, the returned version ID (if available), and the SSE-C key when required.

**Parameters:**

- `bucket_name` (string): Target S3 bucket
- `object_key` (string): S3 object key of the final object
- `upload_id` (string): Upload ID from initiate_multipart_upload
- `parts` (array): Objects with `part_number` and `etag`, plus an optional `checksum` object containing `algorithm` and the Base64 `value` returned by `upload_part`, `upload_part_copy`, or `list_parts`. Include the checksum of each part for an Amazon S3 composite-checksum upload.
- `expected_checksum` (object, optional): The independently computed checksum of the assembled bytes, with `algorithm` (CRC32, CRC32C, or CRC64NVME) and standard Base64 `value` (4 bytes for CRC32/CRC32C, 8 for CRC64NVME before encoding). Use it only with an upload started as `FULL_OBJECT` with the same algorithm. Do not reuse a part checksum or append a part-count suffix. A backend that supports full-object checksum validation checks this value before committing the object. RustFS 1.0.7 can return HTTP 500 `InternalError` rather than `BadDigest` on a mismatch; verify the expected digest before retrying
- `if_match` (string, optional): Complete only if the destination's current ETag matches. Pass the ETag as S3 returned it. This condition applies to the destination, not an uploaded part
- `if_none_match` (string, optional): `"*"` only. Complete only if no current object exists at the destination. Do not combine with `if_match`
- `sse_customer_algorithm` (string, optional): `AES256` for the SSE-C destination; provide together with `sse_customer_key`
- `sse_customer_key` (string, optional): The destination's base64-encoded 32-byte customer key; its MD5 is computed locally

The backend checks these conditions at completion, not when the upload is initiated. A failed condition returns HTTP 412. A concurrent conflict can return HTTP 409 on S3; do not assume the same upload ID can be retried after a 409.

### `abort_multipart_upload`

Abort a multipart upload and permanently discard all parts uploaded so far.

**WARNING: This operation cannot be undone!**

**Parameters:**

- `bucket_name` (string): Target S3 bucket
- `object_key` (string): S3 object key of the final object
- `upload_id` (string): Upload ID from initiate_multipart_upload

---

## Versioning

### `get_bucket_versioning`

Get the versioning configuration of a bucket: `Enabled`, `Suspended`, or never enabled.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

### `put_bucket_versioning`

Enable or suspend versioning for a bucket. Suspending keeps the existing versions; it only stops new ones from being created. RustFS refuses to suspend a bucket with an Object Lock configuration (`InvalidBucketState`) and refuses suspension while a replication configuration exists.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `status` (string): Versioning state to set — `"enabled"` or `"suspended"`

### `list_object_versions`

List every version and delete marker of the objects in a bucket, newest first per key. Returns the version IDs used by `get_object`, `copy_object`, and `delete_object_versions`.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `prefix` (string, optional): Prefix to filter keys
- `delimiter` (string, optional): Character to group keys by (e.g. `/` for directory browsing; matching prefixes are returned as Directories)
- `max_keys` (number, optional): Maximum entries (versions + delete markers) per page, 1-1000 (default: 1000)
- `key_marker` (string, optional): Key marker from a truncated response to fetch the next page
- `version_id_marker` (string, optional): Version ID marker from a truncated response (used together with `key_marker`)
- `encoding_type` (string, optional): `url` requests URL encoding on the backend. MCP decodes version and delete-marker keys, common prefixes, and the next key marker only when the backend declares URL encoding. Version IDs and their markers remain unchanged. Use the same encoding option on the next page.

### `delete_object_versions`

Permanently delete specific object versions or delete markers (up to 1,000 per request) in a single batch call, reporting per-version failures.

**WARNING: This operation cannot be undone!**

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `versions` (array): Object versions to delete, each with a `key` and a `version_id` from `list_object_versions` (max 1000)
- `bypass_governance_retention` (boolean, optional): Delete GOVERNANCE-retained versions even before their retention expires; needs `s3:BypassGovernanceRetention` and does not touch COMPLIANCE retention (default false)

---

## Object Lock (WORM Retention & Legal Hold)

### `get_bucket_lock_configuration`

Get the Object Lock configuration of a bucket: whether Object Lock is enabled and which retention period new object versions receive by default. A bucket without Object Lock is reported as not enabled rather than as a failure: AWS S3, MinIO, and RustFS all answer its absence with `ObjectLockConfigurationNotFoundError`, and the tool first confirms that the bucket exists, because some storage backends give the same answer for a bucket that does not exist.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

### `put_bucket_lock_configuration`

Set or remove the default retention period that every new object version of a bucket receives. The bucket must have Object Lock enabled, which the tool verifies before sending the update — on AWS, a request for a bucket without it would irreversibly enable Object Lock and permanently enable versioning (`create_bucket` with `object_lock_enabled` turns it on).

**WARNING: Retained versions cannot be deleted or overwritten until their retention expires — a COMPLIANCE retention cannot be shortened or removed at all!**

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `mode` (string, optional): Retention mode — `"GOVERNANCE"` (users with `s3:BypassGovernanceRetention` can shorten it) or `"COMPLIANCE"` (cannot be shortened or removed until it expires)
- `days` (number, optional): Retention period in days (at least 1); set exactly one of `days` and `years`
- `years` (number, optional): Retention period in years (at least 1); set exactly one of `days` and `years`

To set a default retention, pass `mode` together with exactly one of `days` and `years`. Omit all three parameters to remove the default retention again: Object Lock stays enabled for the bucket, and versions that already carry a retention period keep it.

### `get_object_retention`

Get the retention period of an object version: the mode and the moment until which the version cannot be deleted or overwritten. "Nothing applies" is reported as such rather than as a failure, whichever way the storage backend says it: a version without a retention period (`NoSuchObjectLockConfiguration` on AWS S3, MinIO, and RustFS, or an empty answer on older RustFS), or a bucket with Object Lock disabled (`InvalidRequest` on all three, each with its own wording). For the latter the tool reads the bucket's Object Lock configuration to confirm it, and the note of the read says whether the version or the bucket is the reason. A missing object, version, or bucket stays an error.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `object_key` (string): S3 object key
- `version_id` (string, optional): Version ID to read the retention of a specific version (default: the current version)

### `put_object_retention`

Set the retention period of an object version until a given moment. Until then the version cannot be deleted or overwritten.

**WARNING: A COMPLIANCE retention cannot be shortened or removed until it expires — not even by the root account!**

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `object_key` (string): S3 object key
- `mode` (string): Retention mode — `"GOVERNANCE"` (users with `s3:BypassGovernanceRetention` can shorten it) or `"COMPLIANCE"` (cannot be shortened or removed until it expires)
- `retain_until` (string): Moment until which the version stays retained, as an ISO 8601 UTC timestamp (e.g. `2030-01-01T00:00:00Z`); must lie in the future
- `bypass_governance_retention` (boolean, optional): Allow shortening an existing GOVERNANCE retention; requires the `s3:BypassGovernanceRetention` permission (default: false)
- `version_id` (string, optional): Version ID to set the retention of a specific version (default: the current version)

The bucket needs Object Lock enabled (`create_bucket` with `object_lock_enabled`), and the retention belongs to a single object version: overwriting the object creates a new version with its own retention.

### `get_object_legal_hold`

Get the legal hold status of an object version. A version without a legal hold, or a bucket with Object Lock disabled, is reported as no legal hold rather than as a failure, and the note of the read says which of the two it is (see `get_object_retention` for how the backends answer each case). An explicit `OFF` stays distinguishable from no legal hold.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `object_key` (string): S3 object key
- `version_id` (string, optional): Version ID to read the legal hold of a specific version (default: the current version)

### `put_object_legal_hold`

Set or remove the legal hold of an object version. While the hold is on, the version cannot be deleted or overwritten.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `object_key` (string): S3 object key
- `status` (string): Legal hold status — `"ON"` or `"OFF"`
- `version_id` (string, optional): Version ID to set the legal hold of a specific version (default: the current version)

The bucket needs Object Lock enabled (`create_bucket` with `object_lock_enabled`), and the hold belongs to a single object version.

---

## Bucket Lifecycle

### `get_bucket_lifecycle`

Get the lifecycle rules of a bucket: when objects expire, move to another storage class, or get cleaned up. Returns a readable summary and the rules as JSON, which can be edited and sent back through `put_bucket_lifecycle`.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

### `put_bucket_lifecycle`

Set the lifecycle rules of a bucket, replacing the current configuration.

**WARNING: Expiration actions permanently delete objects — review the rules before applying them!**

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `rules` (array): The complete lifecycle configuration (1-1000 rules). Each rule has:
  - `id` (string, optional): Unique rule identifier (max 255 characters)
  - `status` (string): `"enabled"` or `"disabled"`
  - `prefix` (string, optional): Key prefix the rule applies to; omit it to match the whole bucket
  - `tags` (object, optional): Tags the object must carry (all of them)
  - `object_size_greater_than` / `object_size_less_than` (number, optional): Size filter in bytes
  - `expiration` (object, optional): Exactly one of `days`, `date` (ISO 8601), or `expired_object_delete_marker` (true)
  - `transitions` (array, optional): Each with a `storage_class` and exactly one of `days` or `date`
  - `noncurrent_version_transitions` (array, optional): Each with `days` (at least 1), `storage_class`, and an optional `newer_noncurrent_versions`
  - `noncurrent_version_expiration` (object, optional): `days` (at least 1), `newer_noncurrent_versions`, or both
  - `abort_incomplete_multipart_upload_after_days` (number, optional): Discard incomplete multipart uploads after this many days

  Every rule needs at least one action.

### `delete_bucket_lifecycle`

Remove every lifecycle rule from a bucket. Objects are then kept until they are deleted by hand.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

---

## Cross-Bucket Replication

### `get_bucket_replication`

Get the replication configuration of a bucket: the role used for copying — an IAM role on AWS S3, the ARN of a replication target configured on the server on MinIO and RustFS — and the rules deciding which object versions are copied to which destination bucket. Returns a readable summary and the rules as JSON, which can be edited and sent back through `put_bucket_replication`. Settings the tool does not model (destination account, access control translation, replication metrics, replication time control, encryption configuration, source selection criteria) are listed as a warning, and `put_bucket_replication` refuses to replace such a configuration, because its request would drop them. A bucket without replication is reported as such instead of as a failure (AWS S3, MinIO, and RustFS answer `ReplicationConfigurationNotFoundError`).

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

### `put_bucket_replication`

Set the replication rules of a bucket, replacing the current configuration. Rules copy new object versions to another bucket, selected by prefix and tags.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket to replicate from
- `role` (string): ARN of an IAM role on AWS S3, e.g. `arn:aws:iam::123456789012:role/replicator`; on MinIO and RustFS the ARN of a replication target configured on the server, e.g. `arn:rustfs:replication::<deployment-id>:<bucket>` — both answer `InvalidRequest` for anything else
- `rules` (array): The complete replication configuration (1-1000 rules). Each rule has:
  - `id` (string, optional): Unique rule identifier (max 255 characters)
  - `status` (string): `"enabled"` or `"disabled"`
  - `priority` (number, optional): Precedence among rules whose filters overlap; a rule without one counts as 0, and priorities must be unique (MinIO and RustFS refuse the configuration otherwise)
  - `prefix` (string, optional): Key prefix the rule applies to; omit it to match the whole bucket
  - `tags` (object, optional): Tags the object must carry (all of them)
  - `delete_marker_replication` (boolean, optional): Whether deleting a source object also places a delete marker on the copy; MinIO and RustFS refuse it on a rule that selects by a single tag
  - `existing_object_replication` (boolean, optional): Whether object versions that already exist are copied once when the rule is created
  - `destination` (object): `bucket` (a name or an ARN such as `arn:aws:s3:::backup` — AWS S3 requires the ARN form; it must differ from the source bucket) and an optional `storage_class` (AWS S3 storage classes; RustFS keeps `STANDARD` copies only and refuses any other class)

  The bucket needs versioning enabled (`put_bucket_versioning`), which MinIO and RustFS check before they accept replication, and rules without `existing_object_replication` only copy object versions created after the rule. RustFS also refuses the settings listed under `get_bucket_replication`.

### `delete_bucket_replication`

Remove every replication rule written through S3 from a bucket, then read the configuration back and report what the storage backend kept. On AWS S3 and MinIO nothing is left: new object versions are then kept in this bucket only, and copies that already reached the destination buckets stay there. On RustFS the rules a site replication manages survive the request and stay in effect, and the tool reports them instead of claiming that the bucket stopped replicating.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

---

## Access Control (Bucket Policies & ACLs)

### `get_bucket_policy`

Get the resource policy of a bucket as a JSON document describing who may access the bucket and its objects.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

### `put_bucket_policy`

Set the resource policy of a bucket from a JSON policy document, replacing the current policy.

**WARNING: A policy can expose a bucket or its objects to other accounts or to everyone — review it before applying!**

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `policy` (object): The complete bucket policy as a JSON resource policy document (`Version` + `Statement` array), passed as a JSON object rather than an escaped string

### `delete_bucket_policy`

Remove the resource policy from a bucket. Access then falls back to the bucket's remaining access controls such as bucket or object ACLs; public ACL grants are not revoked.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

### `get_bucket_policy_status`

Get whether a bucket's policy grants public access. A bucket without a policy is reported as not public with `Policy set: false` instead of as a failure — AWS S3 answers `NoSuchBucketPolicy` for it, while RustFS and MinIO evaluate the bucket's policy access and answer `IsPublic: false`. Because RustFS and MinIO answer that `200` even for a bucket without any policy, the tool follows up with the `get_bucket_policy` read to tell "no policy" from "a policy that is not public"; a failed follow-up fails the whole call rather than guessing. The status only covers the policy: ACLs are a separate way to share a bucket, and the response note points at `get_bucket_acl` and the public access block tools. An answer that carries no `IsPublic` fails the call instead of being read as a private bucket.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

### `get_public_access_block`

Get the public access block configuration of a bucket: the four settings that keep public ACLs and public policies out (`BlockPublicACLs`, `IgnorePublicACLs`, `BlockPublicPolicy`, `RestrictPublicBuckets`).

A bucket without a configuration is reported as "not configured" instead of as a failure, whether the storage backend answers the S3-standard `404 NoSuchPublicAccessBlockConfiguration` (AWS S3 and [updated RustFS](https://github.com/rustfs/rustfs/pull/9844)) or the same error code with HTTP 500 (older RustFS). MCP checks that the bucket is reachable before reporting "not configured"; a missing bucket is still an error. MinIO does not implement the subresource and answers `NotImplemented`. The note names the backend that enforces each setting: AWS S3 enforces all four; RustFS enforces the policy-side ones (`BlockPublicPolicy` makes its `put_bucket_policy` answer AccessDenied for a policy that allows public principals, and `RestrictPublicBuckets` makes its authorization deny public access) and only stores the ACL-side ones.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

### `put_public_access_block`

Set the public access block configuration of a bucket, replacing the current one. Each of the four settings defaults to `false`; a configuration with all four off is the S3 default and is the same as having none.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `block_public_acls` (boolean, optional): Reject new ACLs that grant public access and object/bucket puts that carry a public ACL (default false)
- `ignore_public_acls` (boolean, optional): Ignore public ACLs on existing objects and buckets while authorizing requests (default false)
- `block_public_policy` (boolean, optional): Reject bucket policies that grant public access (default false)
- `restrict_public_buckets` (boolean, optional): Restrict access to the bucket to authorized users and service principals only, whatever the bucket policy allows (default false)

### `delete_public_access_block`

Remove the public access block configuration from a bucket, so public access is again whatever the bucket's ACLs and policy grant. The response suggests reading the configuration back and checking the bucket policy before relying on the bucket staying private.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

### `get_bucket_acl`

Get the access control list (ACL) of a bucket: its owner and the permissions granted to accounts, everyone, or authenticated users.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

### `put_bucket_acl`

Apply a canned ACL to a bucket, replacing its whole ACL, then read the ACL back to confirm that the storage backend applied it.

**WARNING: `public-read` and `public-read-write` make the bucket readable — or writable — by everyone on the internet!**

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `acl` (string): Canned ACL to apply — `"private"`, `"public-read"`, `"public-read-write"`, or `"authenticated-read"`

### `get_object_acl`

Get the access control list (ACL) of an object version: its owner and the permissions granted to accounts, everyone, or authenticated users.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `object_key` (string): S3 object key
- `version_id` (string, optional): Version ID to read the ACL of a specific version (default: the current version)

### `put_object_acl`

Apply a canned ACL to an object version, replacing its whole ACL, then read the ACL back to confirm that the storage backend applied it.

**WARNING: `public-read` and `public-read-write` make the object readable — or writable — by everyone on the internet!**

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `object_key` (string): S3 object key
- `acl` (string): Canned ACL to apply — `"private"`, `"public-read"`, `"public-read-write"`, `"authenticated-read"`, `"bucket-owner-read"`, or `"bucket-owner-full-control"`
- `version_id` (string, optional): Version ID to set the ACL of a specific version (default: the current version)

Some S3-compatible servers accept ACL requests without applying them, and access that should have been revoked may linger. `put_bucket_acl` and `put_object_acl` therefore read the ACL back afterwards and report an unconfirmed result unless the policy matches the ACL's full expectation: the owner's FULL_CONTROL, exactly the ACL's group grants, and nothing extra. The two bucket-owner ACLs are additionally verified against the bucket owner's canonical ID (read from the bucket) and stay unconfirmed when the backend does not report it. RustFS is such a server: it accepts every canned-ACL and grant-header request, but applies none of them — every ACL read answers with a single grant, the bucket owner's FULL_CONTROL, naming the owner; ACL XML bodies are refused with `NotImplemented`. Anonymous access there is decided exclusively by the bucket policy. Manage public access with a bucket policy (`put_bucket_policy`) instead.

---

## Server-Side Encryption

### `get_bucket_encryption`

Get the default server-side encryption configuration of a bucket: the SSE algorithm, the KMS key, and the Bucket Key setting of each rule.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

### `put_bucket_encryption`

Set the default server-side encryption of a bucket by replacing its configuration with a single rule. The rule applies to new objects only; existing objects are not re-encrypted.

**WARNING: This replaces the existing encryption configuration; the previous rule is not kept!**

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `sse_algorithm` (string): Server-side encryption algorithm - `"AES256"` (SSE-S3), `"aws:kms"` (SSE-KMS), or `"aws:kms:dsse"` (exact spelling, case-sensitive)
- `kms_key_id` (string, optional): KMS key ID, ARN, or alias (only used with `aws:kms` and `aws:kms:dsse`)
- `bucket_key_enabled` (boolean, optional): Bucket Key setting, which reduces KMS request costs (only supported with `aws:kms`; S3 does not apply Bucket Keys to `AES256` or `aws:kms:dsse`)

Backend notes: RustFS refuses `aws:kms:dsse` (it accepts `AES256` and `aws:kms` only), and both of its accepted algorithms need the encryption service configured first — SSE-S3 answers `InvalidRequest` until `RUSTFS_SSE_S3_MASTER_KEY` is set, and SSE-KMS needs a configured and running KMS service.

### `delete_bucket_encryption`

Remove the default server-side encryption configuration of a bucket. Subsequent writes follow the backend's default encryption behavior — on Amazon S3, removing the configuration resets the default to SSE-S3.

**WARNING: This operation cannot be undone!**

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

---

## Bucket & Object Tagging

### `get_bucket_tagging`

Get the tags (key-value pairs) of a bucket.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

### `put_bucket_tagging`

Set the tags of a bucket. The given tags replace every existing tag of the bucket.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `tags` (object): Tags to attach — key-value pairs, at most 50; keys up to 128 and values up to 256 characters

### `delete_bucket_tagging`

Remove every tag from a bucket.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

### `get_object_tagging`

Get the tags (key-value pairs) of an object, or of a specific version of it.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `object_key` (string): S3 object key
- `version_id` (string, optional): Version ID to read the tags of a specific version (default: the current version)

### `put_object_tagging`

Set the tags of an object, or of a specific version of it. The given tags replace every existing tag of that object version.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `object_key` (string): S3 object key
- `tags` (object): Tags to attach — key-value pairs, at most 10; keys up to 128 and values up to 256 characters
- `version_id` (string, optional): Version ID to tag a specific version (default: the current version)

### `delete_object_tagging`

Remove every tag from an object, or from a specific version of it.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `object_key` (string): S3 object key
- `version_id` (string, optional): Version ID to untag a specific version (default: the current version)

---

## CORS

### `get_bucket_cors`

Get the cross-origin resource sharing (CORS) rules of a bucket: the origins, HTTP methods, and headers that browsers on other origins may use. A bucket without a CORS configuration is reported as having no rules.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

### `put_bucket_cors`

Replace the CORS configuration of a bucket with the given rules. The rules replace the whole configuration, so send every rule that should apply.

**WARNING: This operation replaces the existing CORS configuration!**

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `rules` (array): Complete CORS configuration that replaces the current one (at least one rule; use `delete_bucket_cors` to remove the configuration). Each rule is an object with:
  - `id` (string, optional): Unique identifier of the rule (up to 255 characters)
  - `allowed_methods` (string[]): HTTP methods the rule allows; each must be exactly `GET`, `PUT`, `POST`, `DELETE`, or `HEAD` (case-sensitive)
  - `allowed_origins` (string[]): Origins allowed to call the bucket, e.g. `https://app.example.com` or `*`
  - `allowed_headers` (string[], optional): Request headers allowed in preflight requests, e.g. `Content-Type` or `*`
  - `expose_headers` (string[], optional): Response headers browsers may read, e.g. `ETag`
  - `max_age_seconds` (number, optional): Seconds browsers may cache preflight responses, 0-86400

### `delete_bucket_cors`

Remove the CORS configuration of a bucket. Afterwards browsers on other origins are no longer allowed to make cross-origin requests to the bucket.

**WARNING: This operation removes the CORS configuration — cross-origin browser requests to the bucket stop working until a new one is set!**

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

---

## Event Notifications

### `get_bucket_notification`

Get the notification configuration of a bucket: which object events are delivered to which Lambda functions, queues, or topics. Returns a readable summary and the rules as JSON, which can be edited and sent back through `put_bucket_notification`. Refuses buckets that also have an EventBridge notification configuration, which this tool cannot show or edit (putting rules back over one would disable EventBridge).

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

### `put_bucket_notification`

Replace the notification configuration of a bucket with the given rules. The rules replace the whole configuration, so send every rule that should apply.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `rules` (array): Complete notification configuration that replaces the current one (at least one rule; use `delete_bucket_notification` to remove the configuration). Each rule is an object with:
  - `destination` (string): Where the events are delivered — `"lambda"`, `"queue"`, or `"topic"`
  - `arn` (string): ARN of the destination: on AWS the ARN of the Lambda function, SQS queue, or SNS topic; on RustFS the ARN of a configured target in the form `arn:rustfs:sqs::<id>:<name>` (e.g. `arn:rustfs:sqs::primary:webhook`)
  - `events` (string[]): S3 events that trigger a notification, e.g. `s3:ObjectCreated:*` or `s3:ObjectRemoved:Delete` (at least one)
  - `prefix` (string, optional): Only keys that start with this prefix trigger the rule. Given literally, e.g. `reports+2026/`; the tool encodes it for the wire, where S3 reads `+` as a space
  - `suffix` (string, optional): Only keys that end with this suffix trigger the rule. Given literally and encoded like the prefix
  - `id` (string, optional): Unique identifier of the rule (up to 255 characters)

RustFS accepts notification rules only after at least one notification target is configured on the server, for example a webhook target defined through its environment; until then it answers every notification write with `InternalError` ("No notify targets configured"), naming the env vars to set.

### `delete_bucket_notification`

Remove every notification rule from a bucket. Object events of the bucket are then no longer delivered anywhere.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

The current configuration is read first: a bucket that delivers no notifications is reported as such and nothing is sent — some storage backends refuse even an empty notification write (RustFS refuses every notification request until a target is configured on the server). A bucket whose notifications are managed by EventBridge is refused for the same reason as in `get_bucket_notification`: putting rules back over it would disable EventBridge. MCP clears the configuration using the standard [`PutBucketNotificationConfiguration`](https://docs.aws.amazon.com/AmazonS3/latest/API/API_PutBucketNotificationConfiguration.html) API with an empty configuration. It does not depend on the [RustFS-specific configuration DELETE](https://github.com/rustfs/rustfs/pull/9931).

---

## Server Access Logging

### `get_bucket_logging`

Get the server access logging configuration of a bucket: the log target bucket requests are recorded to, and the key prefix they are stored under. Settings the tool does not model (log-object access grants, a partitioned log-object key format) are reported as a warning rather than failing the read.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

### `put_bucket_logging`

Enable server access logging for a bucket: its requests are then recorded as objects in a log target bucket. The request replaces the whole configuration, so a bucket whose current configuration holds settings the tool does not model (log-object access grants, a partitioned log-object key format) is refused — manage such a bucket with the storage backend's own tooling, or remove its configuration first (`delete_bucket_logging`).

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket whose requests are recorded
- `target_bucket` (string): Bucket the access logs are written to; it should exist and allow the logging service to write to it
- `target_prefix` (string, optional): Prefix of the keys the logs are stored under, e.g. `logs/` (default: the root of the target bucket)

On AWS, the target bucket needs a bucket policy that lets the S3 logging service write to it (`put_bucket_policy`). Storage backends differ in whether they deliver the logs: RustFS stores the configuration but does not write log objects.

### `delete_bucket_logging`

Disable server access logging for a bucket. Logs that were already written stay in the log target bucket.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

The current configuration is read first: a bucket that records no access logs is reported as such and nothing is sent. MCP disables logging using the standard [`PutBucketLogging`](https://docs.aws.amazon.com/AmazonS3/latest/API/API_PutBucketLogging.html) API with an empty logging status. It does not depend on the [RustFS-specific configuration DELETE](https://github.com/rustfs/rustfs/pull/9931).

---

## Static Website Hosting

### `get_bucket_website`

Get the website configuration of a bucket: the index document served for a request ending with `/`, the error document, a redirect of all requests, and routing rules. Returns a readable summary and the configuration as JSON, which can be edited and sent back through `put_bucket_website`.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

### `put_bucket_website`

Set the website configuration of a bucket, replacing the current one. Visitors can only be served objects that a bucket policy lets everyone read (`put_bucket_policy`).

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `index_document_suffix` (string, optional): Suffix of the key served when a request ends with `/`, e.g. `index.html`; required unless `redirect_all_requests_to` is set
- `error_document_key` (string, optional): Key of the document served for errors, e.g. `errors/404.html`
- `redirect_all_requests_to` (object, optional): Host that every request is redirected to instead of serving documents, as `{"host_name": "www.example.com", "protocol": "HTTPS"}`; cannot be combined with the other settings
- `routing_rules` (array, optional): Rules that redirect requests whose key starts with a given prefix, each as `{"key_prefix_equals": "docs/", "replace_key_prefix_with": "documents/"}`. `key_prefix_equals` may be empty to match every key (e.g. prepending `archive/` to all keys); only `replace_key_prefix_with` must be set

The storage backend serves the website on its website endpoint. RustFS serves it anonymously on the hostnames configured through its `RUSTFS_WEBSITE_DOMAINS` environment variable — the index document for `/`, the error document for misses, and the routing rules — while its S3 endpoint keeps answering S3 requests; without website domains configured it stores the configuration without serving it.

### `delete_bucket_website`

Delete the website configuration of a bucket. Its objects are then no longer served as a website; the objects themselves stay in place.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

---

## Request Payment

### `get_bucket_request_payment`

Get who pays for the requests to a bucket: the bucket owner (the S3 default, reported when the backend leaves the payer element out) or the requester. The note of the read says what the setting does on AWS S3 and warns that RustFS only stores it (see `put_bucket_request_payment`). MinIO does not implement the setting and answers `NotImplemented`.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

### `put_bucket_request_payment`

Set who pays for the requests to a bucket. Only AWS S3 enforces the setting: with `Requester`, callers must authenticate and cover the request and data-transfer costs, and anonymous access to the bucket is disabled. RustFS stores the setting without enforcing it — no request is charged to a caller and the setting does not change anonymous access. To restrict access on RustFS, update the bucket policy (`put_bucket_policy`); canned ACLs are not enforced. MinIO does not implement the setting and answers `NotImplemented`.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `payer` (string): `"BucketOwner"` (the default) or `"Requester"`

---

## Transfer Acceleration

### `get_bucket_accelerate_configuration`

Get the transfer acceleration configuration of a bucket: whether requests can use the bucket's acceleration endpoints. A bucket without a configuration is reported as "not configured" instead of as a failure — AWS S3, RustFS, and MinIO answer the read with an empty configuration. Only AWS S3 serves acceleration endpoints; RustFS stores the setting without serving them, and MinIO answers `NotImplemented` on writes (`put_bucket_accelerate_configuration`).

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

### `put_bucket_accelerate_configuration`

Set the transfer acceleration status of a bucket: `Enabled` or `Suspended`.

**WARNING: Enabling transfer acceleration on AWS S3 routes transfers over the AWS edge network and bills accelerated data-transfer charges on top of storage!**

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `status` (string): Acceleration status to set: `"Enabled"` lets requests use the bucket's acceleration endpoints, `"Suspended"` stops using them while keeping the endpoints reserved

---

## Bucket Ownership Controls

### `get_bucket_ownership_controls`

Get the ownership controls of a bucket: who owns the objects uploaded to it — `BucketOwnerPreferred` (the bucket owner unless the upload carries an ACL saying otherwise), `ObjectWriter` (the uploading account), or `BucketOwnerEnforced` (the bucket owner always, with ACLs disabled). A bucket without ownership controls is reported as "not configured" instead of as a failure, with the bucket confirmed to exist first. The note says what each setting means for the ACL tools: under `BucketOwnerEnforced` they change nothing, and sharing is done with the bucket policy instead. MinIO and RustFS do not implement the setting and answer `NotImplemented`.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

### `put_bucket_ownership_controls`

Set who owns the objects uploaded to a bucket, replacing the current setting. Under `BucketOwnerEnforced`, ACL puts are rejected on AWS S3 and ACL grants stop affecting access there — the default of new AWS S3 buckets.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `object_ownership` (string): `"BucketOwnerPreferred"`, `"ObjectWriter"`, or `"BucketOwnerEnforced"`

### `delete_bucket_ownership_controls`

Remove the ownership controls from a bucket, so it falls back to the ownership behavior its creation defaulted to. The response suggests reading the setting back and checking the bucket's ACLs before relying on who owns what.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
---

## Temporary Credentials (STS)

### `assume_role`

Mint temporary STS credentials with `AssumeRole`: the credentials carry the calling user's permissions — narrowed by an inline session policy when one is given, which RustFS enforces on every later call made with them — until they expire. Pass them to another `rustfs-mcp` instance with `--session-token`, or to any S3 client, without embedding the long-lived credentials. RustFS serves the STS query API on its S3 endpoint and derives the role from the calling user, so the role ARN is sent for the AWS shape and ignored. The tool is not served in read-only mode, and is refused on a server started with `--allowed-buckets`: the credentials it mints carry the server's own permissions, not the allowlist.

The session policy is checked before anything is sent. RustFS takes `Version` `2012-10-17` only, a `Statement` array, and no other top-level key than `Id` — and it *accepts* a policy without any statement by minting credentials that can do nothing. A single statement written as an object is sent as a one-element array (AWS STS reads both spellings, RustFS only the array); a policy without a statement, with an empty `Version`, with an unknown top-level key, or longer than 2048 characters as sent is refused locally. A failed call names what applies to this server: RustFS answers an `AssumeRole` made with temporary credentials (`--session-token`) with `AccessDenied`, and without `--endpoint-url` the request goes to AWS STS rather than to a storage backend.

**Parameters:**

- `duration_seconds` (number, optional): Validity of the credentials in seconds, 900-43200 (default: 3600); a value outside this window is refused
- `role_arn` (string, optional): Role ARN to assume, e.g. `arn:aws:iam::123456789012:role/probe` (ignored by RustFS; required to be real on AWS S3)
- `role_session_name` (string, optional): Session name attached to the credentials (default: `rustfs-mcp`)
- `policy` (object, optional): Inline session policy as a JSON policy document that narrows the credentials below the caller's own permissions: `Version` `2012-10-17` and a `Statement` array (a single statement object is accepted), at most 2048 characters as sent

**WARNING: Anyone holding the credentials can use the bucket as this caller until they expire — share them carefully!**

### `assume_role_with_web_identity`

Mint temporary STS credentials with `AssumeRoleWithWebIdentity`: an OIDC web identity token (a JWT) is the authentication, and the credentials carry the identity it proves — narrowed by an inline session policy when one is given, which RustFS enforces on every later call made with them — until they expire. Pass them to another `rustfs-mcp` instance with `--session-token`, or to any S3 client, without embedding the long-lived credentials or the token. Like `assume_role`, this talks to the STS query API on the storage backend's S3 endpoint; RustFS verifies the token against its configured OIDC provider and answers the pinned AWS XML. The token travels as the request body, so the tool refuses a plain-HTTP endpoint that is not a loopback address — an observer on such a hop could capture and replay the token to mint credentials — the same transport rule the SSE-C requests live by. The tool is not served in read-only mode, and is refused on a server started with `--allowed-buckets`: the credentials it mints carry the token identity's permissions, not the allowlist.

The session policy follows the same rules as for `assume_role` and is checked before anything is sent: `Version` `2012-10-17` only, a `Statement` array, no other top-level key than `Id`, at most 2048 characters as sent — a policy without a statement, with an empty `Version`, or with an unknown top-level key is refused locally. The role ARN and session name are sent for the AWS STS shape; RustFS derives the identity from the token and ignores them (AWS STS requires a real role ARN and reads the session name).

**Parameters:**

- `web_identity_token` (string): OIDC web identity token (a JWT) whose identity the credentials carry; RustFS verifies it against its configured OIDC provider
- `duration_seconds` (number, optional): Validity of the credentials in seconds, 900-43200 (default: 3600); a value outside this window is refused
- `role_arn` (string, optional): Role ARN to assume, e.g. `arn:aws:iam::123456789012:role/probe` (sent for the AWS STS shape; RustFS derives the identity from the token)
- `role_session_name` (string, optional): Session name attached to the credentials (default: `rustfs-mcp`)
- `policy` (object, optional): Inline session policy as a JSON policy document that narrows the credentials below the identity's own permissions: `Version` `2012-10-17` and a `Statement` array (a single statement object is accepted), at most 2048 characters as sent

**WARNING: Anyone holding the credentials can use the bucket as the identity the token proves until they expire — share them carefully!**
---

## Admin (RustFS, behind --enable-admin)

The admin tools talk to the RustFS admin API, a RustFS-only JSON surface served on the same listener as S3 under `/rustfs/admin/...`. The tools require `--enable-admin` and admin-grade credentials. Requests use SigV4 with the S3 credentials, including the session token when present, and RustFS authorizes them with admin IAM actions. With `--read-only`, MCP exposes only admin tools it classifies as reads: `admin_get_*`, `admin_list_*`, `admin_help_*`, and other explicitly recognized reads. All other admin tools are hidden and refused. Per-tool denials and bucket scoping still apply.

Set `--endpoint-url` to an HTTPS listener. Plain HTTP is accepted for local development at a loopback IP. When it includes a path prefix, the client signs the complete path it sends. Use the listener root for a proxy that strips prefixes before RustFS verifies the signature. For HTTPS, use the system trust store or set `SSL_CERT_FILE` to the PEM bundle for your private CA. The request and response body share a 60-second transport deadline. Each answer includes curated fields and up to 64 KiB of raw JSON, with a notice when the JSON is truncated.

When `--allowed-buckets` is set, the server hides and refuses site replication status and metainfo, rebalance and pool maintenance writes, and server configuration writes. These calls report or change state across buckets.

### `admin_server_info`

Server identity and counters: mode, deployment ID, bucket/object/version/delete-marker counts, and usage.

**Parameters:** none

### `admin_storage_info`

Storage pools and drives: total, online, and offline drives with capacity.

**Parameters:** none

### `admin_cluster_usage`

Cluster-wide usage from the usage snapshot: total capacity, used bytes, object totals, and the per-bucket breakdown.

**Parameters:** none

### `admin_runtime_capabilities`

The capabilities the server advertises (observability, profiling, replication, diagnostics, storage classes), by name and status.

**Parameters:** none

### `admin_bucket_usage`

Per-prefix usage of one bucket: object counts and sizes under a prefix, with the per-prefix breakdown.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket to inspect (subject to `--allowed-buckets`)
- `prefix` (string, optional): Scope the usage to a prefix, e.g. `reports/2026/`
- `max_entries` (number, optional): Cap on the per-prefix entries returned (default 1000, max 10000)

### `admin_account_info`

Who the configured credentials belong to: access key, identity type, admin status, attached policies, and groups.

**Parameters:** none
---

## Admin IAM (RustFS, behind --enable-admin)

Twenty-six tools manage the IAM surface through the RustFS admin API (users, groups, canned policies, service accounts, access keys, and the whole-state export/import). Like the observability tools they are hidden and refused without `--enable-admin`, need admin-grade credentials and the `--endpoint-url` of the RustFS listener, and render the raw JSON alongside the curated fields. A user without an attached policy can do nothing: create with `admin_add_user`, then attach with `admin_set_user_policy`. When `--allowed-buckets` is configured, the server hides and refuses `admin_add_user`, `admin_set_user_secret_key`, `admin_add_service_account`, `admin_update_service_account`, `admin_export_iam`, and `admin_import_iam` because they issue, change, or expose credentials usable outside the MCP bucket allowlist.

### `admin_list_users`

List the IAM users with their status and attached policy.

**Parameters:** none

### `admin_get_user`

Show one IAM user's status, attached policy, groups, and update time.

**Parameters:**

- `access_key` (string): Access key of the user

### `admin_add_user`

This tool is unavailable with `--allowed-buckets` because it can set a user secret that works outside the MCP server.

Create an IAM user, or update an existing one, with a secret key and enabled/disabled status. The secret travels in this call and is not shown again.

**WARNING: Without an attached policy the user can do nothing; with a policy it acts with that identity - share the secret carefully!**

**Parameters:**

- `user_name` (string): Access key (name) of the user
- `secret_key` (string): Secret key (at least 8 characters)
- `status` (string, optional): `enabled` (default) or `disabled`

### `admin_delete_user`

Delete an IAM user. The user's service accounts are not deleted with it.

**Parameters:**

- `access_key` (string): Access key of the user

### `admin_set_user_policy`

Attach a canned policy to a user or group, replacing the identity's previous mapping.

**Parameters:**

- `policy_name` (string): Name of the canned policy
- `user_or_group` (string): Name of the user or group
- `is_group` (boolean, optional): `true` when naming a group (default false)

### `admin_list_groups`

List the IAM groups.

**Parameters:** none

### `admin_get_group`

Show one group's members, status, and attached policy.

**Parameters:**

- `group` (string): Name of the group

### `admin_list_policies`

List the canned (custom) policy names.

**Parameters:** none

### `admin_get_policy`

Show one canned policy document.

**Parameters:**

- `name` (string): Name of the policy

### `admin_add_policy`

Create or replace a canned policy from a JSON document (`Version` + `Statement`).

**Parameters:**

- `name` (string): Name of the policy
- `policy` (object): The policy document

### `admin_delete_policy`

Delete a canned policy. Attached identities lose its permissions.

**Parameters:**

- `name` (string): Name of the policy

### `admin_add_service_account`

Create a service account (access key) for a user, optionally narrowed by an inline session policy. The credentials are shown only here, at creation.

This tool is unavailable with `--allowed-buckets` because service account credentials can be used outside the MCP server.

**Parameters:**

- `target_user` (string, optional): User the account is created for (default: the calling admin)
- `name` (string, optional): Display name
- `description` (string, optional): Description
- `policy` (object, optional): Inline session policy (`Version` + `Statement`)

### `admin_list_service_accounts`

List service accounts of one user, or all of them.

**Parameters:**

- `user` (string, optional): Parent user (default: all)

### `admin_delete_service_account`

Delete a service account: the key stops working; what it could reach stays untouched.

**Parameters:**

- `access_key` (string): Access key of the service account

### `admin_set_user_status`

Enable or disable a user without touching its credentials, policies, or groups. The calling admin cannot change its own status.

**Parameters:**

- `access_key` (string): Access key of the user
- `status` (string): `enabled` or `disabled`

### `admin_set_user_secret_key`

Replace a user's secret key (rotate the credential). The server revokes the user's existing sessions; credentials made with the old key stop working. Service accounts are rotated with `admin_update_service_account` instead.

This tool is unavailable with `--allowed-buckets` because it sets a secret that works outside the MCP server.

**WARNING: The new secret travels in this call and is not shown again - share it carefully!**

**Parameters:**

- `access_key` (string): Access key of the user
- `secret_key` (string): New secret key (at least 8 characters)

### `admin_update_service_account`

Update a service account: rotate its secret key, enable or disable it, change its display name or description, or replace its inline session policy. Only the given fields change; at least one is required.

This tool is unavailable with `--allowed-buckets` because it can set a secret that works outside the MCP server.

**Parameters:**

- `access_key` (string): Access key of the service account
- `new_secret_key` (string, optional): New secret key (at least 8 characters)
- `new_status` (string, optional): `enabled` or `disabled`
- `new_name` (string, optional): New display name
- `new_description` (string, optional): New description
- `new_policy` (object, optional): New inline session policy (`Version` + `Statement`) that replaces the previous one

### `admin_get_service_account`

Show one service account: parent user, status, effective policy, name, description, expiration.

**Parameters:**

- `access_key` (string): Access key of the service account

### `admin_temporary_account_info`

Show one temporary (STS) account: parent user, status, effective policy, expiration.

**Parameters:**

- `access_key` (string): Access key of the temporary credential

### `admin_get_access_key`

Show what kind of identity an access key belongs to (IAM user, service account, or temporary STS credential) with its parent, status, and effective policy.

**Parameters:**

- `access_key` (string): Access key to describe

### `admin_list_access_keys_bulk`

List the access keys of several users at once - IAM users, temporary STS credentials, and service accounts, selectable by type. Without arguments it lists the calling identity's keys.

**Parameters:**

- `users` (array of string, optional): Users whose keys are listed (default: the calling identity only)
- `all` (boolean, optional): List the keys of every user; cannot be combined with `users`
- `list_type` (string, optional): `all` (default), `users-only`, `sts-only`, or `svcacc-only`

### `admin_remove_group`

Delete an empty group. Remove its members first with `admin_update_group_members` (the server refuses to delete a group that still has members).

**Parameters:**

- `group` (string): Name of the group

### `admin_update_group_members`

Add users to, or remove them from, a group (the group is created by the first member add). Members keep their own policies and gain everything the group's policy grants.

**Parameters:**

- `group` (string): Name of the group
- `members` (array of string): Users to add or remove (at least one)
- `remove` (boolean, optional): `true` removes the members (default: `false`, add them)

### `admin_set_group_status`

Enable or disable a group. A disabled group's members lose what the group's policy grants; users and their own policies are untouched.

**Parameters:**

- `group` (string): Name of the group
- `status` (string): `enabled` or `disabled`

### `admin_export_iam`

Export the whole IAM state as a ZIP archive saved to a local file: policies, users with their secret keys, groups, service accounts, and the policy mappings. The archive streams to a temporary file and replaces the destination atomically after a successful transfer. On Unix the new file has owner-only permissions (`0600`, subject to a more restrictive umask), including when replacing a file with broader permissions. The tool writes to the local filesystem, so `--read-only` hides and refuses it. A configured `--allowed-buckets` also hides and refuses it.

**WARNING: The archive carries every user's and service account's secret key. Store it where only admins can read it.**

**Parameters:**

- `file_path` (string): Local path the `iam-assets.zip` archive is written to

### `admin_import_iam`

Import IAM entities from a local `iam-assets.zip` archive (as `admin_export_iam` saves it). An empty policy document in the archive deletes that policy; existing identities are replaced. The client checks the 10 MiB compressed size limit against the bytes it reads before uploading. A configured `--allowed-buckets` hides and refuses the tool. The answer's raw JSON (cut at 64 KiB in the preview) names every added, skipped, removed, and failed entity.

**WARNING: This replaces the affected identities on the server. Read the failed/skipped part of the report before trusting the result.**

**Parameters:**

- `file_path` (string): Local path of the archive to import
---

## Admin Bucket Management (RustFS, behind --enable-admin)

Eight tools manage the bucket-level server settings through the RustFS admin API: hard quotas with their statistics, and the lists the replication, notification, and lifecycle tools point into. Like the other admin tools they are hidden and refused without `--enable-admin`, need admin-grade credentials and the `--endpoint-url` of the RustFS listener, and render the raw JSON alongside the curated fields. The tools naming a bucket accept only names the storage accepts as bucket names (3-63 lowercase letters, digits, hyphens, or dots, starting and ending with a letter or digit) and refuse anything else before a request is signed.

### `admin_get_bucket_quota`

Show the hard quota of one bucket as configured on the server, with the current usage. Without a quota the limit reads "none (no quota set)".

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

### `admin_set_bucket_quota`

Set the hard quota of one bucket in bytes. Writes past it answer a quota-exceeded error; RustFS supports hard quotas only. The very first write after the quota changes can answer one `SlowDown` while the server reloads the metadata (SDK clients retry it).

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `quota` (number): Hard quota in bytes, e.g. `1073741824` for 1 GiB

### `admin_delete_bucket_quota`

Remove the hard quota of one bucket: its storage is then limited only by the cluster. Existing objects stay in place.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

### `admin_bucket_quota_stats`

Show the quota limit, current usage, and percentage of quota used for one bucket. The server measures usage in the background, so usage reads "not measured yet" before the first measurement. The percentage is "not applicable" when no quota is set.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

### `admin_list_remote_targets`

List the remote replication targets configured on the server — the ARNs `put_bucket_replication` rules point at.

**Parameters:** none

### `admin_list_notification_targets`

List the notification targets configured on the server (webhook, Kafka, AMQP, ...) that `put_bucket_notification` rules deliver into.

**Parameters:** none

### `admin_list_notification_arns`

List the ARNs of the notification targets, for use in `put_bucket_notification` rules. The notify module must be enabled on the server (`RUSTFS_NOTIFY_ENABLE=true`) — without it the backend answers with the env vars to set.

**Parameters:** none

### `admin_list_tiers`

List the remote storage tiers configured on the server that lifecycle `Transition` rules move cold objects to (S3, MinIO, GCS, Azure, ...).

**Parameters:** none

## Admin Diagnostics, Plugins & Batch Jobs (RustFS, behind --enable-admin)

Twenty tools cover the diagnostics and plugin surface of the RustFS admin API: the cluster snapshot, the MinIO-compatible batch-job contract, the module switches, the extension and plugin catalogs with their instances, the gateway key inventory, the encrypted inspect archive, host health telemetry, the object data cache, and the TLS runtime views. Like the other admin tools they are hidden and refused without `--enable-admin`, need admin-grade credentials and the `--endpoint-url` of the RustFS listener, and render the raw JSON alongside the curated fields. Thirteen of them read and seven change something (including `admin_inspect_archive`, which writes its archive to a local file, so `--read-only` servers do not serve it). The tools validate bucket names and plugin instance ID syntax before signing requests. Gateway key inventory and object-cache flush require an explicit allowed bucket when `--allowed-buckets` is configured. RustFS answers the batch-job family with deliberate compatibility responses: it ships no batch-job execution backend, so `start` is refused with not-implemented, `list` is always empty, and `status`/`describe`/`cancel` answer no-such-job for any well-formed id.

### `admin_get_cluster_snapshot`

Read the cluster health snapshot: runtime readiness and degraded reasons, topology, node and drive membership, peer health, RPC control/data planes, workload admission, usage freshness, and the pool meta write gate. The single richest answer for "is the cluster healthy right now".

**Parameters:** none

Under `--read-only` this tool stays served (with `--enable-admin` set). The snapshot is a point-in-time read; the summary flags under `snapshot.summary` name which component is under pressure and why.

### `admin_start_batch_job`

Submit a batch job definition to the MinIO-compatible start-job endpoint. The backend reads the original definition text line by line.

**Parameters:**

- `job_definition` (string, required): The original YAML text, including its whitespace and comments. The top-level key names the job type (`replicate`, `keyrotate`, or `expire`)

⚠️ **Backend note:** RustFS ships no batch-job execution backend. The endpoint parses the definition and then answers a deliberate `501 Not Implemented` for a recognized job type (and `400` for anything it cannot classify) instead of faking a start. The tool reports the server's answer verbatim and explains the situation; no job is ever accepted or persisted.

### `admin_list_batch_jobs`

List the batch jobs on the server, optionally filtered by job type.

**Parameters:**

- `job_type` (string, optional): Filter by `replicate`, `keyrotate`, or `expire` (anything else is refused by the server)

ℹ️ **Note:** With no batch-job backend, the list is always empty by design.

### `admin_get_batch_job_status`

Read the status of one batch job by id (`GET /v3/status-job`).

**Parameters:**

- `job_id` (string, required): Id of the batch job

A well-formed id is answered with a no-such-job error (RustFS cannot have started any job).

### `admin_get_batch_job_definition`

Read the definition of one batch job by id (`GET /v3/describe-job`).

**Parameters:**

- `job_id` (string, required): Id of the batch job

A well-formed id is answered with a no-such-job error for the same reason.

### `admin_cancel_batch_job`

Cancel one batch job by id (`DELETE /v3/cancel-job`).

**Parameters:**

- `job_id` (string, required): Id of the batch job

A well-formed id is answered with a no-such-job error; nothing is fabricated as cancelled.

### `admin_get_module_switches`

Show the module switches: whether the event notification and audit modules are enabled right now, what is persisted, and where each setting comes from (console, environment, default). The notify/audit instance tools refuse to run against a disabled module, so check here first when they do.

**Parameters:** none

### `admin_set_module_switches`

Enable or disable the event notification and audit modules cluster-wide. Persists the switches, reloads the notification and audit runtimes locally, and signals the peers to do the same.

**Parameters:**

- `notify_enabled` (boolean, required): Whether the event notification module is enabled
- `audit_enabled` (boolean, required): Whether the audit module is enabled

The write is refused when an environment variable overrides one of the switches: the persisted value would never win. The answer carries the new runtime and persisted values; a `module switches persisted but runtime convergence failed` error names which part did not converge.

### `admin_get_extensions_catalog`

Read the extension catalog: the built-in extension schemas, the ops-diagnostics and ops-profiler runtime contracts, the cluster snapshot discovery, and the external plugin flow gate (signature/provenance/sandbox requirements and the circuit breaker).

**Parameters:** none

### `admin_get_plugins_catalog`

Read the plugin catalog: every built-in target plugin with its packaging, runtime contract, supported notify/audit domains, per-domain configuration fields, and the names of its secret fields (names only — values are never in the catalog).

**Parameters:** none

### `admin_list_plugin_instances`

List the plugin instances — the configured and running notification and audit targets — with status, health, configuration source, and diagnostic codes.

**Parameters:**

- `domain` (string, optional): Filter by `notify` or `audit`
- `service` (string, optional): Filter by service, e.g. `webhook`, `kafka`, `amqp`, `redis`
- `status` (string, optional): Filter by `online` or `offline`
- `source` (string, optional): Filter by configuration source: `config`, `env`, `mixed`, or `runtime`
- `diagnostic_code` (string, optional): Filter by `module_disabled`, `instance_disabled`, `environment_managed`, `mixed_source`, `not_loaded_in_runtime`, or `runtime_offline`
- `enabled` (boolean, optional): Filter by enabled state
- `q` (string, optional): Substring matched against instance id, plugin id, subsystem, account, and service
- `limit` (integer, optional): Maximum number of instances to return
- `marker` (string, optional): Instance id to start after (the `next_marker` of the previous page)

A truncated page names its `next_marker` in the answer. Secret configuration values are redacted to `***redacted***` in every instance.

### `admin_add_plugin_instance`

Create or replace the configuration of one plugin instance (a notification or audit target): the PUT of the MinIO-compatible instance contract. Setting `enable: on` plus the target's fields installs the instance; the runtime picks it up and converges cluster-wide. The instance ID travels as a single path segment with literal colons separating its non-empty URL-safe components.

**Parameters:**

- `instance_id` (string, required): Id shaped `plugin-id:domain:name`, e.g. `builtin:webhook:notify:primary` (domain is `notify` or `audit`)
- `key_values` (array, required): Configuration keys to set, e.g. `[{"key":"endpoint","value":"https://example.com/hook"},{"key":"enable","value":"on"}]`; each key is validated against the plugin's schema

ℹ️ **Note:** GET answers redact secret fields. Sending the `***redacted***` placeholder back as a value keeps the stored secret unchanged; the placeholder is invalid for any non-secret key or when no secret is stored. Environment-managed instances cannot be edited.

### `admin_remove_plugin_instance`

Remove the configuration of one plugin instance, so the target stops and disappears from the persisted config.

**Parameters:**

- `instance_id` (string, required): Id shaped `plugin-id:domain:name`, e.g. `builtin:webhook:audit:primary`

Environment-managed instances are refused (change the environment instead); a disabled notify/audit module refuses the whole operation.

### `admin_get_gateway_key_inventory`

Scan stored object keys for names the S3 gateway would refuse after a migration (encoded separators, empty/overlong keys, NUL and control characters, absolute/UNC paths, traversal segments) and report them per bucket, so they can be copied to safe keys before switching.

**Parameters:**

- `bucket_name` (string, optional): Bucket to scan. Required when `--allowed-buckets` is configured. Otherwise omission scans every bucket.
- `max_findings` (integer, optional): Maximum findings to list, 1-10000 (default 1000)

The counts (`keys_scanned`, `refused_keys`, per-rule tallies) stay complete even when the findings list is truncated (`findings_truncated`).

### `admin_inspect_archive`

Fetch the encrypted drive-metadata inspect archive for one object and save it to a local file. The archive is a `RFSINSP1` framed stream (RSA-OAEP-SHA256-wrapped AES-256-GCM records over a tar of per-drive JSON summaries), bounded at 16 MiB and 30 seconds server-side.

**Parameters:**

- `bucket_name` (string, required): Bucket of the object to inspect
- `object_key` (string, required): Key of the object to inspect
- `public_key_pem` (string, required): PKCS#8 RSA public key in PEM (2048-8192 bits); the archive is encrypted to it
- `file_path` (string, required): Local destination. An existing file is replaced only after the transfer completes.

⚠️ **Note:** This tool writes the local `file_path`, so a `--read-only` server hides and refuses it. Decrypt the archive with the matching private key (verify the final authenticated digest record), then untar it: it carries sanitized per-drive metadata summaries — version counts, EC layouts, format versions — and never raw object data, raw `xl.meta`, drive paths, endpoints, user metadata, or encryption keys.

### `admin_get_health_info`

Read the host and storage telemetry of the server node: CPU model and usage, memory and swap, OS and kernel, process CPU/memory, and per-drive state, space, throughput, and latency. The MinIO `perf-net`, `perf-drive-obd`, `config-obd`, and `sys-services` probe families are listed as unsupported rather than reported empty.

**Parameters:** none

### `admin_get_object_data_cache`

Read the object data cache statistics: mode, disabled flag, entries against the cap (with the peak), lookups, hits, fills, invalidations, in-flight fills, single-flight joins, and memory pressure events.

**Parameters:** none

### `admin_flush_object_data_cache`

Flush the object data cache: everything, one bucket, or one object — the remediation for a poisoned cache entry short of a node restart. A whole-cache flush is refused on a server started with `--allowed-buckets` — it would clear entries of buckets outside the list — and an empty `bucket_name` or `object` is refused everywhere, because the backend reads an empty value as absent and would widen the flush.

**Parameters:**

- `bucket_name` (string, optional): Flush this bucket. Required when `--allowed-buckets` is configured.
- `object` (string, optional): Flush the exact non-empty object key. Requires `bucket_name`.

The answer names the scope (`all`/`bucket`/`object`), the outcome (`removed` or `noop`), and how many keys were dropped.

### `admin_get_tls_debug`

Read the TLS runtime debug status of the server node: certificate source path, generation, reload settings, root CA and mTLS identity presence, and the per-consumer views (gRPC channel, HTTP reader, transition client).

**Parameters:** none

### `admin_list_tls_certificates`

Read the published TLS certificate state: target revision, certificate fingerprint, expiry, last issuance id, and whether the fingerprint observed on the live listener matches the published one. The RustFS listener must run native TLS; otherwise the server refuses with access-denied.

**Parameters:** none
## Admin Ops — Heal, Rebalance & Pools (RustFS, behind --enable-admin)

Fifteen tools drive the RustFS operations surface: erasure heals, pool rebalancing, and the pool maintenance / preflight workflow. Like the other admin tools they are hidden and refused without `--enable-admin`, need admin-grade credentials and the `--endpoint-url` of the RustFS listener, and render the raw JSON alongside the curated fields. Ten of them read; five change cluster state and are the only ones this group exposes as writes — the whole decommission flow (`/v3/pools/decommission`, `cancel`, `clear`), the service stop/restart/freeze actions, and the MRF responsibility refresh/recheck/risk-accept actions are deliberately not exposed.

### `admin_heal`

Start a heal scan that repairs damaged or missing object shards (erasure repairs, bit rot). The tool defaults to a **dry run** that reports what would be repaired without writing anything; set `dry_run: false` to apply repairs. Scope the scan to a bucket (optionally a prefix under it); a heal of the whole cluster requires `recursive: true` or a `pool`/`set` pair naming one erasure set — anything narrower is refused locally before a request is signed. A `prefix` without a `bucket_name` is refused too: ignoring it would widen the repair to the whole cluster. On a server started with `--allowed-buckets`, a bucket-less (cluster or erasure-set) heal is refused outright — it would repair data outside the allowlist. Cluster-wide scans are heavy: prefer a bucket scope. The backend admits, merges, or refuses concurrent scans (`SlowDown` / `OperationAborted` name the reason); `force_start` asks for a new scan despite an overlapping one. The answer is the backend's admission receipt for the heal task (it carries the task token RustFS assigned) — the inspection and repairs run in the background, and a dry run is recorded as such rather than performed in the call; `admin_background_heal_status` shows the cluster-level progress. Per-task status queries and cancels on the heal route are not exposed here.

**Parameters:**

- `bucket_name` (string, optional): Bucket to heal; omit for a cluster-wide heal (which then needs `recursive: true`, or `pool` + `set`)
- `prefix` (string, optional): Object prefix under the bucket to scope the scan to; refused without a `bucket_name`
- `dry_run` (boolean, default `true`): Report without writing; set `false` to apply repairs
- `recursive` (boolean, default `false`): Descend into nested prefixes instead of the top level only; required for a cluster heal without pool/set
- `remove` (boolean, default `false`): Remove objects that cannot be repaired at all
- `recreate` (boolean, default `false`): Recreate missing shards, not only damaged ones
- `scan_mode` (string, optional): `normal` (default) or `deep` (reads and hashes every byte; much slower)
- `update_parity` (boolean, default `false`): Adjust parity shards to the current storage class layout
- `force_start` (boolean, default `false`): Start even when an overlapping heal is running
- `pool` (integer, optional): Pool index of one erasure set to heal (cluster heal only; with `set`)
- `set` (integer, optional): Erasure set index (cluster heal only; with `pool`)

**Backend notes:** served by `POST /rustfs/admin/v3/heal/{bucket}` (with an optional `/{prefix}` wildcard segment, or the root `/v3/heal/` form). The body is the heal-options JSON (`dryRun`, `scanMode` as the integers 1/2, ...); `forceStart=true` is a query parameter. The backend rejects `readRepair` for admin heals and always heals under its own object lock, so neither is exposed.

### `admin_background_heal_status`

Show the cluster's background heal state: runtime state (`idle`, `active`, `degraded`, `uninitialized`, `disabled`), queue length, active tasks, healed items, and how many nodes answered (coverage). A partial answer is flagged: when some nodes did not respond the state reads `degraded` rather than a reassuring `idle`.

**Parameters:** none

**Backend notes:** `POST /rustfs/admin/v3/background-heal/status` — a POST route by wire compatibility, reading no body.

### `admin_heal_mrf`

Observe the missing-reclaim (MRF) state across the cluster: pending responsibilities, failed recreation loops, scanner-heal and read-repair counters, node by node, with the topology fingerprint and an opaque `next_cursor` for paging (up to 32 nodes per page).

**Parameters:**

- `cursor` (string, optional): Cursor from the previous page's `next_cursor`
- `limit` (integer, optional): Nodes per page (1–32)

**Backend notes:** `GET /rustfs/admin/v4/heal/mrf/cluster`.

### `admin_heal_mrf_responsibilities`

List the legacy (unverified-generation) MRF responsibilities the answering node still holds, with checkpoint owner/sequence and the held / generation-unknown / incarnation-changed / operator-accepted counts. The refresh, recheck, and risk-accept **actions** on individual responsibilities are a mutation and are deliberately not exposed.

**Parameters:**

- `cursor` (string, optional): UUID cursor from the previous page's `next_cursor`
- `limit` (integer, optional): Entries per page (1–256)

**Backend notes:** `GET /rustfs/admin/v4/heal/mrf/responsibilities`.

### `admin_heal_replacement_recovery_status`

Show what the cluster knows about shards left behind after disk replacement: the per-survivor-disk local snapshot, the local blocked generations with reasons, local recovery diagnostics, and the merged cluster records with a `definitive` flag saying whether every node answered.

**Parameters:** none

**Backend notes:** `GET /rustfs/admin/v4/heal/replacement-recovery`.

### `admin_rebalance_start`

Start rebalancing data across storage pools: the backend moves objects from fuller pools toward emptier ones in the background until usage converges. The answer carries the rebalance ID. The backend refuses to start on a single-pool cluster (`NotImplemented`), while a decommission is running, or when a rebalance is already in progress.

**Parameters:** none

**Backend notes:** `POST /rustfs/admin/v3/rebalance/start` (no query parameters — the route rejects them).

### `admin_rebalance_status`

Show the pool rebalance status: rebalance ID, per-pool progress (bytes, objects, versions, remaining buckets, ETA), usage fraction, last errors, cleanup warnings, and whether a stop is still propagating. Before the first rebalance the backend answers `404` "pool rebalance is not started", which this tool surfaces as an error.

**Parameters:** none

**Backend notes:** `GET /rustfs/admin/v3/rebalance/status`.

### `admin_rebalance_stop`

Stop a running pool rebalance. In-flight object moves finish their current step; pools stop taking new rebalance work. Answers an error when no rebalance is running, and reports (as a backend error) when the stop could not be propagated to every peer.

**Parameters:** none

**Backend notes:** `POST /rustfs/admin/v3/rebalance/stop`.

### `admin_pools_list`

List the storage pools with their status, usage fraction, and decommission/rebalance state — the fleet overview the pool tools operate on.

**Parameters:** none

**Backend notes:** `GET /rustfs/admin/v3/pools/list`.

### `admin_pools_status`

Show the status of one storage pool: endpoint cmdline, total/current/used size, availability, decommission info, and rebalance state. Query it by endpoint name or, with `by_id: true`, by zero-based index. The status route resolves exactly one pool selector on the backend, so omitting `pool` serves the pools listing instead (`admin_pools_list`'s answer).

**Parameters:**

- `pool` (string, optional): Pool endpoint name (or index with `by_id`)
- `by_id` (boolean, default `false`): Interpret `pool` as a zero-based index

**Backend notes:** `GET /rustfs/admin/v3/pools/status?pool=...&by-id=true|false`.

### `admin_pools_maintenance_status`

Show the cluster's pool maintenance window: active or not, mode (`expand` / `decommission`), who entered it and why, config-file lock state, pending commit, last check/preflight/reload outcomes, and the per-peer view.

**Parameters:** none

**Backend notes:** `GET /rustfs/admin/v3/pools/maintenance/status`.

### `admin_pools_maintenance_enter`

Enter the pool maintenance window that freezes pool topology changes while a config or volume change is prepared and verified. `mode` names the change the window is for (`expand` or `decommission`); an optional `reason` is recorded, and `config_file_path` names a server-side candidate config to evaluate.

**Parameters:**

- `mode` (string): `expand` or `decommission`
- `reason` (string, optional): Why maintenance is entered
- `config_file_path` (string, optional): Server-side path of a candidate environment config

**Backend notes:** `POST /rustfs/admin/v3/pools/maintenance/enter` with a required JSON body.

### `admin_pools_maintenance_exit`

Leave the pool maintenance window, optionally applying the candidate topology prepared in it (inline `volumes`, a `volumes_spec` string, or a server-side `config_file_path`). With `apply: false` it only releases the window; `force: true` exits despite reported blockers.

**Parameters:**

- `apply` (boolean, optional, default `true`): Apply the pending topology on exit
- `force` (boolean, optional): Exit even when preflight checks still report blockers
- `mode` (string, optional): Override the recorded mode
- `volumes` (string[], optional): Candidate endpoint/volume list
- `volumes_spec` (string, optional): Candidate endpoint/volume specification string
- `config_file_path` (string, optional): Server-side path of a candidate environment config

**Backend notes:** `POST /rustfs/admin/v3/pools/maintenance/exit` with an optional JSON body (the backend answers 400 for an unparseable one).

### `admin_pools_config_check`

Check a candidate pool topology configuration — inline volumes, a spec string, or a server-side config file — against the running cluster and get the validity report with per-check findings and errors, without applying anything. Not read-only: the POST endpoint records the check in the maintenance bookkeeping (`last_check_*`), so `--read-only` refuses it.

**Parameters:**

- `mode` (string, optional): `expand` or `decommission`
- `volumes` (string[], optional): Candidate endpoint/volume list to evaluate
- `volumes_spec` (string, optional): Candidate endpoint/volume specification string
- `config_file_path` (string, optional): Server-side path of a candidate environment config

**Backend notes:** `POST /rustfs/admin/v3/pools/config/check` with an optional JSON body. The evaluation records its outcome in the maintenance status (`last_check_*`); it changes no topology.

### `admin_pools_preflight`

Run the full live reload preflight — config check, maintenance state, movement-lock exclusion, peer reachability/config consistency/clock skew, candidate disk and format probing, `RLIMIT_NOFILE` — and get the readiness report, without applying anything. This is the last gate before `admin_pools_maintenance_exit` with a topology to apply. Not read-only: the POST endpoint records the `last_preflight_*` bookkeeping state and probes disks and cluster peers, so `--read-only` refuses it.

**Parameters:** same as `admin_pools_config_check`

**Backend notes:** `POST /rustfs/admin/v3/pools/preflight` with an optional JSON body. The preflight probes disks and peers but changes nothing.
---

## Admin Config (RustFS, behind --enable-admin)

Nine tools manage the server configuration through the RustFS admin API: reading and changing settings per subsystem, the help the server publishes for them, and the config history the server records before every change. Like the other admin tools they are hidden and refused without `--enable-admin`, need admin-grade credentials and the `--endpoint-url` of the RustFS listener, and render the raw answer (JSON or config lines) alongside the curated fields, cut at 64 KiB with a notice.

The server stores its configuration as config lines — one subsystem per line, `subsystem key="value" ...`, with an optional `subsystem:target` scope for multi-target subsystems such as `notify_webhook:primary`. A subsystem is *dynamic* when the server applies changes to it at once (notifications, scanner, storage class, audit sinks); every other subsystem takes its new configuration at the next restart. Before each change the server records the previous configuration as a history snapshot, so every change can be rolled back with `admin_restore_config_history`. Sensitive values (secrets, passwords, tokens, private keys) are masked as `*redacted*` by the server itself; no secret ever leaves it unmasked.

### `admin_get_config_kv`

Read the current config entries of one subsystem, optionally of one named target. The server answers with the config lines it would accept back, sensitive values masked as `*redacted*`; lines beginning with `#` are environment variable overrides that take precedence over the stored values.

**Parameters:**

- `key` (string): Subsystem to read, optionally with a target: `notify_webhook` or `notify_webhook:primary` (the default target when no `:target` is given)

### `admin_set_config_kv`

Set one or more entries of a server config subsystem (and optionally one named target). The change is one directive line on the wire — `subsystem[:target] key="value" ...` — and dynamic subsystems apply at once; the previous configuration is kept as a history entry `admin_restore_config_history` can roll back to. The subsystem, target, and keys are single words: whitespace, quotes, backslashes, `=`, and control characters are refused locally, because any of them could turn one entry into another directive line; a value carries no control characters either (its quotes and backslashes are escaped the way the server's own renderer escapes them).

**Parameters:**

- `subsystem` (string): Subsystem to change, e.g. `notify_webhook` or `scanner`
- `target` (string, optional): Named target of a multi-target subsystem, e.g. `primary` to change `notify_webhook:primary` (default: the subsystem's default target)
- `settings` (object): Entries to set as key/value pairs, e.g. `{"enable": "on", "endpoint": "http://host:8080/rustfs"}`; keys are single words without whitespace or `=`

### `admin_delete_config_kv`

Delete entries of a subsystem target; the deleted entries fall back to their defaults. Without `keys` the whole target's configuration is deleted — the subsystem target runs on its defaults again.

**Parameters:**

- `subsystem` (string): Subsystem to change, e.g. `notify_webhook`
- `target` (string, optional): Named target of a multi-target subsystem (default: the subsystem's default target)
- `keys` (array of strings, optional): Keys to delete from the target; omit or send an empty list to delete the whole target, every entry it has included

### `admin_help_config_kv`

Show the config help the server publishes: the keys, types, and defaults one subsystem takes, or — without `sub_system` — the list of subsystems this server takes. With `env=true` the `RUSTFS_...` environment variables the entries map to are named instead of the config keys. Only subsystems the server has help metadata for are described; asking for another is an error.

**Parameters:**

- `sub_system` (string, optional): Subsystem to describe, e.g. `notify_webhook` (default: list the subsystems)
- `key` (string, optional): Single key of the subsystem to describe (needs `sub_system`)
- `env` (boolean, optional): Set true to name the environment variables instead of the config keys (default: false)

### `admin_list_config_history`

List the config history — the snapshots the server records before every config change, most recent last. Each entry names its `RestoreID` and creation time; its `Data` field carries the configuration the snapshot restores, with sensitive values shown as `*redacted*`.

**Parameters:**

- `count` (integer, optional): How many of the most recent entries to return (default: 10)

### `admin_clear_config_history`

Delete config history snapshots — the undo records of earlier config changes. After they are gone the configurations they recorded can no longer be restored. `restore_id` `all` deletes every snapshot at once.

**Parameters:**

- `restore_id` (string): `RestoreID` of one history entry (from `admin_list_config_history`), or `all` for every entry

### `admin_restore_config_history`

Restore the server configuration from one history snapshot: the ENTIRE current configuration is replaced by the one recorded under the `RestoreID`, and every setting changed since the snapshot is lost. The configuration the restore replaced is itself recorded as a new history entry, so a restore can be undone by restoring that entry. A restore takes exactly one snapshot — `all` is refused.

**Parameters:**

- `restore_id` (string): `RestoreID` of the history entry to restore (from `admin_list_config_history`)

### `admin_set_config`

Replace the ENTIRE server configuration with the given config lines (one subsystem per line, e.g. `notify_webhook enable=off`): every subsystem the text does not name is reset to its defaults. Prefer `admin_set_config_kv` to change single entries. The configuration as it was is kept as a history entry, so the import can be rolled back with `admin_restore_config_history`.

**Parameters:**

- `config` (string): The complete server configuration as config lines, e.g. `notify_webhook enable=off\nscanner speed=default`

---

## Admin KMS (RustFS, behind --enable-admin)

Fifteen tools manage KMS keys through the RustFS admin API: the service status, key reads, and the key lifecycle (create, enable, disable, rotate, delete, cancel a deletion), tagging, and data-key derivation. Like the other admin tools they are hidden and refused without `--enable-admin`, need admin-grade credentials and the `--endpoint-url` of the RustFS listener, and render the raw JSON alongside the curated fields. Five read and ten change something; under `--read-only` only the reads are served. Filter values (`status`, `usage`, `key_usage`, `key_spec`) are checked against the spellings the backend accepts before a request is signed.

The service-level KMS operations — `backup`, `restore`, `rekey`, `configure`, `start`/`stop`, `reconfigure`, `reload`, `clear-cache`, `config`, and `service-status` — are deliberately not exposed: they are cluster maintenance, not key management.

### `admin_kms_status`

Show the KMS service status: backend type and health, cache statistics, default key ID, backend capabilities, and the per-node configuration fingerprints (a node that missed a configuration change reads as divergent).

**Parameters:** none

### `admin_kms_describe_key`

Describe one KMS key: state, usage, description, creation and deletion dates, and tags.

**Parameters:**

- `key_id` (string): ID or ARN of the KMS key

### `admin_kms_key_status`

Show one KMS key's status — enabled, disabled, or pending deletion, with its usage and dates. The health check for a single key.

**Parameters:**

- `key_id` (string): ID or ARN of the KMS key

### `admin_list_kms_keys`

List the KMS keys with their status, usage, and version, optionally filtered and paged. A truncated page carries a `next_marker` to resume from; the backend applies its own page cap.

**Parameters:**

- `limit` (number, optional): Page size
- `marker` (string, optional): Resume a listing from the `next_marker` of a truncated page
- `status` (string, optional): Filter by status: `Active`, `Disabled`, `PendingDeletion`, or `Deleted`
- `usage` (string, optional): Filter by usage: `EncryptDecrypt` or `SignVerify`

### `admin_get_kms_key`

Read one KMS key's full metadata by ID, optionally with the configuration that still points at it (bucket default encryption settings, the service default key), so a deletion's blast radius can be inspected without scheduling one first.

**Parameters:**

- `key_id` (string): ID or ARN of the KMS key
- `include_impact` (boolean, optional): Also collect the references to the key (default false)

### `admin_kms_create_key`

Create a KMS key with an optional name, usage, description, and tags; the response carries the key ID every other admin KMS tool refers to. A repeat call creates a different key, it does not update the first one.

**Parameters:**

- `name` (string, optional): Name for the key, stored as its reserved `name` tag; a random ID is generated when omitted
- `key_usage` (string, optional): `EncryptDecrypt` (default) or `SignVerify`
- `description` (string, optional): Description of the key
- `tags` (object, optional): Tags as a JSON object of key/value pairs; a `name` entry must agree with `name`

### `admin_kms_generate_data_key`

Derive a data encryption key from a KMS key and receive its plaintext and its KMS-encrypted form (both base64). For diagnosing envelope-encryption setups — applications should derive data keys through the SDK, not through an MCP tool call.

**Parameters:**

- `key_id` (string): ID or ARN of the KMS key to derive the data key from
- `key_spec` (string): `Aes256` (32 bytes), `Aes128` (16 bytes), or `ChaCha20` (32 bytes)
- `encryption_context` (object, optional): Encryption context as a JSON object of key/value pairs, cryptographically bound to the ciphertext

**WARNING: The answer carries the plaintext data key — it survives in the MCP conversation, its logs, and any transcript that records it. Encrypt with it in memory and discard it; store only the ciphertext blob. The tool holds it in memory only and writes nothing to disk!**

### `admin_kms_delete_key`

Delete a KMS key. By default the deletion is scheduled: the key stops serving new encryption and the material is destroyed once the waiting window ends — `admin_kms_cancel_key_deletion` brings it back until then. The answer reports the configuration that still points at the key. The scheduled deletion worker refuses to destroy key material while those references remain.

For immediate deletion, the key must already be pending deletion, the server must enable `RUSTFS_KMS_ALLOW_IMMEDIATE_DELETION=true`, and all configuration references to the key must be cleared. The request must set `force_immediate: true` and repeat the exact `key_id` in `confirm_key_id`.

**Parameters:**

- `key_id` (string): ID or ARN of the KMS key to delete
- `pending_window_in_days` (number, optional): Waiting window in days before the material is destroyed (the backend applies its default when omitted)
- `force_immediate` (boolean, optional): Permanently destroy a pending-deletion key when the prerequisites above are met (default false)
- `confirm_key_id` (string, optional): Echo of `key_id`, required when `force_immediate` is true

**WARNING: With force_immediate, every object encrypted under the key becomes permanently undecryptable — nothing brings the material back!**

### `admin_kms_cancel_key_deletion`

Cancel the scheduled deletion of a KMS key, restoring it to active use before its waiting window ends.

**Parameters:**

- `key_id` (string): ID or ARN of the KMS key

### `admin_kms_enable_key`

Enable a disabled KMS key so new encryption can use it again.

**Parameters:**

- `key_id` (string): ID or ARN of the KMS key

### `admin_kms_disable_key`

Disable a KMS key so new encryption cannot use it; existing data stays decryptable.

**Parameters:**

- `key_id` (string): ID or ARN of the KMS key

### `admin_kms_rotate_key`

Rotate a KMS key to a new version of its material. Each successful call advances the version, so retrying can rotate the key again. Backends without rotation support refuse the request (the local backend cannot rotate).

**Parameters:**

- `key_id` (string): ID or ARN of the KMS key

### `admin_kms_tag_key`

Add or overwrite tags on a KMS key; tags outside the call are left untouched, and the reserved `name` tag cannot be rewritten.

**Parameters:**

- `key_id` (string): ID or ARN of the KMS key
- `tags` (object): Tags to add or overwrite as a JSON object of key/value pairs

### `admin_kms_untag_key`

Remove tags from a KMS key by their keys; keys that are not set are ignored, and the reserved `name` tag cannot be removed.

**Parameters:**

- `key_id` (string): ID or ARN of the KMS key
- `tag_keys` (array of strings): Tag keys to remove

### `admin_kms_update_key_description`

Replace a KMS key's description; an empty description clears the stored one. This changes only the label, never the key's material or state.

**Parameters:**

- `key_id` (string): ID or ARN of the KMS key
- `description` (string): New description; an empty string clears the stored one

---

## Admin Remote Tiers & Targets (RustFS, behind --enable-admin)

Thirteen tools manage where objects and logs leave the cluster through the RustFS admin API: the remote storage tiers lifecycle rules transition cold objects to, the remote replication targets bucket replication rules point at with their metrics and backlogs, and the notification and audit target instances. Like the other admin tools they are hidden and refused without `--enable-admin`, need admin-grade credentials and the `--endpoint-url` of the RustFS listener, and render the raw JSON alongside the curated fields. Every tool that takes credentials or target settings sends them to the server once and never echoes them back. The tools naming a local bucket validate the name before a request is signed; the replication diff and MRF tools read the server's aggregate JSON envelope so the answer stays one document.

### `admin_add_tier`

Add a remote storage tier that lifecycle `Transition` rules move cold objects to. The server verifies the remote backend and refuses a tier whose remote backend is not empty unless `force` is set, requires an UPPERCASE tier name, and refuses a name a lifecycle rule still references on removal.

**Parameters:**

- `tier_type` (string): Remote tier type: `minio`, `s3`, `r2`, `wasabi`, `rustfs`, `aliyun`, `tencent`, `huaweicloud`, `azure`, or `gcs`
- `name` (string): Tier name (UPPERCASE, e.g. `WARM-MINIO`)
- `endpoint` (string): Endpoint of the remote storage service
- `tier_bucket` (string): Bucket on the remote service that receives the transitioned objects (it lives outside the cluster, so `--allowed-buckets` does not govern it)
- `access_key` (string, optional): Access key of the remote credentials; required for every type except `gcs`
- `secret_key` (string, optional): Secret key of the remote credentials; required for every type except `gcs`, never echoed back
- `prefix` (string, optional): Prefix under which the transitioned objects are stored on the remote service
- `region` (string, optional): Region of the remote service. Required for Wasabi tiers.
- `storage_class` (string, optional): Storage class for `s3`, `rustfs`, and `gcs` tiers. Leave unset for Azure.
- `gcs_creds` (string, optional): `gcs` tiers only: the service-account credentials JSON instead of a key pair
- `azure_tenant_id` / `azure_client_id` / `azure_client_secret` (string, optional): Unsupported. Leave unset and provide the Azure storage account name and account key as `access_key` and `secret_key`.
- `force` (boolean, optional): Skip the server-side reference checks (default: false)

### `admin_remove_tier`

Remove a remote storage tier. Objects already transitioned to it stay on the remote service. The server refuses to remove a tier still named by a lifecycle rule unless `force` is set.

**Parameters:**

- `tier_name` (string): Name of the tier to remove
- `force` (boolean, optional): Skip the server-side reference checks (default: false)

### `admin_tier_stats`

Show the remote tier statistics: the cluster-wide stored inventory per tier, the transitions of the rolling 24 hours, and how much of the cluster the two figures cover (scanner snapshot status, reporting nodes). The figures read "not accounted yet" before the usage scanner has measured.

**Parameters:**

- `tier` (string, optional): Tier name to scope the answer to

### `admin_set_remote_target`

Configure the remote target a bucket replicates into (or transitions to with `ilm`): endpoint, remote bucket, and credentials. The server answers with the target's ARN, which `put_bucket_replication` rules reference. Creating a target needs `access_key` and `secret_key`; `update: true` overlays only the requested field groups onto the stored target named by `arn`. Omit all connection fields to change sync, proxy, bandwidth, or path alone. Replacing connection settings requires the endpoint, destination bucket, access key, and secret key together.

**Parameters:**

- `bucket_name` (string): Local source bucket that replicates into the target
- `endpoint` (string): Remote endpoint. Required on creation and when replacing the connection.
- `target_bucket` (string): Remote destination bucket. Required on creation and when replacing the connection.
- `target_type` (string, optional): `replication` (default) or `ilm`
- `access_key` / `secret_key` / `session_token` (string, optional): Remote credentials. The access key and secret key are required on creation and when replacing the connection.
- `arn` (string, optional): ARN of the target to update; required when `update` is true
- `update` (boolean, optional): Update the existing target instead of creating one (default: false)
- `secure` (boolean, optional): Connect over HTTPS. If omitted, an `https://` endpoint enables TLS.
- `path` (string, optional): Proxy path style: `auto`, `on`, or `off`
- `region` (string, optional): Region of the remote deployment (creation only)
- `bandwidth_limit` (number, optional): Replication bandwidth limit in bytes per second
- `replication_sync` (boolean, optional): Answer writes only after the remote copy exists (default: false)
- `storage_class` (string, optional): Storage class for the remote writes (creation only)
- `skip_tls_verify` (boolean, optional): Skip the remote certificate verification (HTTPS only)
- `ca_cert_pem` (string, optional): PEM bundle of a private CA to trust (HTTPS only)
- `disable_proxy` (boolean, optional): Do not proxy reads for missing objects from this target (default: false)

### `admin_remove_remote_target`

Remove one of a bucket's remote targets by ARN. The server refuses while replication rules still reference the ARN — remove those rules first.

**Parameters:**

- `bucket_name` (string): Local source bucket the target belongs to
- `arn` (string): ARN of the target to remove

### `admin_replication_metrics`

Show the replication metrics of one bucket: replicated and replica counts with sizes, failed and queued totals, and per-target counters, plus how much of the cluster the aggregation covers.

**Parameters:**

- `bucket_name` (string): Name of the replicated bucket

### `admin_replication_diff`

List the object versions of one bucket whose replication is still `PENDING` or `FAILED`. The backend scans versions on demand (capped at 10000 per call) and answers whether the scan completed; a truncated scan says so, and a narrower `prefix` finishes the job. The preview is capped by bytes and reports how many entries it omits. Read-only despite being a `POST` on the wire.

**Parameters:**

- `bucket_name` (string): Name of the replicated bucket
- `prefix` (string, optional): Prefix to narrow the scan to

### `admin_replication_mrf`

Show the failed-replication backlog (MRF) of one bucket: per-target failed and durable recovery totals, the queue figures, and the health of the sources behind them (runtime stats, durable ledger, cluster coverage). Unavailable counters are shown as unknown. A readable ledger can provide a total even when its entries cannot all be attributed to individual targets.

**Parameters:**

- `bucket_name` (string): Name of the replicated bucket

### `admin_set_notification_target`

Configure a notification target instance that `put_bucket_notification` rules deliver into: `notify_webhook`, `notify_amqp`, `notify_kafka`, `notify_mqtt`, `notify_mysql`, `notify_nats`, `notify_postgres`, `notify_redis`, or `notify_pulsar`. The server validates the keys against the target type and enables the instance. A target managed by environment variables cannot be changed here. The notify module must be enabled on the server (`RUSTFS_NOTIFY_ENABLE=true`).

**Parameters:**

- `target_type` (string): One of the `notify_*` types above
- `target_name` (string): Name of the target instance to create or replace
- `key_values` (object): Configuration as key/value pairs, e.g. `{"endpoint": "http://127.0.0.1:3000/hook", "auth_token": "..."}`; values are sent once and never echoed back

### `admin_remove_notification_target`

Remove a notification target instance. Rules still delivering into it stop working. The notify module must be enabled on the server.

**Parameters:**

- `target_type` (string): One of the `notify_*` types
- `target_name` (string): Name of the target instance

### `admin_list_audit_targets`

List the audit targets configured on the server (webhook, Kafka, AMQP, MQTT, NATS, Pulsar) with their health and where their configuration comes from (config, env, or both).

**Parameters:** none

### `admin_set_audit_target`

Configure an audit target instance the server ships audit logs to (`audit_webhook`, `audit_kafka`, `audit_mqtt`, `audit_amqp`, `audit_nats`, or `audit_pulsar`). The server validates the keys against the target type and enables the instance; verify with `admin_list_audit_targets`. The audit module must be enabled on the server (`RUSTFS_AUDIT_ENABLE=true`).

**Parameters:**

- `target_type` (string): One of the `audit_*` types above
- `target_name` (string): Name of the target instance to create or replace
- `key_values` (object): Configuration as key/value pairs; values are sent once and never echoed back

### `admin_remove_audit_target`

Remove an audit target instance, so the server stops shipping audit logs to it. The server's removal route carries the reset suffix. The audit module must be enabled on the server.

**Parameters:**

- `target_type` (string): One of the `audit_*` types
- `target_name` (string): Name of the target instance

---

## Admin Site Replication (RustFS, behind --enable-admin)

Six tools query and recover the site replication of this site — the multi-site replication that mirrors buckets, IAM policies, users, groups, and ILM expiry rules between RustFS deployments. Like the other admin tools they are hidden and refused without `--enable-admin`, need admin-grade credentials and the `--endpoint-url` of the RustFS listener, and render the raw JSON alongside the curated fields. The resync and repair tools act across the whole site, so a server configured with `--allowed-buckets` hides and refuses both. The configuration and topology changes (`add`/`remove`/`edit`/`join`, peer operations, service-account rotation, and the like) are deliberately not exposed.

### `admin_site_replication_info`

Show the site replication configuration of this site: whether replication is enabled, this site's name, every peer site with its deployment ID and endpoint, the replication service account, and any lifecycle operation still pending (a pending removal, for instance, makes the site refuse peer operations).

**Parameters:** none

### `admin_site_replication_status`

Show the replication status of this site against every peer: reachability, per-site metadata summaries, peer errors, and replication statistics.

**Parameters:** none

### `admin_site_replication_metainfo`

Show the metadata the replication state carries for this site: the replicated buckets, IAM policies, users, groups, and ILM expiry rules.

**Parameters:** none

### `admin_site_replication_repair_status`

Report the progress of one site replication repair operation, named by the operation ID supplied when calling `execute`.

**Parameters:**

- `operation_id` (string): Operation ID (a UUID) of the repair to look up

### `admin_site_replication_resync`

Run one resync operation against a peer site.

**WARNING: `start` resynchronizes every bucket of this site into the peer — a large, repeated data transfer over the network.**

**Parameters:**

- `deployment_id` (string): Deployment ID of the peer site (see `admin_site_replication_info`); resyncing to this site itself is refused
- `operation` (string): One of `start` (resynchronize every bucket of this site into the peer), `cancel` (stop an active resync), or `status` (report the current resync)
- `continuation_token` (string, optional): `nextContinuationToken` from the previous status page
- `limit` (integer, optional): Maximum bucket outcomes for `status`, from 1 to 1000 (default 100)

The answer reports the resync state and per-bucket outcomes. If it returns a continuation token, pass it to another `status` call for the same peer. A resync is refused while another one is already active on the peer.

### `admin_site_replication_repair`

Repair the site replication metadata of this site in two steps: call once with mode `dry-run`, which plans the repair without changing anything and answers a `preflightToken`; then call again with mode `execute`, that token, and a caller-generated operation UUID to apply the plan. If execution times out, use the same UUID with `admin_site_replication_repair_status` to check progress before retrying. Extra request fields are rejected.

**Parameters:**

- `mode` (string): `dry-run` (plan and receive a preflight token) or `execute` (apply the repair)
- `preflight_token` (string, optional): Token from the dry-run answer; required for `execute`, refused by `dry-run`
- `operation_id` (string, optional): Caller-generated UUID, required for `execute` and refused by `dry-run`

---

## Admin Bucket Operations (RustFS, behind --enable-admin)

Sixteen tools run bucket-level maintenance and migration through the RustFS admin API: metadata export and import, orphaned-bucket recovery, per-bucket durability and ETag-algorithm settings, on-demand migration (source configuration, status, backfill), integrity inspection and jobs, and the hourly lifecycle rules. Like the other admin tools they are hidden and refused without `--enable-admin`, need admin-grade credentials and the `--endpoint-url` of the RustFS listener, and render the raw JSON alongside the curated fields. The tools naming a bucket accept only names the storage accepts as bucket names (3-63 lowercase letters, digits, hyphens, or dots, starting and ending with a letter or digit) and refuse anything else before a request is signed; UUID parameters (incarnation ids, job ids) are checked locally too. Seven of them read and nine change something; under `--read-only` only the reads are served.

### `admin_export_bucket_metadata`

Export bucket metadata (policy, lifecycle, tagging, versioning, encryption, replication, quota, durability, ETag algorithm, ...) as a ZIP archive streamed to a local file. On success, it atomically replaces any existing file at that path. A server started with `--read-only` hides and refuses this tool. A server with `--allowed-buckets` requires an explicit allowed bucket.

Diagnostic mode writes an inspection-only ZIP. The manifest lists unreadable configurations and the exported configurations use the `_diagnostic/` prefix. RustFS refuses to import diagnostic archives even if the manifest says the export is complete.

**Parameters:**

- `bucket_name` (string, optional): Bucket to export. Required under `--allowed-buckets`. Otherwise, omission exports every bucket.
- `diagnostic` (boolean, optional): Write an inspection-only diagnostic archive
- `file_path` (string): Local path the ZIP archive is saved to

### `admin_import_bucket_metadata`

Import bucket metadata from an ordinary local `bucket-meta.zip` export: archived buckets are recreated when missing and their policy, lifecycle, tagging, versioning, encryption, replication, targets, and quota settings are applied, replacing what those buckets carry now. The input must be a regular file, and the client rejects compressed archives above 100 MiB before upload. An allowlisted server hides and refuses the tool because the archive can modify buckets outside the allowlist. The server logs entries it cannot apply.

**Parameters:**

- `file_path` (string): Local path of the ZIP archive to import

### `admin_recover_orphaned_bucket`

Recover an orphaned bucket by retiring the metadata generation named by `expected_incarnation_id`. The recovery is refused unless the bucket metadata still carries that incarnation, so a stale generation cannot be resurrected by accident.

**Parameters:**

- `bucket_name` (string): Name of the orphaned bucket
- `expected_incarnation_id` (string): UUID of the incarnation the recovery expects to retire (never the nil UUID)

### `admin_bucket_durability`

Show the durability tier override of one bucket: `strict`, `file-sync`, `relaxed`, or `none`. Without an override the bucket inherits the process-wide durability mode.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

### `admin_get_bucket_etag`

Show the ETag algorithm of one bucket: `md5` (the default) or `xxh3`. Objects written without Content-MD5 derive their ETag from it; a multipart upload keeps the algorithm it was created with.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

### `admin_set_bucket_etag`

Set the ETag algorithm of one bucket to `md5` or `xxh3` (the value is normalized, `XXH3` becomes `xxh3`). Clients that never treat the ETag as an MD5 — such as an LLM KV cache — can switch to `xxh3`.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `algorithm` (string): `md5` or `xxh3`

### `admin_delete_bucket_etag`

Remove the ETag algorithm setting of one bucket, so objects written without Content-MD5 get MD5 ETags again.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

### `admin_on_demand_migrate`

Configure the on-demand migration source of one bucket: an external S3-compatible bucket whose objects are pulled on first access. The server validates the configuration and probes the source (a one-key listing); credentials are never echoed — the answer carries the redacted configuration. With `dry_run` the configuration is validated and probed without saving.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket to configure
- `config` (object): On-demand migration configuration the server validates (`provider`, `endpoint`, `region`, source `bucket`, `path_style`, `credentials`, `tls`; see the RustFS admin API for the exact schema)
- `dry_run` (boolean, optional): Validate and probe without saving

### `admin_on_demand_migration_status`

Show the on-demand migration state of one bucket: configured, enabled, the module switch, provider and endpoint host, circuit breaker, runtime counters, last source error, and the backfill job summary.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

### `admin_on_demand_backfill`

Start or cancel the background backfill job that pulls the on-demand migration source of one bucket in bulk. `start` answers 409 while a backfill job holds the lease; `cancel` on a bucket that never had one answers 404.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `operation` (string): `start` or `cancel`
- `prefix` (string, optional): Scope the backfill to a prefix (start only)
- `skip_existing` (string, optional): What to do with a listed key that already exists locally: `always` (default) or `etag_or_size` (start only)
- `dry_run` (boolean, optional): Walk the plan without pulling anything (start only)

### `admin_integrity_readiness`

Show the integrity readiness of the server: whether the protected-write and migration prerequisites are in place before a job is created.

**Parameters:** none

### `admin_integrity_inventory`

List the objects of one bucket the integrity jobs can address: an inventory page scoped by an optional prefix, with pagination markers and a page size (default 100).

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket to inspect
- `prefix` (string, optional): Scope the inventory to a prefix
- `key_marker` (string, optional): Key the listing continues after
- `version_marker` (string, optional): Version marker that pairs with `key_marker`
- `limit` (number, optional): Page size

### `admin_integrity_job_create`

Create an integrity job for one bucket: `audit` verifies explicit source versions against expected SHA-256 digests, `migrate` re-stages them under distinct target keys. The request names 1-64 source versions and bounds the transfer rate (64 KiB/s to 1 GiB/s) and the staging size per object; the job runs with one worker per cluster.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket the job reads from
- `job` (object): Job request the server validates: `mode` (`audit` or `migrate`), `items` (each with `key`, optional `version_id`, `expected_sha256`, and for migrate a distinct `target_key`), `bytes_per_second`, `max_object_bytes`

### `admin_integrity_job_status`

Show one integrity job of a bucket: state, progress, and per-item results. The job id is the UUID the creation answered.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket the job belongs to
- `job_id` (string): UUID of the integrity job

### `admin_integrity_job_control`

Pause, resume, or cancel a running integrity job of one bucket. A paused job resumes where it stopped; `cancel` retires it.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket the job belongs to
- `job_id` (string): UUID of the integrity job
- `operation` (string): `pause`, `resume`, or `cancel`

### `admin_get_hourly_lifecycle`

Show the hourly lifecycle rules of one bucket: per-rule id, status, hours, and prefix filter, plus the configuration revision. Expired-by-hours deletion runs per hour, separate from the daily S3 lifecycle.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
---

## v0.9.5 Admin Additions (behind `--enable-admin`)

All 125 tools added in `v0.9.5` require `--enable-admin`, carry MCP safety annotations (`readOnlyHint`, `destructiveHint`, `idempotentHint`), respect `--read-only`, `--allowed-buckets`, and `--denied-tools`.

### Admin Parity Completion (19 Tools)

- `admin_get_config` (`GET /rustfs/admin/v3/config`, read-only): Export full server configuration text (secrets redacted by server).
- `admin_set_bucket_durability` (`PUT /rustfs/admin/v3/bucket-durability/{bucket}`, write, bucket-scoped): Set per-bucket durability mode (`strict`, `file-sync`, `relaxed`, `none`).
- `admin_delete_bucket_durability` (`DELETE /rustfs/admin/v3/bucket-durability/{bucket}`, write, bucket-scoped): Clear bucket durability override back to cluster default.
- `admin_put_hourly_lifecycle` (`PUT /rustfs/admin/v4/buckets/{bucket}/lifecycle/hourly`, write, bucket-scoped): Replace hourly lifecycle rules with SigV4-signed `If-Match` revision guard.
- `admin_get_tier` (`GET /rustfs/admin/v3/tier/{tier}`, read-only): Inspect one configured remote tier.
- `admin_edit_tier` (`POST /rustfs/admin/v3/tier/{tiername}`, write): Rotate a static access/secret key pair or set base64-encoded GCS service account credentials.
- `admin_tier_deletion_check` (`GET /rustfs/admin/v3/tier/{tier}/deletion-check`, read-only): Check whether a remote tier can be safely deleted.
- `admin_tier_cleanup_retry` (`POST /rustfs/admin/v3/tier/{tier}/cleanup-retry`, write): Retry failed remote tier cleanup tasks.
- `admin_tier_clear` (`POST /rustfs/admin/v3/tier/clear`, write, blocked under `--allowed-buckets`): Clear all remote tier configurations (requires `rand` confirmation token).
- `admin_quota_check` (`POST /rustfs/admin/v3/quota-check/{bucket}`, read-only, bucket-scoped): Dry-run quota admission check for an operation size.
- `admin_quota_migration` (`POST /rustfs/admin/v3/quota-migration`, write, blocked under `--allowed-buckets`): Trigger cluster quota metadata migration.
- `admin_list_notification_subscriptions` (`GET /rustfs/admin/v3/target/{target_type}/{target_name}/subscriptions`, read-only, blocked under `--allowed-buckets`): List buckets subscribed to a notification target.
- `admin_publish_tls_certificate` (`POST /rustfs/admin/v3/tls/certificate`, write, blocked under `--allowed-buckets`): Publish a TLS certificate/private key bundle (private key never echoed).
- `admin_version_check` (`GET /rustfs/admin/v3/version-check`, read-only): Check running RustFS version vs latest available release.
- `admin_list_extension_instances` (`GET /rustfs/admin/v4/extensions/instances`, read-only): List configured extension instances.
- `admin_top_locks` (`GET /rustfs/admin/v3/top/locks`, read-only, requires an unrestricted bucket scope): Inspect oldest active cluster locks.
- `admin_force_unlock` (`POST /rustfs/admin/v3/force-unlock`, write, blocked under `--allowed-buckets`): Force-release stuck distributed locks.
- `admin_obd_info` (`GET /rustfs/admin/v3/obdinfo`, read-only): Collect host/cluster OBD diagnostics (CPU, memory, drives, OS, version).
- `admin_speedtest` (`POST /rustfs/admin/v3/speedtest[/{mode}]`, non-read-only): Run server speedtest (`object`, `drive`, `net`, `site`, or default).

### Admin KMS Operations Additions (16 Tools)

- `admin_kms_get_config` (`GET /rustfs/admin/v3/kms/config`, read-only)
- `admin_kms_service_status` (`GET /rustfs/admin/v3/kms/service-status`, read-only)
- `admin_kms_configure` (`POST /rustfs/admin/v3/kms/configure`, write, blocked under `--allowed-buckets`)
- `admin_kms_reconfigure` (`POST /rustfs/admin/v3/kms/reconfigure`, write, blocked under `--allowed-buckets`)
- `admin_kms_start`, `admin_kms_stop`, `admin_kms_reload`, `admin_kms_clear_cache` (`POST /rustfs/admin/v3/kms/{start,stop,reload,clear-cache}`, writes, blocked under `--allowed-buckets`)
- `admin_kms_rekey_start`, `admin_kms_rekey_status` (read-only, requires an unrestricted bucket scope), `admin_kms_rekey_cancel` (`/rustfs/admin/v3/kms/keys/rekey*`)
- `admin_kms_backup_status` (read-only), `admin_kms_backup_create`, `admin_kms_restore_dry_run`, `admin_kms_restore`, `admin_kms_restore_abort` (`/rustfs/admin/v3/kms/{backup,restore*}`)

### Admin Cluster Ops Additions (14 Tools)

- **Pool Decommission & Reload:** `admin_pools_decommission_status` (read-only), `admin_pools_decommission_start`, `admin_pools_decommission_cancel`, `admin_pools_decommission_clear`, `admin_pools_reload`
- **Site Replication Topology:** `admin_site_replication_add`, `admin_site_replication_edit`, `admin_site_replication_remove`, `admin_site_replication_remove_capabilities` (read-only), `admin_site_replication_state_edit`, `admin_site_replication_rotate_service_account`
- **Heal MRF Cluster Responsibilities:** `admin_heal_mrf_cluster_responsibilities` and `admin_heal_mrf_cluster_responsibility_detail` (read-only, require an unrestricted bucket scope), `admin_heal_mrf_cluster_responsibility_action`

---

## Admin Scanner & ILM Operations (RustFS, behind `--enable-admin`)

Transition job status, transaction reconciliation status, and recovery record and export reads require an unrestricted bucket scope.

- **Scanner:** `admin_scanner_status` (`GET /v3/scanner/status`, read-only), `admin_scanner_reset_cycle_state` (`POST /v3/scanner/cycle-state/reset`), `admin_scanner_reset_usage_state` (`POST /v3/scanner/usage-state/reset`), `admin_scanner_usage_recovery_intent` (`GET /v3/scanner/usage-state/recovery-intents/{intent_id}`, read-only).
- **ILM Expiry & Transition:** `admin_ilm_expiry_status` (`GET /v3/ilm/expiry/status`, read-only), `admin_ilm_transition_run` (`POST /v3/ilm/transition/run`, bucket-scoped), `admin_ilm_transition_job_status` (`GET /v3/ilm/transition/jobs/{job_id}`, read-only), `admin_ilm_transition_job_cancel` (`DELETE /v3/ilm/transition/jobs/{job_id}`), `admin_ilm_transition_reconcile_status` (`GET /v3/ilm/transition/reconcile/{transaction_id}`, read-only), `admin_ilm_transition_reconcile` (`POST /v3/ilm/transition/reconcile/{transaction_id}`), `admin_ilm_transition_state_reconcile_status` (`GET /v3/ilm/transition/state/reconcile`, read-only, bucket-scoped), `admin_ilm_transition_state_reconcile` (`POST /v3/ilm/transition/state/reconcile`, bucket-scoped), `admin_ilm_list_recovery_records` (`GET /v3/ilm/recovery/records`, read-only), `admin_ilm_get_recovery_record` (`GET /v3/ilm/recovery/records/{control_id}`, read-only), `admin_ilm_action_recovery_record` (`POST /v3/ilm/recovery/records/{control_id}`), `admin_ilm_get_recovery_export` (`GET /v3/ilm/recovery/exports/{export_id}`, read-only).

---

## Admin OIDC & External IDP (RustFS, behind `--enable-admin`)

- **OIDC:** `admin_list_oidc_providers` (`GET /v3/oidc/providers`, read-only), `admin_get_oidc_config` (`GET /v3/oidc/config`, read-only), `admin_put_oidc_config` (`PUT /v3/oidc/config/{provider_id}`), `admin_delete_oidc_config` (`DELETE /v3/oidc/config/{provider_id}`), `admin_validate_oidc_config` (`POST /v3/oidc/validate`).
- **External IDP & Token Revocation:** `admin_list_idp_configs` (`GET /v3/idp-config/{idp_type}`, read-only), `admin_get_idp_config` (`GET /v3/idp-config/{idp_type}/{name}`, read-only), `admin_put_idp_config` (`PUT /v3/idp-config/{idp_type}/{name}`), `admin_delete_idp_config` (`DELETE /v3/idp-config/{idp_type}/{name}`), `admin_revoke_tokens` (`POST /v3/revoke-tokens/{user_provider}`).
- **LDAP Service Accounts & Policy Bindings:** `admin_idp_ldap_add_service_account` (`PUT /v3/idp/ldap/add-service-account`), `admin_idp_ldap_list_access_keys` (`GET /v3/idp/ldap/list-access-keys`, read-only), `admin_idp_ldap_list_policy_entities` (`GET /v3/idp/ldap/policy-entities`, read-only), `admin_idp_ldap_policy_action` (`POST /v3/idp/ldap/policy/{operation}`), `admin_attach_builtin_policy` (`POST /v3/idp/builtin/policy/attach`), `admin_detach_builtin_policy` (`POST /v3/idp/builtin/policy/detach`).

---

## Admin Account, Permissions & MFA (RustFS, behind `--enable-admin`)

- `admin_is_admin` (`GET /v3/is-admin`, read-only): Check whether the current credentials have administrator privileges.
- `admin_evaluate_account_permissions` (`POST /v4/account/permissions`, read-only): Evaluate effective IAM permissions for 1–128 action/resource checks.
- `admin_change_own_password` (`POST /v3/account/password`, write, blocked under `--allowed-buckets`): Rotate the authenticated account password (redacted in `Debug`).
- `admin_get_account_mfa` (`GET /v3/account/mfa`, read-only): Inspect the caller MFA enrollment status.
- `admin_get_user_mfa` (`GET /v3/user/mfa`, read-only): Inspect a user MFA status by `access_key`.
- `admin_reset_user_mfa` (`DELETE /v3/user/mfa`, write, blocked under `--allowed-buckets`): Break-glass admin MFA reset for a user.

---

## Admin Plugin Delegations & Object ZIP Downloads (RustFS, behind `--enable-admin`)

- **Plugin Delegations** (require an unrestricted bucket scope): `admin_create_plugin_delegation` (`POST /v3/plugin-delegations`), `admin_get_plugin_delegation` (`GET /v3/plugin-delegations/{id}`, read-only), `admin_revoke_plugin_delegation` (`POST /v3/plugin-delegations/{id}/revoke`), `admin_submit_plugin_delegation_job` (`POST /v3/plugin-delegations/{id}/submit`), `admin_query_plugin_delegation_runs` (`POST /v3/plugin-delegations/{id}/runs/query`, read-only), `admin_plugin_delegation_runs_history` (`POST /v3/plugin-delegations/{id}/runs/history`, read-only), `admin_plugin_delegation_runs_page` (`POST /v3/plugin-delegations/{id}/runs/page`, read-only), `admin_cancel_plugin_delegation_run` (`POST /v3/plugin-delegations/{id}/runs/cancel`), `admin_replay_plugin_delegation_run` (`POST /v3/plugin-delegations/{id}/runs/replay`).
- **Object ZIP Downloads:** `admin_create_object_zip_download` (`POST /v3/object-zip-downloads`, bucket-scoped), `admin_download_object_zip` (`GET /v3/object-zip-downloads/{id}.zip?token=...`, writes an atomically staged local ZIP file, unavailable with `--read-only` or `--allowed-buckets`).

---

## Admin Iceberg / S3 Tables REST Catalog (RustFS, behind `--enable-admin`)

All 27 `admin_iceberg_*` tools enforce `--allowed-buckets` on `warehouse` and are gated behind `--enable-admin`:

- **Catalog Config & Warehouses (4):** `admin_iceberg_get_config` (read-only), `admin_iceberg_get_warehouse` (read-only), `admin_iceberg_create_warehouse`, `admin_iceberg_delete_warehouse`.
- **Namespaces (5):** `admin_iceberg_list_namespaces` (read-only), `admin_iceberg_create_namespace`, `admin_iceberg_get_namespace` (read-only), `admin_iceberg_update_namespace_properties`, `admin_iceberg_delete_namespace`.
- **Tables & Views (11):** `admin_iceberg_list_tables` (read-only), `admin_iceberg_create_table`, `admin_iceberg_get_table` (read-only), `admin_iceberg_commit_table`, `admin_iceberg_delete_table`, `admin_iceberg_rename_table`, `admin_iceberg_register_table`, `admin_iceberg_list_views` (read-only), `admin_iceberg_create_view`, `admin_iceberg_get_view` (read-only), `admin_iceberg_delete_view`.
- **Refs, Metadata & Maintenance/Diagnostics (7):** `admin_iceberg_list_table_refs` (read-only), `admin_iceberg_put_table_ref`, `admin_iceberg_delete_table_ref`, `admin_iceberg_get_table_metadata_location` (read-only), `admin_iceberg_get_table_maintenance_config` (read-only), `admin_iceberg_put_table_maintenance_config`, `admin_iceberg_get_table_diagnostics` (read-only).
