# RustFS MCP Server — Complete Tools Reference (394 Tools)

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

This reference documents all **394 tools** (108 S3-compatible, 286 admin) exposed by `rustfs-mcp`, including every parameter, safety warning, and backend behavior note across **RustFS**, **AWS S3**, and **MinIO**.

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
- **[Replication Extensions & Event Listening (RustFS)](#replication-extensions--event-listening-rustfs)** (5): [`get_bucket_replication_metrics`](#get_bucket_replication_metrics), [`get_bucket_replication_reset_status`](#get_bucket_replication_reset_status), [`start_bucket_replication_reset`](#start_bucket_replication_reset), [`check_bucket_replication`](#check_bucket_replication), [`listen_bucket_notifications`](#listen_bucket_notifications)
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
- **[S3 Vectors (Vector Buckets, Indexes & Queries)](#s3-vectors-vector-buckets-indexes--queries)** (19): [`create_vector_bucket`](#create_vector_bucket), [`get_vector_bucket`](#get_vector_bucket), [`list_vector_buckets`](#list_vector_buckets), [`delete_vector_bucket`](#delete_vector_bucket), [`get_vector_bucket_policy`](#get_vector_bucket_policy), [`put_vector_bucket_policy`](#put_vector_bucket_policy), [`delete_vector_bucket_policy`](#delete_vector_bucket_policy), [`create_vector_index`](#create_vector_index), [`get_vector_index`](#get_vector_index), [`list_vector_indexes`](#list_vector_indexes), [`delete_vector_index`](#delete_vector_index), [`put_vectors`](#put_vectors), [`get_vectors`](#get_vectors), [`list_vectors`](#list_vectors), [`delete_vectors`](#delete_vectors), [`query_vectors`](#query_vectors), [`list_vector_resource_tags`](#list_vector_resource_tags), [`tag_vector_resource`](#tag_vector_resource), [`untag_vector_resource`](#untag_vector_resource)
- **[Admin (RustFS, behind --enable-admin)](#admin-rustfs-behind---enable-admin)** (6): [`admin_server_info`](#admin_server_info), [`admin_storage_info`](#admin_storage_info), [`admin_cluster_usage`](#admin_cluster_usage), [`admin_runtime_capabilities`](#admin_runtime_capabilities), [`admin_bucket_usage`](#admin_bucket_usage), [`admin_account_info`](#admin_account_info)
- **[Admin IAM (RustFS, behind --enable-admin)](#admin-iam-rustfs-behind---enable-admin)** (27): [`admin_list_users`](#admin_list_users), [`admin_get_user`](#admin_get_user), [`admin_add_user`](#admin_add_user), [`admin_delete_user`](#admin_delete_user), [`admin_set_user_status`](#admin_set_user_status), [`admin_set_user_secret_key`](#admin_set_user_secret_key), [`admin_set_user_policy`](#admin_set_user_policy), [`admin_list_groups`](#admin_list_groups), [`admin_get_group`](#admin_get_group), [`admin_update_group_members`](#admin_update_group_members), [`admin_set_group_status`](#admin_set_group_status), [`admin_remove_group`](#admin_remove_group), [`admin_list_policies`](#admin_list_policies), [`admin_get_policy`](#admin_get_policy), [`admin_add_policy`](#admin_add_policy), [`admin_delete_policy`](#admin_delete_policy), [`admin_add_service_account`](#admin_add_service_account), [`admin_update_service_account`](#admin_update_service_account), [`admin_list_service_accounts`](#admin_list_service_accounts), [`admin_get_service_account`](#admin_get_service_account), [`admin_delete_service_account`](#admin_delete_service_account), [`admin_temporary_account_info`](#admin_temporary_account_info), [`admin_get_access_key`](#admin_get_access_key), [`admin_list_access_keys_bulk`](#admin_list_access_keys_bulk), [`admin_list_builtin_policy_entities`](#admin_list_builtin_policy_entities), [`admin_export_iam`](#admin_export_iam), [`admin_import_iam`](#admin_import_iam)
- **[Admin Bucket Management (RustFS, behind --enable-admin)](#admin-bucket-management-rustfs-behind---enable-admin)** (11 — 8 below + 3 in [v0.9.5 additions](#admin-parity-completion-19-tools)): [`admin_get_bucket_quota`](#admin_get_bucket_quota), [`admin_set_bucket_quota`](#admin_set_bucket_quota), [`admin_delete_bucket_quota`](#admin_delete_bucket_quota), [`admin_bucket_quota_stats`](#admin_bucket_quota_stats), [`admin_quota_check`](#admin_quota_check), [`admin_quota_migration`](#admin_quota_migration), [`admin_list_remote_targets`](#admin_list_remote_targets), [`admin_list_notification_targets`](#admin_list_notification_targets), [`admin_list_notification_arns`](#admin_list_notification_arns), [`admin_list_notification_subscriptions`](#admin_list_notification_subscriptions), [`admin_list_tiers`](#admin_list_tiers)
- **[Admin Bucket Operations (RustFS, behind --enable-admin)](#admin-bucket-operations-rustfs-behind---enable-admin)** (22 — 19 below + 3 in [v0.9.5 additions](#admin-parity-completion-19-tools)): [`admin_export_bucket_metadata`](#admin_export_bucket_metadata), [`admin_import_bucket_metadata`](#admin_import_bucket_metadata), [`admin_recover_orphaned_bucket`](#admin_recover_orphaned_bucket), [`admin_bucket_durability`](#admin_bucket_durability), [`admin_set_bucket_durability`](#admin_set_bucket_durability), [`admin_delete_bucket_durability`](#admin_delete_bucket_durability), [`admin_get_bucket_etag`](#admin_get_bucket_etag), [`admin_set_bucket_etag`](#admin_set_bucket_etag), [`admin_delete_bucket_etag`](#admin_delete_bucket_etag), [`admin_on_demand_migrate`](#admin_on_demand_migrate), [`admin_on_demand_migration_status`](#admin_on_demand_migration_status), [`admin_get_on_demand_migration`](#admin_get_on_demand_migration), [`admin_on_demand_backfill`](#admin_on_demand_backfill), [`admin_on_demand_backfill_status`](#admin_on_demand_backfill_status), [`admin_delete_on_demand_migration`](#admin_delete_on_demand_migration), [`admin_integrity_readiness`](#admin_integrity_readiness), [`admin_integrity_inventory`](#admin_integrity_inventory), [`admin_integrity_job_create`](#admin_integrity_job_create), [`admin_integrity_job_status`](#admin_integrity_job_status), [`admin_integrity_job_control`](#admin_integrity_job_control), [`admin_get_hourly_lifecycle`](#admin_get_hourly_lifecycle), [`admin_put_hourly_lifecycle`](#admin_put_hourly_lifecycle)
- **[Admin Diagnostics, Plugins & Batch Jobs (RustFS, behind --enable-admin)](#admin-diagnostics-plugins--batch-jobs-rustfs-behind---enable-admin)** (29 — 22 below + 7 in [v0.9.5 additions](#admin-parity-completion-19-tools)): [`admin_get_cluster_snapshot`](#admin_get_cluster_snapshot), [`admin_start_batch_job`](#admin_start_batch_job), [`admin_list_batch_jobs`](#admin_list_batch_jobs), [`admin_get_batch_job_status`](#admin_get_batch_job_status), [`admin_get_batch_job_definition`](#admin_get_batch_job_definition), [`admin_cancel_batch_job`](#admin_cancel_batch_job), [`admin_get_module_switches`](#admin_get_module_switches), [`admin_set_module_switches`](#admin_set_module_switches), [`admin_get_extensions_catalog`](#admin_get_extensions_catalog), [`admin_list_extension_instances`](#admin_list_extension_instances), [`admin_get_plugins_catalog`](#admin_get_plugins_catalog), [`admin_list_plugin_instances`](#admin_list_plugin_instances), [`admin_add_plugin_instance`](#admin_add_plugin_instance), [`admin_remove_plugin_instance`](#admin_remove_plugin_instance), [`admin_get_gateway_key_inventory`](#admin_get_gateway_key_inventory), [`admin_inspect_archive`](#admin_inspect_archive), [`admin_get_health_info`](#admin_get_health_info), [`admin_get_object_data_cache`](#admin_get_object_data_cache), [`admin_flush_object_data_cache`](#admin_flush_object_data_cache), [`admin_get_tls_debug`](#admin_get_tls_debug), [`admin_list_tls_certificates`](#admin_list_tls_certificates), [`admin_publish_tls_certificate`](#admin_publish_tls_certificate), [`admin_version_check`](#admin_version_check), [`admin_top_locks`](#admin_top_locks), [`admin_force_unlock`](#admin_force_unlock), [`admin_obd_info`](#admin_obd_info), [`admin_speedtest`](#admin_speedtest), [`admin_realtime_metrics`](#admin_realtime_metrics), [`admin_trace`](#admin_trace)
- **[Admin Ops — Heal, Rebalance & Pools (RustFS, behind --enable-admin)](#admin-ops--heal-rebalance--pools-rustfs-behind---enable-admin)** (23 — 15 below + 8 in [v0.9.5 additions](#admin-cluster-ops-additions-14-tools)): [`admin_heal`](#admin_heal), [`admin_background_heal_status`](#admin_background_heal_status), [`admin_heal_mrf`](#admin_heal_mrf), [`admin_heal_mrf_responsibilities`](#admin_heal_mrf_responsibilities), [`admin_heal_mrf_cluster_responsibilities`](#admin_heal_mrf_cluster_responsibilities), [`admin_heal_mrf_cluster_responsibility_detail`](#admin_heal_mrf_cluster_responsibility_detail), [`admin_heal_mrf_cluster_responsibility_action`](#admin_heal_mrf_cluster_responsibility_action), [`admin_heal_replacement_recovery_status`](#admin_heal_replacement_recovery_status), [`admin_rebalance_start`](#admin_rebalance_start), [`admin_rebalance_status`](#admin_rebalance_status), [`admin_rebalance_stop`](#admin_rebalance_stop), [`admin_pools_list`](#admin_pools_list), [`admin_pools_status`](#admin_pools_status), [`admin_pools_maintenance_status`](#admin_pools_maintenance_status), [`admin_pools_maintenance_enter`](#admin_pools_maintenance_enter), [`admin_pools_maintenance_exit`](#admin_pools_maintenance_exit), [`admin_pools_config_check`](#admin_pools_config_check), [`admin_pools_preflight`](#admin_pools_preflight), [`admin_pools_decommission_status`](#admin_pools_decommission_status), [`admin_pools_decommission_start`](#admin_pools_decommission_start), [`admin_pools_decommission_cancel`](#admin_pools_decommission_cancel), [`admin_pools_decommission_clear`](#admin_pools_decommission_clear), [`admin_pools_reload`](#admin_pools_reload)
- **[Admin Remote Tiers & Targets (RustFS, behind --enable-admin)](#admin-remote-tiers--targets-rustfs-behind---enable-admin)** (18 — 13 below + 5 in [v0.9.5 additions](#admin-parity-completion-19-tools)): [`admin_add_tier`](#admin_add_tier), [`admin_get_tier`](#admin_get_tier), [`admin_edit_tier`](#admin_edit_tier), [`admin_remove_tier`](#admin_remove_tier), [`admin_tier_stats`](#admin_tier_stats), [`admin_tier_deletion_check`](#admin_tier_deletion_check), [`admin_tier_cleanup_retry`](#admin_tier_cleanup_retry), [`admin_tier_clear`](#admin_tier_clear), [`admin_set_remote_target`](#admin_set_remote_target), [`admin_remove_remote_target`](#admin_remove_remote_target), [`admin_replication_metrics`](#admin_replication_metrics), [`admin_replication_diff`](#admin_replication_diff), [`admin_replication_mrf`](#admin_replication_mrf), [`admin_set_notification_target`](#admin_set_notification_target), [`admin_remove_notification_target`](#admin_remove_notification_target), [`admin_list_audit_targets`](#admin_list_audit_targets), [`admin_set_audit_target`](#admin_set_audit_target), [`admin_remove_audit_target`](#admin_remove_audit_target)
- **[Admin Site Replication (RustFS, behind --enable-admin)](#admin-site-replication-rustfs-behind---enable-admin)** (12 — 6 below + 6 in [v0.9.5 additions](#admin-cluster-ops-additions-14-tools)): [`admin_site_replication_info`](#admin_site_replication_info), [`admin_site_replication_status`](#admin_site_replication_status), [`admin_site_replication_metainfo`](#admin_site_replication_metainfo), [`admin_site_replication_repair_status`](#admin_site_replication_repair_status), [`admin_site_replication_resync`](#admin_site_replication_resync), [`admin_site_replication_repair`](#admin_site_replication_repair), [`admin_site_replication_add`](#admin_site_replication_add), [`admin_site_replication_edit`](#admin_site_replication_edit), [`admin_site_replication_remove`](#admin_site_replication_remove), [`admin_site_replication_remove_capabilities`](#admin_site_replication_remove_capabilities), [`admin_site_replication_state_edit`](#admin_site_replication_state_edit), [`admin_site_replication_rotate_service_account`](#admin_site_replication_rotate_service_account)
- **[Admin Config (RustFS, behind --enable-admin)](#admin-config-rustfs-behind---enable-admin)** (11 — 10 below + 1 in [v0.9.5 additions](#admin-parity-completion-19-tools)): [`admin_get_config`](#admin_get_config), [`admin_get_config_kv`](#admin_get_config_kv), [`admin_set_config_kv`](#admin_set_config_kv), [`admin_delete_config_kv`](#admin_delete_config_kv), [`admin_help_config_kv`](#admin_help_config_kv), [`admin_list_config_history`](#admin_list_config_history), [`admin_clear_config_history`](#admin_clear_config_history), [`admin_restore_config_history`](#admin_restore_config_history), [`admin_set_config`](#admin_set_config), [`admin_get_storage_units`](#admin_get_storage_units), [`admin_set_storage_units`](#admin_set_storage_units)
- **[Admin KMS (RustFS, behind --enable-admin)](#admin-kms-rustfs-behind---enable-admin)** (31 — 15 below + 16 in [v0.9.5 additions](#admin-kms-operations-additions-16-tools)): [`admin_kms_status`](#admin_kms_status), [`admin_kms_get_config`](#admin_kms_get_config), [`admin_kms_service_status`](#admin_kms_service_status), [`admin_kms_configure`](#admin_kms_configure), [`admin_kms_reconfigure`](#admin_kms_reconfigure), [`admin_kms_start`](#admin_kms_start), [`admin_kms_stop`](#admin_kms_stop), [`admin_kms_reload`](#admin_kms_reload), [`admin_kms_clear_cache`](#admin_kms_clear_cache), [`admin_kms_describe_key`](#admin_kms_describe_key), [`admin_kms_key_status`](#admin_kms_key_status), [`admin_list_kms_keys`](#admin_list_kms_keys), [`admin_get_kms_key`](#admin_get_kms_key), [`admin_kms_create_key`](#admin_kms_create_key), [`admin_kms_generate_data_key`](#admin_kms_generate_data_key), [`admin_kms_delete_key`](#admin_kms_delete_key), [`admin_kms_cancel_key_deletion`](#admin_kms_cancel_key_deletion), [`admin_kms_enable_key`](#admin_kms_enable_key), [`admin_kms_disable_key`](#admin_kms_disable_key), [`admin_kms_rotate_key`](#admin_kms_rotate_key), [`admin_kms_tag_key`](#admin_kms_tag_key), [`admin_kms_untag_key`](#admin_kms_untag_key), [`admin_kms_update_key_description`](#admin_kms_update_key_description), [`admin_kms_rekey_start`](#admin_kms_rekey_start), [`admin_kms_rekey_status`](#admin_kms_rekey_status), [`admin_kms_rekey_cancel`](#admin_kms_rekey_cancel), [`admin_kms_backup_status`](#admin_kms_backup_status), [`admin_kms_backup_create`](#admin_kms_backup_create), [`admin_kms_restore_dry_run`](#admin_kms_restore_dry_run), [`admin_kms_restore`](#admin_kms_restore), [`admin_kms_restore_abort`](#admin_kms_restore_abort)
- **[Admin Scanner & ILM Operations (RustFS, behind --enable-admin)](#admin-scanner--ilm-operations-rustfs-behind---enable-admin)** (16): [`admin_scanner_status`](#admin_scanner_status), [`admin_scanner_reset_cycle_state`](#admin_scanner_reset_cycle_state), [`admin_scanner_reset_usage_state`](#admin_scanner_reset_usage_state), [`admin_scanner_usage_recovery_intent`](#admin_scanner_usage_recovery_intent), [`admin_ilm_expiry_status`](#admin_ilm_expiry_status), [`admin_ilm_transition_run`](#admin_ilm_transition_run), [`admin_ilm_transition_job_status`](#admin_ilm_transition_job_status), [`admin_ilm_transition_job_cancel`](#admin_ilm_transition_job_cancel), [`admin_ilm_transition_reconcile_status`](#admin_ilm_transition_reconcile_status), [`admin_ilm_transition_reconcile`](#admin_ilm_transition_reconcile), [`admin_ilm_transition_state_reconcile_status`](#admin_ilm_transition_state_reconcile_status), [`admin_ilm_transition_state_reconcile`](#admin_ilm_transition_state_reconcile), [`admin_ilm_list_recovery_records`](#admin_ilm_list_recovery_records), [`admin_ilm_get_recovery_record`](#admin_ilm_get_recovery_record), [`admin_ilm_action_recovery_record`](#admin_ilm_action_recovery_record), [`admin_ilm_get_recovery_export`](#admin_ilm_get_recovery_export)
- **[Admin OIDC & External IDP (RustFS, behind --enable-admin)](#admin-oidc--external-idp-rustfs-behind---enable-admin)** (16): [`admin_list_oidc_providers`](#admin_list_oidc_providers), [`admin_get_oidc_config`](#admin_get_oidc_config), [`admin_put_oidc_config`](#admin_put_oidc_config), [`admin_delete_oidc_config`](#admin_delete_oidc_config), [`admin_validate_oidc_config`](#admin_validate_oidc_config), [`admin_list_idp_configs`](#admin_list_idp_configs), [`admin_get_idp_config`](#admin_get_idp_config), [`admin_put_idp_config`](#admin_put_idp_config), [`admin_delete_idp_config`](#admin_delete_idp_config), [`admin_revoke_tokens`](#admin_revoke_tokens), [`admin_idp_ldap_add_service_account`](#admin_idp_ldap_add_service_account), [`admin_idp_ldap_list_access_keys`](#admin_idp_ldap_list_access_keys), [`admin_idp_ldap_list_policy_entities`](#admin_idp_ldap_list_policy_entities), [`admin_idp_ldap_policy_action`](#admin_idp_ldap_policy_action), [`admin_attach_builtin_policy`](#admin_attach_builtin_policy), [`admin_detach_builtin_policy`](#admin_detach_builtin_policy)
- **[Admin Account, Permissions & MFA (RustFS, behind --enable-admin)](#admin-account-permissions--mfa-rustfs-behind---enable-admin)** (6): [`admin_is_admin`](#admin_is_admin), [`admin_evaluate_account_permissions`](#admin_evaluate_account_permissions), [`admin_change_own_password`](#admin_change_own_password), [`admin_get_account_mfa`](#admin_get_account_mfa), [`admin_get_user_mfa`](#admin_get_user_mfa), [`admin_reset_user_mfa`](#admin_reset_user_mfa)
- **[Admin Plugin Delegations & Object ZIP Downloads (RustFS, behind --enable-admin)](#admin-plugin-delegations--object-zip-downloads-rustfs-behind---enable-admin)** (11): [`admin_create_plugin_delegation`](#admin_create_plugin_delegation), [`admin_get_plugin_delegation`](#admin_get_plugin_delegation), [`admin_revoke_plugin_delegation`](#admin_revoke_plugin_delegation), [`admin_submit_plugin_delegation_job`](#admin_submit_plugin_delegation_job), [`admin_query_plugin_delegation_runs`](#admin_query_plugin_delegation_runs), [`admin_plugin_delegation_runs_history`](#admin_plugin_delegation_runs_history), [`admin_plugin_delegation_runs_page`](#admin_plugin_delegation_runs_page), [`admin_cancel_plugin_delegation_run`](#admin_cancel_plugin_delegation_run), [`admin_replay_plugin_delegation_run`](#admin_replay_plugin_delegation_run), [`admin_create_object_zip_download`](#admin_create_object_zip_download), [`admin_download_object_zip`](#admin_download_object_zip)
- **[Admin Iceberg / S3 Tables REST Catalog (RustFS, behind --enable-admin)](#admin-iceberg--s3-tables-rest-catalog-rustfs-behind---enable-admin)** (52): [`admin_iceberg_get_config`](#admin_iceberg_get_config), [`admin_iceberg_get_warehouse`](#admin_iceberg_get_warehouse), [`admin_iceberg_create_warehouse`](#admin_iceberg_create_warehouse), [`admin_iceberg_delete_warehouse`](#admin_iceberg_delete_warehouse), [`admin_iceberg_get_table_directory_status`](#admin_iceberg_get_table_directory_status), [`admin_iceberg_create_catalog_backup`](#admin_iceberg_create_catalog_backup), [`admin_iceberg_export_catalog_backup`](#admin_iceberg_export_catalog_backup), [`admin_iceberg_import_catalog_backup`](#admin_iceberg_import_catalog_backup), [`admin_iceberg_prepare_catalog_backup_object`](#admin_iceberg_prepare_catalog_backup_object), [`admin_iceberg_restore_catalog_backup`](#admin_iceberg_restore_catalog_backup), [`admin_iceberg_backfill_warehouse_index`](#admin_iceberg_backfill_warehouse_index), [`admin_iceberg_get_table_directory_status`](#admin_iceberg_get_table_directory_status), [`admin_iceberg_create_catalog_backup`](#admin_iceberg_create_catalog_backup), [`admin_iceberg_export_catalog_backup`](#admin_iceberg_export_catalog_backup), [`admin_iceberg_import_catalog_backup`](#admin_iceberg_import_catalog_backup), [`admin_iceberg_prepare_catalog_backup_object`](#admin_iceberg_prepare_catalog_backup_object), [`admin_iceberg_restore_catalog_backup`](#admin_iceberg_restore_catalog_backup), [`admin_iceberg_backfill_warehouse_index`](#admin_iceberg_backfill_warehouse_index), [`admin_iceberg_list_namespaces`](#admin_iceberg_list_namespaces), [`admin_iceberg_create_namespace`](#admin_iceberg_create_namespace), [`admin_iceberg_get_namespace`](#admin_iceberg_get_namespace), [`admin_iceberg_update_namespace_properties`](#admin_iceberg_update_namespace_properties), [`admin_iceberg_delete_namespace`](#admin_iceberg_delete_namespace), [`admin_iceberg_list_tables`](#admin_iceberg_list_tables), [`admin_iceberg_create_table`](#admin_iceberg_create_table), [`admin_iceberg_get_table`](#admin_iceberg_get_table), [`admin_iceberg_commit_table`](#admin_iceberg_commit_table), [`admin_iceberg_delete_table`](#admin_iceberg_delete_table), [`admin_iceberg_rename_table`](#admin_iceberg_rename_table), [`admin_iceberg_register_table`](#admin_iceberg_register_table), [`admin_iceberg_list_views`](#admin_iceberg_list_views), [`admin_iceberg_create_view`](#admin_iceberg_create_view), [`admin_iceberg_get_view`](#admin_iceberg_get_view), [`admin_iceberg_delete_view`](#admin_iceberg_delete_view), [`admin_iceberg_list_table_refs`](#admin_iceberg_list_table_refs), [`admin_iceberg_put_table_ref`](#admin_iceberg_put_table_ref), [`admin_iceberg_delete_table_ref`](#admin_iceberg_delete_table_ref), [`admin_iceberg_get_table_metadata_location`](#admin_iceberg_get_table_metadata_location), [`admin_iceberg_get_table_maintenance_config`](#admin_iceberg_get_table_maintenance_config), [`admin_iceberg_put_table_maintenance_config`](#admin_iceberg_put_table_maintenance_config), [`admin_iceberg_get_table_diagnostics`](#admin_iceberg_get_table_diagnostics), [`admin_iceberg_export_table_catalog`](#admin_iceberg_export_table_catalog), [`admin_iceberg_recover_table_catalog`](#admin_iceberg_recover_table_catalog), [`admin_iceberg_rollback_table_catalog`](#admin_iceberg_rollback_table_catalog), [`admin_iceberg_update_table_metadata_location`](#admin_iceberg_update_table_metadata_location), [`admin_iceberg_get_external_catalog_bridge`](#admin_iceberg_get_external_catalog_bridge), [`admin_iceberg_put_external_catalog_bridge`](#admin_iceberg_put_external_catalog_bridge), [`admin_iceberg_sync_external_catalog`](#admin_iceberg_sync_external_catalog), [`admin_iceberg_get_table_credentials`](#admin_iceberg_get_table_credentials), [`admin_iceberg_run_table_maintenance`](#admin_iceberg_run_table_maintenance), [`admin_iceberg_get_table_maintenance_job`](#admin_iceberg_get_table_maintenance_job), [`admin_iceberg_get_table_maintenance_scheduler`](#admin_iceberg_get_table_maintenance_scheduler)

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

When returned by the backend, entries include checksum algorithms and type. This is listing metadata, not a checksum value or byte verification.

With `include_metadata`, MCP reads the RustFS/MinIO metadata-listing extension (`list-type=2&metadata=true`): each entry gains the object's user metadata, its tags, and the erasure layout (data + parity blocks), fetched with the listing instead of one `head_object` per object. The standard rows, extensions, and continuation token come from the same signed response. The extension needs a configured `--endpoint-url`; without one, MCP makes the standard request and notes that the extension was not requested. A backend that accepts the request but does not return extensions still yields the standard rows. Backend errors are reported normally. Entries the backend reports no extension for (unset, or the caller lacks `GetObjectMetadata`-class permission) simply carry no extra lines.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `prefix` (string, optional): Prefix to filter objects
- `delimiter` (string, optional): Character to group keys by (e.g. `/` for directory browsing; matching prefixes are returned as Directories)
- `max_keys` (number, optional): Maximum entries per page, 0-1000 (default: 1000); 0 requests no entries and does not check whether the bucket is empty. If a zero-entry response includes a next token, resume with that token and a positive limit or omit the limit.
- `continuation_token` (string, optional): Token from a truncated response to fetch the next page
- `start_after` (string, optional): Key to start listing after (ignored when a continuation token is provided)
- `encoding_type` (string, optional): `url` requests URL encoding for keys with characters XML cannot carry. Keys and common prefixes are decoded when the response declares URL encoding. Continuation tokens remain opaque.
- `fetch_owner` (boolean, optional): Name each object's owner in the listing (default: false)
- `include_metadata` (boolean, optional): RustFS/MinIO extension — fetch each object's user metadata, tags, and erasure layout with the listing (see above; requires `--endpoint-url`)

### `list_objects_v1`

List objects in an S3 bucket with the legacy ListObjects V1 API: optional prefix filtering, directory-style browsing, and marker pagination. Prefer `list_objects` unless a client or a backend integration requires the V1 wire format.

When returned by the backend, entries include checksum algorithms and type. This is listing metadata, not a checksum value or byte verification.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `prefix` (string, optional): Prefix to filter objects
- `delimiter` (string, optional): Character to group keys by (e.g. `/` for directory browsing; matching prefixes are returned as Directories)
- `max_keys` (number, optional): Maximum keys per page, 1-1000 (default: 1000)
- `marker` (string, optional): Key to start listing after — the marker of the previous page (default: the start of the listing)
- `encoding_type` (string, optional): `url` requests URL encoding on the backend. MCP decodes keys, common prefixes, and the returned marker only when the backend declares URL encoding. Use the returned marker with the same encoding option to continue.

The V1 listing pages on a key `marker` instead of the V2 continuation token. A truncated page reports the next marker: the backend's `NextMarker` when it sends one (it only does with a `delimiter`), or the last returned key or prefix otherwise. The V1 answer names every object's owner, which is reported in the listing.

### `get_object`

Retrieve an object from S3 with two operation modes: read content directly or download to a file. Supports byte-range partial reads, conditional reads, and RustFS's Object Lambda transform.

Download mode streams to a temporary file next to the destination and replaces the destination after the body is fully read and any SDK-supported checksum is verified. The destination directory must be writable.

With `lambda_arn`, the read goes out with the `lambdaArn` query member appended before signing, and RustFS serves the content transformed server-side through its Object Lambda webhook target (configured and enabled under the `lambda_webhook` config subsystem). Both modes work; the transform applies to the object (or the requested byte range), never to one stored part, so `lambda_arn` and `part_number` are mutually exclusive and refused together locally. The ARN is validated locally (`arn:<partition>:<service>:<region>:<account>:<target>`, six non-empty members, the target naming a `webhook` target), and the read refuses without a path-style request target (`--endpoint-url` or force-path-style): RustFS admits Object Lambda reads only on `/{bucket}/{object}` targets, so a virtual-hosted request would return the plain object as if no transform ran. If appending the member to the request target ever fails, the answer is discarded instead of served as an untransformed read. RustFS-only: AWS S3 and MinIO do not serve the member — and note the transformed response carries no client-visible marker, so MCP reports which target the read named and surfaces every server-side refusal (disabled target, empty endpoint, target not configured, unsupported target type) as-is rather than pretending to verify the transform.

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
- `lambda_arn` (string, optional): RustFS Object Lambda webhook target ARN to read the object through (see above; both modes; mutually exclusive with `part_number`)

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

When applying metadata overrides without an explicit `source_version_id`, MCP copies the non-`null` source version it observed while reading inherited metadata. This keeps headers and bytes on the same revision if the object is overwritten meanwhile. The credentials must be able to read that version (on AWS S3, `s3:GetObjectVersion`); MCP does not fall back to latest if that copy fails. Without a version ID or with a mutable `null` version, the metadata lookup and copy are not atomic. Copying without metadata overrides does not perform that lookup.

The response reports the source version when returned by the backend, even if the request copied the latest version without specifying an ID. This is separate from `Version ID`, which identifies the destination. If only the request names a source version, the receipt labels it as requested rather than confirmed.

Metadata overrides preserve the source HTTP `Expires` cache deadline when present. This header is unrelated to lifecycle expiration or Object Lock retention.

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

Upload a local file as a single multipart part (part numbers 1-10000). Use at least 5 MiB for nonfinal parts for portability. The backend and version determine the enforced minimum at completion; for example, RustFS 1.0.7 enforces 5 MiB. A part receipt does not guarantee that a small nonfinal part will pass completion (`EntityTooSmall`). The final part is exempt from the nonfinal minimum.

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

Upload one part of a multipart upload by copying an existing object server-side. The part is either the whole source object or an inclusive byte range (`range` as `"<start>-<end>"`). Record the returned ETag and any checksum for `complete_multipart_upload`. For portability, use at least 5 MiB for nonfinal parts; the server enforces its own minimum at completion. A ranged copy reports its byte count and adds a sizing note below 5 MiB. This advice is about the resulting part, not any backend-specific minimum size of the source object for a ranged copy.

**Parameters:**

- `bucket_name` (string): Target S3 bucket
- `object_key` (string): S3 object key of the final object
- `upload_id` (string): Upload ID from initiate_multipart_upload
- `part_number` (number): Part number, 1-10000
- `source_bucket` (string): Name of the source S3 bucket
- `source_key` (string): Key of the source object to copy
- `source_version_id` (string, optional): Version ID of the source object; copies that specific version instead of the latest one
- `range` (string, optional): Byte range of the source object to copy as `"<start>-<end>"` (zero-based, inclusive byte offsets, e.g. `0-5242879` for the first 5 MiB); omit it to copy the whole source object
- `copy_source_if_match` (string, optional): Copy only if the selected source ETag matches
- `copy_source_if_none_match` (string, optional): Copy only if the selected source ETag differs
- `copy_source_if_modified_since` (string, optional): Copy only if the selected source was modified after this ISO 8601 or HTTP date
- `copy_source_if_unmodified_since` (string, optional): Copy only if the selected source was not modified after this ISO 8601 or HTTP date
- `copy_source_sse_customer_algorithm` (string, optional): Read an SSE-C-encrypted source object: `AES256` (exact spelling); goes together with `copy_source_sse_customer_key`
- `copy_source_sse_customer_key` (string, optional): The base64-encoded 32-byte key the source object was written with; a source under a customer key answers `400` without the pair, and a half-specified pair fails locally
- `sse_customer_algorithm` (string, optional): `AES256` for the SSE-C destination; provide together with `sse_customer_key`
- `sse_customer_key` (string, optional): The destination's base64-encoded 32-byte customer key; its MD5 is computed locally

The receipt shows the source version returned by the copy response. A non-`null` ID returned by the first part can be reused as `source_version_id` on all remaining parts. A literal `null` differs from a missing version, but can be overwritten in a suspended bucket, so it is not an immutable pin. When copying a mutable source, get its ETag with `head_object` and pass it as `copy_source_if_match` on every part, including the first. Do not use the copied part's ETag as the source ETag. A source version sent in the request but not confirmed by the backend is labeled as requested.

These conditions apply to the source, not the destination. If the source condition fails, stop instead of combining parts from different revisions. The backend decides how combined conditions are evaluated.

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

When returned by the backend, uploads include their negotiated checksum algorithm and type. This does not verify any part or object bytes.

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

List versions and delete markers of the objects in a bucket. MCP displays each page by key, with the entry flagged `IsLatest` first for its key, then by descending timestamp. Historical versions and delete markers with the same timestamp may not appear in the backend's original order. Use the server's next markers, not the last displayed row, to continue. Returns the version IDs used by `get_object`, `copy_object`, and `delete_object_versions`.

When returned by the backend, entries include checksum algorithms and type. This is listing metadata, not a checksum value or byte verification.

With `include_metadata`, MCP reads the RustFS/MinIO metadata-listing extension (`versions&metadata=true`): each version or delete marker gains the object's user metadata, its tags, and the erasure layout. The same single-response behavior and `--endpoint-url` requirement of `list_objects` apply.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `prefix` (string, optional): Prefix to filter keys
- `delimiter` (string, optional): Character to group keys by (e.g. `/` for directory browsing; matching prefixes are returned as Directories)
- `max_keys` (number, optional): Maximum entries (versions + delete markers) per page, 1-1000 (default: 1000)
- `key_marker` (string, optional): Key marker from a truncated response to fetch the next page
- `version_id_marker` (string, optional): Version ID marker from a truncated response (used together with `key_marker`)
- `encoding_type` (string, optional): `url` requests URL encoding on the backend. MCP decodes version and delete-marker keys, common prefixes, and the next key marker only when the backend declares URL encoding. Version IDs and their markers remain unchanged. Use the same encoding option on the next page.
- `include_metadata` (boolean, optional): RustFS/MinIO extension — fetch each entry's user metadata, tags, and erasure layout with the listing (see above; requires `--endpoint-url`)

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

Get the standard S3 lifecycle rules of a bucket, not RustFS hourly rules: when objects expire, move to another storage class, or get cleaned up. Returns a readable summary and the rules as JSON, which can be edited and sent back through `put_bucket_lifecycle`.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

### `put_bucket_lifecycle`

Replace the standard S3 lifecycle rules of a bucket. RustFS hourly rules are unchanged.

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

Remove only the standard S3 lifecycle configuration. On RustFS servers with hourly lifecycle support, existing hourly rules are unchanged and can still expire matching objects. Use [admin_get_hourly_lifecycle](#admin_get_hourly_lifecycle) to inspect them.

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

## Replication Extensions & Event Listening (RustFS)

Five tools for RustFS's replication extensions and its bucket event stream. These are **not admin tools**: every one is an ordinary S3 request — signed with the `s3` service and the same credentials as every other data-plane call, against the same endpoint, addressed as a path-style bucket subresource — that the server's admin router serves beside the S3 API. An S3 action authorizes each of them (`s3:GetReplicationConfiguration` for the metrics read, `s3:ResetBucketReplicationState` for the reset status and reset start, `s3:PutReplicationConfiguration` for the replication check, `s3:ListenBucketNotification` for the event listener), so no `--enable-admin` is needed. The server does require `--endpoint-url` (the tools sign and send to the same listener the S3 API is served on), and every tool takes `bucket_name`, so the `--allowed-buckets` allowlist applies as usual. The metrics, reset-status, and check reads answer with a summary plus the raw JSON the server returned, so nothing the summary leaves out is lost. On AWS S3 these subresources do not exist and the tools report the backend's error.

### `get_bucket_replication_metrics`

Read the replication metrics of a bucket through the S3-shaped `replication-metrics` subresource: per-target and aggregate counters for what has been replicated, failed, and queued. `metrics_version` "2" (the default) asks for the answer version that adds the server's runtime fields; "1" asks for the base answer. The bucket must have a replication configuration, otherwise the server answers `ReplicationConfigurationNotFoundError`.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `metrics_version` (string, optional): `"1"` or `"2"` (default `"2"`); anything else is refused before a request is sent

### `get_bucket_replication_reset_status`

Read the resync (replication reset) state of the bucket's remote targets: per target the reset id, when the reset started and ended, its current status, and the replicated, completed, and failed counters and sizes. Narrow the answer to one target with `arn`.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `arn` (string, optional): Replication target ARN, e.g. `arn:rustfs:replication::<deployment-id>:<bucket>`; only that target's state is reported

### `start_bucket_replication_reset`

Start a replication reset (resync) through the `replication-reset` subresource: the server re-copies the object versions a remote target is missing in a background job, so the call returns the started target list while the copying continues server-side. Narrow it to one target with `arn` — the server requires the ARN when several resettable targets exist and answers `OperationAborted` with guidance otherwise (the tool surfaces that text). `older_than` (e.g. `"24h"`) skips object versions last modified within the duration; `reset_id` continues a previous reset by its UUID instead of starting a new one, and must be a UUID (refused locally otherwise). The server refuses a target an active resync already runs on, naming the active reset id. Watch the reset with `get_bucket_replication_reset_status`.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `arn` (string, optional): Replication target ARN to reset
- `older_than` (string, optional): Skip versions modified within this duration, e.g. `"24h"`
- `reset_id` (string, optional): UUID of a previous reset to continue

### `check_bucket_replication`

Check the replication health of a bucket through the `replication-check` subresource. **This is not a read**: the server performs real probe writes against every configured remote target — probe objects are written (and deleted again) on each destination — which is why the tool needs `confirm: true` and is not annotated read-only. The bucket needs versioning enabled, or the server refuses the check. The answer reports the overall status, whether a mutation is active, the probe namespace, and per target which phases work: bucket metadata, versioning, object lock, put, version fidelity, SSE-C passthrough, delete markers, versioned deletes, and cleanup. Failed targets and failed phases (with their errors) are listed per target.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket
- `confirm` (boolean): Must be `true`; the tool refuses the call before anything is sent otherwise

### `listen_bucket_notifications`

Listen to a bucket's live event stream (an S3 `ListenBucketNotification` request) and collect a bounded sample of the events it serves: each event arrives as one JSON record naming what happened and to which key. `events` names what to listen for (e.g. `"s3:ObjectCreated:*"`, `"s3:ObjectRemoved:*"`); each name travels as its own repeatable `events` parameter, which is how the server classifies subscriptions. `prefix` and `suffix` filter by object key (each limited to 1024 bytes).

The server never ends the stream — only the client can stop listening — so the tool bounds the collection itself: it stops after `duration_secs` (1-30, default 10) or `max_events` (1-500, default 100), whichever comes first, and reports whether the sample was cut short. The server interleaves keepalive lines on a quiet stream; the tool skips them and counts unparseable lines as malformed instead of failing. The tool is read-only: it subscribes and reads, it writes nothing.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket to listen on
- `events` (array): One or more event names, e.g. `"s3:ObjectCreated:*"`; non-empty, no whitespace
- `prefix` (string, optional): Only events for keys beginning with it
- `suffix` (string, optional): Only events for keys ending with it
- `duration_secs` (number, optional): Collection window, 1-30 seconds (default 10)
- `max_events` (number, optional): Event cap, 1-500 (default 100)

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
## S3 Vectors (Vector Buckets, Indexes & Queries)

Nineteen tools for the S3 Vectors protocol, backed by the official `aws-sdk-s3vectors` SDK. RustFS serves the protocol on the same S3 endpoint. Vector buckets are a namespace of their own next to S3 buckets; they hold vector indexes, which hold the vectors. Bucket tools are addressed by `vector_bucket_name` or `vector_bucket_arn` — exactly one of the two. Index and vector tools take `index_arn` alone, or the vector bucket name together with `index_name`; an ambiguous mix is refused locally before anything is signed.

Local validation mirrors the protocol's limits: names 3-63 characters of `[a-z0-9-]` (dots allowed in index names only), 1-50 tags per resource with keys of up to 128 and values of up to 256 characters, 1-500 vectors per put/delete batch, 1-100 keys per get, page limits of 1-500 (`list_vector_buckets`, `list_vector_indexes`) and 1-1000 with a default of 500 (`list_vectors`), `top_k` 1-10000, vector data `{"float32": [...]}` with a dimension of 1-4096 and all-finite values, index data type `float32` only with `euclidean` or `cosine` distance, 1-10 distinct non-filterable metadata keys of up to 63 characters (none blank), encryption `AES256` or `aws:kms` (with a KMS key ARN only for the latter), and a bucket policy of 1-20 KiB as sent. A `next_token` page repeats the first page's request with the token added — the same index, query vector, `top_k`, `filter`, and return flags — because the token is bound to exactly that request. The result snapshots of `query_vectors` and `list_vectors` live about 900 seconds on RustFS (several minutes on AWS) and are not changed by writes between the pages. A rejected token — a changed argument, an unknown token, an elapsed snapshot alike — is reported as "invalid or expired": the server answers all three the same way.

**Permissions:** each tool needs its own `s3vectors:*` action, and some options need a second one. AWS requires `s3vectors:GetVectors` in addition to `s3vectors:QueryVectors` for a metadata `filter` or `return_metadata: true`, and in addition to `s3vectors:ListVectors` for `return_data` or `return_metadata: true`; `s3vectors:TagResource` joins `create_vector_bucket` and `create_vector_index` when they carry `tags`. Without the second action AWS answers `AccessDeniedException` (403); RustFS enforces the same rule. The receipts name the second action only when the request used the option. Distances are omitted by every answer unless the query carries `return_distance`; they may arrive as the protocol's `NaN`, `Infinity`, or `-Infinity` spellings and are passed through. Under `--read-only` the nine reads stay served. Under `--allowed-buckets` the whole group is hidden and refused, because vector buckets live outside the S3 bucket allowlist. Not exposed: `PutVectorBucketDefaultIndexMode` and `UpdateIndexMode` — the server accepts only `ENHANCED`, and there is no operator value to set.

### `create_vector_bucket`

Create a vector bucket, optionally with server-side encryption and tags. Write, not idempotent: an existing name answers a conflict.

**Parameters:**

- `vector_bucket_name` (string): Name of the vector bucket to create, 3-63 characters of lowercase letters, digits, and hyphens (no dots)
- `encryption` (object, optional): `{"sse_type": "AES256"|"aws:kms", "kms_key_arn": ...}`; omitted uses the backend default (AES256), and `kms_key_arn` pairs with `aws:kms` only
- `tags` (object, optional): 1-50 tags as key/value pairs (keys ≤128, values ≤256 characters); with tags the call also needs the `s3vectors:TagResource` permission (AWS documents this, and RustFS enforces the same rule)

### `get_vector_bucket`

Read one vector bucket: name, ARN, creation time, encryption, and default index mode.

**Parameters:**

- `vector_bucket_name` (string, optional): Name of the vector bucket; exactly one of this or `vector_bucket_arn`
- `vector_bucket_arn` (string, optional): ARN of the vector bucket; exactly one of this or `vector_bucket_name`

### `list_vector_buckets`

List the vector buckets visible to the configured credentials, with prefix filtering and pagination.

**Parameters:**

- `max_results` (number, optional): Maximum buckets per page, 1-500
- `next_token` (string, optional): Token from a previous truncated response
- `prefix` (string, optional): Only buckets whose names begin with this prefix

### `delete_vector_bucket`

Delete an empty vector bucket — its indexes must be deleted first. The backend answers a conflict while anything is left inside.

**WARNING: This operation will permanently delete the vector bucket!**

**Parameters:**

- `vector_bucket_name` (string, optional): Name of the vector bucket; exactly one of this or `vector_bucket_arn`
- `vector_bucket_arn` (string, optional): ARN of the vector bucket; exactly one of this or `vector_bucket_name`

### `get_vector_bucket_policy`

Read the resource policy of a vector bucket as a JSON document.

**Parameters:**

- `vector_bucket_name` (string, optional): Name of the vector bucket; exactly one of this or `vector_bucket_arn`
- `vector_bucket_arn` (string, optional): ARN of the vector bucket; exactly one of this or `vector_bucket_name`

### `put_vector_bucket_policy`

Replace the resource policy of a vector bucket with the given JSON document. Idempotent: the same policy can be re-applied.

**Parameters:**

- `vector_bucket_name` (string, optional): Name of the vector bucket; exactly one of this or `vector_bucket_arn`
- `vector_bucket_arn` (string, optional): ARN of the vector bucket; exactly one of this or `vector_bucket_name`
- `policy` (string): The policy document as a JSON string, 1-20 KiB as sent; it replaces the previous policy

### `delete_vector_bucket_policy`

Delete the resource policy of a vector bucket.

**WARNING: This operation will permanently remove the policy!**

**Parameters:**

- `vector_bucket_name` (string, optional): Name of the vector bucket; exactly one of this or `vector_bucket_arn`
- `vector_bucket_arn` (string, optional): ARN of the vector bucket; exactly one of this or `vector_bucket_name`

### `create_vector_index`

Create a vector index inside a vector bucket: a dimension of 1-4096, a distance metric, an optional set of non-filterable metadata keys, encryption, and tags. Write, not idempotent: a repeated name answers a conflict.

**Parameters:**

- `vector_bucket_name` (string, optional): Vector bucket name; exactly one of this or `vector_bucket_arn`
- `vector_bucket_arn` (string, optional): Vector bucket ARN; exactly one of this or `vector_bucket_name`
- `index_name` (string): Name of the new index, 3-63 characters, dots allowed as separators
- `dimension` (number): Dimension of the vectors the index stores, 1-4096; every vector must match it exactly
- `distance_metric` (string): `euclidean` or `cosine` (case-insensitive)
- `data_type` (string, optional): Data type of the vectors; only `float32` exists (default)
- `non_filterable_metadata_keys` (array, optional): 1-10 distinct metadata keys queries cannot filter on, each up to 63 characters, none blank
- `encryption` (object, optional): Server-side encryption for the index; omitted follows the bucket's configuration
- `tags` (object, optional): 1-50 tags as key/value pairs; with tags the call also needs the `s3vectors:TagResource` permission (AWS documents this, and RustFS enforces the same rule)

### `get_vector_index`

Read one vector index: name, ARN, creation time, data type, dimension, distance metric, metadata configuration, and encryption.

**Parameters:**

- `index_arn` (string, optional): ARN of the index; pass it alone, without the bucket and index names
- `vector_bucket_name` (string, optional): Vector bucket name; pair with `index_name`, or pass `index_arn` instead
- `index_name` (string, optional): Name of the index; pair with `vector_bucket_name`, or pass `index_arn` instead

### `list_vector_indexes`

List the vector indexes of a vector bucket, with prefix filtering and pagination.

**Parameters:**

- `vector_bucket_name` (string, optional): Vector bucket name; exactly one of this or `vector_bucket_arn`
- `vector_bucket_arn` (string, optional): Vector bucket ARN; exactly one of this or `vector_bucket_name`
- `max_results` (number, optional): Maximum indexes per page, 1-500
- `next_token` (string, optional): Token from a previous truncated response
- `prefix` (string, optional): Only indexes whose names begin with this prefix

### `delete_vector_index`

Delete a vector index together with its vectors.

**WARNING: This operation will permanently delete the index and its vectors!**

**Parameters:**

- `index_arn` (string, optional): ARN of the index; pass it alone, without the bucket and index names
- `vector_bucket_name` (string, optional): Vector bucket name; pair with `index_name`, or pass `index_arn` instead
- `index_name` (string, optional): Name of the index; pair with `vector_bucket_name`, or pass `index_arn` instead

### `put_vectors`

Write a batch of 1-500 vectors into a vector index, each with a key, `{"float32": [...]}` data matching the index dimension (1-4096, all values finite), and optional metadata as a JSON object. Idempotent: a repeated key overwrites its vector in place.

**Parameters:**

- `index_arn` (string, optional): ARN of the index; pass it alone, without the bucket and index names
- `vector_bucket_name` (string, optional): Vector bucket name; pair with `index_name`, or pass `index_arn` instead
- `index_name` (string, optional): Name of the index; pair with `vector_bucket_name`, or pass `index_arn` instead
- `vectors` (array): 1-500 vectors of `{"key": ..., "data": {"float32": [...]}, "metadata": {...}}`

### `get_vectors`

Read 1-100 vectors of an index by key, optionally with their data and metadata.

**Parameters:**

- `index_arn` (string, optional): ARN of the index; pass it alone, without the bucket and index names
- `vector_bucket_name` (string, optional): Vector bucket name; pair with `index_name`, or pass `index_arn` instead
- `index_name` (string, optional): Name of the index; pair with `vector_bucket_name`, or pass `index_arn` instead
- `keys` (array): 1-100 keys to read
- `return_data` (boolean, optional): Include the vector data in the answer (default: false)
- `return_metadata` (boolean, optional): Include the metadata in the answer (default: false)

### `list_vectors`

List the vectors of an index with pagination, optionally including data and metadata. A `next_token` page repeats the first page's request with the token added — the same index, segments, and return flags; the snapshot behind a token lives about 900 seconds on RustFS. With `return_data` or `return_metadata` the call also needs the `s3vectors:GetVectors` permission (AWS).

**Parameters:**

- `index_arn` (string, optional): ARN of the index; pass it alone, without the bucket and index names
- `vector_bucket_name` (string, optional): Vector bucket name; pair with `index_name`, or pass `index_arn` instead
- `index_name` (string, optional): Name of the index; pair with `vector_bucket_name`, or pass `index_arn` instead
- `max_results` (number, optional): Maximum vectors per page, 1-1000 (default: 500)
- `next_token` (string, optional): Token from a previous truncated response; the next page repeats the first page's request with it added — the same index, segments, and return flags. A rejected token is reported as invalid or expired
- `return_data` (boolean, optional): Include the vector data in the answer (default: false); asking for the data also needs the `s3vectors:GetVectors` permission (AWS answers 403 without it)
- `return_metadata` (boolean, optional): Include the metadata in the answer (default: false); asking for the metadata also needs the `s3vectors:GetVectors` permission (AWS answers 403 without it)
- `segment_count` (integer, optional): Number of segments the index's vectors are split into for this listing, 1-16; pass `segment_index` with it (both together, or neither)
- `segment_index` (integer, optional): The segment to list, 0 to `segment_count`-1; requires `segment_count`

### `delete_vectors`

Delete 1-500 vectors of an index by key.

**WARNING: This operation will permanently delete the named vectors!**

**Parameters:**

- `index_arn` (string, optional): ARN of the index; pass it alone, without the bucket and index names
- `vector_bucket_name` (string, optional): Vector bucket name; pair with `index_name`, or pass `index_arn` instead
- `index_name` (string, optional): Name of the index; pair with `vector_bucket_name`, or pass `index_arn` instead
- `keys` (array): 1-500 keys to delete

### `query_vectors`

Run a similarity search on a vector index: the query vector, up to `top_k` matches ranked by distance, and an optional metadata filter. A `next_token` page repeats the first page's request with the token added — the same index, query vector, `top_k`, `filter`, and return flags — and the receipt of a truncated answer repeats those arguments as the block to send back. The result snapshot behind a token lives about 900 seconds on RustFS and several minutes on AWS; writes between the pages are not reflected in it. A rejected token is reported as "invalid or expired": the server answers a changed argument, an unknown token, and an elapsed snapshot alike. Distances are omitted unless the query carries `return_distance: true`; they pass through in the protocol's spelling, including `NaN`, `Infinity`, and `-Infinity`.

**Permissions:** `s3vectors:QueryVectors` alone returns keys and distances. A metadata `filter` or `return_metadata: true` also needs `s3vectors:GetVectors` — AWS documents this and answers `AccessDeniedException` without it; RustFS enforces the same rule.

**Parameters:**

- `index_arn` (string, optional): ARN of the index; pass it alone, without the bucket and index names
- `vector_bucket_name` (string, optional): Vector bucket name; pair with `index_name`, or pass `index_arn` instead
- `index_name` (string, optional): Name of the index; pair with `vector_bucket_name`, or pass `index_arn` instead
- `query_vector` (object): The query vector as `{"float32": [...]}`, matching the index dimension, all values finite
- `top_k` (number): Maximum matches to return, 1-10000
- `filter` (object, optional): Metadata filter as a JSON object; keys listed as non-filterable on the index cannot be filtered on. A filter also needs the `s3vectors:GetVectors` permission (AWS answers AccessDenied without it)
- `return_metadata` (boolean, optional): Include the metadata of each match in the answer (default: false); asking for the metadata also needs the `s3vectors:GetVectors` permission (AWS answers AccessDenied without it)
- `return_distance` (boolean, optional): Include each match's similarity distance in the answer (default: false; the backend omits every distance unless this is set)
- `next_token` (string, optional): Opaque token from a previous truncated answer; the next page repeats the first page's request with it added — the same index, query vector, `top_k`, `filter`, and return flags. The token is bound to exactly that request, and a rejected token is reported as invalid or expired

### `list_vector_resource_tags`

List the tags of a vector bucket or vector index, addressed by ARN.

**Parameters:**

- `resource_arn` (string): ARN of the vector bucket or index

### `tag_vector_resource`

Tag a vector bucket or vector index, addressed by ARN. Existing keys among the given tags are overwritten, the rest keep theirs.

**Parameters:**

- `resource_arn` (string): ARN of the vector bucket or index
- `tags` (object): 1-50 tags as key/value pairs (keys ≤128, values ≤256 characters)

### `untag_vector_resource`

Remove tags from a vector bucket or vector index, addressed by ARN. Unknown keys are ignored, so the call is idempotent.

**Parameters:**

- `resource_arn` (string): ARN of the vector bucket or index
- `tag_keys` (array): 1-50 tag keys to remove (each ≤128 characters)

---

## Admin (RustFS, behind --enable-admin)

The admin tools talk to the RustFS admin API, a RustFS-only JSON surface served on the same listener as S3 under `/rustfs/admin/...`. The tools require `--enable-admin` and admin-grade credentials. Requests use SigV4 with the S3 credentials, including the session token when present, and RustFS authorizes them with admin IAM actions. With `--read-only`, MCP exposes only admin tools it classifies as reads: `admin_get_*` (except `admin_get_tier`, whose connectivity check writes a probe object), `admin_list_*`, `admin_help_*`, and other explicitly recognized reads. All other admin tools are hidden and refused. Per-tool denials and bucket scoping still apply.

Set `--endpoint-url` to an HTTPS listener. Plain HTTP is accepted for local development at a loopback IP. When it includes a path prefix, the client signs the complete path it sends. Use the listener root for a proxy that strips prefixes before RustFS verifies the signature. For HTTPS, use the system trust store or set `SSL_CERT_FILE` to the PEM bundle for your private CA. The request and response body share a 60-second transport deadline. Each answer includes curated fields and up to 64 KiB of raw JSON, with a notice when the JSON is truncated.

When `--allowed-buckets` is set, the server hides and refuses credential-management tools, whole-site replication actions, cluster-wide mutations (IAM/policy/group writes, KMS key & service mutations, server config writes, rebalance/pool/decommission mutations, tier/target/switch/plugin/batch mutations, OIDC/IDP/delegation writes), and cross-bucket metadata reads (`admin_cluster_usage`, `admin_top_locks`, `admin_site_replication_status`/`metainfo`, `admin_list_remote_targets`, `admin_list_notification_subscriptions`, `admin_tier_deletion_check`, `admin_get_kms_key`, `admin_kms_rekey_status`, `admin_evaluate_account_permissions`, pool/MRF/ILM/delegation listings). Bucket-optional tools (`admin_export_bucket_metadata`, `admin_get_gateway_key_inventory`, `admin_flush_object_data_cache`, `admin_heal`) require an explicit allowed `bucket_name`.

### `admin_server_info`

Server identity and counters: mode, deployment ID, bucket/object/version/delete-marker counts, and usage. Each statistic reported as unavailable by RustFS is shown as `unavailable`, not zero. A measured zero is still shown as `0`; the raw JSON includes the server's error details.

**Parameters:** none

### `admin_storage_info`

Storage pools and drives: total, online, and offline drives with capacity.

**Parameters:** none

### `admin_cluster_usage`

Cluster-wide usage from the usage snapshot: total capacity, used bytes, object totals, and the per-bucket breakdown. Buckets without usage in the snapshot appear separately from measured buckets with zero objects.

**Parameters:** none

The object subtotal is reported by the server; it is not recomputed from the displayed rows. Where the server supplies them, completed-scan estimates and initial scan progress are listed separately and are not included in that subtotal. A bucket with recorded usage, including a recorded zero, takes precedence over advisory scan data. Buckets without usable values remain unmeasured.

### `admin_runtime_capabilities`

The capabilities the server advertises (observability, profiling, replication, diagnostics, storage classes), by name and status.

**Parameters:** none

### `admin_bucket_usage`

Shows scanner-cached usage, not a live inventory. Coverage counts sets that supplied a matching cached bucket/prefix entry; a nonreporting set is not necessarily offline. With no matching entries, usage is unavailable, even if raw totals are zero. When available, the newest bucket cache update is shown in Unix seconds; it is not a freshness guarantee for every set. Compaction, partial attribution, and the entry limit can all leave the child breakdown incomplete even when aggregate usage is available.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket to inspect (subject to `--allowed-buckets`)
- `prefix` (string, optional): Scope the usage to a prefix, e.g. `reports/2026/`
- `max_entries` (number, optional): Cap on the per-prefix entries returned (default 1000, max 10000)

### `admin_account_info`

Who the configured credentials belong to: access key, identity type, admin status, attached policies, and groups.

**Parameters:** none
---

## Admin IAM (RustFS, behind --enable-admin)

Twenty-seven tools manage the IAM surface through the RustFS admin API (users, groups, canned policies, service accounts, access keys, the builtin policy-entity mappings, and the whole-state export/import). Like the observability tools they are hidden and refused without `--enable-admin`, need admin-grade credentials and the `--endpoint-url` of the RustFS listener, and render the raw JSON alongside the curated fields. A user without an attached policy can do nothing: create with `admin_add_user`, then attach with `admin_set_user_policy`. When `--allowed-buckets` is configured, the server hides and refuses `admin_add_user`, `admin_set_user_secret_key`, `admin_add_service_account`, `admin_update_service_account`, `admin_export_iam`, and `admin_import_iam` because they issue, change, or expose credentials usable outside the MCP bucket allowlist.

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
- `provider` (string, optional): `ldap` or `openid` to query that provider's bulk route instead of the provider-agnostic one; the caller needs the users-listing permission when `all` is set

### `admin_list_builtin_policy_entities`

Report the builtin IDP's user-policy-group bindings: which policies a user has attached and which groups it belongs to (with each group's own policies), which policies a group carries, and which users and groups a policy is bound to. Read-only; every dimension can be filtered, and the answer renders the raw mapping JSON alongside the counts.

**Parameters:**

- `users` (array of string, optional): Builtin IAM users to report policy and group mappings for
- `groups` (array of string, optional): Builtin IAM groups to report policy mappings for
- `policies` (array of string, optional): Policy names to report user and group bindings for

The filters are optional: an unfiltered call goes out without a query, and the server answers the `policyMappings` of every bound policy. Blank entries inside a filter are refused; every remaining entry becomes its own `user=`, `group=`, or `policy=` query parameter.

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

Export the whole IAM state as a ZIP archive saved to a local file: policies, users with their secret keys, groups, service accounts, and the policy mappings. The client checks the ZIP signature, enforces a 256 MiB download limit, and replaces the destination atomically after writing and syncing the temporary file. It refuses a destination that is a symbolic link. On Unix the new file has owner-only permissions (`0600`, subject to a more restrictive umask), including when replacing a file with broader permissions. The tool writes to the local filesystem, so `--read-only` hides and refuses it. A configured `--allowed-buckets` also hides and refuses it.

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

Eleven tools (eight detailed below plus `admin_quota_check`, `admin_quota_migration`, and `admin_list_notification_subscriptions` in [v0.9.5 additions](#admin-parity-completion-19-tools)) manage the bucket-level server settings through the RustFS admin API: hard quotas with their statistics, and the lists the replication, notification, and lifecycle tools point into. Like the other admin tools they are hidden and refused without `--enable-admin`, need admin-grade credentials and the `--endpoint-url` of the RustFS listener, and render the raw JSON alongside the curated fields. The tools naming a bucket accept only names the storage accepts as bucket names (3-63 lowercase letters, digits, hyphens, or dots, starting and ending with a letter or digit) and refuse anything else before a request is signed.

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

### `admin_inspect_object`

Fetch the raw stored bytes of one object through the RustFS admin inspect-data route (`GET /rustfs/admin/v3/inspect-data`) and write them to a local file, for diagnosing objects the S3 read path renders oddly. The backend answers `application/octet-stream` and caps the transfer at 64 MiB; it needs the `InspectData` admin permission scoped to the bucket and object and, for SSE-KMS-encrypted objects, additionally `kms:Decrypt`. Reserved system bucket names are refused server-side.

**Parameters:**

- `bucket_name` (string, required): Name of the S3 bucket that holds the object
- `object_key` (string, required): Key of the object to inspect (its stored bytes are fetched, up to 64 MiB)
- `file_path` (string, required): Local file path to write the raw bytes to. An existing file is atomically replaced only after the transfer completes.

⚠️ **Note:** This tool writes the local `file_path`, so a `--read-only` server hides and refuses it.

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

### `admin_realtime_metrics`

Collect a bounded sample of live metrics from the streaming realtime route (`GET /rustfs/admin/v3/realtime`): the server emits exactly one frame per interval tick, marks the last one `"final": true`, and ends the stream by itself, so one call never runs longer than its sample window. Optional `hosts` and `disks` arguments scope the collection; `by_disk` and `by_host` add per-drive and per-host breakdowns to every frame.

**Parameters:**

- `hosts` (optional, string or null) — Comma-separated host names to scope the collection to (default: every host)
- `disks` (optional, string or null) — Comma-separated drive paths to scope the collection to (default: every drive)
- `interval_secs` (optional, integer or null) — Seconds between the sampled frames, 1-30 (default 3)
- `samples` (optional, integer or null) — Number of frames to collect, one per interval tick, 1-120; samples times interval_secs must stay within 60 seconds, so one tool call can never hang for minutes (default 1)
- `by_disk` (optional, boolean or null) — Set true to add a per-drive breakdown to every frame
- `by_host` (optional, boolean or null) — Set true to add a per-host breakdown to every frame

Under `--read-only` this tool stays served (with `--enable-admin` set). The answer reports collected versus requested samples, a per-sample final flag next to the aggregated host and drive counts, and the raw frames as one JSON array; a blank or keepalive line never becomes a sample. Under `--allowed-buckets` the tool is refused outright: the site-wide response can include metadata for buckets outside the allowlist.

### `admin_trace`

Collect a bounded sample of the server trace stream (`GET /rustfs/admin/v3/trace`), which never ends by itself: the MCP tool reads for a limited duration (1-30 seconds, default 10) and stops early at a record cap (default 500, at most 2000), reporting whether the cap or the deadline stopped the collection. Only the heal and scanner trace classes are honored server-side (`kind`: heal, scanner, or all); an optional `filter` regular expression is passed through percent-encoded. The stream's keepalive lines are skipped, and a line that is not valid JSON is counted as malformed instead of failing the collection. Records are only ever read, never filtered by content.

**Parameters:**

- `kind` (optional, string or null) — Trace class to stream: heal, scanner, or all (default all; the server only carries heal and scanner events on the stream)
- `filter` (optional, string or null) — Regular expression the streamed records must match (passed to the server as filter=)
- `duration_secs` (optional, integer or null) — How long to read the stream, 1-30 seconds (default 10)
- `max_records` (optional, integer or null) — Record cap that stops the collection early, 1-2000 (default 500)

Under `--read-only` this tool stays served (with `--enable-admin` set). Under `--allowed-buckets` the tool is refused outright for the same site-wide reason as `admin_realtime_metrics`.

## Admin Ops — Heal, Rebalance & Pools (RustFS, behind --enable-admin)

Twenty-three tools (fifteen detailed below plus eight pool-decommission, reload, and cluster MRF tools in [v0.9.5 additions](#admin-cluster-ops-additions-14-tools)) drive the RustFS operations surface: erasure heals, pool rebalancing, pool decommission, and the pool maintenance / preflight workflow. Like the other admin tools they are hidden and refused without `--enable-admin`, need admin-grade credentials and the `--endpoint-url` of the RustFS listener, and render the raw JSON alongside the curated fields. Among the fifteen tools detailed below, eight read and seven change cluster state (including `admin_pools_config_check` and `admin_pools_preflight`, which record maintenance bookkeeping). Service stop/restart/freeze actions remain unexposed.

### `admin_heal`

Start a heal scan that repairs damaged or missing object shards (erasure repairs, bit rot). The tool defaults to a **dry run** that reports what would be repaired without writing anything; set `dry_run: false` to apply repairs. With a bucket and a nonempty `prefix`, the default `recursive: false` heals one exact object key. Set `recursive: true` to scan objects under that prefix. A bucket without a prefix is healed recursively regardless of the flag. A heal of the whole cluster requires `recursive: true` or a `pool`/`set` pair naming one erasure set — anything narrower is refused locally before a request is signed. A `prefix` without a `bucket_name` is refused too: ignoring it would widen the repair to the whole cluster. On a server started with `--allowed-buckets`, a bucket-less (cluster or erasure-set) heal is refused outright — it would repair data outside the allowlist. Cluster-wide scans are heavy: prefer a bucket scope. The backend admits, merges, or refuses concurrent scans (`SlowDown` / `OperationAborted` name the reason); `force_start` asks for a new scan despite an overlapping one. The answer is the backend's admission receipt for the heal task (it carries the task token RustFS assigned) — the inspection and repairs run in the background, and a dry run is recorded as such rather than performed in the call; `admin_background_heal_status` shows the cluster-level progress. Per-task status queries and cancels on the heal route are not exposed here.

**Parameters:**

- `bucket_name` (string, optional): Bucket to heal; omit for a cluster-wide heal (which then needs `recursive: true`, or `pool` + `set`)
- `prefix` (string, optional): Exact object key by default, or an object prefix when `recursive: true`; refused without a `bucket_name`
- `dry_run` (boolean, default `true`): Report without writing; set `false` to apply repairs
- `recursive` (boolean, default `false`): With a nonempty `prefix`, scan by prefix instead of selecting one exact object key. Bucket-only heals are always recursive. Required for a cluster heal without pool/set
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

List the legacy (unverified-generation) MRF responsibilities the answering node still holds, with checkpoint owner/sequence and the held / generation-unknown / incarnation-changed / operator-accepted counts. For cluster-wide MRF responsibility listing, detail inspection, and control actions (`refresh`, `recheck`, `acceptUnverifiedRisk`), see [Admin Cluster Ops Additions](#admin-cluster-ops-additions-14-tools).

**Parameters:**

- `cursor` (string, optional): UUID cursor from the previous page's `next_cursor`
- `limit` (integer, optional): Entries per page (1–256)

**Backend notes:** `GET /rustfs/admin/v4/heal/mrf/responsibilities`.

### `admin_heal_replacement_recovery_status`

Show what the cluster knows about shards left behind after disk replacement: the per-survivor-disk local snapshot, the local blocked generations (`localBlocked`) with reasons, local recovery diagnostics, and the merged cluster records.

`cluster.definitive: true` means the server had a complete topology, received a definitive snapshot from every expected node, and found no conflicting recovery records when merging them. It does **not** certify that a replacement generation completed. Check the generation's own state and verification fields. On backends that report `transferred`, that state indicates a handoff to a successor, not completion; follow the `successorTaskId` record. If `cluster.definitive` is false, check `cluster.reason` in the raw response.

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

List the storage pools with their status, usage fraction, and decommission or rebalance state. This report covers the cluster and requires an unrestricted bucket scope.

**Parameters:** none

**Backend notes:** `GET /rustfs/admin/v3/pools/list`.

### `admin_pools_status`

Show one storage pool’s endpoint, total/current/used size, availability, decommission information, and rebalance state. Query by endpoint name or, with `by_id: true`, by zero-based index. Omit `pool` to get the same overview as `admin_pools_list`. This report requires an unrestricted bucket scope.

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

Eleven tools (ten detailed below plus `admin_get_config` in [v0.9.5 additions](#admin-parity-completion-19-tools)) manage the server configuration through the RustFS admin API: reading and changing settings per subsystem, the help the server publishes for them, the config history the server records before every change, and the deployment-wide storage-unit preference. Like the other admin tools they are hidden and refused without `--enable-admin`, need admin-grade credentials and the `--endpoint-url` of the RustFS listener, and render the raw answer (JSON or config lines) alongside the curated fields, cut at 64 KiB with a notice.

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

### `admin_get_storage_units`

Show the deployment-wide storage-unit preference: `binary` (1024-based, KiB/MiB/GiB) or `decimal` (1000-based, kB/MB/GB). The answer also reports `can_update` — whether the current credentials carry the `ConfigUpdate` permission the setter needs. Any authenticated admin-grade credential can read the preference itself.

**Parameters:** none

### `admin_set_storage_units`

Set the deployment-wide storage-unit preference that console capacity displays use: `binary` (1024-based KiB/MiB/GiB) or `decimal` (1000-based kB/MB/GB). The setting persists cluster-wide and takes `ConfigUpdate` permission; on RustFS, a topology change in progress can make the write fail with a retryable service-unavailable answer — the tool reports it instead of retrying. Setting the mode that is already active succeeds unchanged (idempotent).

**Parameters:**

- `mode` (string): `binary` (1024-based KiB/MiB/GiB) or `decimal` (1000-based kB/MB/GB), case-insensitive

---

## Admin KMS (RustFS, behind --enable-admin)

Thirty-one tools (fifteen key-management tools detailed below plus sixteen service lifecycle, configuration, rekey, and backup/restore tools in [v0.9.5 additions](#admin-kms-operations-additions-16-tools)) manage KMS through the RustFS admin API. Like the other admin tools they are hidden and refused without `--enable-admin`, need admin-grade credentials and the `--endpoint-url` of the RustFS listener, and render the raw JSON alongside the curated fields. Under `--read-only`, only the read-only KMS tools are served. Filter values (`status`, `usage`, `key_usage`, `key_spec`) are checked against the spellings the backend accepts before a request is signed.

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

Eighteen tools (thirteen detailed below plus five tier inspection/management tools in [v0.9.5 additions](#admin-parity-completion-19-tools)) manage where objects and logs leave the cluster through the RustFS admin API: the remote storage tiers lifecycle rules transition cold objects to, the remote replication targets bucket replication rules point at with their metrics and backlogs, and the notification and audit target instances. Like the other admin tools they are hidden and refused without `--enable-admin`, need admin-grade credentials and the `--endpoint-url` of the RustFS listener, and render the raw JSON alongside the curated fields. Every tool that takes credentials or target settings sends them to the server once and never echoes them back. The tools naming a local bucket validate the name before a request is signed; the replication diff and MRF tools read the server's aggregate JSON envelope so the answer stays one document.

### `admin_add_tier`

Add a remote storage tier that lifecycle `Transition` rules move cold objects to. The server requires an uppercase tier name and refuses a non-empty remote tier unless `force` is set. MCP hides and refuses `admin_add_tier` when `--allowed-buckets` is configured because tier creation changes cluster-wide configuration.

**Parameters:**

- `tier_type` (string): Remote tier type: `minio`, `s3`, `r2`, `wasabi`, `rustfs`, `aliyun`, `tencent`, `huaweicloud`, `azure`, or `gcs`
- `name` (string): Tier name (UPPERCASE, e.g. `WARM-MINIO`)
- `endpoint` (string): Endpoint of the remote storage service
- `tier_bucket` (string): Bucket on the remote service that receives the transitioned objects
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

Use these tools to query and recover site replication, which mirrors buckets, IAM policies, users, groups, and ILM expiry rules between RustFS deployments. Like the other admin tools they are hidden and refused without `--enable-admin`, need admin-grade credentials and the `--endpoint-url` of the RustFS listener, and render the raw JSON alongside the curated fields. The resync and repair tools act across the whole site, so a server configured with `--allowed-buckets` hides and refuses both. See [Admin Cluster Ops Additions](#admin-cluster-ops-additions-14-tools) for topology changes and service-account rotation.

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

Twenty-two tools (nineteen detailed below plus `admin_set_bucket_durability`, `admin_delete_bucket_durability`, and `admin_put_hourly_lifecycle` in [v0.9.5 additions](#admin-parity-completion-19-tools)) run bucket-level maintenance and migration through the RustFS admin API: metadata export and import, orphaned-bucket recovery, per-bucket durability and ETag-algorithm settings, on-demand migration (source configuration, configuration read-back, status, backfill control and checkpoint, configuration removal), integrity inspection and jobs, and the hourly lifecycle rules. Like the other admin tools they are hidden and refused without `--enable-admin`, need admin-grade credentials and the `--endpoint-url` of the RustFS listener, and render the raw JSON alongside the curated fields. The tools naming a bucket accept only names the storage accepts as bucket names (3-63 lowercase letters, digits, hyphens, or dots, starting and ending with a letter or digit) and refuse anything else before a request is signed; UUID parameters (incarnation ids, job ids) are checked locally too. Under `--read-only`, only the read tools are served.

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

### `admin_get_on_demand_migration`

Read the on-demand migration configuration the server has saved for one bucket. The answer carries the redacted configuration (credentials the server masks) and the updated-at stamp. A 404 can mean the bucket does not exist or that no on-demand migration is configured for it; the tool says both rather than reporting a bare failure.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket to read

### `admin_on_demand_backfill_status`

Show the recorded checkpoint of the bucket's on-demand backfill job: job id, state, the listed / enqueued / pulled / skipped / failed counters, pulled bytes, and the updated-at stamp. Start or cancel the job with `admin_on_demand_backfill`; this tool only reports what the server has recorded. A 404 can mean the bucket does not exist (`NoSuchBucket`) or that no backfill job has started yet (`NoSuchBackfillJob` — possible even when a migration is configured).

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket whose backfill checkpoint is read

### `admin_delete_on_demand_migration`

Remove the bucket's on-demand migration configuration. Objects already pulled stay in the bucket and the external source is untouched; after the removal, keys are served as ordinary (missing) objects. `confirm_bucket` must repeat `bucket_name` exactly so the removal cannot run on the wrong bucket. Idempotent on the server: the removal answers success even when nothing is configured; only a missing bucket returns 404.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket whose on-demand migration configuration is removed
- `confirm_bucket` (string): Repeat `bucket_name` exactly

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

Show the hourly lifecycle rules of one bucket: per-rule id, status, hours, and prefix filter, plus the configuration revision. On RustFS servers with hourly lifecycle support, enabled rules make matching objects eligible for expiration after the configured age in hours from their last modification. The scanner executes expiration asynchronously; it is not a fixed hourly deletion schedule. These rules are separate from standard S3 lifecycle rules.

**Parameters:**

- `bucket_name` (string): Name of the S3 bucket

---

## v0.9.5 Admin Additions (behind `--enable-admin`)

All 125 tools added in `v0.9.5` require `--enable-admin`. See the [MCP parameter reference](#v095-admin-tool-parameters) for inputs and operation-specific requirements.

### Admin Parity Completion (19 Tools)

- `admin_get_config` (`GET /rustfs/admin/v3/config`, read-only): Export full server configuration text (secrets redacted by server).
- `admin_set_bucket_durability` (`PUT /rustfs/admin/v3/bucket-durability/{bucket}`, write, bucket-scoped): Set per-bucket durability mode (`strict`, `file-sync`, `relaxed`, `none`).
- `admin_delete_bucket_durability` (`DELETE /rustfs/admin/v3/bucket-durability/{bucket}`, write, bucket-scoped): Clear bucket durability override back to cluster default.
- `admin_put_hourly_lifecycle` (`PUT /rustfs/admin/v4/buckets/{bucket}/lifecycle/hourly`, write, bucket-scoped): Replace hourly lifecycle rules with SigV4-signed `If-Match` revision guard.
- `admin_get_tier` (`GET /rustfs/admin/v3/tier/{tier}`, requires an unrestricted, read-write admin session): Inspect a remote tier and verify connectivity. RustFS writes and removes a temporary object during verification.
- `admin_edit_tier` (`POST /rustfs/admin/v3/tier/{tiername}`, write, requires an unrestricted bucket scope): Rotate a static access/secret key pair or set base64-encoded GCS service account credentials.
- `admin_tier_deletion_check` (`GET /rustfs/admin/v3/tier/{tier}/deletion-check`, read-only): Check whether a remote tier can be safely deleted.
- `admin_tier_cleanup_retry` (`POST /rustfs/admin/v3/tier/{tier}/cleanup-retry`, write, requires an unrestricted bucket scope): Retry failed remote tier cleanup tasks.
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

- **Pool Decommission & Reload:** `admin_pools_decommission_status` (read-only, requires an unrestricted bucket scope), `admin_pools_decommission_start`, `admin_pools_decommission_cancel`, `admin_pools_decommission_clear`, `admin_pools_reload`
- **Site Replication Topology:** `admin_site_replication_add`, `admin_site_replication_edit`, `admin_site_replication_remove`, `admin_site_replication_remove_capabilities` (read-only), `admin_site_replication_state_edit`, `admin_site_replication_rotate_service_account`
- **Heal MRF Cluster Responsibilities:** `admin_heal_mrf_cluster_responsibilities` and `admin_heal_mrf_cluster_responsibility_detail` (read-only, require an unrestricted bucket scope), `admin_heal_mrf_cluster_responsibility_action`

---

## Admin Scanner & ILM Operations (RustFS, behind `--enable-admin`)

Transition job status, transaction reconciliation status, and recovery record and export reads require an unrestricted bucket scope.

- **Scanner:** `admin_scanner_status` (`GET /v3/scanner/status`, read-only), `admin_scanner_reset_cycle_state` (`POST /v3/scanner/cycle-state/reset`), `admin_scanner_reset_usage_state` (`POST /v3/scanner/usage-state/reset`), `admin_scanner_usage_recovery_intent` (`GET /v3/scanner/usage-state/recovery-intents/{intent_id}`, read-only).
- **ILM Expiry & Transition:** `admin_ilm_expiry_status` (`GET /v3/ilm/expiry/status`, read-only), `admin_ilm_transition_run` (`POST /v3/ilm/transition/run`, bucket-scoped), `admin_ilm_transition_job_status` (`GET /v3/ilm/transition/jobs/{job_id}`, read-only), `admin_ilm_transition_job_cancel` (`DELETE /v3/ilm/transition/jobs/{job_id}`), `admin_ilm_transition_reconcile_status` (`GET /v3/ilm/transition/reconcile/{transaction_id}`, read-only), `admin_ilm_transition_reconcile` (`POST /v3/ilm/transition/reconcile/{transaction_id}`), `admin_ilm_transition_state_reconcile_status` (`GET /v3/ilm/transition/state/reconcile`, read-only, bucket-scoped), `admin_ilm_transition_state_reconcile` (`POST /v3/ilm/transition/state/reconcile`, bucket-scoped), `admin_ilm_list_recovery_records` (`GET /v3/ilm/recovery/records`, read-only), `admin_ilm_get_recovery_record` (`GET /v3/ilm/recovery/records/{control_id}`, read-only), `admin_ilm_action_recovery_record` (`POST /v3/ilm/recovery/records/{control_id}`), `admin_ilm_get_recovery_export` (`GET /v3/ilm/recovery/exports/{export_id}`, read-only).

---

## Admin OIDC & External IDP (RustFS, behind `--enable-admin`)

- **OIDC:** `admin_list_oidc_providers` (`GET /v3/oidc/providers`, read-only), `admin_get_oidc_config` (`GET /v3/oidc/config`, read-only), `admin_put_oidc_config` (`PUT /v3/oidc/config/{provider_id}`), `admin_delete_oidc_config` (`DELETE /v3/oidc/config/{provider_id}`), `admin_validate_oidc_config` (`POST /v3/oidc/validate`, unavailable with `--read-only` or `--allowed-buckets`).
- **External IDP & Token Revocation:** `admin_list_idp_configs` (`GET /v3/idp-config/{idp_type}`, read-only), `admin_get_idp_config` (`GET /v3/idp-config/{idp_type}/{name}`, read-only), `admin_put_idp_config` (`PUT /v3/idp-config/{idp_type}/{name}`), `admin_delete_idp_config` (`DELETE /v3/idp-config/{idp_type}/{name}`), `admin_revoke_tokens` (`POST /v3/revoke-tokens/{user_provider}`).
- **LDAP Service Accounts & Policy Bindings:** `admin_idp_ldap_add_service_account` (`PUT /v3/idp/ldap/add-service-account`), `admin_idp_ldap_list_access_keys` (`GET /v3/idp/ldap/list-access-keys`, read-only), `admin_idp_ldap_list_policy_entities` (`GET /v3/idp/ldap/policy-entities`, read-only), `admin_idp_ldap_policy_action` (`POST /v3/idp/ldap/policy/{operation}`), `admin_attach_builtin_policy` (`POST /v3/idp/builtin/policy/attach`), `admin_detach_builtin_policy` (`POST /v3/idp/builtin/policy/detach`).

---

## Admin Account, Permissions & MFA (RustFS, behind `--enable-admin`)

- `admin_is_admin` (`GET /v3/is-admin`, read-only): Check whether the current credentials have administrator privileges.
- `admin_evaluate_account_permissions` (`POST /v4/account/permissions`, read-only): Evaluate effective IAM permissions for 1–128 action/resource checks. The checks can address resources across buckets, so the tool requires an unrestricted bucket scope.
- `admin_change_own_password` (`POST /v3/account/password`, write, blocked under `--allowed-buckets`): Rotate the authenticated account password (redacted in `Debug`).
- `admin_get_account_mfa` (`GET /v3/account/mfa`, read-only): Inspect the caller MFA enrollment status.
- `admin_get_user_mfa` (`GET /v3/user/mfa`, read-only): Inspect a user MFA status by `access_key`.
- `admin_reset_user_mfa` (`DELETE /v3/user/mfa`, write, blocked under `--allowed-buckets`): Break-glass admin MFA reset for a user.

---

## Admin Plugin Delegations & Object ZIP Downloads (RustFS, behind `--enable-admin`)

- **Plugin Delegations** (require an unrestricted bucket scope): `admin_create_plugin_delegation` (`POST /v3/plugin-delegations`), `admin_get_plugin_delegation` (`GET /v3/plugin-delegations/{id}`, read-only), `admin_revoke_plugin_delegation` (`POST /v3/plugin-delegations/{id}/revoke`), `admin_submit_plugin_delegation_job` (`POST /v3/plugin-delegations/{id}/submit`), `admin_query_plugin_delegation_runs` (`POST /v3/plugin-delegations/{id}/runs/query`, read-only), `admin_plugin_delegation_runs_history` (`POST /v3/plugin-delegations/{id}/runs/history`, read-only), `admin_plugin_delegation_runs_page` (`POST /v3/plugin-delegations/{id}/runs/page`, read-only), `admin_cancel_plugin_delegation_run` (`POST /v3/plugin-delegations/{id}/runs/cancel`), `admin_replay_plugin_delegation_run` (`POST /v3/plugin-delegations/{id}/runs/replay`).
- **Object ZIP Downloads:** `admin_create_object_zip_download` (`POST /v3/object-zip-downloads`, bucket-scoped), `admin_download_object_zip` (`GET /v3/object-zip-downloads/{id}.zip?token=...`, checks for an `application/zip` response and saves the ZIP atomically, unavailable with `--read-only` or `--allowed-buckets`).

---

## Admin Iceberg / S3 Tables REST Catalog (RustFS, behind `--enable-admin`)

All 46 tools in this chapter (45 `admin_iceberg_*` tools plus `admin_list_table_buckets`) require `--enable-admin`. With `--allowed-buckets` configured, the warehouse must be allowed when supplied, and `admin_list_table_buckets` is unavailable because its listing is site-wide. The same check applies to `s3://`, `s3a://`, and `s3n://` locations in table and view creation (including properties), table registration, and table commits (including nested `updates` and the legacy `new_metadata_location`).

- **Catalog Config & Warehouses (5):** `admin_iceberg_get_config` (read-only), `admin_iceberg_get_warehouse` (read-only), `admin_list_table_buckets` (read-only; probes the served per-warehouse read), `admin_iceberg_create_warehouse`, `admin_iceberg_delete_warehouse`.
- **Catalog Backup & Restore (7):** `admin_iceberg_get_table_directory_status` (read-only), `admin_iceberg_create_catalog_backup`, `admin_iceberg_export_catalog_backup`, `admin_iceberg_import_catalog_backup`, `admin_iceberg_prepare_catalog_backup_object`, `admin_iceberg_restore_catalog_backup`, `admin_iceberg_backfill_warehouse_index`.
- **Table Catalog Repair (4):** `admin_iceberg_export_table_catalog` (read-only), `admin_iceberg_recover_table_catalog`, `admin_iceberg_rollback_table_catalog`, `admin_iceberg_update_table_metadata_location`.
- **External Catalog Bridge (3):** `admin_iceberg_get_external_catalog_bridge` (read-only), `admin_iceberg_put_external_catalog_bridge`, `admin_iceberg_sync_external_catalog`.
- **Table Credentials (1):** `admin_iceberg_get_table_credentials` (mints credentials; a GET route that is not read-only and is unavailable under `--allowed-buckets` and `--read-only`).
- **Maintenance Runs (3):** `admin_iceberg_run_table_maintenance`, `admin_iceberg_get_table_maintenance_job` (read-only), `admin_iceberg_get_table_maintenance_scheduler` (read-only).
- **Namespaces (5):** `admin_iceberg_list_namespaces` (read-only), `admin_iceberg_create_namespace`, `admin_iceberg_get_namespace` (read-only), `admin_iceberg_update_namespace_properties`, `admin_iceberg_delete_namespace`.
- **Tables & Views (11):** `admin_iceberg_list_tables` (read-only), `admin_iceberg_create_table`, `admin_iceberg_get_table` (read-only), `admin_iceberg_commit_table`, `admin_iceberg_delete_table`, `admin_iceberg_rename_table`, `admin_iceberg_register_table`, `admin_iceberg_list_views` (read-only), `admin_iceberg_create_view`, `admin_iceberg_get_view` (read-only), `admin_iceberg_delete_view`.
- **Refs, Metadata & Maintenance/Diagnostics (7):** `admin_iceberg_list_table_refs` (read-only), `admin_iceberg_put_table_ref`, `admin_iceberg_delete_table_ref`, `admin_iceberg_get_table_metadata_location` (read-only), `admin_iceberg_get_table_maintenance_config` (read-only), `admin_iceberg_put_table_maintenance_config`, `admin_iceberg_get_table_diagnostics` (read-only).

**Warehouse-level catalog backup and restore.** The operator flow is: create a backup with `admin_iceberg_create_catalog_backup`, move it off-cluster with `admin_iceberg_export_catalog_backup` (raw JSON artifact written to a local file), bring it back with `admin_iceberg_import_catalog_backup` (the local file travels as the request body), and put it live again with `admin_iceberg_restore_catalog_backup`. Large objects can instead be staged individually with `admin_iceberg_prepare_catalog_backup_object` from local files. Size caps: a backup artifact is at most 64 MiB on export and import (the request body itself is capped at 64 MiB), and one prepared object carries at most 16 MiB of decoded data inside a request body of at most 24 MiB. Create, import, and prepare are idempotent: the same backup ID with identical content answers `ALREADY_PRESENT`, different bytes under one backup ID are refused with 409. Restore is destructive — it overwrites the warehouse's live catalog entries — so it requires `confirm_table_bucket` to repeat the warehouse name exactly, and the server refuses a differing catalog unless the request carries `allow_replace: true`; retries stay idempotent when they reuse the same `restore_id` (they answer `ALREADY_RESTORED`). While a restore is in progress the server refuses backup, import, and prepare with 503 (busy), and preparing another object for the same backup ID stays allowed. Every write route (and the index backfill) requires the warehouse to be table-enabled (`admin_iceberg_create_warehouse`): until then the server answers 400 InvalidRequest ("bucket X is not table-enabled") — the directory status read included.

**Table catalog repair.** Three table-level routes repair one table's commit state. `admin_iceberg_export_table_catalog` answers the table's catalog entry as JSON (tombstones included) — it writes no local file. `admin_iceberg_recover_table_catalog` re-finalizes the commit bookkeeping after an interrupted writer; it is idempotent and safe to re-run. `admin_iceberg_rollback_table_catalog` is destructive to the metadata pointer only: it moves the pointer back to a known metadata-location and version token, abandoning later commits at the catalog level without deleting data files. `admin_iceberg_update_table_metadata_location` is the compare-and-swap variant: it applies only while the given version token still names the table's current metadata, and answers 409 COMMIT_FAILED otherwise — including when the same idempotency key is reused with different content. Rollback and the metadata-location update carry the optional `idempotency_key` (a canonical 36-character hyphenated UUID, refused otherwise) both as the Iceberg REST `Idempotency-Key` header and as the `idempotency-key` body field, like `admin_iceberg_create_table` does.

**External catalog bridge.** RustFS can track a table's twin in an external catalog: Polaris, Glue, DLF, or Hive Metastore. `admin_iceberg_get_external_catalog_bridge` reads whether a bridge is configured, which catalogs the server supports importing from, and each capability's reason. `admin_iceberg_put_external_catalog_bridge` configures the bridge; the identity string fields are capped at 512 characters without `/`, `\`, or control characters, and the `policy_mode`, `credential_mode`, and `sync_mode` fields must be exactly `rustfs-authoritative`, `rustfs-table-credentials`, or `manual`. `admin_iceberg_sync_external_catalog` points the table at metadata the external catalog knows: with both `expected_version_token` and `expected_metadata_location` given, the server commits compare-and-swap against the current pointer; with both absent, it registers the table. The tool refuses a half-given pair locally before anything is sent.

**Table credentials.** `admin_iceberg_get_table_credentials` loads the temporary storage credentials (S3 access key, secret key, and session token) an Iceberg REST client uses to read and write one table. It is a GET route that mints credentials: under `--read-only` it is hidden and refused like a write, and it is unavailable while `--allowed-buckets` is set because the credentials can be used independently of the allowlist. The secrets appear only in the tool answer and are never written to disk or logged; with the server's default configuration credential vending is unsupported and the answer says so with an empty `storage-credentials` list.

**Maintenance runs.** `admin_iceberg_run_table_maintenance` plans (dry-run, the default) or runs one table's metadata maintenance: retain recent metadata files, delete planned files, expire snapshots, and compact. At most one of `delete`, `commit_snapshot_expiration`, and `commit_compaction` may be true per run, `commit_compaction` requires a `compaction` plan, and every committing or deleting run requires `confirm: true` — all refused locally before a request is sent. `admin_iceberg_get_table_maintenance_job` reads a run's report by job UUID or the alias `current` or `latest` (a missing job answers 400 "maintenance job not found"), and `admin_iceberg_get_table_maintenance_scheduler` reads the table's scheduler report: status, configuration source, background/worker/delete switches, retries, quarantine, audit timeline, and recommended actions.

---

## v0.9.5 Admin Tool Parameters

Field names and types below match the MCP input schemas. A nested field is required only when its containing object is supplied.

### Admin Parity Completion

#### `admin_get_config`

Export the full server configuration as plain-text directive lines (one subsystem/target per line. Sensitive values are masked as *redacted*). Complements admin_set_config.

**Parameters**

This tool takes no arguments.

#### `admin_set_bucket_durability`

Set the durability tier override of one bucket (strict, file-sync, relaxed, or none). System buckets cannot carry an override.

**Parameters**

- `bucket_name` (required, string) — Name of the S3 bucket to configure
- `mode` (required, string) — Durability override tier: strict, file-sync, relaxed, or none (system buckets cannot carry an override)

#### `admin_delete_bucket_durability`

Clear the durability tier override of one bucket so it inherits the process-wide durability mode again.

**Parameters**

- `bucket_name` (required, string) — Name of the S3 bucket

#### `admin_put_hourly_lifecycle`

Replace the hourly lifecycle expiration rules of one bucket using optimistic concurrency (expected_revision UUID from admin_get_hourly_lifecycle, sent in the signed If-Match header). Pass an empty rules list to clear all hourly rules.

**Parameters**

- `bucket_name` (required, string) — Name of the S3 bucket to update
- `expected_revision` (required, string) — Current hourly lifecycle revision UUID returned by admin_get_hourly_lifecycle (sent in the signed If-Match header for optimistic concurrency)
- `rules` (required, array of object) — Complete list of hourly lifecycle rules to store (pass an empty list to clear all hourly rules)
- `rules[].hours` (required, integer) — Expiration age in positive whole hours (1..=2147483647)
- `rules[].id` (required, string) — Unique rule ID (1-255 characters, no control characters, quotes, or backslashes)
- `rules[].status` (required, string) — Rule status: Enabled or Disabled
- `rules[].object_size_greater_than` (optional, integer or null) — Optional minimum object size in bytes (exclusive)
- `rules[].object_size_less_than` (optional, integer or null) — Optional maximum object size in bytes (exclusive)
- `rules[].prefix` (optional, string or null) — Optional key prefix filter (up to 1024 bytes)
- `rules[].tags` (optional, array of object or null) — Optional object tag filters (up to 10 tags with unique keys)
- `rules[].tags[].key` (required, string) — Object tag key (1-128 characters)
- `rules[].tags[].value` (required, string) — Object tag value (up to 256 characters)

#### `admin_get_tier`

Verify connectivity to a remote storage tier and read its configuration. RustFS writes and removes a temporary verification object. This tool requires an unrestricted, read-write admin session.

**Parameters**

- `tier_name` (required, string) — Name of the remote tier (e.g. COLD-S3)

#### `admin_edit_tier`

Rotate or update credentials of an existing remote storage tier using access and secret keys or base64 GCS credentials JSON. Secrets are sent once and never echoed back. This cluster-tier write requires an unrestricted bucket scope.

**Parameters**

- `tier_name` (required, string) — Name of the existing remote tier to update (e.g. COLD-S3)
- `access_key` (optional, string or null) — New access key (S3-compatible, Wasabi, MinIO, RustFS, Aliyun, Tencent, Huawei Cloud, R2, or Azure account name)
- `creds_json_base64` (optional, string or null) — Base64-encoded GCS service account JSON credentials (sent once and never echoed back)
- `secret_key` (optional, string or null) — New secret key (or Azure account key). Sent once and never echoed back

#### `admin_tier_deletion_check`

Run a deletion-safety diagnostic check for one remote storage tier before removing it (reports referencing buckets/rules or pending cleanup).

**Parameters**

- `tier_name` (required, string) — Name of the remote tier (e.g. COLD-S3)

#### `admin_tier_cleanup_retry`

Trigger a retry of deferred free-version cleanup on one remote storage tier. This cluster-tier write requires an unrestricted bucket scope.

**Parameters**

- `tier_name` (required, string) — Name of the remote tier (e.g. COLD-S3)

#### `admin_tier_clear`

Clear ALL remote storage tier configurations from the cluster (requires the server's confirmation_token as the 'rand' query parameter. Optionally set force=true). Destructive cluster-wide operation.

**Parameters**

- `confirmation_token` (required, string) — Server confirmation token required by POST /rustfs/admin/v3/tier/clear (sent as the 'rand' query parameter)
- `force` (optional, boolean or null) — Set true to force-clear tiers even when referenced by lifecycle rules

#### `admin_quota_check`

Dry-run check whether a hypothetical operation (PUT, POST, COPY, DELETE) of operation_size bytes would be allowed under a bucket's quota.

**Parameters**

- `bucket_name` (required, string) — Name of the S3 bucket to check
- `operation_size` (required, integer) — Hypothetical operation size in bytes
- `operation_type` (required, string) — Operation to simulate: PUT, PUTOBJECT, POST, POSTOBJECT, COPY, COPYOBJECT, DELETE, or DELETEOBJECT

#### `admin_quota_migration`

Migrate all buckets whose quota predates the sharded durable reservation protocol (v2) without changing limits or types, returning a per-bucket report.

**Parameters**

This tool takes no arguments.

#### `admin_list_notification_subscriptions`

List all bucket notification subscriptions delivering into a specific notification target (target_type and target_name).

**Parameters**

- `target_name` (required, string) — Name of the target instance, e.g. primary-hook
- `target_type` (required, string) — Target type: notify_webhook, notify_amqp, notify_kafka, notify_mqtt, notify_mysql, notify_nats, notify_postgres, notify_redis, or notify_pulsar (audit targets use the audit_ prefix: audit_webhook, audit_kafka, audit_mqtt, audit_amqp, audit_nats, audit_pulsar)

#### `admin_publish_tls_certificate`

Publish a new server TLS certificate and private key using optimistic concurrency (expected_target_revision from admin_list_tls_certificates and a fresh issuance_id UUID). The listener must run native TLS. The private key is sent once and never echoed back.

**Parameters**

- `certificate_pem` (required, string) — PEM-encoded leaf certificate (and optional chain)
- `expected_target_revision` (required, string) — Expected target_revision from admin_list_tls_certificates for optimistic concurrency
- `issuance_id` (required, string) — Non-nil UUID identifying this certificate issuance
- `private_key_pem` (required, string) — PEM-encoded private key matching the leaf certificate (sent once and never echoed back)
- `resource_id` (optional, string or null) — Target resource ID (defaults to 'server-default')
- `schema_version` (optional, string or null) — Publication schema version (defaults to 'rustfs.tls-publish/v1alpha1')

#### `admin_version_check`

Check the server's current version against the latest known release snapshot (current_version, latest_version, update_available).

**Parameters**

This tool takes no arguments.

#### `admin_list_extension_instances`

List extension instances (configured and running target plugin extensions) with status, operational state, diagnostics, and optional filtering/pagination.

**Parameters**

- `diagnostic_code` (optional, string or null) — Filter by diagnostic code: module_disabled, instance_disabled, environment_managed, mixed_source, not_loaded_in_runtime, or runtime_offline
- `domain` (optional, string or null) — Filter by domain: notify or audit
- `enabled` (optional, boolean or null) — Filter by enabled state: true or false
- `limit` (optional, integer or null) — Maximum number of instances to return
- `marker` (optional, string or null) — Instance id to start listing after (the next_marker of the previous page)
- `q` (optional, string or null) — Substring to match against instance id, plugin id, subsystem, account, or service
- `service` (optional, string or null) — Filter by service, e.g. webhook, kafka, amqp, redis
- `source` (optional, string or null) — Filter by configuration source: config, env, mixed, or runtime
- `status` (optional, string or null) — Filter by status: online or offline

#### `admin_top_locks`

Enumerate the longest-held namespace locks on the server (resource, type, owner, holder count, elapsed time, and remaining TTL).

**Parameters**

- `count` (optional, integer or null) — Maximum number of held locks to return, 1-10000 (default 1000)

#### `admin_force_unlock`

Force-release held namespace locks on one or more resources (each 'bucket/object' or bucket name). Use only to clear wedged locks identified via admin_top_locks.

**Parameters**

- `resources` (required, array of string) — Non-empty list of lock resources to force-release, each as 'bucket/object' or a bucket-only name

#### `admin_obd_info`

Read the on-board diagnostics (OBD) host and storage telemetry via the legacy /v3/obdinfo alias (CPU, memory, OS, process, and per-drive metrics).

**Parameters**

This tool takes no arguments.

#### `admin_speedtest`

Run a server speedtest (optional mode: object, drive, net, or site. Omitting mode runs /v3/speedtest). Drive reports live per-drive throughput and net probes inter-node peers.

**Parameters**

- `mode` (optional, string or null) — Optional speedtest mode: object (default), drive (live per-drive throughput), net (inter-node network probe), or site

### Admin Scanner & ILM Operations

#### `admin_scanner_status`

Show the scanner status (enabled state, freshness, cycle schedule, runtime config, cycle recovery, bitrot, disk I/O budget, data movement pause, backlog, catch-up estimate, and heal observation).

**Parameters**

This tool takes no arguments.

#### `admin_scanner_reset_cycle_state`

Reset the scanner cycle recovery state to trigger a full rescan (mode must be 'full-rescan').

**Parameters**

- `mode` (optional, string or null) — Reset mode to execute. Only 'full-rescan' is accepted by RustFS (default: 'full-rescan')

#### `admin_scanner_reset_usage_state`

Reset the scanner usage state for a full rebuild (mode must be 'full-rebuild'). Set async_mode=true with an idempotency_key to submit an asynchronous durable recovery intent, or omit both for a synchronous reset.

**Parameters**

- `async_mode` (optional, boolean or null) — Set true to submit an asynchronous durable recovery intent (returns 202 with an intent_id). Requires idempotency_key
- `idempotency_key` (optional, string or null) — Idempotency key for async usage state reset. Required when async_mode is true and forbidden when async_mode is false or omitted
- `mode` (optional, string or null) — Reset mode to execute. Only 'full-rebuild' is accepted by RustFS (default: 'full-rebuild')

#### `admin_scanner_usage_recovery_intent`

Check the status of one asynchronous scanner usage-state recovery intent by its 64-character lowercase hex SHA-256 intent_id.

**Parameters**

- `intent_id` (required, string) — 64-character lowercase hexadecimal SHA-256 intent ID returned by an async scanner usage state reset

#### `admin_ilm_expiry_status`

Show the ILM lifecycle expiry status (scanner enabled state, freshness, lifecycle expiry queue/action counters, maintenance control, pause status, and catch-up estimate).

**Parameters**

This tool takes no arguments.

#### `admin_ilm_transition_run`

Trigger a manual ILM transition scan/enqueue run for one bucket (bounded synchronous enqueue_only by default, or async durable job with async_mode=true / mode='async'). Supports prefix, tier, dry_run, pagination markers/continuation_token, max_objects (1..100000), and max_duration_seconds (1..3600).

**Parameters**

- `bucket_name` (required, string) — Name of the S3 bucket to scan for eligible ILM transition objects
- `async_mode` (optional, boolean or null) — Set true to run as a durable background job (returns 202 with job_id). Must not conflict with mode
- `continuation_token` (optional, string or null) — Optional opaque continuation token from a previous truncated run (cannot be combined with marker or version_marker)
- `dry_run` (optional, boolean or null) — Set true to evaluate eligibility without enqueuing or moving objects
- `marker` (optional, string or null) — Optional key marker to resume scanning from (cannot be combined with continuation_token)
- `max_duration_seconds` (optional, integer or null) — Maximum run duration in seconds (1 to 3600)
- `max_objects` (optional, integer or null) — Maximum objects to scan in this run (1 to 100000. Server default 10000)
- `mode` (optional, string or null) — Execution mode: 'enqueue_only' (default synchronous bounded run) or 'async' (durable background job)
- `prefix` (optional, string or null) — Optional object key prefix to scope the manual transition run
- `tier` (optional, string or null) — Optional remote tier name filter
- `version_marker` (optional, string or null) — Optional version marker paired with marker (cannot be combined with continuation_token)

#### `admin_ilm_transition_job_status`

Show the status and progress report of a durable manual ILM transition job by its UUID job_id.

**Parameters**

- `job_id` (required, string) — UUID of the manual ILM transition job, e.g. 7b2e1c5a-9f3d-4a8b-b6c1-2e9f0a7d8e4c

#### `admin_ilm_transition_job_cancel`

Request cancellation of a running durable manual ILM transition job by its UUID job_id.

**Parameters**

- `job_id` (required, string) — UUID of the manual ILM transition job, e.g. 7b2e1c5a-9f3d-4a8b-b6c1-2e9f0a7d8e4c

#### `admin_ilm_transition_reconcile_status`

Inspect an ILM transition transaction for operator reconciliation by its UUID transaction_id.

**Parameters**

- `transaction_id` (required, string) — UUID of the ILM transition transaction, e.g. 7b2e1c5a-9f3d-4a8b-b6c1-2e9f0a7d8e4c

#### `admin_ilm_transition_reconcile`

Apply an operator reconciliation action ('delete_candidate' with remote_version_id, or 'finalize_missing' without remote_version_id) to an ILM transition transaction. Requires confirm=true.

**Parameters**

- `action` (required, string) — Operator reconciliation action: 'delete_candidate' (requires remote_version_id) or 'finalize_missing' (must omit remote_version_id)
- `confirm` (required, boolean) — Must be true to confirm applying the reconciliation action. Use admin_ilm_transition_reconcile_status to inspect without changes
- `transaction_id` (required, string) — UUID of the ILM transition transaction, e.g. 7b2e1c5a-9f3d-4a8b-b6c1-2e9f0a7d8e4c
- `remote_version_id` (optional, string or null) — Exact non-empty remote version ID to delete. Required for 'delete_candidate' and forbidden for 'finalize_missing'

#### `admin_ilm_transition_state_reconcile_status`

Inspect legacy ILM transition state metadata for one exact object version (bucket_name, object_key, and version_id as a non-nil UUID or 'null').

**Parameters**

- `bucket_name` (required, string) — Name of the S3 bucket containing the object
- `object_key` (required, string) — Exact object key to inspect
- `version_id` (required, string) — Exact local version ID: a non-nil UUID or the literal 'null' for an unversioned object

#### `admin_ilm_transition_state_reconcile`

Apply generation-conditional reconciliation to legacy ILM transition state metadata for one exact object version. Requires confirm=true and the source, original_sets, target, and reconciliation_digest returned by admin_ilm_transition_state_reconcile_status.

**Parameters**

- `bucket_name` (required, string) — Name of the S3 bucket containing the object
- `confirm` (required, boolean) — Must be true to confirm applying the reconciliation. Use admin_ilm_transition_state_reconcile_status to inspect first
- `object_key` (required, string) — Exact object key to reconcile
- `original_sets` (required, array of JSON value) — The 'original_sets' JSON array returned by admin_ilm_transition_state_reconcile_status
- `reconciliation_digest` (required, string) — The 'reconciliation_digest' string returned by admin_ilm_transition_state_reconcile_status
- `source` (required, object) — The 'source' JSON object returned by admin_ilm_transition_state_reconcile_status
- `target` (required, object) — The 'target' JSON object returned by admin_ilm_transition_state_reconcile_status
- `version_id` (required, string) — Exact local version ID: a non-nil UUID or the literal 'null' for an unversioned object

#### `admin_ilm_list_recovery_records`

List ILM recovery control records for a protocol ('transition_transaction', 'tier_delete_journal', or 'tier_delete_manifest'), optionally filtered by classification, limit (1..1000), and marker.

**Parameters**

- `protocol` (required, string) — Recovery protocol to list: 'transition_transaction', 'tier_delete_journal', or 'tier_delete_manifest'
- `classification` (optional, string or null) — Optional classification filter: 'retrying', 'retained_ambiguous', 'corrupt', 'operator_required', 'abandoned', or 'terminal'
- `limit` (optional, integer or null) — Optional maximum records to return (1 to 1000. Server default 100)
- `marker` (optional, string or null) — Optional non-empty pagination marker from a previous page

#### `admin_ilm_get_recovery_record`

Inspect one ILM recovery control record by its 64-character lowercase hex SHA-256 control_id (includes export readiness, observation receipts, and transition retry status).

**Parameters**

- `control_id` (required, string) — 64-character lowercase hexadecimal SHA-256 control ID of the ILM recovery record

#### `admin_ilm_action_recovery_record`

Run an operator recovery action on one ILM recovery control record by its 64-character lowercase hex SHA-256 control_id: 'export' (with observation_receipt), 'abandon_remote_cleanup' (dry_run or execute with confirm+acknowledge_remote_cleanup_abandoned), or 'retry_transition_recovery' (dry_run or execute with confirm).

**Parameters**

- `action` (required, string) — Action to run: 'export', 'abandon_remote_cleanup', or 'retry_transition_recovery'
- `control_id` (required, string) — 64-character lowercase hexadecimal SHA-256 control ID of the ILM recovery record
- `acknowledge_remote_cleanup_abandoned` (optional, boolean or null) — Abandonment acknowledgement flag: must be true for 'abandon_remote_cleanup' with mode='execute' and omitted for mode='dry_run'
- `confirm` (optional, boolean or null) — Terminal confirmation flag: must be true for mode='execute' and omitted for mode='dry_run'
- `expected_control_revision` (optional, integer or null) — Nonzero expected control revision (required for 'retry_transition_recovery')
- `expected_source_generation_sha256` (optional, string or null) — 64-character lowercase hex SHA-256 expected source generation checksum (required for 'retry_transition_recovery')
- `export_id` (optional, string or null) — 64-character lowercase hex SHA-256 export ID (required for 'abandon_remote_cleanup')
- `export_sha256` (optional, string or null) — 64-character lowercase hex SHA-256 export content checksum (required for 'abandon_remote_cleanup')
- `mode` (optional, string or null) — Mode for 'abandon_remote_cleanup' and 'retry_transition_recovery': 'dry_run' or 'execute'
- `observation_receipt` (optional, string or null) — Opaque observation receipt token (required for 'export' and 'abandon_remote_cleanup')
- `reason_code` (optional, string or null) — Disposition reason code (required for 'abandon_remote_cleanup', e.g. 'legacy_remote_cleanup_abandoned')

#### `admin_ilm_get_recovery_export`

Fetch an ILM recovery export JSON document by its 64-character lowercase hex SHA-256 export_id.

**Parameters**

- `export_id` (required, string) — 64-character lowercase hexadecimal SHA-256 export ID returned when creating a recovery export

### Admin KMS Operations

#### `admin_kms_get_config`

Show the active KMS configuration summary (backend name, cache settings, default key ID) with all secrets omitted.

**Parameters**

This tool takes no arguments.

#### `admin_kms_service_status`

Show the dynamic KMS service manager status (NotConfigured, Configured, Running, or Error), backend type, health check result, and redacted configuration summary.

**Parameters**

This tool takes no arguments.

#### `admin_kms_configure`

Configure the KMS service backend (Local, VaultKV2, VaultTransit, or AWS), persist the configuration, and broadcast a reload to cluster peers. Secrets travel in this call and are never echoed back.

**Parameters**

- `backend_type` (required, string) — KMS backend type: Local, VaultKV2 (aliases: vault, vault-kv2), VaultTransit (alias: vault-transit), or AWS (aliases: aws, aws-kms). Static KMS must be configured via server environment variables rather than this endpoint
- `address` (optional, string or null) — Vault server URL, e.g. https://vault.example.com:8200 (required for VaultKV2 and VaultTransit)
- `allow_insecure_dev_defaults` (optional, boolean or null) — Allow development-only insecure defaults such as plaintext Local KMS or HTTP Vault (default: false)
- `auth_method_type` (optional, string or null) — Vault authentication method: token (default for Vault), approle, kubernetes, or token-file
- `ca_cert_path` (optional, string or null) — Server-local path to a PEM CA bundle for Vault TLS
- `cache_ttl_seconds` (optional, integer or null) — Optional cache entry TTL in seconds
- `client_cert_path` (optional, string or null) — Server-local path to a PEM client certificate for Vault mTLS
- `client_key_path` (optional, string or null) — Server-local path to a PEM client private key for Vault mTLS
- `default_key_id` (optional, string or null) — Optional default master key ID or ARN for automatic encryption
- `enable_cache` (optional, boolean or null) — Whether to enable KMS metadata caching (default: true)
- `endpoint_url` (optional, string or null) — Optional AWS KMS endpoint URL override for local emulators or private endpoints (AWS backend only)
- `file_permissions` (optional, integer or null) — Optional octal file permissions for Local KMS key files, e.g. 384 for 0o600
- `key_dir` (optional, string or null) — Directory to store key files (required for Local backend)
- `key_path_prefix` (optional, string or null) — Path prefix for keys inside the Vault KV v2 store (VaultKV2 only. Default: rustfs/kms/keys)
- `kv_mount` (optional, string or null) — Vault KV v2 engine mount path (VaultKV2 only. Default: secret)
- `master_key` (optional, string or null) — Optional master key for encrypting stored Local KMS keys. Never echoed back
- `max_cached_keys` (optional, integer or null) — Optional maximum number of keys to keep in cache
- `mount_path` (optional, string or null) — Vault Transit engine mount path (default: transit. Optional legacy field on VaultKV2)
- `namespace` (optional, string or null) — Optional Vault Enterprise namespace
- `region` (optional, string or null) — AWS region hosting the KMS keys, e.g. us-east-1 (required for AWS backend)
- `retry_attempts` (optional, integer or null) — Optional number of backend retry attempts (default: 3)
- `skip_tls_verify` (optional, boolean or null) — Skip TLS certificate verification for Vault (development only)
- `timeout_seconds` (optional, integer or null) — Optional KMS backend operation timeout in seconds (default: 30)
- `vault_auth_mount` (optional, string or null) — Vault auth engine mount path for approle (default: approle) or kubernetes (default: kubernetes)
- `vault_kubernetes_jwt_path` (optional, string or null) — Server-local path to the projected Kubernetes ServiceAccount JWT (optional for kubernetes)
- `vault_kubernetes_role` (optional, string or null) — Vault Kubernetes role name (required when auth_method_type is kubernetes)
- `vault_refresh_safety_window_secs` (optional, integer or null) — Fail-closed token refresh safety window in seconds (optional for approle, kubernetes, or token-file)
- `vault_role_id` (optional, string or null) — Vault AppRole role_id (required when auth_method_type is approle)
- `vault_secret_id` (optional, string or null) — Inline Vault AppRole secret_id (when auth_method_type is approle and vault_secret_id_file is unset). Never echoed back
- `vault_secret_id_file` (optional, string or null) — Server-local file path holding the Vault AppRole secret_id (optional for approle. Takes precedence over vault_secret_id)
- `vault_token` (optional, string or null) — Vault token when auth_method_type is token. Leave empty on reconfigure to reuse existing stored Vault credentials
- `vault_token_file_path` (optional, string or null) — Server-local path to the Vault agent token file (required when auth_method_type is token-file)
- `vault_token_poll_interval_secs` (optional, integer or null) — Seconds between Vault token-file re-reads (optional for token-file. Default 30)

#### `admin_kms_reconfigure`

Reconfigure and restart the KMS service with updated settings (Local, VaultKV2, VaultTransit, or AWS), persist the configuration, and broadcast a reload to cluster peers. Leave vault_token empty to reuse existing stored Vault credentials.

**Parameters**

- `backend_type` (required, string) — KMS backend type: Local, VaultKV2 (aliases: vault, vault-kv2), VaultTransit (alias: vault-transit), or AWS (aliases: aws, aws-kms). Static KMS must be configured via server environment variables rather than this endpoint
- `address` (optional, string or null) — Vault server URL, e.g. https://vault.example.com:8200 (required for VaultKV2 and VaultTransit)
- `allow_insecure_dev_defaults` (optional, boolean or null) — Allow development-only insecure defaults such as plaintext Local KMS or HTTP Vault (default: false)
- `auth_method_type` (optional, string or null) — Vault authentication method: token (default for Vault), approle, kubernetes, or token-file
- `ca_cert_path` (optional, string or null) — Server-local path to a PEM CA bundle for Vault TLS
- `cache_ttl_seconds` (optional, integer or null) — Optional cache entry TTL in seconds
- `client_cert_path` (optional, string or null) — Server-local path to a PEM client certificate for Vault mTLS
- `client_key_path` (optional, string or null) — Server-local path to a PEM client private key for Vault mTLS
- `default_key_id` (optional, string or null) — Optional default master key ID or ARN for automatic encryption
- `enable_cache` (optional, boolean or null) — Whether to enable KMS metadata caching (default: true)
- `endpoint_url` (optional, string or null) — Optional AWS KMS endpoint URL override for local emulators or private endpoints (AWS backend only)
- `file_permissions` (optional, integer or null) — Optional octal file permissions for Local KMS key files, e.g. 384 for 0o600
- `key_dir` (optional, string or null) — Directory to store key files (required for Local backend)
- `key_path_prefix` (optional, string or null) — Path prefix for keys inside the Vault KV v2 store (VaultKV2 only. Default: rustfs/kms/keys)
- `kv_mount` (optional, string or null) — Vault KV v2 engine mount path (VaultKV2 only. Default: secret)
- `master_key` (optional, string or null) — Optional master key for encrypting stored Local KMS keys. Never echoed back
- `max_cached_keys` (optional, integer or null) — Optional maximum number of keys to keep in cache
- `mount_path` (optional, string or null) — Vault Transit engine mount path (default: transit. Optional legacy field on VaultKV2)
- `namespace` (optional, string or null) — Optional Vault Enterprise namespace
- `region` (optional, string or null) — AWS region hosting the KMS keys, e.g. us-east-1 (required for AWS backend)
- `retry_attempts` (optional, integer or null) — Optional number of backend retry attempts (default: 3)
- `skip_tls_verify` (optional, boolean or null) — Skip TLS certificate verification for Vault (development only)
- `timeout_seconds` (optional, integer or null) — Optional KMS backend operation timeout in seconds (default: 30)
- `vault_auth_mount` (optional, string or null) — Vault auth engine mount path for approle (default: approle) or kubernetes (default: kubernetes)
- `vault_kubernetes_jwt_path` (optional, string or null) — Server-local path to the projected Kubernetes ServiceAccount JWT (optional for kubernetes)
- `vault_kubernetes_role` (optional, string or null) — Vault Kubernetes role name (required when auth_method_type is kubernetes)
- `vault_refresh_safety_window_secs` (optional, integer or null) — Fail-closed token refresh safety window in seconds (optional for approle, kubernetes, or token-file)
- `vault_role_id` (optional, string or null) — Vault AppRole role_id (required when auth_method_type is approle)
- `vault_secret_id` (optional, string or null) — Inline Vault AppRole secret_id (when auth_method_type is approle and vault_secret_id_file is unset). Never echoed back
- `vault_secret_id_file` (optional, string or null) — Server-local file path holding the Vault AppRole secret_id (optional for approle. Takes precedence over vault_secret_id)
- `vault_token` (optional, string or null) — Vault token when auth_method_type is token. Leave empty on reconfigure to reuse existing stored Vault credentials
- `vault_token_file_path` (optional, string or null) — Server-local path to the Vault agent token file (required when auth_method_type is token-file)
- `vault_token_poll_interval_secs` (optional, integer or null) — Seconds between Vault token-file re-reads (optional for token-file. Default 30)

#### `admin_kms_start`

Start the configured KMS service, or force-restart it when force=true and it is already running.

**Parameters**

- `force` (optional, boolean or null) — Force restart the KMS service if it is already running (default: false)

#### `admin_kms_stop`

Stop the running KMS service. Required before running admin_kms_restore so restore cannot race the live key directory.

**Parameters**

This tool takes no arguments.

#### `admin_kms_reload`

Reload the cluster-persisted KMS configuration on this node and broadcast a reload to cluster peers (also recovers a node whose KMS is in Error state).

**Parameters**

This tool takes no arguments.

#### `admin_kms_clear_cache`

Clear the in-memory KMS metadata cache on this node so subsequent operations fetch fresh key metadata from the backend.

**Parameters**

This tool takes no arguments.

#### `admin_kms_rekey_start`

Start a cluster-wide bulk DEK rekey sweep that rewraps stored object data-key envelopes onto current master key versions (rewrites object metadata only. Optional buckets list and prefix filter). Only one sweep can run at a time.

**Parameters**

- `buckets` (optional, array of string or null) — Optional list of bucket names to sweep. Sweeps every bucket when omitted or empty
- `prefix` (optional, string or null) — Optional object key prefix to restrict the rekey sweep to

#### `admin_kms_rekey_status`

Show the progress and counters of the currently running or most recent KMS bulk DEK rekey sweep.

**Parameters**

This tool takes no arguments.

#### `admin_kms_rekey_cancel`

Cancel the currently running KMS bulk DEK rekey sweep. Already-rewrapped objects stay rewrapped. Re-running the sweep later converges on the remainder.

**Parameters**

This tool takes no arguments.

#### `admin_kms_backup_status`

Show the KMS backup/restore subsystem readiness (service status, backend responsibility, export support, backup root, backup KEK identifier/version, and target key directory. Never returns KEK material).

**Parameters**

This tool takes no arguments.

#### `admin_kms_backup_create`

Create a sealed server-side KMS backup bundle under the server's RUSTFS_KMS_BACKUP_DIR encrypted with the server's independent backup KEK (returns manifest identifiers only, never key material).

**Parameters**

- `backup_id` (optional, string or null) — Optional bundle name under the server's RUSTFS_KMS_BACKUP_DIR (single path component of [A-Za-z0-9._-], not starting with '.'). Generated automatically when omitted

#### `admin_kms_restore_dry_run`

Run a zero-write preflight dry-run of a KMS restore for a named bundle under the server's RUSTFS_KMS_BACKUP_DIR, reporting blockers, conflicts, and config comparison.

**Parameters**

- `bundle` (required, string) — Bundle name under the server's RUSTFS_KMS_BACKUP_DIR to preflight (single name component, no path separators)
- `observed_generation` (optional, integer or null) — Optional highest snapshot generation the target has already observed. A bundle older than this is reported as a generation regression

#### `admin_kms_restore`

Execute a KMS restore from a sealed server-side backup bundle. Requires the KMS service to be stopped first (admin_kms_stop) and both confirmations: confirm_backup_id matching the bundle manifest and explicit confirm_conflict_policy ("fail" or "restore-into-empty-target").

**Parameters**

- `bundle` (required, string) — Bundle name under the server's RUSTFS_KMS_BACKUP_DIR to restore (single name component, no path separators)
- `confirm_backup_id` (required, string) — First confirmation: the exact backup_id reported by admin_kms_restore_dry_run for this bundle
- `confirm_conflict_policy` (required, string) — Second confirmation: explicit conflict policy, either "fail" (refuses writes) or "restore-into-empty-target" (writes only into an empty target key directory)
- `observed_generation` (optional, integer or null) — Optional highest snapshot generation the target has already observed

#### `admin_kms_restore_abort`

Abort and roll back an interrupted KMS restore by confirming the server's configured target_key_dir (from admin_kms_backup_status).

**Parameters**

- `confirm_target_key_dir` (required, string) — Confirmation: the exact target_key_dir reported by admin_kms_backup_status whose interrupted restore is being rolled back

### Admin OIDC & External IDP Management

#### `admin_list_oidc_providers`

List visible OIDC identity providers configured for login discovery (provider_id and display_name).

**Parameters**

This tool takes no arguments.

#### `admin_get_oidc_config`

Read the full OIDC provider configuration list (both environment-managed and persisted providers, with client secrets redacted as client_secret_configured) and whether a restart is required.

**Parameters**

This tool takes no arguments.

#### `admin_put_oidc_config`

Create or update a persisted OIDC provider configuration by provider_id (environment-managed providers cannot be edited). Omitting client_secret preserves any previously persisted secret. Changes require a server restart to take effect.

**Parameters**

- `client_id` (required, string) — OAuth2 / OIDC client ID registered with the identity provider
- `config_url` (required, string) — OpenID Connect discovery URL (absolute https:// URL, or http:// for loopback), e.g. https://idp.example.com/.well-known/openid-configuration
- `provider_id` (required, string) — Identifier of the OIDC provider (ASCII letters, digits, underscores, or hyphens, e.g. 'default' or 'okta')
- `claim_name` (optional, string or null) — JWT claim carrying policy names (server default: 'policy')
- `claim_prefix` (optional, string or null) — Optional prefix prepended to claim-derived policy names
- `client_secret` (optional, string or null) — Optional OAuth2 / OIDC client secret. When omitted on an update, the server preserves any previously persisted secret
- `display_name` (optional, string or null) — Display name shown on the login page
- `email_claim` (optional, string or null) — JWT claim carrying user email (server default: 'email')
- `enabled` (optional, boolean or null) — Whether the provider is enabled (server default: true)
- `groups_claim` (optional, string or null) — JWT claim carrying group memberships (server default: 'groups')
- `hide_from_ui` (optional, boolean or null) — Hide this provider from the public login UI (server default: false)
- `issuer` (optional, string or null) — Optional expected OIDC issuer URL override
- `other_audiences` (optional, array of string or null) — Additional accepted JWT audience values
- `redirect_uri` (optional, string or null) — Explicit callback redirect URI (required when redirect_uri_dynamic is false)
- `redirect_uri_dynamic` (optional, boolean or null) — Whether to derive the callback redirect URI dynamically from incoming request headers (server default: true)
- `role_policy` (optional, string or null) — Comma-separated IAM policies. A non-empty value overrides both policy-claim and group-derived policies
- `roles_claim` (optional, string or null) — JWT claim carrying roles (server default: 'roles')
- `scopes` (optional, array of string or null) — OAuth2 scopes to request (must include 'openid'. Server default: ['openid', 'profile', 'email'])
- `username_claim` (optional, string or null) — JWT claim carrying username (server default: 'preferred_username')

#### `admin_delete_oidc_config`

Delete a persisted OIDC provider configuration by provider_id (environment-managed providers cannot be deleted. Changes require a server restart).

**Parameters**

- `provider_id` (required, string) — Identifier of the OIDC provider (ASCII letters, digits, underscores, or hyphens, e.g. 'default' or 'okta')

#### `admin_validate_oidc_config`

Validate an OIDC provider configuration by fetching its OpenID discovery document. The tool performs an outbound HTTP request and requires an unrestricted, read-write admin session.

**Parameters**

- `client_id` (required, string) — OAuth2 / OIDC client ID registered with the identity provider
- `config_url` (required, string) — OpenID Connect discovery URL (absolute https:// URL, or http:// for loopback)
- `claim_name` (optional, string or null) — JWT claim carrying policy names (server default: 'policy')
- `claim_prefix` (optional, string or null) — Optional prefix prepended to claim-derived policy names
- `client_secret` (optional, string or null) — Optional OAuth2 / OIDC client secret
- `display_name` (optional, string or null) — Display name shown on the login page
- `email_claim` (optional, string or null) — JWT claim carrying user email (server default: 'email')
- `enabled` (optional, boolean or null) — Whether the provider is enabled (server default: true)
- `groups_claim` (optional, string or null) — JWT claim carrying group memberships (server default: 'groups')
- `hide_from_ui` (optional, boolean or null) — Hide this provider from the public login UI (server default: false)
- `issuer` (optional, string or null) — Optional expected OIDC issuer URL override
- `other_audiences` (optional, array of string or null) — Additional accepted JWT audience values
- `provider_id` (optional, string or null) — Optional OIDC provider ID to validate under (ASCII letters, digits, underscores, or hyphens. Server default: 'default')
- `redirect_uri` (optional, string or null) — Explicit callback redirect URI (required when redirect_uri_dynamic is false)
- `redirect_uri_dynamic` (optional, boolean or null) — Whether to derive the callback redirect URI dynamically (server default: true)
- `role_policy` (optional, string or null) — Comma-separated IAM policies. A non-empty value overrides both policy-claim and group-derived policies
- `roles_claim` (optional, string or null) — JWT claim carrying roles (server default: 'roles')
- `scopes` (optional, array of string or null) — OAuth2 scopes to request (must include 'openid'. Server default: ['openid', 'profile', 'email'])
- `username_claim` (optional, string or null) — JWT claim carrying username (server default: 'preferred_username')

#### `admin_list_idp_configs`

List external identity provider configurations of a given type ('openid' or 'ldap') with their enabled state.

**Parameters**

- `idp_type` (required, string) — Identity provider type: 'openid' or 'ldap'

#### `admin_get_idp_config`

Read one external identity provider configuration by type ('openid' or 'ldap') and name (secrets such as client_secret are redacted by the server).

**Parameters**

- `idp_type` (required, string) — Identity provider type: 'openid' or 'ldap'
- `name` (required, string) — Provider configuration name (e.g. 'default', '_', or 'okta')

#### `admin_put_idp_config`

Create or update an external IDP configuration through the generic MinIO-compatible route. RustFS returns `NotImplemented` on this route for both `openid` and `ldap`. Use `admin_put_oidc_config` to write an OIDC provider configuration.

**Parameters**

- `idp_type` (required, string) — Identity provider type: 'openid' or 'ldap'
- `name` (required, string) — Provider configuration name (e.g. 'default', '_', or 'okta')
- `config` (optional, object or null) — Optional JSON configuration payload to send with the PUT request

#### `admin_delete_idp_config`

Delete an external IDP configuration through the generic MinIO-compatible route. RustFS returns `NotImplemented` on this route for both `openid` and `ldap`. Use `admin_delete_oidc_config` to remove an OIDC provider configuration.

**Parameters**

- `idp_type` (required, string) — Identity provider type: 'openid' or 'ldap'
- `name` (required, string) — Provider configuration name (e.g. 'default', '_', or 'okta')

#### `admin_revoke_tokens`

Revoke temporary STS credentials for a user under a specific identity provider ('builtin', 'ldap', or 'openid'). Defaults to revoking the calling identity's tokens when 'user' is omitted.

**Parameters**

- `user_provider` (required, string) — Identity provider of the tokens to revoke: 'builtin', 'ldap', or 'openid'
- `full_revoke` (optional, boolean or null) — Set true to revoke all matching STS credentials for the user under the provider even when token_revoke_type is set
- `token_revoke_type` (optional, string or null) — Optional MinIO-compatible tokenRevokeType filter (note: RustFS does not persist tokenRevokeType claims, so a non-empty value revokes nothing unless full_revoke is true)
- `user` (optional, string or null) — Target parent user whose STS tokens are revoked (default: the calling identity. Revoking another user's tokens requires admin ListUsers permission)

#### `admin_idp_ldap_add_service_account`

Create a service account (access key) under an LDAP user DN, optionally with its own inline session policy. Credentials are shown once when created.

**Parameters**

- `description` (optional, string or null) — Optional description of the service account
- `name` (optional, string or null) — Optional display name of the service account
- `policy` (optional, object or null) — Optional inline session policy as a JSON object that narrows the account below the parent user's permissions
- `target_user` (optional, string or null) — LDAP user DN the service account is created for, e.g. uid=alice,ou=people,dc=example,dc=com (default: the calling admin)

#### `admin_idp_ldap_list_access_keys`

List LDAP service-account and/or STS access keys for a single LDAP user DN (defaults to the calling identity).

**Parameters**

- `list_type` (optional, string or null) — Which keys to include: 'all' (default), 'sts-only', 'svcacc-only', or 'users-only'
- `user_dn` (optional, string or null) — LDAP user DN whose access keys are listed, e.g. uid=alice,ou=people,dc=example,dc=com (default: the calling identity)

#### `admin_idp_ldap_list_policy_entities`

List policy entity mappings (users, groups, and policies) via the LDAP policy-entities route, optionally filtered by user, group, or policy names.

**Parameters**

- `groups` (optional, array of string or null) — Optional group names or LDAP group DNs to query policy mappings for
- `policies` (optional, array of string or null) — Optional policy names to filter the returned policy mappings by
- `users` (optional, array of string or null) — Optional user names or LDAP DNs to query policy mappings for

#### `admin_idp_ldap_policy_action`

Attach or detach canned policies on an LDAP user or group DN ('operation': 'attach' or 'detach'. Give either 'user' or 'group', not both).

**Parameters**

- `operation` (required, string) — Policy operation to perform: 'attach' or 'detach'
- `policies` (required, array of string) — Non-empty list of canned policy names to attach or detach
- `group` (optional, string or null) — Target LDAP group DN (give either 'user' or 'group', not both)
- `user` (optional, string or null) — Target LDAP user DN (give either 'user' or 'group', not both)

#### `admin_attach_builtin_policy`

Attach one or more canned IAM policies to a builtin IAM user or group (give either 'user' or 'group', not both). Existing attached policies are preserved.

**Parameters**

- `policies` (required, array of string) — Non-empty list of canned policy names to attach or detach
- `group` (optional, string or null) — Target IAM group name (give either 'user' or 'group', not both)
- `user` (optional, string or null) — Target IAM user access key (give either 'user' or 'group', not both)

#### `admin_detach_builtin_policy`

Detach one or more canned IAM policies from a builtin IAM user or group (give either 'user' or 'group', not both). Other attached policies remain intact.

**Parameters**

- `policies` (required, array of string) — Non-empty list of canned policy names to attach or detach
- `group` (optional, string or null) — Target IAM group name (give either 'user' or 'group', not both)
- `user` (optional, string or null) — Target IAM user access key (give either 'user' or 'group', not both)

### Admin Account, Permissions & MFA

#### `admin_is_admin`

Check whether the authenticated caller has administrator privileges.

**Parameters**

This tool takes no arguments.

#### `admin_evaluate_account_permissions`

Evaluate effective S3, Admin, or KMS permissions for 1 to 128 advisory caller-bound checks without executing any operation. This tool requires an unrestricted bucket scope.

For `copy_source`, `if_match`, and `if_none_match`, omit the field when the fact is unknown and pass JSON `null` when it is known to be absent. A concrete value is forwarded to the server for evaluation.

**Parameters**

- `checks` (required, array of object) — List of 1 to 128 permission checks with unique IDs to evaluate for the authenticated caller
- `checks[].action` (required, string) — Concrete S3, Admin, or KMS action to evaluate (e.g., s3:GetObject, s3:PutObject, admin:ServerInfo, kms:ListKeys). Wildcards are not allowed
- `checks[].id` (required, string) — Unique non-empty caller-chosen identifier for this check (1 to 128 characters)
- `checks[].auth_type` (optional, string or null) — Planned S3 authentication type: REST-HEADER or REST-QUERY-STRING
- `checks[].bucket` (optional, string or null) — Target bucket name, when applicable
- `checks[].copy_source` (optional, object or null) — Planned copy source facts for s3:PutObject
- `checks[].copy_source.bucket` (required, string) — Source bucket name for a planned copy operation
- `checks[].copy_source.object` (required, string) — Source object key for a planned copy operation
- `checks[].copy_source.version_id` (optional, string or null) — Optional source object version ID
- `checks[].if_match` (optional, string or null) — Planned If-Match conditional header value for supported S3 object actions
- `checks[].if_none_match` (optional, string or null) — Planned If-None-Match conditional header value for supported S3 object actions
- `checks[].key_id` (optional, string or null) — Target KMS key ID (only for KMS actions)
- `checks[].legal_hold_status` (optional, string or null) — Planned legal hold status for s3:PutObjectLegalHold: ON or OFF
- `checks[].object` (optional, string or null) — Target object key (or table/namespace target), when applicable
- `checks[].operation` (optional, string or null) — Planned S3 operation shape for s3:PutObject: PutObject, CopyObject, CreateMultipartUpload, UploadPart, UploadPartCopy, or CompleteMultipartUpload
- `checks[].prefix` (optional, string or null) — List prefix for s3:ListBucket or s3:ListBucketVersions
- `checks[].request_tags` (optional, map of string or null) — Planned object tags for s3:PutObject, s3:PutObjectTagging, or s3:PutObjectVersionTagging (at most 10 tags)
- `checks[].retain_until_date` (optional, string or null) — Planned RFC 3339 retention date for s3:PutObjectRetention
- `checks[].retention_mode` (optional, string or null) — Planned retention mode for s3:PutObjectRetention: GOVERNANCE or COMPLIANCE
- `checks[].version_id` (optional, string or null) — Target object version ID (only for version-specific S3 actions)

#### `admin_change_own_password`

Rotate the authenticated account's own secret key (password). Existing sessions are revoked by the server. Root credentials provisioned from the environment cannot be rotated at runtime. Both secrets travel in the tool call - share them carefully. Unavailable with --allowed-buckets.

**Parameters**

- `current_secret_key` (required, string) — Current secret key (password) of the authenticated account as proof of possession
- `new_secret_key` (required, string) — New secret key (at least 8 characters and different from the current secret key). Shown in this call only

#### `admin_get_account_mfa`

Inspect the authenticated caller's own MFA (two-factor authentication) status, enrollment availability, and remaining recovery codes.

**Parameters**

This tool takes no arguments.

#### `admin_get_user_mfa`

Inspect an IAM user's MFA (two-factor authentication) status and remaining recovery codes.

**Parameters**

- `access_key` (required, string) — Access key of the IAM user or service account

#### `admin_reset_user_mfa`

Break-glass reset of an IAM user's MFA (two-factor authentication), clearing their TOTP secret and recovery codes so they can re-enroll. Unavailable with --allowed-buckets.

**Parameters**

- `access_key` (required, string) — Access key of the IAM user or service account

### Admin Cluster Ops — Pool Decommission, Site Replication Topology & MRF Cluster Actions

#### `admin_pools_decommission_status`

Show storage pool decommission status for all pools or one pool by endpoint string or by zero-based index with `by_id: true`. This report requires an unrestricted bucket scope.

**Parameters**

- `by_id` (optional, boolean) — Interpret pool as a zero-based index instead of an endpoint name (default false) · default `false`
- `pool` (optional, string or null) — Pool to query: its endpoint name or index. Omit for every pool

#### `admin_pools_decommission_start`

Start decommissioning one or more storage pools (drains objects off the selected pool(s) onto remaining active pools). Refused while a rebalance or pool-expansion maintenance window is active. Disabled when --allowed-buckets is configured.

**Parameters**

- `pools` (required, array of string) — One or more pools to decommission: endpoint layout strings (e.g. ["http://server{1...4}/disk{1...4}"]) or zero-based pool indices when by_id is true
- `by_id` (optional, boolean) — Interpret entries in pools as zero-based pool indices instead of endpoint strings (default false) · default `false`

#### `admin_pools_decommission_cancel`

Cancel an in-progress storage pool decommission for one pool (by endpoint string or zero-based index when by_id is true). Already moved objects stay on their destination pools. Disabled when --allowed-buckets is configured.

**Parameters**

- `pool` (required, string) — Pool to act on: its endpoint layout string or zero-based pool index when by_id is true
- `by_id` (optional, boolean) — Interpret pool as a zero-based pool index instead of an endpoint string (default false) · default `false`

#### `admin_pools_decommission_clear`

Clear failed or canceled decommission metadata for one storage pool so it can accept writes again (already moved data is not rolled back). Disabled when --allowed-buckets is configured.

**Parameters**

- `pool` (required, string) — Pool to act on: its endpoint layout string or zero-based pool index when by_id is true
- `by_id` (optional, boolean) — Interpret pool as a zero-based pool index instead of an endpoint string (default false) · default `false`

#### `admin_pools_reload`

Trigger a live storage pool hot-reload to apply a candidate pool topology (volumes, volumes_spec, or server-side config file) across the cluster. Run admin_pools_config_check and admin_pools_preflight first. Disabled when --allowed-buckets is configured.

**Parameters**

- `config_file_path` (optional, string or null) — Server-side path of a candidate environment config file to apply
- `mode` (optional, `"expand"` or `"decommission"` or null) — Topology change mode: expand or decommission
- `require_maintenance` (optional, boolean or null) — Require an active pool maintenance window before reloading (server default when omitted)
- `volumes` (optional, array of string or null) — Candidate endpoint/volume list to apply, e.g. ["http://server{1...4}/disk{1...4}"]
- `volumes_spec` (optional, string or null) — Candidate endpoint/volume specification string to apply, e.g. http://server{1...4}/disk{1...4}

#### `admin_site_replication_add`

Add one or more sites to site replication (configures peer topology, service accounts, and initial bucket/metadata backfill). Disabled when --allowed-buckets is configured.

**Parameters**

- `sites` (required, array of object) — Peer sites to configure for site replication (at least one remote site with credentials. The server injects the local site if omitted)
- `sites[].endpoint` (required, string) — Site endpoint URL, e.g. 'https://site-b.example.com:9000' (sent as 'endpoints' on the wire)
- `sites[].access_key` (optional, string or null) — Admin access key for this peer site (required for remote sites. Omit for the local site)
- `sites[].ca_cert_pem` (optional, string or null) — Custom CA certificate PEM bundle used to verify this peer's TLS certificate
- `sites[].name` (optional, string) — Human-readable site name, e.g. 'site-a' · default `""`
- `sites[].secret_key` (optional, string or null) — Admin secret key for this peer site (required for remote sites. Omit for the local site)
- `sites[].skip_tls_verify` (optional, boolean) — Skip TLS certificate verification when connecting to this peer · default `false`
- `replicate_ilm_expiry` (optional, boolean) — Enable ILM expiry rule replication across the added sites (default false) · default `false`

#### `admin_site_replication_edit`

Edit an existing site's replication settings by deployment_id or current endpoint. Reads the current peer before applying the supplied changes. To change the endpoint, identify the peer by deployment_id. For a cluster-wide ILM expiry toggle alone, omit all peer fields. Disabled when --allowed-buckets is configured.

**Parameters**

- `ca_cert_pem` (optional, string or null) — Override custom CA certificate PEM bundle for this peer (omit to preserve current setting)
- `default_bandwidth_limit` (optional, integer or null) — Default per-bucket replication bandwidth limit in bytes/sec (0 disables throttling)
- `deployment_id` (optional, string or null) — Deployment ID of the existing peer. Required when changing its endpoint
- `endpoint` (optional, string or null) — Current site endpoint if deployment_id is omitted. With deployment_id, this may be the new endpoint
- `ilm_expiry_replication` (optional, boolean or null) — Cluster-wide ILM expiry replication toggle: true enables, false disables, omit leaves unchanged
- `name` (optional, string or null) — Updated site name (omitting preserves the stored name)
- `object_naming_mode` (optional, string or null) — Object naming mode for this peer
- `skip_tls_verify` (optional, boolean or null) — Override TLS verification skip for this peer (omit to preserve current setting)
- `sync` (optional, string or null) — Sync state override for this peer: 'enable' or 'disable'

#### `admin_site_replication_remove`

Remove one or more sites (or all sites) from site replication. Omit mode for legacy removal (/remove), or set mode='dry-run' then mode='execute' (with operation_id and preflight_token from dry-run) for durable two-phase removal (/remove-v2). Check admin_site_replication_remove_capabilities first for remove-v2 support. Disabled when --allowed-buckets is configured.

**Parameters**

- `all` (optional, boolean) — Remove all sites from site replication (default false) · default `false`
- `decommissioned_sites` (optional, array of string) — Sites to mark as decommissioned during durable remove-v2 (only valid when mode is set) · default `[]`
- `mode` (optional, string or null) — Removal protocol mode: omit for legacy remove (/remove), or set 'dry-run' / 'execute' for durable two-phase removal (/remove-v2)
- `operation_id` (optional, string or null) — Operation ID from the dry-run answer (required for mode 'execute'. Only valid for remove-v2)
- `preflight_token` (optional, string or null) — Preflight token from the dry-run answer (required for mode 'execute'. Not accepted by 'dry-run')
- `sites` (optional, array of string) — Site names to remove from replication · default `[]`

#### `admin_site_replication_remove_capabilities`

Check whether this site (and optionally all local cluster nodes) supports durable site-replication removal v2.

**Parameters**

- `local` (optional, boolean) — Set true to query only the receiving node instead of probing every node in the local site (default false) · default `false`

#### `admin_site_replication_state_edit`

Apply per-peer ILM expiry settings with a newer RFC3339 `updated_at` timestamp. For existing deployments, the server updates `replicate_ilm_expiry`. Use `admin_site_replication_edit` for other peer settings. If an existing deployment omits `endpoint`, MCP reads its current endpoint from the site replication info endpoint. Supply an endpoint for each new deployment. This operation requires an unrestricted bucket scope.

**Parameters**

- `peers` (required, map of object) — Map of deployment IDs to explicit ILM expiry settings. Existing peers update only that flag. Use admin_site_replication_edit for other settings
- `peers.{key}.replicate_ilm_expiry` (required, boolean) — Required ILM expiry replication setting for this deployment
- `peers.{key}.ca_cert_pem` (optional, string or null) — Custom CA certificate PEM bundle for a new deployment entry
- `peers.{key}.deployment_id` (optional, string) — Deployment ID (defaults to the map key when omitted) · default `""`
- `peers.{key}.endpoint` (optional, string) — Site endpoint URL. Required for a new deployment. Omit to use the current endpoint for an existing deployment
- `peers.{key}.name` (optional, string) — Human-readable site name for a new deployment entry · default `""`
- `peers.{key}.object_naming_mode` (optional, string or null) — Object naming mode for a new deployment entry
- `peers.{key}.skip_tls_verify` (optional, boolean) — Skip TLS verification for a new deployment entry · default `false`
- `peers.{key}.sync` (optional, string or null) — Sync state for a new deployment entry: enable or disable
- `updated_at` (required, string) — RFC3339 timestamp newer than the site's current updatedAt (e.g. '2026-07-22T01:00:00Z'). Older or missing timestamps are ignored by the server

#### `admin_site_replication_rotate_service_account`

Rotate the internal site-replicator service account secret locally and push the new credentials to every remote peer (a retry resumes a partial rotation. Another call after completion starts a new rotation). Disabled when --allowed-buckets is configured.

**Parameters**

This tool takes no arguments.

#### `admin_heal_mrf_cluster_responsibilities`

List legacy MRF responsibilities across cluster nodes with cursor pagination (up to 256 entries per page across a bounded node budget per call).

**Parameters**

- `cursor` (optional, string or null) — Cursor from the previous page's next_cursor. Omit for the first page
- `limit` (optional, integer or null) — Page cap: nodes per page for the cluster summary (max 32), entries per page for the legacy responsibilities (max 256)

#### `admin_heal_mrf_cluster_responsibility_detail`

Inspect one legacy MRF responsibility on a specific cluster node by node ID and responsibility UUID.

**Parameters**

- `id` (required, string) — Non-nil UUID of the legacy MRF responsibility to inspect
- `node_id` (required, string) — Node ID (SHA-256 hex digest of the node's grid host) from admin_heal_mrf_cluster_responsibilities

#### `admin_heal_mrf_cluster_responsibility_action`

Run a lifecycle control action ('refresh', 'recheck', or 'acceptUnverifiedRisk') on one legacy MRF responsibility on a specific cluster node. 'recheck' requires expected_bucket_incarnation_id. 'acceptUnverifiedRisk' additionally requires acknowledge_unverified_data_risk=true, both source-incarnation acknowledgment flags, reason, reference, and a caller-generated request_id UUID. Disabled when --allowed-buckets is configured.

**Parameters**

- `action` (required, string) — Lifecycle action: 'refresh' re-probes bucket identity, 'recheck' re-enqueues verification for a known incarnation, or 'acceptUnverifiedRisk' records operator risk acceptance
- `node_id` (required, string) — Node ID (SHA-256 hex digest of the node's grid host) that owns the responsibility
- `responsibility_id` (required, string) — Non-nil UUID of the legacy MRF responsibility
- `acknowledge_bucket_incarnation_mismatch` (optional, boolean or null) — Required boolean for 'acceptUnverifiedRisk' acknowledging a bucket incarnation mismatch. Forbidden for 'refresh' and 'recheck'
- `acknowledge_unknown_source_incarnation` (optional, boolean or null) — Required boolean for 'acceptUnverifiedRisk' acknowledging an unknown source incarnation. Forbidden for 'refresh' and 'recheck'
- `acknowledge_unverified_data_risk` (optional, boolean or null) — Must be true for 'acceptUnverifiedRisk' to acknowledge data has not been verified. Forbidden for 'refresh' and 'recheck'
- `expected_bucket_incarnation_id` (optional, string or null) — Non-nil UUID of the expected current bucket incarnation (required for 'recheck' and 'acceptUnverifiedRisk'. Optional for 'refresh')
- `reason` (optional, string or null) — Operator justification required for 'acceptUnverifiedRisk' (non-empty, max 1024 UTF-8 bytes). Forbidden for 'refresh' and 'recheck'
- `reference` (optional, string or null) — Ticket or incident reference required for 'acceptUnverifiedRisk' (non-empty, max 256 UTF-8 bytes). Forbidden for 'refresh' and 'recheck'
- `request_id` (optional, string or null) — Caller-generated non-nil UUID required for 'acceptUnverifiedRisk'

### Admin Plugin Delegations & Object ZIP Downloads

#### `admin_create_plugin_delegation`

Create a plugin delegation restriction record scoped to one deployment, input bucket/prefix, output prefix (and optional v2 output bucket), and expiration timestamp. Requires an authenticated non-root IAM user (not root, temporary, or service account).

**Parameters**

- `bucket_name` (required, string) — Name of the S3 input bucket the delegation is scoped to
- `deployment` (required, string) — Deployment identifier the delegation is scoped to (must match RUSTFS_PLUGIN_RUNNER_DEPLOYMENT)
- `expires_at_unix_seconds` (required, integer) — Expiration timestamp in Unix seconds (must be in the future and at most 24 hours ahead)
- `input_prefix` (required, string) — Non-empty input key prefix within bucket_name (no '*' or '?')
- `output_prefix` (required, string) — Non-empty output key prefix (no '*' or '?')
- `destination_bucket` (optional, string or null) — Optional output bucket for v2 cross-bucket delegations (sends version=2 and output_bucket). Omit for v1 same-bucket delegations

#### `admin_get_plugin_delegation`

Fetch one active plugin delegation record by ID (restrictions, revision, owner, and expiration).

**Parameters**

- `delegation_id` (required, string) — Plugin delegation ID (32-character hex identifier returned by admin_create_plugin_delegation)

#### `admin_revoke_plugin_delegation`

Revoke a plugin delegation by ID so it can no longer be used to submit or replay plugin jobs.

**Parameters**

- `delegation_id` (required, string) — Plugin delegation ID (32-character hex identifier returned by admin_create_plugin_delegation)

#### `admin_submit_plugin_delegation_job`

Submit a manual plugin job under an active plugin delegation for one versioned object and plugin instance. Returns the run receipt (run_id, pool, deadline).

**Parameters**

- `bucket_name` (required, string) — Name of the S3 bucket holding the target object (must match the delegation scope)
- `delegation_id` (required, string) — Plugin delegation ID
- `idempotency_key` (required, string) — Caller-chosen idempotency key for deduplicating job submissions
- `instance_id` (required, string) — Plugin instance ID to run the job
- `object_key` (required, string) — Object key within bucket_name (must fall under the delegation's input_prefix)
- `version_id` (required, string) — Explicit object version ID (non-empty, must not be 'null')

#### `admin_query_plugin_delegation_runs`

Query the current status, epoch, and result manifest of one plugin run under a delegation.

**Parameters**

- `delegation_id` (required, string) — Plugin delegation ID
- `run_id` (required, string) — UUID of the plugin run

#### `admin_plugin_delegation_runs_history`

Retrieve the state transition event history of one plugin run under a delegation.

**Parameters**

- `delegation_id` (required, string) — Plugin delegation ID
- `run_id` (required, string) — UUID of the plugin run

#### `admin_plugin_delegation_runs_page`

List a page of plugin runs owned under a delegation (1-100 runs per page, with optional cursor pagination).

**Parameters**

- `delegation_id` (required, string) — Plugin delegation ID
- `cursor` (optional, object or null) — Optional pagination cursor returned as next_cursor by a previous page
- `cursor.created_at_unix_micros` (required, integer) — Creation timestamp in Unix microseconds from next_cursor
- `cursor.run_id` (required, string) — UUID of the run from next_cursor
- `limit` (optional, integer or null) — Optional page size (1-100. Defaults to 50)

#### `admin_cancel_plugin_delegation_run`

Cancel one plugin run under a delegation. Returns the updated run state and whether cleanup is pending.

**Parameters**

- `delegation_id` (required, string) — Plugin delegation ID
- `run_id` (required, string) — UUID of the plugin run

#### `admin_replay_plugin_delegation_run`

Replay an existing plugin run under an active delegation with a new idempotency key and deadline. Returns the new run receipt.

**Parameters**

- `deadline_unix_micros` (required, integer) — Positive deadline timestamp in Unix microseconds for the replayed run
- `delegation_id` (required, string) — Plugin delegation ID
- `idempotency_key` (required, string) — Caller-chosen idempotency key for the replay (1-1024 bytes)
- `origin_run_id` (required, string) — UUID of the original run to replay

#### `admin_create_object_zip_download`

Create a short-lived tokenized multi-object ZIP download job for one bucket (by explicit objects, prefixes, or a base prefix). Returns the download_url (with download_id and token) and expires_at for use with admin_download_object_zip.

**Parameters**

- `bucket_name` (required, string) — Name of the S3 bucket to package objects from
- `filename` (optional, string or null) — Optional filename for the ZIP Content-Disposition header (defaults to download.zip)
- `objects` (optional, array of string or null) — Optional list of explicit object keys in bucket_name to include
- `prefix` (optional, string or null) — Optional base prefix stripped from ZIP entry names. Also listed when both objects and prefixes are empty
- `prefixes` (optional, array of string or null) — Optional list of key prefixes in bucket_name to recursively include

#### `admin_download_object_zip`

Fetch a tokenized multi-object ZIP archive created by admin_create_object_zip_download and atomically save it to a local file (replaces an existing file). Unavailable with --read-only or --allowed-buckets.

**Parameters**

- `download_id` (required, string) — Download ID from the download_url returned by admin_create_object_zip_download (the segment before .zip)
- `file_path` (required, string) — Local path where the ZIP archive will be written atomically (replaces an existing file)
- `token` (required, string) — Encrypted download token from the token query parameter of download_url

### Admin Iceberg / S3 Tables REST Catalog

#### `admin_iceberg_get_config`

Fetch the RustFS Iceberg REST Catalog configuration (defaults, overrides, supported endpoints, and admin discovery routes), optionally scoped to a warehouse.

**Parameters**

- `warehouse` (optional, string or null) — Optional warehouse (table bucket) name to include as the catalog prefix in defaults

#### `admin_iceberg_get_warehouse`

Inspect an Iceberg warehouse (table bucket), including whether table-bucket mode is enabled, warehouse location, catalog URI, and credential vending metadata.

**Parameters**

- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse

#### `admin_list_table_buckets`

List the table buckets of this deployment. RustFS serves no deployment-wide table-bucket listing: the tool enumerates the S3 buckets (`ListBuckets`) and probes each through the served admin table-catalog read (`GET /iceberg/v1/buckets/{warehouse}`, the same route `admin_iceberg_get_warehouse` uses). A bucket is listed when its table-bucket metadata is enabled (`enabled: true`); every probed bucket answers the shape, so plain buckets are classified locally. Each entry carries the warehouse name, location, catalog URIs, and properties. Read-only: the tool never changes stored state.

**Parameters**

- `prefix` (optional, string or null) — Only buckets whose name starts with this prefix (applied to the S3 listing)
- `max_buckets` (optional, integer or null) — At most this many table buckets in the answer, 1-1000; the answer says when the cap stopped the search early

Unavailable with `--allowed-buckets` (the listing is site-wide). The probe cost is one admin read per bucket, so deployments with many buckets answer slower than a single call. A probe that fails for any reason other than a bucket removed in between fails the listing rather than answering a partial list.

#### `admin_iceberg_create_warehouse`

Enable an existing S3 bucket as an Iceberg warehouse (table bucket) in the RustFS REST Catalog.

**Parameters**

- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse

#### `admin_iceberg_delete_warehouse`

Disable an Iceberg warehouse (table bucket), optionally cleaning up empty table-catalog metadata objects when cleanup is true.

**Parameters**

- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `cleanup` (optional, boolean or null) — Set true to also remove empty table-catalog metadata objects before disabling the warehouse (default: false)

#### `admin_iceberg_get_table_directory_status`

Read the table-catalog directory status of a warehouse (table bucket): the build phase (absent while unbuilt, `building`, or `ready` — the wire spells the phases lowercase) and how many catalog objects were scanned or marked as removal candidates while the directory was built. Read-only, but it still needs the warehouse to be table-enabled: until then the server answers 400 InvalidRequest ("bucket X is not table-enabled").

**Parameters**

- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse

#### `admin_iceberg_create_catalog_backup`

Create a warehouse-level backup of the live Iceberg table catalog (a snapshot-consistent copy of the catalog entries and their metadata objects). Idempotent: the same backup answers `ALREADY_PRESENT`. A restore in progress refuses new backups with 503 (busy), and the warehouse must be table-enabled or the server answers 400.

**Parameters**

- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `expected_snapshot_etag` (optional, string or null) — Optional ETag of the source snapshot the backup must still carry; the server refuses the backup when the snapshot changed

#### `admin_iceberg_export_catalog_backup`

Export one catalog backup as its raw JSON artifact and atomically save it to a local file (at most 64 MiB, replaces an existing file), so it can be moved off-cluster or to another RustFS server. The server answers the artifact bytes with `application/json`; an unknown backup ID answers 404.

**Parameters**

- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `backup_id` (required, string) — Backup ID from admin_iceberg_create_catalog_backup whose artifact to export
- `file_path` (required, string) — Local path where the backup artifact (JSON, at most 64 MiB) is written atomically (replaces an existing file)

#### `admin_iceberg_import_catalog_backup`

Import a locally saved catalog backup artifact (the JSON file admin_iceberg_export_catalog_backup saves, at most 64 MiB) into a warehouse as a backup: the file bytes travel verbatim as the request body. Idempotent: the same backup ID with identical bytes answers `ALREADY_PRESENT`; different bytes under one ID are refused with 409. A restore in progress refuses imports with 503 (busy).

**Parameters**

- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `file_path` (required, string) — Local path of the backup artifact (JSON, at most 64 MiB) previously saved by admin_iceberg_export_catalog_backup

#### `admin_iceberg_prepare_catalog_backup_object`

Stage one local file (at most 16 MiB of content) as an object of a catalog backup; the file bytes travel Base64-encoded (standard padded alphabet) inside a request body the server caps at 24 MiB. Idempotent: identical content answers `ALREADY_PRESENT`.

**Parameters**

- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `backup_id` (required, string) — Backup ID from admin_iceberg_create_catalog_backup the object belongs to
- `object` (required, string) — Object path inside the backup, exactly as the artifact names it (e.g. a metadata JSON path)
- `file_path` (required, string) — Local path of the object's content (at most 16 MiB); the file bytes are Base64-encoded into the request

#### `admin_iceberg_restore_catalog_backup`

Restore a warehouse's live Iceberg table catalog from a catalog backup. Destructive: the restore overwrites the catalog entries in place, so `confirm_table_bucket` must repeat the warehouse name exactly and the server's preflight refuses a differing catalog unless `allow_replace` is true. Repeating a restore with the same `restore_id` is idempotent and answers `ALREADY_RESTORED` instead of overwriting again.

**Parameters**

- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `backup_id` (required, string) — Backup ID from admin_iceberg_create_catalog_backup or admin_iceberg_import_catalog_backup to restore
- `confirm_table_bucket` (required, string) — Confirmation: repeat the warehouse name exactly. Refused locally when it does not match 'warehouse'
- `allow_replace` (optional, boolean or null) — Set true to replace a live catalog that differs from the backup (default: false). Destructive: the restore overwrites the warehouse's live catalog entries
- `expected_snapshot_etag` (optional, string or null) — Optional ETag the live catalog snapshot must still carry; the server refuses the restore when the catalog changed underneath
- `restore_id` (optional, string or null) — Optional caller-chosen id (at most 128 characters) that makes restore retries idempotent: repeating the restore with the same restore_id answers ALREADY_RESTORED instead of overwriting again

#### `admin_iceberg_backfill_warehouse_index`

Backfill (rebuild) the warehouse index of a warehouse: the server runs the scan synchronously and answers 204 No Content once the index is populated; admin_iceberg_get_table_directory_status then reports the current state.

**Parameters**

- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse

#### `admin_iceberg_export_table_catalog`

Export an Iceberg table's catalog entry from the warehouse's table-catalog directory as JSON: the entry with its tombstones and its backing manifest (version, backing kind, active-active support, and scale validation status). This answers JSON in the tool result; it writes no local file. Read-only.

**Parameters**

- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `table` (required, string) — Name of the table

#### `admin_iceberg_recover_table_catalog`

Recover an Iceberg table's commit state: the server re-finalizes the table-catalog commit bookkeeping after an interrupted writer and reports what it finalized. Idempotent and safe to re-run.

**Parameters**

- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `table` (required, string) — Name of the table

#### `admin_iceberg_rollback_table_catalog`

Roll an Iceberg table's metadata pointer back to a known metadata-location and version token, abandoning the commits made after it at the catalog level. Destructive to the pointer only: no data files are deleted, but the current pointer is replaced — record it first with admin_iceberg_get_table_metadata_location. Retrying with the same `idempotency_key` is safe.

**Parameters**

- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `table` (required, string) — Name of the table
- `metadata_location` (required, string) — s3:// URI of the table metadata JSON file the pointer rolls back to (the target of a previous commit)
- `version_token` (required, string) — Version token of the metadata location to roll back to, as an earlier table load or commit reported it
- `commit_id` (optional, string or null) — Optional caller-supplied commit identifier
- `idempotency_key` (optional, string or null) — Optional 36-character hyphenated UUID sent as the Iceberg REST Idempotency-Key header and idempotency-key body field so retrying this same rollback is safe

#### `admin_iceberg_update_table_metadata_location`

Compare-and-swap an Iceberg table's metadata-location pointer. The write applies only while `version_token` still names the table's current metadata; the server answers 409 COMMIT_FAILED when the table moved underneath or the same idempotency key was reused with different content.

**Parameters**

- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `table` (required, string) — Name of the table
- `metadata_location` (required, string) — s3:// URI of the table metadata JSON file to point the table at
- `version_token` (required, string) — Version token the table must still carry for the write to apply (compare-and-swap)
- `commit_id` (optional, string or null) — Optional caller-supplied commit identifier
- `idempotency_key` (optional, string or null) — Optional 36-character hyphenated UUID sent as the Iceberg REST Idempotency-Key header and idempotency-key body field. Reusing one key with different content is refused with 409 COMMIT_FAILED

#### `admin_iceberg_get_external_catalog_bridge`

Read the external catalog bridge of an Iceberg table: whether one is configured, which external catalogs (Polaris, Glue, DLF, Hive Metastore) the server can import from, and each catalog's capability status and reason. Read-only.

**Parameters**

- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `table` (required, string) — Name of the table

#### `admin_iceberg_put_external_catalog_bridge`

Configure the external catalog bridge of an Iceberg table so RustFS tracks the table's twin in Polaris, Glue, DLF, or Hive Metastore. String fields are capped at 512 characters and the mode fields must be exactly 'rustfs-authoritative', 'rustfs-table-credentials', or 'manual'.

**Parameters**

- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `table` (required, string) — Name of the table
- `catalog` (required, string) — External catalog kind: 'polaris', 'glue', 'dlf', or 'hive-metastore'
- `external_namespace` (required, string) — Namespace of the table in the external catalog (at most 512 characters, no '/', '\\', or control characters)
- `external_table` (required, string) — Table name in the external catalog (at most 512 characters, no '/', '\\', or control characters)
- `external_catalog_id` (optional, string or null) — Optional identifier of the table in the external catalog (at most 512 characters, no '/', '\\', or control characters)
- `external_table_uuid` (optional, string or null) — Optional 36-character hyphenated UUID of the table in the external catalog
- `metadata_location` (optional, string or null) — Optional s3:// URI of the metadata JSON the bridge starts from
- `external_version_token` (optional, string or null) — Optional version token of the external table's metadata
- `policy_mode` (optional, string or null) — Optional policy mode: 'rustfs-authoritative', 'rustfs-table-credentials', or 'manual'
- `credential_mode` (optional, string or null) — Optional credential mode: 'rustfs-authoritative', 'rustfs-table-credentials', or 'manual'
- `sync_mode` (optional, string or null) — Optional sync mode: 'rustfs-authoritative', 'rustfs-table-credentials', or 'manual'
- `properties` (optional, object or null) — Optional key-value bridge properties

#### `admin_iceberg_sync_external_catalog`

Sync an Iceberg table to metadata its external catalog knows: point the table at a metadata-location reported by Polaris, Glue, DLF, or Hive Metastore. With `expected_version_token` and `expected_metadata_location` both given the server commits compare-and-swap against the current pointer; with both absent it registers the table. The tool refuses a half-given pair locally.

**Parameters**

- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `table` (required, string) — Name of the table
- `catalog` (required, string) — External catalog kind: 'polaris', 'glue', 'dlf', or 'hive-metastore'
- `external_namespace` (required, string) — Namespace of the table in the external catalog (at most 512 characters, no '/', '\\', or control characters)
- `external_table` (required, string) — Table name in the external catalog (at most 512 characters, no '/', '\\', or control characters)
- `metadata_location` (required, string) — s3:// URI of the metadata JSON file to sync the table to
- `external_table_uuid` (optional, string or null) — Optional 36-character hyphenated UUID of the table in the external catalog
- `external_catalog_id` (optional, string or null) — Optional identifier of the table in the external catalog (at most 512 characters)
- `external_version_token` (optional, string or null) — Optional version token of the external table's metadata
- `expected_version_token` (optional, string or null) — Optional current version token for a compare-and-swap sync commit. Must be given together with expected_metadata_location, or both omitted for a registration sync
- `expected_metadata_location` (optional, string or null) — Optional current metadata-location for a compare-and-swap sync commit. Must be given together with expected_version_token, or both omitted for a registration sync
- `commit_id` (optional, string or null) — Optional caller-supplied commit identifier
- `idempotency_key` (optional, string or null) — Optional 36-character hyphenated UUID sent as the Iceberg REST Idempotency-Key header and idempotency-key body field
- `policy_mode` (optional, string or null) — Optional policy mode: 'rustfs-authoritative', 'rustfs-table-credentials', or 'manual'
- `credential_mode` (optional, string or null) — Optional credential mode: 'rustfs-authoritative', 'rustfs-table-credentials', or 'manual'
- `rollback_strategy` (optional, string or null) — Optional rollback strategy name the bridge records for the sync
- `properties` (optional, object or null) — Optional key-value bridge properties

#### `admin_iceberg_get_table_credentials`

Load the temporary storage credentials (S3 access key, secret key, and session token) an Iceberg REST client uses to read and write one table — the Iceberg REST LoadCredentials flow. The answer carries live secrets — share it carefully. Unavailable with `--allowed-buckets` and hidden under `--read-only` (it mints credentials despite the GET route). With the server's default configuration credential vending is unsupported and the answer says so with an empty `storage-credentials` list.

**Parameters**

- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `table` (required, string) — Name of the table

#### `admin_iceberg_run_table_maintenance`

Plan or run an Iceberg table's metadata maintenance: retain recent metadata files, delete planned files, expire snapshots, and compact data files. Without a committing or deleting flag this returns the server's dry-run plan only. At most one of `delete`, `commit_snapshot_expiration`, and `commit_compaction` may be true per run, `commit_compaction` requires `compaction`, and every committing or deleting run needs `confirm: true` — refused locally otherwise.

**Parameters**

- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `table` (required, string) — Name of the table
- `retain_recent_metadata_files` (optional, integer or null) — Number of recent metadata files to retain beyond the plan (default: 0)
- `delete` (optional, boolean or null) — Set true to delete the files the plan names (default: false; needs confirm: true)
- `snapshot_expiration` (optional, object or null) — Optional snapshot-expiration plan as a JSON object validated by RustFS; both keys are required and no other key is accepted (e.g. {"min-snapshots-to-keep": 1, "max-snapshot-age-ms": 86400000})
- `commit_snapshot_expiration` (optional, boolean or null) — Set true to commit the snapshot-expiration plan (default: false; needs confirm: true)
- `compaction` (optional, object or null) — Optional compaction plan as a JSON object validated by RustFS; all four keys are required and no other key is accepted (e.g. {"target-file-size-bytes": 134217728, "small-file-threshold-bytes": 16777216, "min-input-files": 4, "max-rewrite-bytes-per-job": 536870912})
- `commit_compaction` (optional, boolean or null) — Set true to commit the compaction plan; requires compaction (default: false; needs confirm: true)
- `confirm` (optional, boolean or null) — Set true when delete, commit_snapshot_expiration, or commit_compaction is true. Refused locally otherwise

#### `admin_iceberg_get_table_maintenance_job`

Read one Iceberg table metadata maintenance job's report. Pass a job UUID or the alias 'current' or 'latest'; a missing job answers 400 maintenance job not found. Read-only.

**Parameters**

- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `table` (required, string) — Name of the table
- `job` (required, string) — Maintenance job UUID, or the alias 'current' or 'latest' for the most recent job

#### `admin_iceberg_get_table_maintenance_scheduler`

Read an Iceberg table's maintenance scheduler report: status, configuration source, whether background runs and deletes are enabled, worker pause state, retries, quarantine, audit timeline, and the recommended actions. Read-only.

**Parameters**

- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `table` (required, string) — Name of the table

#### `admin_iceberg_list_namespaces`

List Iceberg namespaces in a warehouse, optionally under a parent namespace and with pagination.

**Parameters**

- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `page_size` (optional, integer or null) — Optional page size (positive integer, max 1000)
- `page_token` (optional, string or null) — Continuation token from a previous list response. Pass an empty string for the first page with the default page size
- `parent` (optional, string or null) — Optional parent namespace to list direct children under (dot-separated or unit-separator-delimited, e.g. 'analytics' or 'analytics.daily')

#### `admin_iceberg_create_namespace`

Create a new Iceberg namespace (single or multi-level) in a warehouse with optional properties.

**Parameters**

- `namespace` (required, array of string) — Non-empty list of namespace levels, e.g. ['analytics'] or ['analytics', 'daily']
- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `properties` (optional, map of string or null) — Optional key-value properties to store on the namespace

#### `admin_iceberg_get_namespace`

Load an Iceberg namespace's metadata and properties.

**Parameters**

- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f', e.g. 'analytics.daily')
- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse

#### `admin_iceberg_update_namespace_properties`

Update and/or remove properties on an Iceberg namespace.

**Parameters**

- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `removals` (optional, array of string or null) — Optional property keys to remove from the namespace
- `updates` (optional, map of string or null) — Optional key-value properties to insert or overwrite

#### `admin_iceberg_delete_namespace`

Delete an empty Iceberg namespace from a warehouse.

**Parameters**

- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f', e.g. 'analytics.daily')
- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse

#### `admin_iceberg_list_tables`

List Iceberg tables in a namespace with optional pagination.

**Parameters**

- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `page_size` (optional, integer or null) — Optional page size (positive integer, max 1000)
- `page_token` (optional, string or null) — Continuation token from a previous list response. Pass an empty string for the first page with the default page size

#### `admin_iceberg_create_table`

Create an Iceberg table in a namespace with the given schema and optional location, partition spec, write order, stage-create flag, and properties.

**Parameters**

- `name` (required, string) — Name of the table to create
- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `schema` (required, JSON value) — Iceberg table schema as a JSON object
- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `idempotency_key` (optional, string or null) — Caller-supplied hyphenated UUID, sent as the `Idempotency-Key` HTTP header. Use only when `admin_iceberg_get_config` shows `idempotency-key-lifetime`. Retry the same request with the same key within that lifetime; MCP does not automatically retry.
- `location` (optional, string or null) — Optional custom s3:// table location inside the warehouse
- `partition_spec` (optional, JSON value) — Optional Iceberg partition-spec JSON object
- `properties` (optional, map of string or null) — Optional key-value table properties
- `stage_create` (optional, boolean or null) — Set true to stage table creation without publishing to the catalog (default: false)
- `write_order` (optional, JSON value) — Optional Iceberg write-order (sort order) JSON object

#### `admin_iceberg_get_table`

Load an Iceberg table's metadata and configuration. Use `snapshots: "all"` or `snapshots: "refs"` to choose which snapshots to include.

**Parameters**

- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `table` (required, string) — Name of the table
- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `snapshots` (optional, string or null) — Optional snapshot filter: 'all' (default, return all snapshots) or 'refs' (only snapshots referenced by refs or current-snapshot-id)

#### `admin_iceberg_commit_table`

Commit atomic metadata updates (requirements and updates) or a legacy metadata-location pointer update to an Iceberg table.

**Parameters**

- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `table` (required, string) — Name of the table
- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `commit_id` (optional, string or null) — Optional caller-supplied commit identifier
- `expected_metadata_location` (optional, string or null) — Optional expected current metadata-location
- `expected_version_token` (optional, string or null) — Optional expected version token for optimistic concurrency
- `idempotency_key` (optional, string or null) — Optional idempotency key for retrying a commit safely
- `new_metadata_location` (optional, string or null) — Optional new metadata-location for a legacy pointer commit (mutually exclusive with non-empty requirements/updates)
- `operation` (optional, string or null) — Optional commit operation label
- `requirements` (optional, array of JSON value or null) — Iceberg REST commit requirements (array of requirement objects). Sent as [] if omitted on standard commits
- `updates` (optional, array of JSON value or null) — Iceberg REST commit updates (array of update objects). Sent as [] if omitted on standard commits
- `writer` (optional, string or null) — Optional writer identifier recorded with the commit

#### `admin_iceberg_delete_table`

Drop an Iceberg table from a namespace.

**Parameters**

- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `table` (required, string) — Name of the table to drop
- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `purge_requested` (optional, boolean or null) — Optional purgeRequested flag (RustFS currently rejects purgeRequested=true with 406)

#### `admin_iceberg_rename_table`

Rename or move an Iceberg table to another name or namespace within the same warehouse.

**Parameters**

- `destination_namespace` (required, array of string) — Destination namespace levels, e.g. ['archive']
- `destination_table` (required, string) — New name of the table
- `source_namespace` (required, array of string) — Source namespace levels, e.g. ['analytics']
- `source_table` (required, string) — Current name of the table
- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse

#### `admin_iceberg_register_table`

Register an existing Iceberg table metadata file into a namespace.

**Parameters**

- `metadata_location` (required, string) — s3:// URI of the existing Iceberg metadata JSON file
- `name` (required, string) — Name of the table to register
- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `overwrite` (optional, boolean or null) — Omit or set `false` when using RustFS. RustFS rejects `true`.

#### `admin_iceberg_list_views`

List Iceberg views in a namespace with optional pagination.

**Parameters**

- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `page_size` (optional, integer or null) — Optional page size (positive integer, max 1000)
- `page_token` (optional, string or null) — Continuation token from a previous list response. Pass an empty string for the first page with the default page size

#### `admin_iceberg_create_view`

Create an Iceberg view in a namespace with the given schema, initial view-version, and optional location and properties.

**Parameters**

- `name` (required, string) — Name of the view to create
- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `schema` (required, JSON value) — Iceberg view schema as a JSON object
- `view_version` (required, JSON value) — Initial Iceberg view-version JSON object
- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `idempotency_key` (optional, string or null) — Caller-supplied hyphenated UUID, sent as the `Idempotency-Key` HTTP header. Use only when `admin_iceberg_get_config` shows `idempotency-key-lifetime`. Retry the same request with the same key within that lifetime; MCP does not automatically retry.
- `location` (optional, string or null) — Optional custom s3:// view location inside the warehouse
- `properties` (optional, map of string or null) — Optional key-value view properties

#### `admin_iceberg_get_view`

Load an Iceberg view's metadata and config.

**Parameters**

- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `view` (required, string) — Name of the view
- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse

#### `admin_iceberg_delete_view`

Drop an Iceberg view from a namespace.

**Parameters**

- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `view` (required, string) — Name of the view
- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse

#### `admin_iceberg_list_table_refs`

List all branches and tags (snapshot references) of an Iceberg table.

**Parameters**

- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `table` (required, string) — Name of the table
- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse

#### `admin_iceberg_put_table_ref`

Create or update a branch or tag reference on an Iceberg table pointing to a snapshot ID.

**Parameters**

- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `ref_name` (required, string) — Name of the branch or tag reference
- `ref_type` (required, string) — Reference type: 'branch' or 'tag'
- `snapshot_id` (required, integer) — Target Iceberg snapshot ID for the reference
- `table` (required, string) — Name of the table
- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `commit_id` (optional, string or null) — Optional caller-supplied commit identifier
- `expected_snapshot_id` (optional, integer) — Expected current snapshot ID for compare-and-swap. Omit to skip the snapshot ID condition. To require an absent reference, use `admin_iceberg_commit_table` with an `assert-ref-snapshot-id` requirement and a null `snapshot-id`.
- `idempotency_key` (optional, string or null) — Optional idempotency key
- `max_ref_age_ms` (optional, integer or null) — Optional maximum reference age in milliseconds
- `max_snapshot_age_ms` (optional, integer or null) — Optional maximum snapshot age in milliseconds on a branch
- `min_snapshots_to_keep` (optional, integer or null) — Optional minimum number of snapshots to keep on a branch
- `writer` (optional, string or null) — Optional writer identifier

#### `admin_iceberg_delete_table_ref`

Delete a branch or tag reference from an Iceberg table.

**Parameters**

- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `ref_name` (required, string) — Name of the branch or tag reference to delete
- `table` (required, string) — Name of the table
- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
- `commit_id` (optional, string or null) — Optional caller-supplied commit identifier
- `expected_snapshot_id` (optional, integer) — Expected current snapshot ID for compare-and-swap. Omit to skip the snapshot ID condition.
- `force` (optional, boolean or null) — Optional force flag (default: false)
- `idempotency_key` (optional, string or null) — Optional idempotency key
- `writer` (optional, string or null) — Optional writer identifier

#### `admin_iceberg_get_table_metadata_location`

Read the current metadata-location, version-token, generation, and warehouse-location of an Iceberg table.

**Parameters**

- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `table` (required, string) — Name of the table
- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse

#### `admin_iceberg_get_table_maintenance_config`

Inspect the maintenance configuration (snapshot expiration, compaction, metadata cleanup) of an Iceberg table.

**Parameters**

- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `table` (required, string) — Name of the table
- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse

#### `admin_iceberg_put_table_maintenance_config`

Replace the maintenance configuration of an Iceberg table.

**Parameters**

- `config` (required, object) — TableMaintenanceConfig JSON object validated by RustFS (e.g. snapshot_expiration, compaction, metadata_cleanup settings)
- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `table` (required, string) — Name of the table
- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse

#### `admin_iceberg_get_table_diagnostics`

Run catalog diagnostics for an Iceberg table (metadata consistency, orphan metadata files, and commit health).

**Parameters**

- `namespace` (required, string) — Namespace name (single level like 'analytics', or nested levels separated by '.' or '\u001f')
- `table` (required, string) — Name of the table
- `warehouse` (required, string) — Name of the S3 bucket acting as the Iceberg warehouse
