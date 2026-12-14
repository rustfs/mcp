# Changelog

All notable changes to this project will be documented in this file.

## 0.9.6 - 2026-12-14

This release adds **52 tools, bringing the total to 394 tools across 35 domains (108 S3-compatible + 286 admin)**: 28 RustFS admin tools (storage-unit preferences, raw-object inspection, table-bucket listing, realtime metrics and trace, builtin IDP policy entities, the completed on-demand migration surface, and the Iceberg catalog backup/restore and table-catalog families), the 19 S3 Vectors tools via the official `aws-sdk-s3vectors` SDK, and 5 replication-extension and event-listening tools. `get_object` can read through a RustFS Object Lambda target, and the listing tools render the metadata-listing extension. The new admin tools need `--enable-admin`; the vector tools are hidden and refused under `--allowed-buckets` because vector buckets live outside the S3 bucket namespace. See the [tool reference](docs/tools.md) for every parameter and behavior note.

### Security

- Require HTTPS or a reachable literal loopback IP for all SSE-C operations, STS `assume_role`, and presigned GET/PUT destinations. Ordinary S3 HTTP requests are unchanged. Redact credentials and presigned request data in debug output, and set default connect and read timeouts. ([#158](https://github.com/rustfs/mcp/pull/158))
- Tighten admin path and bucket allowlist checks, validate archive exports before writing local files, and report unsuccessful admin responses as failures. Keep backend permissions scoped to the operations you intend to allow. ([#161](https://github.com/rustfs/mcp/pull/161))

### Added

- Five S3-shaped tools for RustFS's replication extensions and bucket event listening — no `--enable-admin` needed, each is an ordinary S3 request served beside the S3 API and authorized by its S3 action: `get_bucket_replication_metrics` (per-target replicated/failed/queued counters, answer version 1 or 2), `get_bucket_replication_reset_status` and `start_bucket_replication_reset` (read and start a background resync of a target, optionally by ARN, skipping versions newer than a duration, or continuing a previous reset by its UUID), `check_bucket_replication` (the server performs real probe writes against every remote target, so it requires `confirm: true` and is not read-only), and `listen_bucket_notifications` (a bounded sample of the bucket's live event stream — the server never ends it, so the tool stops after 1-30 seconds or 1-500 events and reports whether the sample was cut short). All take `bucket_name`, so `--allowed-buckets` applies. ([#186](https://github.com/rustfs/mcp/pull/186))
- Two bounded admin observability reads behind `--enable-admin`: `admin_realtime_metrics` collects exactly `n` frames (1-120 samples, one per 1-30 second interval tick, window capped at 60 seconds) from the streaming `/rustfs/admin/v3/realtime` route, and `admin_trace` samples the heal/scanner-only `/rustfs/admin/v3/trace` stream for 1-30 seconds with a record cap of at most 2000, reporting whether the cap or the deadline stopped the collection. Both are read-only, refused under `--allowed-buckets`, and skip keepalive lines while counting malformed ones instead of failing. ([#184](https://github.com/rustfs/mcp/pull/184))
- Iceberg table and view creation accepts a caller-supplied `idempotency_key` when the catalog advertises a key lifetime. MCP signs the header and does not retry automatically. Rust callers using exhaustive literals for either create request should set `idempotency_key: None` if they do not use it. ([#157](https://github.com/rustfs/mcp/pull/157))
- `admin_inspect_object`: fetches the raw stored bytes of one object through the RustFS admin inspect-data route and writes them to a local `file_path` (up to 64 MiB, an existing file is atomically replaced) for diagnosing objects the S3 path reads oddly. It needs the `InspectData` admin permission and, for SSE-KMS objects, `kms:Decrypt`; it writes the local file, so a `--read-only` server hides and refuses it. ([#181](https://github.com/rustfs/mcp/pull/181))
- `admin_get_storage_units` and `admin_set_storage_units` read and set the deployment-wide storage-unit preference (`binary` 1024-based or `decimal` 1000-based) behind `--enable-admin`; the read reports whether the caller may change it, and the write refuses anything but the two modes before a request is signed. ([#178](https://github.com/rustfs/mcp/pull/178))
- `admin_list_table_buckets` lists the table buckets of a deployment: it enumerates the S3 buckets and probes each through the served admin table-catalog read (`GET /iceberg/v1/buckets/{warehouse}`), listing the buckets whose table-bucket metadata is enabled, with prefix and cap filters. Requires `--enable-admin`; unavailable with `--allowed-buckets`. ([#182](https://github.com/rustfs/mcp/pull/182))
- `admin_get_on_demand_migration`, `admin_on_demand_backfill_status`, and `admin_delete_on_demand_migration` complete the on-demand migration surface behind `--enable-admin`: read back the saved configuration of a bucket, report the recorded backfill checkpoint, and remove the configuration (`confirm_bucket` must repeat `bucket_name`). A 404 on the reads names both possible causes — a missing bucket, or nothing recorded yet (no configuration saved, or no backfill job started) — instead of a bare failure. ([#179](https://github.com/rustfs/mcp/pull/179))
- New admin tool `admin_list_builtin_policy_entities` reports the builtin IDP's user-policy-group bindings: which policies and group memberships a user has, and which users and groups a policy is bound to, optionally filtered by user, group, or policy names; an unfiltered call reports every bound policy's mappings. Behind `--enable-admin`. ([#185](https://github.com/rustfs/mcp/pull/185))
- `list_objects` and `list_object_versions` accept `include_metadata`: MCP reads the RustFS/MinIO metadata-listing extension (`metadata=true`) and renders each entry's user metadata, tags, and erasure layout with the listing instead of one HEAD per entry. The SDK and extension parser use the same signed response for rows and cursors; missing extension fields are omitted. Requires `--endpoint-url`. ([#180](https://github.com/rustfs/mcp/pull/180), [#191](https://github.com/rustfs/mcp/pull/191))
- `get_object` accepts `lambda_arn`: MCP appends the `lambdaArn` query member before signing and RustFS serves the content transformed server-side through its Object Lambda webhook target (both read and download modes; mutually exclusive with `part_number`; the ARN is validated locally). RustFS-only, and the transformed response carries no client-visible marker of the transform — the tool names the target it read through and surfaces every server-side refusal as-is. ([#183](https://github.com/rustfs/mcp/pull/183))
- Seven warehouse-level Iceberg catalog backup and restore tools: `admin_iceberg_get_table_directory_status` (read-only), `admin_iceberg_create_catalog_backup`, `admin_iceberg_export_catalog_backup` (writes the raw JSON artifact to a local file, at most 64 MiB), `admin_iceberg_import_catalog_backup` (uploads a local artifact verbatim), `admin_iceberg_prepare_catalog_backup_object` (stages one local file of at most 16 MiB as a Base64-encoded backup object), `admin_iceberg_restore_catalog_backup` (destructive: overwrites the live catalog entries; requires `confirm_table_bucket` to repeat the warehouse, refuses a differing catalog unless `allow_replace` is true, and stays idempotent per `restore_id`), and `admin_iceberg_backfill_warehouse_index` (204 means the scan was accepted). Create, import, and prepare answer `ALREADY_PRESENT` for identical content; while a restore is in progress the server refuses backup, import, and prepare. The writes require a table-enabled warehouse (otherwise 400) and are hidden under `--read-only`. ([#187](https://github.com/rustfs/mcp/pull/187))
- Eleven table-level Iceberg catalog tools. Catalog repair: `admin_iceberg_export_table_catalog` (read-only, answers the table's catalog entry as JSON, tombstones included), `admin_iceberg_recover_table_catalog` (idempotent commit re-finalization), `admin_iceberg_rollback_table_catalog` (destructive to the metadata pointer only: rolls back to a known metadata-location/version-token pair; no data files are deleted), and `admin_iceberg_update_table_metadata_location` (compare-and-swap pointer write, 409 COMMIT_FAILED on a stale token or idempotency-key reuse). Rollback and the pointer update carry the optional `idempotency_key` (canonical UUID, validated before signing) as the Iceberg REST `Idempotency-Key` header and the `idempotency-key` body field. External catalog bridge: `admin_iceberg_get_external_catalog_bridge` (read-only), `admin_iceberg_put_external_catalog_bridge`, and `admin_iceberg_sync_external_catalog` for Polaris, Glue, DLF, and Hive Metastore twins (identity strings capped at 512 characters without separators; mode fields must be exactly `rustfs-authoritative`, `rustfs-table-credentials`, or `manual`; a half-given `expected_version_token`/`expected_metadata_location` pair is refused locally). Credentials: `admin_iceberg_get_table_credentials` loads the table's temporary S3 storage credentials for the Iceberg REST LoadCredentials flow — it is a GET route that mints credentials, so it is hidden and refused under `--read-only` and unavailable with `--allowed-buckets`; the secrets are relayed in the answer only, never written to disk, and the answer warns that they survive in the conversation and its logs. Maintenance runs: `admin_iceberg_run_table_maintenance` (dry-run plan by default; at most one of `delete`/`commit_snapshot_expiration`/`commit_compaction` per run, `commit_compaction` requires `compaction`, and every committing or deleting run requires `confirm: true` — all refused locally before a request is sent), `admin_iceberg_get_table_maintenance_job` (read-only, by job UUID or `current`/`latest` alias; a missing job answers 400), and `admin_iceberg_get_table_maintenance_scheduler` (read-only scheduler report). All eleven require `--enable-admin`, enforce the warehouse allowlist on `warehouse` and on `s3://` locations, and the writes are hidden under `--read-only`. ([#188](https://github.com/rustfs/mcp/pull/188))

### Changed

- `GetObjectRequest` and `GetObjectOptions` gained an optional `lambda_arn` field. Rust callers using exhaustive literals should add `lambda_arn: None` or construct with `..Default::default()`. ([#183](https://github.com/rustfs/mcp/pull/183))
- `admin_list_access_keys_bulk` accepts `provider: "ldap"` or `"openid"` to query that provider's bulk access-key route instead of the provider-agnostic one. Rust callers using exhaustive literals for `AdminListAccessKeysBulkRequest` should set `provider: None` or use `..Default::default()`. ([#185](https://github.com/rustfs/mcp/pull/185))
- `ListObjectsRequest` and `ListObjectVersionsRequest` gained an optional `include_metadata` field. Rust callers using exhaustive literals should add `include_metadata: None` or construct with `..Default::default()`. ([#180](https://github.com/rustfs/mcp/pull/180), [#191](https://github.com/rustfs/mcp/pull/191))
- 19 S3 Vectors tools backed by the new `aws-sdk-s3vectors` dependency (RustFS serves the protocol on the same S3 endpoint): vector buckets (`create_vector_bucket`, `get_vector_bucket`, `list_vector_buckets`, `delete_vector_bucket`) with their policies (`get_vector_bucket_policy`, `put_vector_bucket_policy`, `delete_vector_bucket_policy`), vector indexes (`create_vector_index`, `get_vector_index`, `list_vector_indexes`, `delete_vector_index`), the vectors in them (`put_vectors`, `get_vectors`, `list_vectors`, `delete_vectors`, `query_vectors`), and resource tags (`list_vector_resource_tags`, `tag_vector_resource`, `untag_vector_resource`). Selectors are validated locally (bucket name XOR ARN; index ARN XOR vector bucket name + index name), the protocol's limits are enforced before anything is signed, a `next_token` page repeats the first page's request (a truncated `query_vectors` answer repeats those arguments as the block to send back), and a rejected token is reported as invalid or expired and nothing more, because the server answers a changed argument, an unknown token, and an elapsed snapshot alike; non-finite distances pass through in the protocol's spelling (`NaN`, `Infinity`, `-Infinity`). The receipts name the extra permission some options need on AWS (`s3vectors:GetVectors` beside a query filter or returned metadata and beside listed data or metadata, `s3vectors:TagResource` beside tags) only when the request used the option. The nine reads stay served under `--read-only`; under `--allowed-buckets` the whole group is hidden and refused, because vector buckets live outside the S3 bucket allowlist. Tool total moves 375 -> 394 (admin 286 unchanged). ([#189](https://github.com/rustfs/mcp/pull/189))

### Fixed

- Preserve server pagination cursors on empty truncated object, V1, version, and multipart upload listings. Label a whole-object composite digest in part-number HEAD responses without mislabeling newer per-part digests. ([#154](https://github.com/rustfs/mcp/pull/154))
- Accept complete initial `get_object_attributes` responses that report a part count but omit part details. Keep validation when part details are present or pagination has started. ([#156](https://github.com/rustfs/mcp/pull/156))
- Improve S3 listing and copy fidelity, file type detection, and local transfer file handling. ([#159](https://github.com/rustfs/mcp/pull/159))
- Validate bucket configuration inputs and preserve useful HEAD diagnostics, S3 error causes, and delete receipts. Count only objects in object-list summaries. ([#160](https://github.com/rustfs/mcp/pull/160), [#162](https://github.com/rustfs/mcp/pull/162))

### Documentation and internals

- Split request types by domain without changing published tool schemas, and synchronize the tool catalog and Docker image descriptions with 342 tools across 33 domains. ([#155](https://github.com/rustfs/mcp/pull/155), [#163](https://github.com/rustfs/mcp/pull/163))
- An opt-in live check (`tests/live_vector_pagination.py`) starts a disposable local RustFS build on loopback and drives `query_vectors` pagination against it — first page, continuation, and the expired-token answer — verifying the mocked wire tests against real server behavior. ([#193](https://github.com/rustfs/mcp/pull/193))

## 0.9.5 - 2026-12-08

This release adds **125 RustFS Admin and Iceberg / S3 Tables REST Catalog tools**, bringing the total to **342 tools across 33 domains**. It expands S3 checksum reporting, supports full-object checksum verification at multipart completion on compatible backends, and adds URL-encoded listings and conditional multipart copy and completion. The new admin and Iceberg tools require `--enable-admin`. See the [tool reference](docs/tools.md#v095-admin-tool-parameters) for input schemas and operational restrictions.

### Added

- `list_multipart_uploads`, `list_objects_v1`, and `list_object_versions` accept `encoding_type: "url"`. Decode key names, common prefixes, and next key markers when the backend declares URL encoding; upload IDs and version IDs stay unchanged. ([#125](https://github.com/rustfs/mcp/pull/125), [#126](https://github.com/rustfs/mcp/pull/126))
- `copy_object` accepts a checksum algorithm override and reports backend digests. HEAD reports additional algorithms, including MD5 and XXHash. Single-object and multipart uploads show returned checksums in their receipts. Full-object GET reads and downloads show reported checksums when checksum mode is requested; byte-range and selected-part reads do not display them. ([#127](https://github.com/rustfs/mcp/pull/127), [#128](https://github.com/rustfs/mcp/pull/128), [#131](https://github.com/rustfs/mcp/pull/131), [#132](https://github.com/rustfs/mcp/pull/132), [#133](https://github.com/rustfs/mcp/pull/133))
- Multipart uploads can use `FULL_OBJECT` with CRC32, CRC32C, or CRC64NVME and send an `expected_checksum` on completion with an `algorithm` and a Base64-encoded `value`. Set `if_match` to require the current destination ETag, or `if_none_match: "*"` for create-only completion. The backend evaluates the condition on the completion request. ([#134](https://github.com/rustfs/mcp/pull/134), [#135](https://github.com/rustfs/mcp/pull/135))
- `upload_part_copy` accepts source ETag and last-modified conditions alongside copy ranges and source version IDs, so callers can stop copying if an unversioned source changes. ([#145](https://github.com/rustfs/mcp/pull/145))
- **Admin Parity Completion (19 tools, #137):**
  - Config read: `admin_get_config` (`GET /rustfs/admin/v3/config`)
  - Bucket durability & hourly lifecycle writes: `admin_set_bucket_durability`, `admin_delete_bucket_durability`, `admin_put_hourly_lifecycle` (with SigV4-signed `If-Match` via `AdminClient::put_json_with_headers`)
  - Remote tier lifecycle: `admin_get_tier`, `admin_edit_tier`, `admin_tier_deletion_check`, `admin_tier_cleanup_retry`, `admin_tier_clear`
  - Quota & notification subscriptions: `admin_quota_check`, `admin_quota_migration`, `admin_list_notification_subscriptions`
  - TLS, version, extensions & diagnostics: `admin_publish_tls_certificate`, `admin_version_check`, `admin_list_extension_instances`, `admin_top_locks`, `admin_force_unlock`, `admin_obd_info`, `admin_speedtest`
- **Admin Scanner & ILM Operations (16 tools, #138):**
  - Scanner: `admin_scanner_status`, `admin_scanner_reset_cycle_state`, `admin_scanner_reset_usage_state`, `admin_scanner_usage_recovery_intent`
  - ILM expiry, transition & recovery: `admin_ilm_expiry_status`, `admin_ilm_transition_run`, `admin_ilm_transition_job_status`, `admin_ilm_transition_job_cancel`, `admin_ilm_transition_reconcile_status`, `admin_ilm_transition_reconcile`, `admin_ilm_transition_state_reconcile_status`, `admin_ilm_transition_state_reconcile`, `admin_ilm_list_recovery_records`, `admin_ilm_get_recovery_record`, `admin_ilm_action_recovery_record`, `admin_ilm_get_recovery_export`
- **Admin KMS Operations (16 tools, #139):**
  - KMS config & service lifecycle: `admin_kms_get_config`, `admin_kms_service_status`, `admin_kms_configure`, `admin_kms_reconfigure`, `admin_kms_start`, `admin_kms_stop`, `admin_kms_reload`, `admin_kms_clear_cache`
  - KMS rekey: `admin_kms_rekey_start`, `admin_kms_rekey_status`, `admin_kms_rekey_cancel`
  - KMS backup & restore: `admin_kms_backup_status`, `admin_kms_backup_create`, `admin_kms_restore_dry_run`, `admin_kms_restore`, `admin_kms_restore_abort`
- **Admin OIDC & External IDP Management (16 tools, #140):**
  - OIDC: `admin_list_oidc_providers`, `admin_get_oidc_config`, `admin_put_oidc_config`, `admin_delete_oidc_config`, `admin_validate_oidc_config`
  - External IDP & token revocation: `admin_list_idp_configs`, `admin_get_idp_config`, `admin_put_idp_config`, `admin_delete_idp_config`, `admin_revoke_tokens`
  - LDAP service accounts & policy bindings: `admin_idp_ldap_add_service_account`, `admin_idp_ldap_list_access_keys`, `admin_idp_ldap_list_policy_entities`, `admin_idp_ldap_policy_action`, `admin_attach_builtin_policy`, `admin_detach_builtin_policy`
- **Admin Account, Permissions & MFA (6 tools, #141):**
  - `admin_is_admin`, `admin_evaluate_account_permissions`, `admin_change_own_password`, `admin_get_account_mfa`, `admin_get_user_mfa`, `admin_reset_user_mfa`
- **Admin Cluster Ops — Pool Decommission, Site Replication Topology & MRF Cluster Actions (14 tools, #142):**
  - Pool decommission & reload: `admin_pools_decommission_status`, `admin_pools_decommission_start`, `admin_pools_decommission_cancel`, `admin_pools_decommission_clear`, `admin_pools_reload`
  - Site replication topology: `admin_site_replication_add`, `admin_site_replication_edit`, `admin_site_replication_remove`, `admin_site_replication_remove_capabilities`, `admin_site_replication_state_edit`, `admin_site_replication_rotate_service_account`
  - Heal MRF cluster responsibilities: `admin_heal_mrf_cluster_responsibilities`, `admin_heal_mrf_cluster_responsibility_detail`, `admin_heal_mrf_cluster_responsibility_action`
- **Admin Plugin Delegations & Object ZIP Downloads (11 tools, #143):**
  - Plugin delegations: `admin_create_plugin_delegation`, `admin_get_plugin_delegation`, `admin_revoke_plugin_delegation`, `admin_submit_plugin_delegation_job`, `admin_query_plugin_delegation_runs`, `admin_plugin_delegation_runs_history`, `admin_plugin_delegation_runs_page`, `admin_cancel_plugin_delegation_run`, `admin_replay_plugin_delegation_run`
  - Object ZIP downloads: `admin_create_object_zip_download`, `admin_download_object_zip` (atomically staged local ZIP archive download that requires an unrestricted, read-write admin session)
- **Admin Iceberg / S3 Tables REST Catalog (27 tools, #144):**
  - Config & warehouses: `admin_iceberg_get_config`, `admin_iceberg_get_warehouse`, `admin_iceberg_create_warehouse`, `admin_iceberg_delete_warehouse`
  - Namespaces: `admin_iceberg_list_namespaces`, `admin_iceberg_create_namespace`, `admin_iceberg_get_namespace`, `admin_iceberg_update_namespace_properties`, `admin_iceberg_delete_namespace`
  - Tables & views: `admin_iceberg_list_tables`, `admin_iceberg_create_table`, `admin_iceberg_get_table`, `admin_iceberg_commit_table`, `admin_iceberg_delete_table`, `admin_iceberg_rename_table`, `admin_iceberg_register_table`, `admin_iceberg_list_views`, `admin_iceberg_create_view`, `admin_iceberg_get_view`, `admin_iceberg_delete_view`
  - Refs, metadata & maintenance: `admin_iceberg_list_table_refs`, `admin_iceberg_put_table_ref`, `admin_iceberg_delete_table_ref`, `admin_iceberg_get_table_metadata_location`, `admin_iceberg_get_table_maintenance_config`, `admin_iceberg_put_table_maintenance_config`, `admin_iceberg_get_table_diagnostics`

### Changed

- In the Rust library, exhaustive literals for `CopyObjectOptions`, `ListObjectsV1Options`, `ListObjectVersionsOptions`, and `ListMultipartUploadsOptions` must cover new checksum or encoding fields. Use `..Default::default()` when the new option fields can stay unset. Exhaustive literals for `CopyObjectResultData`, `UploadResult`, `CompletedMultipartResult`, and `HeadObjectResult` must also initialize the new checksum receipt fields.

### Fixed

- Update `serde_json` to `1.0.157` for RUSTSEC-2026-0649 and RUSTSEC-2026-0650. ([#147](https://github.com/rustfs/mcp/pull/147))
- `get_object_attributes` reports per-part checksums when provided and labels repeated object-level composite checksums on RustFS 1.0.7. It rejects inconsistent part markers, missing continuation data, and conflicting version IDs. ([#129](https://github.com/rustfs/mcp/pull/129), [#130](https://github.com/rustfs/mcp/pull/130))
- Reject object-attribute pages with conflicting ETags or part totals, check the ZIP response media type before replacing a local file, and preserve explicitly absent account permission facts. Tighten admin read-only and bucket-allowlist checks and keep credential fields out of RPC and signing diagnostics. ([#148](https://github.com/rustfs/mcp/pull/148))
- `copy_object` and `upload_part_copy` report the source version returned by the backend separately from the requested source version and, where applicable, the destination version. ([#150](https://github.com/rustfs/mcp/pull/150))
- When applying metadata overrides, `copy_object` pins the source version observed during the metadata lookup if it identifies an immutable version. This keeps inherited metadata and copied bytes on the same revision. ([#151](https://github.com/rustfs/mcp/pull/151))
- `copy_object` preserves the source object's HTTP `Expires` cache deadline when applying metadata overrides. ([#152](https://github.com/rustfs/mcp/pull/152))

### Documentation

- Document the v0.9.4 HTTPS endpoint migration (#123) and align RustFS compatibility guidance and fixtures (#124)
- Update `README.md`, `docs/tools.md`, and all eight localized READMEs (`docs/i18n/README.{ar,de,es,fr,ja,ko,pt,zh-CN}.md`) for the 342-tool, 33-domain `v0.9.5` release and `rustfs/mcp:0.9.5` Docker tag

## 0.9.4 - 2026-12-06

This release adds 109 tools for a total of 217 across 28 domains: the S3 surface finishes the data-path parity (V1 listings, torrents, part reads, checksum reports, presigned POST, web-identity STS), a `--denied-tools` guardrail joins the runtime options, and the RustFS admin surface grows from 28 to 133 tools — server configuration, completed IAM, KMS key management, remote tiers and replication/notification/audit targets, site replication, heal/rebalance/pools, per-bucket operations, and diagnostics, plugins and batch jobs. The 105 new RustFS admin tools are gated behind `--enable-admin`, classified for `--read-only`, and verified against the upstream handlers' routes, methods, and parameter parsing, with the runtime guardrails (`--read-only`, `--allowed-buckets`, `--denied-tools`) applying across the surface.

### Added

- `list_objects_v1`: the legacy ListObjects listing with marker pagination (`prefix`, `delimiter`, `max_keys`, `marker`). A truncated page names its next marker — the backend's `NextMarker` when it sends one (delimiter listings only), or the greatest returned key or prefix otherwise — and the V1 answer names every object's owner
- `get_object_torrent`: fetch the BitTorrent file of an object to a local path (`bucket_name`, `object_key`, `version_id`, `local_path`), staged and published like download mode. Requires a backend that serves torrents: RustFS returns `404 NoSuchKey` even when the object exists. A requested version travels as the `versionId` subresource, appended before signing because the SDK does not model the parameter on GetObjectTorrent. Not annotated read-only and refused under `--read-only`: the tool writes a local file and replaces an existing one
- `get_object` takes `part_number`: read one part (1-10000, validated locally like `head_object`) of a multipart object instead of the whole one, in both read and download modes; `part_number` and `range` are mutually exclusive and rejected together before anything is sent
- `head_object` takes `checksum_mode`: the read sends `x-amz-checksum-mode: ENABLED` and reports the checksums the version was stored with (CRC32, CRC32C, CRC64NVME, SHA1, SHA256, SHA512) and the checksum type, when the storage backend provides them
- `presigned_post`: generate a presigned S3 POST policy for browser form uploads. The answer carries the form action URL, the ordered field table (`key`, `Content-Type` when bound, `policy`, `x-amz-algorithm`, `x-amz-credential`, `x-amz-date`, `x-amz-security-token` when the server runs with `--session-token`, `x-amz-signature`), and a ready-to-paste `curl -F` example. The AWS SDK for Rust has no presigned-POST API, so the policy document (base64 JSON constraining bucket, exact key or key prefix, optional `Content-Type` and `content-length-range`) and its SigV4 signature are computed locally — no request leaves the process — signing with the public `aws_sigv4` key-derivation helpers already in the dependency tree. `key` and `key_prefix` are mutually exclusive, `content_length_min`/`content_length_max` are validated as a pair, and `expires_in_secs` clamps to 1-604800 seconds like `presigned_url`. Not annotated read-only: the policy grants upload access until it expires, so `--read-only` hides it
- `assume_role_with_web_identity`: temporary STS credentials minted from an OIDC web identity token, valid for 15 minutes to 12 hours and optionally narrowed by an inline session policy. The token is the authentication: RustFS verifies it against its configured OIDC provider and derives the identity from it, while the role ARN and session name are sent for the AWS STS shape. The token travels as the request body, so a plain-HTTP endpoint is refused unless it is a loopback address — the same HTTPS-or-loopback transport rule the SSE-C requests live by. The session policy is validated before it is sent with the same rules as `assume_role`, and like `assume_role` the tool is hidden under `--read-only` and refused on a server started with `--allowed-buckets`
- `--denied-tools` (`RUSTFS_MCP_DENIED_TOOLS`): a comma-separated list of tool names the server hides from `tools/list` and refuses on call, so a read-write server can turn individual tools off (e.g. every admin write: `admin_add_user,admin_delete_user,admin_set_user_policy,admin_add_policy,admin_delete_policy,admin_add_service_account,admin_delete_service_account,admin_set_bucket_quota,admin_delete_bucket_quota`). Entries are trimmed, empty ones are dropped, duplicates are removed, and the names keep their case (tool names are snake_case); a name that matches no registered tool is silently ignored. The list applies on top of the existing guardrails — `--read-only` and `--denied-tools` union (either one that hits hides and refuses a tool), the `--enable-admin` gate and the `--allowed-buckets` rules are unchanged — and a refused call fails with an error naming the tool and the option
- Eight RustFS configuration management admin tools behind `--enable-admin` (36 admin tools, 116 in total). They speak the server's config routes, which exchange plain-text config lines rather than JSON, and the admin API client gained the matching text helpers:
  - `admin_get_config_kv` reads one subsystem (optionally one named target like `notify_webhook:primary`) and answers the config lines the server would accept back; `admin_set_config_kv` sets key/value pairs of one subsystem (built into the quoted, escaped directive line the server parses) and `admin_delete_config_kv` deletes named entries or, without keys, a whole target back to its defaults. The server masks sensitive values as `*redacted*` itself
  - `admin_help_config_kv` shows the keys, types, and defaults a subsystem takes — or, with `env=true`, the `RUSTFS_...` environment variables they map to — and lists the subsystems when asked without one
  - `admin_list_config_history` lists the undo snapshots the server records before every config change, `admin_clear_config_history` deletes one or (`restore_id: "all"`) every snapshot, and `admin_restore_config_history` rolls the whole configuration back to one — both destructive operations are annotated and worded as such
  - `admin_set_config` replaces the whole configuration and resets every subsystem the text does not name to its defaults, so it points at `admin_set_config_kv` for single-entry changes
- Twelve Admin IAM tools behind `--enable-admin`, completing the IAM surface at 26 admin IAM tools (132 tools in total). New: `admin_set_user_status` and `admin_set_user_secret_key` (enable/disable a user, rotate its secret), `admin_set_group_status`, `admin_update_group_members`, and `admin_remove_group` (enable/disable a group, change its members, delete an empty one), `admin_update_service_account` (rotate a service account's secret, status, name, description, or session policy), `admin_get_service_account`, `admin_temporary_account_info`, `admin_get_access_key`, and `admin_list_access_keys_bulk` (reads across users, IAM/service-account/STS keys selectable by type), and `admin_export_iam` / `admin_import_iam` (the whole IAM state as a local `iam-assets.zip`, secrets included - the export streams into a private staged file on Unix and is hidden under `--read-only`, and the import reads at most 10 MiB plus one byte and reports added, skipped, removed, and failed entities with the raw JSON cut at 64 KiB). Both archive tools are hidden and refused while `--allowed-buckets` is set, as are the tools that issue or rotate credentials
- Admin KMS tools behind `--enable-admin` (15, for a total of 147 tools): `admin_kms_status`, `admin_kms_describe_key`, `admin_kms_key_status`, `admin_list_kms_keys`, `admin_get_kms_key` read the service status and the keys; `admin_kms_create_key`, `admin_kms_generate_data_key`, `admin_kms_delete_key`, `admin_kms_cancel_key_deletion`, `admin_kms_enable_key`, `admin_kms_disable_key`, `admin_kms_rotate_key`, `admin_kms_tag_key`, `admin_kms_untag_key`, and `admin_kms_update_key_description` manage them. Five read and ten change something; under `--read-only` only the reads are served. `admin_kms_generate_data_key` answers with the plaintext data key and says so in the tool description and the answer (it is relayed in memory only, never written to disk); `admin_kms_delete_key` schedules a deletion by default and refuses an immediate deletion without `confirm_key_id` echoing the key ID; `admin_get_kms_key` and `admin_kms_delete_key` report the configuration that still points at the key; enum-like values (`key_spec`, `key_usage`, the list filters) are checked against the backend's spellings before a request is signed. Service-level KMS operations (backup, restore, rekey, configure, start/stop, reload, clear-cache, config, service-status) are deliberately not exposed — they are cluster maintenance, not key management
- Admin API tools for remote tiers and replication, notification, and audit targets behind `--enable-admin` (13 tools, 160 total; hidden and refused by default as before):
  - Remote tiers (ILM transition destinations): `admin_add_tier` (minio, s3, r2, wasabi, rustfs, aliyun, tencent, huaweicloud, azure, gcs — the remote credentials travel once and are never echoed back), `admin_remove_tier`, and the `admin_tier_stats` read (stored inventory, 24-hour transitions, scanner and node coverage)
  - Site replication remote targets and metrics: `admin_set_remote_target` (create or partial-update with the MinIO wire body, answering the target ARN), `admin_remove_remote_target`, and the `admin_replication_metrics`, `admin_replication_diff`, and `admin_replication_mrf` reads (per-target counters, pending/failed versions, durable recovery backlog). The diff and MRF tools read the server's aggregate JSON envelope so each answer stays one document; the diff is a read despite its POST route
  - Notification target instances: `admin_set_notification_target` (key/value configuration, validated and enabled server-side), and `admin_remove_notification_target` (calls the server's DELETE route with the reset suffix)
  - Audit target instances: `admin_list_audit_targets`, `admin_set_audit_target`, and `admin_remove_audit_target` (the server's removal route carries the reset suffix)
  - Five of them read and eight change something; the new reads are served under `--read-only` with the other admin reads, and the bucket allowlist still applies to every local bucket the new tools name (a tier's remote bucket is outside the cluster and stays ungoverned)
- Six site replication admin tools behind `--enable-admin` for a new total of 166 tools. Four read the replication state of this site against its peers — `admin_site_replication_info` (configuration, peers, pending operations), `admin_site_replication_status` (per-peer reachability, summaries, and errors), `admin_site_replication_metainfo` (replicated buckets, policies, users, groups, ILM expiry rules), and `admin_site_replication_repair_status` (progress of one repair operation) — and two recover it: `admin_site_replication_resync` starts, cancels, or reports a full resync of every bucket into a peer site, and `admin_site_replication_repair` plans a metadata repair as a `dry-run` and applies it on `execute` with the dry-run token and a caller-generated operation UUID. Configuration and topology changes (site add/remove/edit/join, peer operations, service-account rotation) stay out of the surface. Resync status supports pagination. Whole-site resync and repair are hidden and refused when `--allowed-buckets` is configured. Under `--read-only` only the four reads are served
- Fifteen RustFS admin operations tools behind `--enable-admin`, covering the heal, rebalance, and pool surfaces (each verified against the upstream handlers' routes, methods, and parameter parsing):
  - Heal: `admin_heal` (starts an erasure heal scan, a dry run by default, scoped to a bucket/prefix or — explicitly — the whole cluster), and the reads `admin_background_heal_status`, `admin_heal_mrf` (cluster MRF summary), `admin_heal_mrf_responsibilities` (legacy responsibility listing), `admin_heal_replacement_recovery_status`
  - Rebalance: `admin_rebalance_start`, `admin_rebalance_stop` (writes) and `admin_rebalance_status`
  - Pools: the reads `admin_pools_list`, `admin_pools_status` (an omitted selector serves the pools listing — the status route resolves exactly one pool), `admin_pools_maintenance_status`, and the writes `admin_pools_config_check`, `admin_pools_preflight` (both record their report in the maintenance bookkeeping, so `--read-only` refuses them), `admin_pools_maintenance_enter`, `admin_pools_maintenance_exit`
  - Eight of the fifteen read and seven change cluster state; under `--read-only` only the reads are served. A bucket-less heal is refused on an `--allowed-buckets` server (it would repair outside the list), a prefix without a bucket is refused (it would widen the heal), and the heal answer is an admission receipt for the background task rather than a report. Deliberately not exposed: the decommission start/cancel/clear flow, the service stop/restart/freeze actions, per-task heal status queries and cancels, and the MRF responsibility refresh/recheck/risk-accept actions
- Sixteen bucket-operations admin tools behind `--enable-admin`: bucket metadata export to and import from a local ZIP archive (`admin_export_bucket_metadata` with an optional bucket filter and diagnostic mode, `admin_import_bucket_metadata`), generation-fenced orphaned-bucket recovery (`admin_recover_orphaned_bucket`), the per-bucket durability tier read (`admin_bucket_durability`), the bucket ETag algorithm (`admin_get_bucket_etag`, `admin_set_bucket_etag` md5/xxh3, `admin_delete_bucket_etag`), on-demand migration (`admin_on_demand_migrate` configures and probes the external source with an optional dry run, `admin_on_demand_migration_status`, `admin_on_demand_backfill` starts or cancels the bulk pull), integrity inspection and jobs (`admin_integrity_readiness`, `admin_integrity_inventory`, `admin_integrity_job_create`, `admin_integrity_job_status`, `admin_integrity_job_control` pause/resume/cancel), and the hourly lifecycle rules read (`admin_get_hourly_lifecycle`). Seven of them read and nine change something; under `--read-only` only the reads are served. Bucket names and UUID parameters (incarnation and job ids) are validated before a request is signed, and archive exports stream to a staged local file and imports enforce the 100 MiB compressed limit. Under `--allowed-buckets`, export requires an allowed bucket and import is refused
- Twenty admin API tools for diagnostics, plugins, and batch jobs (thirteen of the new ones read, seven change something, and under `--read-only` only the reads are served):
  - Cluster and host: `admin_get_cluster_snapshot` (runtime readiness, topology, membership, peer health, RPC planes, workload admission, usage freshness, pool meta write gate) and `admin_get_health_info` (CPU, memory, process, OS, and per-drive throughput and latency)
  - Batch jobs, MinIO-compatible with honest compatibility answers — RustFS ships no batch-job execution backend, so `admin_start_batch_job` reports the deliberate not-implemented refusal, `admin_list_batch_jobs` is always empty, `admin_get_batch_job_status` / `admin_get_batch_job_definition` / `admin_cancel_batch_job` answer no-such-job for any well-formed id
  - Modules and extensions: `admin_get_module_switches` / `admin_set_module_switches` (enable or disable the notify and audit modules cluster-wide), `admin_get_extensions_catalog`, and `admin_get_plugins_catalog`
  - Plugin instances: `admin_list_plugin_instances` (with the domain, service, status, source, diagnostic, and paging filters), `admin_add_plugin_instance` (writes the instance's key-values; the `***redacted***` placeholder preserves stored secrets), and `admin_remove_plugin_instance`
  - Data and TLS diagnostics: `admin_get_gateway_key_inventory` (stored keys the S3 gateway would refuse, per bucket and rule), `admin_get_object_data_cache` / `admin_flush_object_data_cache` (stats; flush everything, a bucket, or one object), `admin_get_tls_debug`, and `admin_list_tls_certificates`
  - `admin_inspect_archive`: fetches the encrypted drive-metadata inspect archive for one object (RSA-OAEP + AES-256-GCM framed, sanitized summaries only) and saves it to a local `file_path`; it writes the local file, so a `--read-only` server hides and refuses it

### Security

- Require HTTPS for admin API connections and presigned POST destinations unless the endpoint uses a literal loopback IP (`127.0.0.1` or `[::1]`). The names `localhost` and `host.docker.internal` do not qualify for the plain-HTTP exception. Validate presigned POST destinations and send curl form values as literal strings.
- Enforce bucket allowlists on unscoped site metadata reads and cluster-wide configuration, pool maintenance, and rebalance writes.
- Open Unix archive inputs and download destinations without waiting on special files. Buffer staged archive writes.

### Changed

- Serialize presigned POST policy conditions directly to reduce allocations while preserving the signed bytes.

### Dependencies

- Widen the direct `http` requirement to `1.6`, the version the AWS SDK stack already resolves to; `cargo update` and `cargo upgrade` report every other dependency current, and the lockfile is unchanged

## 0.9.3 - 2026-12-05

This release adds 29 tools for a total of 108 across 21 domains. The RustFS admin API adds 28 tools behind `--enable-admin`, and `assume_role` creates temporary STS credentials. The release expands SSE-C support, multipart checksums, Object Lock at write time, conditional reads, and listing options. It also applies the bucket allowlist to tools that issue credentials or set user secrets.

### Added

- Admin API tools behind `--enable-admin` (#91, #92, #93; hidden and refused by default). They are served over the listener `--endpoint-url` names, `http://` or `https://`, SigV4-signed with the S3 credentials — a session token included — and need admin-grade credentials:
  - Server and deployment: `admin_server_info`, `admin_storage_info`, `admin_cluster_usage`, `admin_runtime_capabilities`, `admin_account_info`
  - IAM: `admin_list_users`, `admin_get_user`, `admin_add_user`, `admin_delete_user`, `admin_set_user_policy`, `admin_list_groups`, `admin_get_group`, `admin_list_policies`, `admin_get_policy`, `admin_add_policy`, `admin_delete_policy`, `admin_add_service_account`, `admin_list_service_accounts`, `admin_delete_service_account`
  - Buckets, quota, tiers, and targets: `admin_bucket_usage`, `admin_get_bucket_quota`, `admin_set_bucket_quota`, `admin_delete_bucket_quota`, `admin_bucket_quota_stats`, `admin_list_tiers`, `admin_list_remote_targets`, `admin_list_notification_targets`, `admin_list_notification_arns`
  - Nineteen of them read and nine change something; under `--read-only` only the reads are served. Every answer renders curated fields plus the raw JSON, cut at 64 KiB with a notice; bucket names follow S3's rules and are validated before a request leaves; quota figures the backend has not measured yet are reported as such rather than as zero
- `assume_role` (#89): temporary STS credentials valid for 15 minutes to 12 hours, optionally narrowed by an inline session policy that RustFS enforces on every later call. The policy is validated before it is sent: RustFS takes `Version` `2012-10-17` only, a `Statement` array, and no other top-level key than `Id`, and it accepts a policy without any statement by minting credentials that can do nothing — refused locally (#98)
- Write options on `upload_file` / `upload_content` (#87): `checksum_algorithm` (the tool computes the value), SSE-C (`sse_customer_algorithm` + `sse_customer_key`, the key's MD5 computed locally), Object Lock at write time (`object_lock_mode`, `object_lock_retain_until_date`, `object_lock_legal_hold_status`), `website_redirect_location`, and `expires`
- Read options on `get_object`, in both modes (#87): the six `response_*` header overrides, `checksum_mode`, and SSE-C reads of objects written with a customer key
- `copy_object` (#86): `server_side_encryption`, `kms_key_id`, `tagging`, `tagging_directive`, and the source date conditionals `copy_source_if_modified_since` / `copy_source_if_unmodified_since`; `head_object` (#86): `part_number` (reporting `parts_count`) and the four conditional reads, with `304` and `412` named
- `list_objects` (#87): `encoding_type` and `fetch_owner`. When the response declares URL encoding, keys and prefixes are decoded for use with other tools (#97)
- `initiate_multipart_upload` (#95) carries the object record: `checksum_algorithm`, the Object Lock trio, `website_redirect_location`, and `expires`; `upload_part` takes `checksum_algorithm`, so a multipart upload declared with a checksum algorithm completes (RustFS refuses a part of such an upload that carries no matching checksum)
- SSE-C on `head_object`, `copy_object` — a source pair that decrypts what is read and a destination pair that encrypts what is stored — and `upload_part_copy` (#99)
- SSE-C on `get_object_attributes` and `select_object_content`. Both validate the algorithm and customer key and compute the key MD5 locally. Attribute requests send the pair on every page (#102, #103)
- SSE-C multipart uploads end to end (#105): `initiate_multipart_upload`, `upload_part`, `upload_part_copy`, `list_parts`, and `complete_multipart_upload` take the destination customer key (the MD5 computed locally), so a large object can be assembled under one customer key. SSE-C multipart requests require an HTTPS endpoint or a loopback address for local HTTP, upload keys are redacted from `Debug` output, and `list_parts` validates the pagination entries and markers a backend returns
- The `--log-level` default now names this crate's target (`rustfs_mcp=info`): a server started without the option logs its own `info` lines again (the old default named a former crate name and matched nothing) (#98)

### Changed

- The admin tools use the SDK HTTP client with HTTPS and HTTP/2 (#94), share a 60-second transport deadline, bound their response previews, and sign with one request builder (#96). Set `SSL_CERT_FILE` to the PEM bundle for a private CA
- `--allowed-buckets` hides and blocks `assume_role`, `admin_add_service_account`, and `admin_add_user`. Credentials issued by these tools, or set through an IAM user secret change, can be used outside the MCP server. Non-string bucket arguments are rejected, and `null` is treated as omitted (#98)
- Multipart checksums are carried through upload, copy, listing, and completion (#100). The tools explain how to include each part's checksum for composite-checksum uploads (#104). Ranged part copies report the inclusive byte count and warn below 5 MiB (#97, #104)
- Downloads are staged and replace the destination only after the stream completes, including checksum validation when enabled (#100)
- `select_object_content` sends the CSV header setting explicitly (#84), refuses options of another format and a compressed Parquet object locally, and reports an answer that ends without its `End` event as an error instead of an empty or "truncated" result (#97)
- `get_bucket_policy_status` decides "no policy" from the policy read (#84) and fails instead of reporting a private bucket when the answer carries no `IsPublic` (#97)
- Invalid option values that used to reach the backend, or vanish, now fail locally with a message naming the field: the `server_side_encryption` value, the shape of `tagging`, conditional dates in either spelling (ISO 8601 or the HTTP date a listing reports), `range`, `part_number`, `encoding_type`, SSE-C pairs, and the copy's encryption pairs (#90, #95, #97, #99)
- Read mode bounds `max_content_size` to 1 byte … 100 MB (#95)

### Fixed

- `initiate_multipart_upload` validated a copy of its options and then dropped the Object Lock / checksum / website-redirect / `expires` options (#95)
- `get_bucket_policy_status` reported `Policy set: true` for every `200`, claiming a policy on RustFS and MinIO where none was set (#84)
- `delete_bucket_notification` / `delete_bucket_logging` wrote an empty configuration unconditionally; they now read first, report "nothing to remove" when nothing is set, and refuse to clear an EventBridge configuration (#84)
- `get_object` accepted an SSE-C pair that was half specified (#90)
- `list_buckets` applies the requested name prefix even if the backend ignores it, and preserves pagination tokens for pages that have no matching buckets (#102)
- `assume_role`'s policy check was dead code, its credentials printed their secret and token to `Debug`, and an STS answer without an expiration was reported as `1970-01-01` (#98)
- A unit test called the real AWS STS through the default endpoint (#98)
- The weekday of the date examples was wrong (#95)

### Documentation

- `README.md` and the eight localized READMEs (`docs/i18n/README.{zh-CN,fr,de,ja,ko,pt,es,ar}.md`): the 108-tool / 21-domain reference, `--enable-admin`, HTTPS admin endpoints, the new CLI options and tool parameters, the architecture tree, and the `0.9.3` Docker tag
- `docs/tools.md` describes every new tool and parameter, and its backend notes were re-verified against current RustFS main (#88): ACLs, static website hosting, `put_bucket_encryption`, `storage_class` on writes, versioning suspension, notification without a target, and `restore_object`
- Requester Pays guidance now points to bucket policy for restricting access on RustFS (#102)

### Dependencies

- `sha2` (dev) to `0.11.3` (#96) and `tempfile` to stage downloads until their checksum validates (#100); transitive refresh: `cc` to `1.13.0`, `find-msvc-tools` to `0.1.17`, and `rustls` to `0.23.48` (#85)

## 0.9.2 - 2026-12-03

Eleven new S3 tools expand the surface to 79 tools across 17 domains (Public Access Block, bucket policy status, Transfer Acceleration, Glacier/archive restore, S3 Select, and Bucket Ownership Controls), existing object and presigned URL tools gain conditional-write/KMS/tag/governance-bypass/versioning parity, runtime safety guardrails (`--read-only`, `--allowed-buckets`, and STS `--session-token`) arrive for production deployments, and Linux `io-uring` is now opt-in so `cargo install rustfs-mcp` works out of the box on every platform.

### Added

- Bucket Public Access Block tools: `get_public_access_block`, `put_public_access_block`, and `delete_public_access_block` to inspect, configure, and remove the four S3 public access block flags (`block_public_acls`, `ignore_public_acls`, `block_public_policy`, `restrict_public_buckets`), reporting unset buckets cleanly on AWS S3 and RustFS and noting MinIO's `NotImplemented` response
- Bucket policy status tool: `get_bucket_policy_status` to check whether a bucket's policy grants public access (`is_public`), reporting buckets without a policy as private across AWS S3, RustFS, and MinIO
- Transfer Acceleration tools: `get_bucket_accelerate_configuration` and `put_bucket_accelerate_configuration` (`Enabled` / `Suspended`), with backend behavior notes across AWS S3, RustFS, and MinIO
- Archive restore tool & `head_object` restore reporting: `restore_object` submits Glacier/archive restore requests with `days >= 1` and optional retrieval tier (`Standard`, `Bulk`, `Expedited` inside `GlacierJobParameters`) and optional `version_id`, handling `202 Accepted`, `200 OK`, and `409 RestoreAlreadyInProgress`; `head_object` now parses and reports `x-amz-restore` (`ongoing-request` and `expiry-date`)
- S3 Select tool: `select_object_content` runs SQL queries (`SELECT ... FROM S3Object`) over CSV, JSON, and Parquet objects (including `GZIP`/`BZIP2` compression, optional byte `scan_range_start`/`scan_range_end`, `version_id`, and UTF-8-safe truncation at `max_output_bytes`), supported on RustFS and MinIO
- Bucket Ownership Controls tools: `get_bucket_ownership_controls`, `put_bucket_ownership_controls` (`BucketOwnerEnforced`, `BucketOwnerPreferred`, `ObjectWriter`), and `delete_bucket_ownership_controls`, handling `OwnershipControlsNotFoundError` cleanly on AWS S3
- Parameter parity across existing tools:
  - `upload_file`, `upload_content`, and `initiate_multipart_upload`: `kms_key_id`, `tagging`, and (`upload_file`/`upload_content`) conditional writes via `if_match` and `if_none_match` (`*` to prevent overwriting existing keys), with local validation requiring `server_side_encryption` of `aws:kms` or `aws:kms:dsse` when `kms_key_id` is set
  - `copy_object`: `server_side_encryption`, `kms_key_id`, `tagging`, `tagging_directive` (`COPY` / `REPLACE`), and source conditional headers (`copy_source_if_match`, `copy_source_if_none_match`, `copy_source_if_modified_since`, `copy_source_if_unmodified_since`)
  - `delete_object`, `delete_objects`, and `delete_object_versions`: `bypass_governance_retention` (only transmitted when `true`)
  - `get_object`: `if_match`, `if_none_match`, `if_modified_since`, `if_unmodified_since`, and `version_id` in both `read` and `download` modes
  - `head_object`: `part_number` (reports `parts_count`) and conditional read headers (`if_match`, `if_none_match`, `if_modified_since`, `if_unmodified_since`)
  - `list_buckets`: `prefix`, `max_buckets` (validated `1..=10000`), `continuation_token`, and `bucket_region`
  - `presigned_url`: `version_id`, `response_content_type`, and `response_content_disposition` for GET URLs; signed `content_type` (with matching `-H 'Content-Type: ...'` in the `curl` example) for PUT URLs, rejecting method-mismatched options locally
- Temporary STS credentials and runtime safety guardrails:
  - `--session-token` / `AWS_SESSION_TOKEN`: supports temporary STS / IAM role credentials (`X-Amz-Security-Token`), treating blank values as unset and never logging the token
  - `--read-only` / `RUSTFS_MCP_READ_ONLY`: hides mutating tools from `tools/list` and `get_tool` and rejects mutating calls (including `get_object` in `download` mode) while permitting `list_*`, `get_*`, `head_*`, `select_object_content`, and `get_object` in `read` mode
  - `--allowed-buckets` / `RUSTFS_MCP_ALLOWED_BUCKETS`: comma-separated bucket allowlist enforced across top-level bucket parameters, nested `put_bucket_replication` destinations, and `list_buckets` output
- Prebuilt multi-platform GitHub Release binaries (`linux-musl` x86_64/arm64, macOS arm64/x86_64, Windows x86_64) with `SHA256SUMS`, `cargo-binstall` metadata, and native multi-arch Docker builds (`linux/amd64`, `linux/arm64`)

### Changed

- `io-uring` Cargo feature is now opt-in (`default = []`) rather than enabled by default, so plain `cargo install rustfs-mcp` and `cargo build --release` work without `RUSTFLAGS="--cfg tokio_unstable"` on Linux, macOS, and Windows; Linux users can still opt in with `--features io-uring`

### Fixed

- Forward `if_match` and `if_none_match` headers in `download_object` (`get_object` download mode)
- Forward all six upload options (`server_side_encryption`, `kms_key_id`, `tagging`, `content_disposition`, `content_encoding`, `content_language`) in `initiate_multipart_upload`
- Only send `x-amz-bypass-governance-retention` when `bypass_governance_retention` is `true` on `delete_objects` and `delete_object_versions`
- Send `restore_object` retrieval tier in `GlacierJobParameters` (AWS S3 wire requirement), accept any `days >= 1`, fix `RestoreAlreadyInProgress` error handling, and set `restore_object` annotations to non-destructive/idempotent
- Guard UTF-8 character boundaries when truncating `select_object_content` output, accept case-insensitive `file_header_info`, reject half-specified scan ranges, and use `QuoteFields::Asneeded`
- Match AWS S3's `OwnershipControlsNotFoundError` in `get_bucket_ownership_controls`
- Remove accidental `*.md` rule from `.gitignore` and fix unused test imports in `s3_client` tests

### Documentation

- Overhaul `README.md` with Docker / `cargo-binstall` / `crates.io` quick start, MCP client setup guides, runtime guardrail options, and the 79-tool / 17-domain reference table
- Update `docs/tools.md` for all 79 tools and new parameters, with verified AWS S3 / RustFS / MinIO compatibility notes
- Add and synchronize localized README guides across 8 additional languages (`docs/i18n/README.{zh-CN,fr,de,ja,ko,pt,es,ar}.md`)

### Dependencies

- Upgrade `aws-sdk-s3` to `1.163.0`, `rmcp` to `3.12.1`, `rustls` to `0.23.47`, `cc` to `1.12.0`, and `pin-project-lite` to `0.2.19` (replacing yanked `0.2.18`), and refresh GitHub Actions workflows

## 0.9.1 - 2026-11-28

Bucket replication and request payment tools join the S3 surface, Object Lock reads report the same "not configured" semantics on all three backends — AWS S3, MinIO, and RustFS — matching the S3-standard error codes RustFS now answers with (rustfs/rustfs#9654), and every tool response surfaces the full SDK error chain.

### Added

- Bucket replication tools: `get_bucket_replication` (readable summary plus JSON that round-trips back into `put_bucket_replication`), `put_bucket_replication` (a role plus typed rules for prefix/tag selection, delete-marker and existing-object replication, and destination buckets with an optional storage class, validated locally first: rule IDs, non-empty tag sets, a destination that differs from the source bucket, priorities that stay unique once a rule without one counts as 0, and no delete marker replication on a rule that selects by a single tag — the last two as MinIO and RustFS check them), and `delete_bucket_replication`. A bucket without replication is reported as such instead of as a failure (AWS S3, MinIO, and RustFS answer `ReplicationConfigurationNotFoundError`). The getter lists the settings it does not model (destination account, access control translation, replication metrics, replication time control, encryption configuration, source selection criteria) per rule, and the setter refuses to replace a configuration that carries them, since its request would drop them. `delete_bucket_replication` reads the configuration back and reports rules the storage backend kept — on RustFS the rules of a site replication survive the request — instead of claiming that the bucket stopped replicating
- Request payment tools: `get_bucket_request_payment` (who pays for the requests to a bucket, reported as the S3 default `BucketOwner` when the backend leaves the payer element out; a payer the tool does not know is reported as an error instead of being guessed at) and `put_bucket_request_payment` (`BucketOwner` or `Requester`). The notes name the backend that enforces the setting: on AWS S3, requester pays means callers must authenticate and cover the request and data-transfer costs and anonymous access is disabled, while RustFS (1.0.7) only stores the setting without charging callers or restricting access; MinIO does not implement it and answers `NotImplemented`
### Changed

- Every tool response now renders the **Error:** field with anyhow's alternate Display (`{:#}`), so the full cause chain reaches the MCP client on every tool — the bucket CORS and multipart tools already did this. A missing bucket, object, or version now reports e.g. `NoSuchKey` together with the service message instead of a bare "Failed to ..." line; the `{:?}` lines in the tracing logs are unchanged

### Fixed

- `get_object_retention` and `get_object_legal_hold` report "nothing applies" instead of a failure for a bucket with Object Lock disabled, which AWS S3, MinIO, and RustFS all answer with `InvalidRequest` — each with its own wording, and RustFS with two, one per bucket state (rustfs/rustfs#9654). The tools read the bucket's Object Lock configuration to confirm that instead of matching the message, and the note of the read says whether the version or the bucket is the reason. A missing object, version, or bucket stays an error, also on MinIO, which answers a missing bucket with the same `InvalidRequest`
- `get_bucket_lock_configuration` accepts `NoSuchObjectLockConfiguration` as another spelling of "no Object Lock configuration", next to the `ObjectLockConfigurationNotFoundError` that AWS S3, MinIO, and RustFS answer

### Documentation

- Rewrite the README Architecture section for the per-method module layout introduced in 0.7.0 (`src/server/` and `src/s3_client/`), which the section still predates

## 0.9.0 - 2026-11-26

Six tool modules extend the S3 surface further — Object Lock, bucket notifications, ACLs, object attributes, static websites, and server access logging — and every setter verifies what the storage backend actually applied before reporting success.

### Added

- ACL tools: `get_bucket_acl` / `put_bucket_acl` and `get_object_acl` / `put_object_acl` read the access control policy of a bucket or object version and apply canned ACLs (`private`, `public-read`, `public-read-write`, `authenticated-read`, and for objects `bucket-owner-read` and `bucket-owner-full-control`), where the read-back must match the ACL's full expected policy — the owner's FULL_CONTROL, exactly the ACL's group grants, nothing extra — and the bucket-owner ACLs are additionally verified against the bucket owner's canonical ID, staying unconfirmed when the backend does not report it
- `put_bucket_acl` and `put_object_acl` read the ACL back after setting it and report an unconfirmed result when the storage backend does not show the requested access, instead of claiming success on servers that accept ACL requests without applying them (RustFS 1.0.6 does)
- Bucket notification tools: `get_bucket_notification` (readable summary plus JSON that round-trips back into `put_bucket_notification`), `put_bucket_notification` (rules that name a Lambda function, queue, or topic by ARN, the S3 events, and an optional key prefix/suffix filter, validated locally first: event names must have S3's shape and key filters are given literally and encoded for the wire, where a literal `+` travels as `%2B`), and `delete_bucket_notification`
- `get_bucket_notification` refuses buckets that also have an EventBridge notification configuration instead of showing rules whose round-trip would disable EventBridge
- `delete_bucket_notification` clears the configuration with an empty `put_bucket_notification_configuration` request rather than S3's own DELETE operation, which some S3-compatible servers do not support (RustFS 1.0.6 answers it by deleting the bucket)
- `get_object_attributes` tool: read the ETag, the checksums recorded for the object, the part details reported for it, storage class, and size of an object version without downloading its content; the parts list follows S3's pagination markers (pinned to the version the first page read, so concurrent overwrites cannot mix versions into one answer) and objects with more than 1,000 parts report every part
- Static website tools: `get_bucket_website` (readable summary plus JSON that round-trips back into `put_bucket_website`), `put_bucket_website` (index document, error document, a redirect of all requests, and routing rules, validated locally first — an empty `key_prefix_equals` is accepted as the match-all prefix S3 defines), and `delete_bucket_website`
- Server access logging tools: `get_bucket_logging`, `put_bucket_logging` (log target bucket and optional key prefix, validated locally first), and `delete_bucket_logging`
- `get_bucket_logging` reports settings it does not model (log-object access grants, a partitioned log-object key format) as a warning instead of failing the whole read, and accepts the default `SimplePrefix` naming; `put_bucket_logging` refuses buckets whose current configuration carries such settings, since its request would drop them
- `delete_bucket_logging` clears the configuration with an empty `put_bucket_logging` request rather than S3's own DELETE operation, which some S3-compatible servers do not support (RustFS 1.0.6 answers it by deleting the bucket)
- Object Lock tools: `create_bucket` new `object_lock_enabled` option creates the bucket with Object Lock (and versioning) on; `get_bucket_lock_configuration` / `put_bucket_lock_configuration` read, set, and remove the default retention period (`GOVERNANCE` / `COMPLIANCE`, in days or years), with `put_bucket_lock_configuration` verifying that Object Lock is enabled before the update (on AWS the request would irreversibly enable Object Lock and permanently enable versioning for a bucket without it); `get_object_retention` / `put_object_retention` read and set the retention period of one object version, optionally shortening a GOVERNANCE retention with a bypass; `get_object_legal_hold` / `put_object_legal_hold` read and set the legal hold of one object version
- `head_object` reports the retention mode, retain-until date, and legal hold status of a version when the storage backend sends them
- Unset states are reported as such instead of as failures: a bucket without Object Lock, and versions without a retention period or legal hold, whether the storage backend answers with S3's `NoSuchObjectLockConfiguration` error or with an empty setting

### Documentation

- Add a License section to the README: the Apache License 2.0 with a link to the LICENSE file, the copyright notice, and the trademark note

## 0.8.0 - 2026-11-25

Eight tool modules round out the S3 surface, and every tool now carries MCP annotations clients can use to decide which calls need confirmation.

### Added

- `upload_content` tool: store text held in memory - notes, JSON, code - as an object without creating a local file; content type is detected from the object key extension (falling back to text/plain), all `upload_file` options are supported, and inline payloads are capped at 5 MB
- Versioning tools: `get_bucket_versioning` and `put_bucket_versioning` inspect and change a bucket's versioning state (enabled / suspended); `list_object_versions` lists every version and delete marker newest first per key, with prefix/delimiter filtering and key/version marker pagination; `delete_object_versions` permanently deletes up to 1,000 specific versions per batch with per-version error reporting
- `copy_object` tool new `source_version_id` parameter: copy a specific version, e.g. to roll back an object by copying an older version over the current key; metadata overrides read the source version's headers, and the copy-source header URL-encodes the version ID
- Tagging tools: `get_object_tagging` / `put_object_tagging` / `delete_object_tagging` and `get_bucket_tagging` / `put_bucket_tagging` / `delete_bucket_tagging` manage tag sets per object version and per bucket; tag sets are validated locally (count, key/value lengths in characters) and output is sorted by key
- Bucket inspection and policy tools: `head_bucket` (existence and accessibility, distinguishing a missing bucket from a denied one), `get_bucket_location`, and `get_bucket_policy` / `put_bucket_policy` / `delete_bucket_policy` with the policy passed as a JSON object and pretty-printed when read back
- Lifecycle tools: `get_bucket_lifecycle` (readable summary plus JSON that round-trips back into `put_bucket_lifecycle`), `put_bucket_lifecycle` (typed rules for expiration, storage-class transitions, noncurrent version actions, incomplete multipart cleanup, and prefix/tag/size filters, validated locally with clear per-rule messages), and `delete_bucket_lifecycle`
- Bucket CORS tools: `get_bucket_cors` / `put_bucket_cors` / `delete_bucket_cors` with typed rules validated locally (allowed methods, origins, max age range)
- Bucket encryption tools: `get_bucket_encryption` / `put_bucket_encryption` / `delete_bucket_encryption` for the default server-side encryption (`AES256`, `aws:kms`, `aws:kms:dsse` with optional KMS key and Bucket Key), validated locally
- Multipart management tools: `list_multipart_uploads` (in-progress uploads with prefix/delimiter filtering and marker pagination) and `upload_part_copy` (build a part by copying an object or byte range server-side, optionally from a specific version, with local range validation and percent-encoded copy-source headers)
- MCP tool annotations on every tool: `readOnlyHint` for listing/inspecting tools, `destructiveHint` for overwriting and deleting tools, `idempotentHint` where repeating a call converges; `presigned_url` and `get_object` are deliberately not read-only (credential-bearing URL minting / local file writes)

### Changed

- `serde_json` moved from dev-dependencies to dependencies (policy documents and lifecycle rules render as JSON)

### Fixed

- Reading the tags or policy of a never-configured bucket or object is reported as an empty/unset state instead of an error, with bucket existence confirmed first where S3 implementations reuse the same error code for missing buckets

## 0.7.0 - 2026-11-25

Internal restructuring with an unchanged public API.

### Changed

- Split `s3_client.rs` and `server.rs` into per-method module files (`src/s3_client/`, `src/server/`); external paths `rustfs_mcp::s3_client::*` and `rustfs_mcp::server::*` are unchanged

### Dependencies

- Refresh transitive dependencies (aws-smithy-runtime-api, aws-smithy-types, clap 4.6.10, crc32fast, h2, hyper 1.13.0); no incompatible upgrades were available
- Update the Docker builder image to rust:1.100.0-bookworm

## 0.6.0 - 2026-11-25

Multipart upload workflow for large files.

### Added

- `initiate_multipart_upload` tool: start a multipart upload and get an upload ID, with optional content type, storage class, cache control, and user metadata
- `upload_part` tool: upload a local file as a single part (part numbers 1-10000) and record its ETag
- `complete_multipart_upload` tool: assemble the uploaded parts (part number + ETag pairs, sorted automatically)
- `abort_multipart_upload` tool: cancel a multipart upload and discard its parts
- `list_parts` tool: inspect uploaded parts and their ETags
- `upload_file` tool new options: `metadata` (user metadata), `server_side_encryption`, `content_disposition`, `content_encoding`, `content_language`

### Fixed

- `upload_part` and `upload_file` stream files from disk instead of buffering them fully in memory, so multi-GiB parts no longer exhaust server memory
- `list_parts` follows S3 pagination markers, so uploads with more than 1,000 parts report the complete inventory instead of only the first page
- `initiate_multipart_upload` applies all requested upload options, including server-side encryption and content headers

## 0.5.0 - 2026-11-24

Presigned URLs for credential-free temporary access.

### Added

- `presigned_url` tool: generate time-limited SigV4 presigned URLs for objects, with a `method` parameter granting `get` (download) or `put` (upload) access and `expires_in_secs` validity (clamped to 1-604800 seconds, i.e. the 7-day SigV4 maximum; default 3600)
- Output includes a ready-to-run `curl` example and a sharing caution; presigned URLs are never logged

## 0.4.0 - 2026-11-24

Range and conditional reads for `get_object`.

### Added

- `get_object` tool `range` parameter for partial reads (e.g. `bytes=0-1023`), supported in both read and download modes; partial reads are labeled in the output
- `get_object` tool conditional read parameters `if_modified_since` and `if_unmodified_since` (ISO 8601 timestamps)
- Error guidance for out-of-bounds ranges and failed conditional reads

### Fixed

- `if_unmodified_since` is now sent to S3: the option existed in the data layer but was never applied to read or download requests, so the precondition was silently ignored

## 0.3.0 - 2026-11-24

Pagination and directory browsing for object listings.

### Added

- `list_objects` tool pagination parameters: `max_keys` (1-1000 per page), `continuation_token` (resume from a truncated response), and `start_after` (begin listing after a key)
- `list_objects` tool `delimiter` parameter for directory-style browsing; matching common prefixes are reported as Directories
- Truncated responses now include the continuation token with usage guidance for fetching the next page

## 0.2.0 - 2026-11-23

Feature release expanding the MCP tool surface with full object CRUD support.

### Added

- `delete_object` tool: permanently delete a single object, optionally by version ID
- `delete_objects` tool: batch-delete up to 1,000 objects in one request, with per-key error reporting
- `copy_object` tool: server-side copy within or across buckets, with optional content type, storage class, and cache control overrides (source headers and user metadata are preserved unless overridden; storage class changes do not affect metadata)
- `head_object` tool: retrieve object metadata (size, ETag, content type, storage class, version, user metadata) without downloading the content
- GitHub Release automation: the Publish Crate workflow now creates a GitHub Release (notes extracted from this changelog) after a successful crates.io publish on `v*` tags

### Changed

- Renamed the request structs `CreateBucketReqeust` → `CreateBucketRequest` and `DeleteBucketReqeust` → `DeleteBucketRequest` (typo fix in the library's public API)

### Documentation

- Refresh the README badges: point the CI badge at this repository and add crates.io version, docs.rs, license, and download badges

### Dependencies

- Upgrade rmcp to 3.11.0 and aws-sdk-s3 to 1.161.0
- Refresh the full dependency set (aws-smithy-http-client, tokio, clap, serde, schemars, tracing, anyhow)

## 0.1.0 - 2026-09-16

First milestone release of the RustFS MCP server.

### Dependencies

- Upgrade rmcp to 3.4.0 and adapt to the renamed `ServerConfig` API (previously `ServerInfo`)
- Upgrade aws-sdk-s3 to 1.146.1 and aws-smithy-http-client to 1.4.2
- Refresh the full dependency set (tokio, clap, serde, schemars, tracing, anyhow, mime_guess)

### CI & Infrastructure

- Refresh GitHub Actions workflows (actions/checkout@v7)
- Update the Docker builder image to rust:1.98.1-bookworm

### Documentation

- Document the `create_bucket` and `delete_bucket` tools in the feature list
- Document the `--force-path-style` command-line option
- Update the minimum supported Rust version to 1.85 (edition 2024)
- Fix formatting of the `delete_bucket` tool reference and minor typos
- Add this changelog

## 0.0.8 - 2026-07-13

- Dependency refresh release.

## 0.0.7 - 2026-05-27

- Dependency refresh release.

## 0.0.6 - 2026-04-17

- Dependency refresh release.
