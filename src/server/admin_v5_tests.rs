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
use crate::s3_client::fake_s3::{Answer, FakeS3};
use serde_json::{Value, json};

async fn server(s3: &FakeS3, admin: &FakeS3) -> RustfsMcpServer {
    RustfsMcpServer::new(Config {
        access_key_id: Some("test".into()),
        secret_access_key: Some("test_secret".into()),
        endpoint_url: Some(s3.endpoint().into()),
        admin_endpoint_url: Some(admin.endpoint().into()),
        enable_admin: true,
        force_path_style: true,
        ..Config::default()
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn users_use_signed_v5_pages_on_the_admin_listener() {
    let s3 = FakeS3::start(|_| Answer::ok("{}"));
    let admin = FakeS3::start(|req| {
        assert!(req.header("authorization").is_some());
        assert_eq!(req.method, "GET");
        assert_eq!(req.target.split('?').next(), Some("/rustfs/admin/v5/users"));
        let page = match req.query("pageToken") {
            None => {
                json!({"users":[{"name":"users/alice","status":"ENABLED","policies":["policies/read"]}],"nextPageToken":"a+b/=="})
            }
            Some("a+b/==") => json!({"users":[{"name":"users/bob","status":"DISABLED"}]}),
            _ => panic!("bad token"),
        };
        Answer::ok(page.to_string())
    });
    let result = server(&s3, &admin).await.admin_list_users().await;
    assert!(
        result.contains("alice: ENABLED, policy: read") && result.contains("bob: DISABLED"),
        "{result}"
    );
    assert!(s3.requests().is_empty());
    assert_eq!(admin.requests().len(), 2);
}

#[tokio::test]
async fn repeated_tokens_fail_without_returning_a_partial_list() {
    let admin = FakeS3::start(|_| Answer::ok(r#"{"users":[],"nextPageToken":"same"}"#));
    let result = server(&admin, &admin).await.admin_list_users().await;
    assert!(result.contains("Failed to list"), "{result}");
    assert_eq!(admin.requests().len(), 2);
}

#[tokio::test]
async fn stale_quota_is_never_retried_or_downgraded() {
    let admin = FakeS3::start(|req| {
        if req.method == "GET" {
            assert_eq!(
                req.target,
                "/rustfs/admin/v5/buckets/photos/quota?view=CONFIG"
            );
            return Answer::ok(r#"{"etag":"rev+1"}"#);
        }
        assert_eq!(req.method, "PATCH");
        assert_eq!(
            req.target,
            "/rustfs/admin/v5/buckets/photos/quota?updateMask=limitBytes"
        );
        assert_eq!(
            serde_json::from_slice::<Value>(&req.body).unwrap(),
            json!({"etag":"rev+1","name":"buckets/photos/quota","limitBytes":"1024"})
        );
        Answer::with_headers(
            412,
            r#"{"error":{"status":"FAILED_PRECONDITION"}}"#,
            [("Content-Type", "application/json")],
        )
    });
    let result = server(&admin, &admin)
        .await
        .admin_set_bucket_quota(Parameters(AdminSetBucketQuotaRequest {
            bucket_name: "photos".into(),
            quota: 1024,
        }))
        .await;
    assert!(result.contains("Failed to set"), "{result}");
    assert_eq!(admin.requests().len(), 2);
}

#[tokio::test]
async fn missing_etag_blocks_the_write() {
    let admin = FakeS3::start(|_| Answer::ok("{}"));
    let result = server(&admin, &admin)
        .await
        .admin_set_bucket_quota(Parameters(AdminSetBucketQuotaRequest {
            bucket_name: "photos".into(),
            quota: 1024,
        }))
        .await;
    assert!(result.contains("Failed to set"), "{result}");
    assert_eq!(admin.requests().len(), 1);
}

/// Exercise the complete media handshake, including receipt binding. Claims
/// about size come from the control plane, independently of Content-Length.
pub(super) fn archive_endpoint(archive: Vec<u8>, truncated: bool) -> FakeS3 {
    use sha2::{Digest, Sha256};
    let hash = |bytes: &[u8]| {
        Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    };
    let expected = hash(&archive);
    FakeS3::start(move |r| {
        let path = r.target.split('?').next().unwrap();
        let body = || serde_json::from_slice::<Value>(&r.body).unwrap();
        let upload = "uploads/upload-1";
        let media = if archive.starts_with(b"inspect") {
            "application/vnd.rustfs.inspect-archive.v1"
        } else {
            "application/zip"
        };
        let response = match (r.method.as_str(), path) {
            (
                "POST",
                "/rustfs/admin/v5/iamExports"
                | "/rustfs/admin/v5/bucketMetadataExports"
                | "/rustfs/admin/v5/inspectionArchives",
            ) => {
                if path.ends_with("bucketMetadataExports") {
                    assert_eq!(body()["buckets"], json!(["probe.bucket-1"]));
                }
                if path.ends_with("inspectionArchives") {
                    assert_eq!(
                        body()["targets"],
                        json!([{"bucket":"media","object":"folder/photo.jpg"}])
                    );
                    assert_eq!(body()["encryptionKeyRef"], upload);
                }
                json!({"done":true,"response":{"name":"artifacts/archive","mediaType":media,"sizeBytes":archive.len().to_string(),"sha256":expected}})
            }
            ("GET", "/rustfs/admin/media/v5/artifacts/archive") => {
                let size = archive.len() - usize::from(truncated);
                return Answer::with_headers(
                    200,
                    String::from_utf8(archive[..size].to_vec()).unwrap(),
                    [("Content-Type", media)],
                );
            }
            ("POST", "/rustfs/admin/v5/uploads") => {
                let mut reservation = body();
                reservation["name"] = upload.into();
                reservation["state"] = "PENDING".into();
                reservation
            }
            ("PUT", "/rustfs/admin/media/v5/uploads/upload-1") => {
                assert_eq!(r.header("content-type"), Some("application/octet-stream"));
                json!({"name":upload,"sha256":hash(&r.body),"sizeBytes":r.body.len().to_string(),"state":"READY"})
            }
            ("POST", "/rustfs/admin/v5/iamImports" | "/rustfs/admin/v5/bucketMetadataImports") => {
                assert!(r.has("requestId"));
                assert_eq!(body()["upload"], upload);
                let preview = body()["validateOnly"] == true;
                if !preview {
                    assert_eq!(body()["planId"], "reviewed");
                }
                json!({"done":true,"metadata":{"validateOnly":preview},"response":{"planId":"reviewed","applied":"2","failed":"0","unconfirmed":"0","skipped":"0"}})
            }
            _ => panic!("unexpected archive request"),
        };
        Answer::ok(response.to_string())
    })
}

#[tokio::test]
async fn incomplete_speed_tests_never_claim_success_or_retry() {
    let s3 = FakeS3::start(|_| Answer::ok("{}"));
    for (done, state) in [
        (false, "RUNNING"),
        (true, "PARTIAL"),
        (true, "FAILED"),
        (true, "CANCELLED"),
        (true, "UNKNOWN"),
    ] {
        let admin = FakeS3::start(move |r| {
            assert_eq!(r.target, "/rustfs/admin/v5/speedTests");
            Answer::ok(
                json!({"name":"operations/test","done":done,"metadata":{"state":state}})
                    .to_string(),
            )
        });
        let result = server(&s3, &admin)
            .await
            .admin_speedtest(Parameters(AdminSpeedtestRequest {
                mode: Some("drive".into()),
            }))
            .await;
        assert!(result.starts_with('❌'), "{result}");
        assert_eq!(admin.requests().len(), 1);
    }
    assert!(s3.requests().is_empty());
}

#[tokio::test]
async fn v5_account_mfa_and_batch_iam_tools_hit_canonical_routes() {
    let admin = FakeS3::start(|req| match (req.method.as_str(), req.target.as_str()) {
        ("GET", "/rustfs/admin/v5/account/usage?view=DETAIL") => {
            Answer::ok(r#"{"name":"account/usage"}"#)
        }
        ("POST", "/rustfs/admin/v5/account:beginMfaChallenge") => {
            Answer::ok(r#"{"challenge":"c1"}"#)
        }
        ("POST", "/rustfs/admin/v5/account/mfa:enroll") => {
            Answer::ok(r#"{"secretBase32":"BASE32"}"#)
        }
        ("POST", "/rustfs/admin/v5/account/mfa:activate") => {
            Answer::ok(r#"{"recoveryCodes":["r1"]}"#)
        }
        ("POST", "/rustfs/admin/v5/account/mfa:disable") => Answer::ok(""),
        ("POST", "/rustfs/admin/v5/account/mfa:regenerateRecoveryCodes") => {
            Answer::ok(r#"{"recoveryCodes":["r2"]}"#)
        }
        ("GET", "/rustfs/admin/v5/oidcRuntime") => {
            Answer::ok(r#"{"providers":[],"restart_required":false}"#)
        }
        ("POST", "/rustfs/admin/v5/users/alice:setAccess") => {
            Answer::ok(r#"{"name":"users/alice","status":"ENABLED"}"#)
        }
        ("POST", "/rustfs/admin/v5/users:batchDelete")
        | ("POST", "/rustfs/admin/v5/groups:batchModifyMembers")
        | ("POST", "/rustfs/admin/v5/policyBindings:batchReplace")
        | ("POST", "/rustfs/admin/v5/serviceAccounts:batchDelete") => {
            Answer::ok(r#"{"name":"operations/batch-1","done":false}"#)
        }
        ("POST", "/rustfs/admin/v5/serviceAccounts?requestId=req-1") => {
            Answer::ok(r#"{"name":"serviceAccounts/sa1","accessKey":"sa1"}"#)
        }
        ("POST", "/rustfs/admin/v5/pluginDelegations/del-1:issueAttempt") => {
            Answer::ok(r#"{"accessKeyId":"ak","secretAccessKey":"sk"}"#)
        }
        (m, t) => panic!("unexpected {m} {t}"),
    });
    let srv = server(&admin, &admin).await;

    assert!(
        !srv.admin_get_account_usage(Parameters(AdminGetAccountUsageRequest {
            view: Some("DETAIL".into()),
        }))
        .await
        .starts_with('❌')
    );
    assert!(!srv.admin_begin_mfa_challenge().await.starts_with('❌'));
    assert!(
        !srv.admin_enroll_account_mfa(Parameters(AdminEnrollAccountMfaRequest {
            current_secret_key: None,
            code: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_activate_account_mfa(Parameters(AdminMfaCodeRequest {
            code: "123456".into(),
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_disable_account_mfa(Parameters(AdminDisableAccountMfaRequest {
            current_secret_key: "sec".into(),
            code: "123456".into(),
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_regenerate_mfa_recovery_codes(Parameters(AdminMfaCodeRequest {
            code: "123456".into(),
        }))
        .await
        .starts_with('❌')
    );
    assert!(!srv.admin_get_oidc_runtime().await.starts_with('❌'));
    assert!(
        !srv.admin_set_user_access(Parameters(AdminSetUserAccessRequest {
            user: "alice".into(),
            etag: "\"e1\"".into(),
            policies: Some(vec!["policies/read".into()]),
            add_groups: None,
            remove_groups: None,
            request_id: None,
        }))
        .await
        .starts_with('❌')
    );
    for res in [
        srv.admin_batch_delete_users(Parameters(AdminBatchIamRequest {
            requests: vec![json!({"name":"users/u1","etag":"\"e1\""})],
            request_id: Some("r1".into()),
        }))
        .await,
        srv.admin_batch_modify_group_members(Parameters(AdminBatchIamRequest {
            requests: vec![json!({"name":"groups/g1","etag":"\"e1\"","add":["users/u1"]})],
            request_id: Some("r2".into()),
        }))
        .await,
        srv.admin_batch_replace_policy_bindings(Parameters(AdminBatchIamRequest {
            requests: vec![json!({"principal":"users/u1","policies":[],"etag":"\"e1\""})],
            request_id: Some("r3".into()),
        }))
        .await,
        srv.admin_batch_delete_service_accounts(Parameters(AdminBatchIamRequest {
            requests: vec![json!({"name":"serviceAccounts/sa1","etag":"\"e1\""})],
            request_id: Some("r4".into()),
        }))
        .await,
    ] {
        assert!(!res.starts_with('❌'), "{res}");
    }
    assert!(
        !srv.admin_create_service_account(Parameters(AdminCreateServiceAccountRequest {
            parent: "users/alice".into(),
            secret_key: "supersecret".into(),
            access_key: Some("sa1".into()),
            policy: None,
            expire_time: None,
            display_name: None,
            description: None,
            request_id: Some("req-1".into()),
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_issue_plugin_attempt(Parameters(AdminIssuePluginAttemptRequest {
            delegation_id: "del-1".into(),
            tenant: "t1".into(),
            run_id: "run-1".into(),
            attempt_id: "att-1".into(),
            revision: "1".into(),
            deployment: "dep-1".into(),
            input: json!({"bucket":"b","object":"k"}),
            output_bucket: "out".into(),
            output_prefix: "p/".into(),
            ttl: "60s".into(),
        }))
        .await
        .starts_with('❌')
    );
    assert_eq!(admin.requests().len(), 14);
}

#[tokio::test]
async fn v5_cluster_operations_nodes_profiling_license_and_uploads_routes() {
    let admin = FakeS3::start(|req| match (req.method.as_str(), req.target.as_str()) {
        ("GET", "/rustfs/admin/v5/apiCapabilities") => {
            Answer::ok(r#"{"name":"apiCapabilities","apiVersion":"v5","methods":[]}"#)
        }
        ("GET", "/rustfs/admin/v5/operations?target=buckets&pageSize=10") => {
            Answer::ok(r#"{"operations":[]}"#)
        }
        ("GET", "/rustfs/admin/v5/operations/op-1") => {
            Answer::ok(r#"{"name":"operations/op-1","done":true}"#)
        }
        ("GET", "/rustfs/admin/v5/operations/op-1/results?pageSize=5") => {
            Answer::ok(r#"{"results":[]}"#)
        }
        ("POST", "/rustfs/admin/v5/operations/op-1:cancel") => {
            Answer::ok(r#"{"name":"operations/op-1","done":true}"#)
        }
        ("POST", "/rustfs/admin/v5/nodes/n1:freeze")
        | ("POST", "/rustfs/admin/v5/nodes/n1:unfreeze")
        | ("POST", "/rustfs/admin/v5/nodes/n1:restart")
        | ("POST", "/rustfs/admin/v5/nodes/n1:stop") => Answer::ok(r#"{"accepted":true}"#),
        ("GET", "/rustfs/admin/v5/profilingStatus") => {
            Answer::ok(r#"{"name":"profilingStatus","state":"IDLE"}"#)
        }
        ("POST", "/rustfs/admin/v5/profiles") => {
            Answer::ok(r#"{"name":"profiles/p1","kind":"THREADS","state":"RUNNING"}"#)
        }
        ("POST", "/rustfs/admin/v5/profiles/p1:stop") => {
            Answer::ok(r#"{"name":"operations/stop-p1","done":true}"#)
        }
        ("GET", "/rustfs/admin/v5/serverLicense")
        | ("POST", "/rustfs/admin/v5/serverLicense:import") => {
            Answer::ok(r#"{"name":"serverLicense","status":"ACTIVE"}"#)
        }
        ("POST", "/rustfs/admin/v5/diagnosticReports") => {
            Answer::ok(r#"{"name":"operations/diag-1","done":false}"#)
        }
        ("GET", "/rustfs/admin/v5/logEntries?pageSize=10") => Answer::ok(r#"{"logEntries":[]}"#),
        ("GET", "/rustfs/admin/v5/metricSamples?pageSize=10") => {
            Answer::ok(r#"{"metricSamples":[]}"#)
        }
        ("GET", "/rustfs/admin/v5/topLocks?count=20") => {
            Answer::ok(r#"{"total":0,"truncated":false,"locks":[]}"#)
        }
        (
            "GET",
            "/rustfs/admin/v5/pools/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        ) => Answer::ok(
            r#"{"name":"pools/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef","state":"CONFIGURED"}"#,
        ),
        ("GET", "/rustfs/admin/v5/uploads/up-1") => {
            Answer::ok(r#"{"name":"uploads/up-1","state":"READY"}"#)
        }
        ("DELETE", "/rustfs/admin/v5/uploads/up-1?etag=e1") => Answer::ok(""),
        ("GET", "/rustfs/admin/v5/artifacts/art-1") => Answer::ok(r#"{"name":"artifacts/art-1"}"#),
        (m, t) => panic!("unexpected {m} {t}"),
    });
    let srv = server(&admin, &admin).await;

    assert!(!srv.admin_get_api_capabilities().await.starts_with('❌'));
    assert!(
        !srv.admin_list_operations(Parameters(AdminListOperationsRequest {
            target: Some("buckets".into()),
            filter: None,
            page_size: Some(10),
            page_token: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_get_operation(Parameters(AdminOperationIdRequest {
            operation_id: "operations/op-1".into(),
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_list_operation_results(Parameters(AdminListOperationResultsRequest {
            operation_id: "op-1".into(),
            filter: None,
            page_size: Some(5),
            page_token: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_cancel_operation(Parameters(AdminOperationIdRequest {
            operation_id: "op-1".into(),
        }))
        .await
        .starts_with('❌')
    );
    let node_req = || AdminNodeControlRequest {
        node: "n1".into(),
        etag: "e1".into(),
        reason: "maint".into(),
        request_id: None,
    };
    assert!(
        !srv.admin_freeze_node(Parameters(node_req()))
            .await
            .starts_with('❌')
    );
    assert!(
        !srv.admin_unfreeze_node(Parameters(node_req()))
            .await
            .starts_with('❌')
    );
    assert!(
        !srv.admin_restart_node(Parameters(node_req()))
            .await
            .starts_with('❌')
    );
    assert!(
        !srv.admin_stop_node(Parameters(node_req()))
            .await
            .starts_with('❌')
    );
    assert!(!srv.admin_get_profiling_status().await.starts_with('❌'));
    assert!(
        !srv.admin_create_profile(Parameters(AdminCreateProfileRequest {
            kind: "THREADS".into(),
            duration: "10s".into(),
            request_id: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_stop_profile(Parameters(AdminStopProfileRequest {
            profile_id: "p1".into(),
            etag: "e1".into(),
            request_id: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(!srv.admin_get_server_license().await.starts_with('❌'));
    assert!(
        !srv.admin_import_server_license(Parameters(AdminImportServerLicenseRequest {
            license: "lic".into(),
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_create_diagnostic_report(Parameters(AdminCreateDiagnosticReportRequest {
            sections: vec!["cluster".into()],
            duration: None,
            request_id: None,
        }))
        .await
        .starts_with('❌')
    );
    let obs = || AdminObservationQueryRequest {
        start_time: None,
        end_time: None,
        filter: None,
        page_size: Some(10),
        page_token: None,
    };
    assert!(
        !srv.admin_list_log_entries(Parameters(obs()))
            .await
            .starts_with('❌')
    );
    assert!(
        !srv.admin_list_metric_samples(Parameters(obs()))
            .await
            .starts_with('❌')
    );
    assert!(
        !srv.admin_top_locks(Parameters(AdminTopLocksRequest { count: Some(20) }))
            .await
            .starts_with('❌')
    );
    assert!(
        !srv.admin_pools_status(Parameters(AdminPoolStatusRequest {
            pool: Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".into()),
            by_id: true,
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_get_upload(Parameters(AdminUploadIdRequest {
            upload_id: "up-1".into(),
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_delete_upload(Parameters(AdminDeleteUploadRequest {
            upload_id: "up-1".into(),
            etag: "e1".into(),
            request_id: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_get_artifact(Parameters(AdminArtifactIdRequest {
            artifact_id: "art-1".into(),
        }))
        .await
        .starts_with('❌')
    );
    assert_eq!(admin.requests().len(), 22);
}

#[tokio::test]
async fn v5_heal_delete_residues_scanner_config_and_site_tools_routes() {
    let admin = FakeS3::start(|req| match (req.method.as_str(), req.target.as_str()) {
        ("GET", "/rustfs/admin/v5/backgroundHeal") => {
            Answer::ok(r#"{"name":"backgroundHeal","state":"IDLE"}"#)
        }
        ("GET", "/rustfs/admin/v5/healSummary") => {
            Answer::ok(r#"{"name":"healSummary","pending":"0"}"#)
        }
        ("GET", "/rustfs/admin/v5/healJobs/j1") => Answer::ok(r#"{"name":"healJobs/j1"}"#),
        ("POST", "/rustfs/admin/v5/healJobs/j1:cancel") => Answer::ok(r#"{"accepted":true}"#),
        ("GET", "/rustfs/admin/v5/nodes/n1/healResponsibilities") => {
            Answer::ok(r#"{"healResponsibilities":[]}"#)
        }
        ("POST", "/rustfs/admin/v5/healResponsibilities/r1:refresh")
        | ("POST", "/rustfs/admin/v5/healResponsibilities/r1:recheck")
        | ("POST", "/rustfs/admin/v5/healResponsibilities/r1:acceptUnverifiedRisk") => {
            Answer::ok(r#"{"name":"healResponsibilities/r1","state":"OK"}"#)
        }
        ("GET", "/rustfs/admin/v5/deleteResidueInspection?bucket=b&object=k&pool=0&set=1") => {
            Answer::ok(r#"{"bucket":"b","object":"k"}"#)
        }
        ("GET", "/rustfs/admin/v5/deleteResidues?bucket=b") => {
            Answer::ok(r#"{"deleteResidues":[]}"#)
        }
        ("GET", "/rustfs/admin/v5/deleteResidues/res-1") => {
            Answer::ok(r#"{"name":"deleteResidues/res-1","discardable":true}"#)
        }
        ("POST", "/rustfs/admin/v5/deleteResidues/res-1:discard") => {
            Answer::ok(r#"{"reclaimed":1}"#)
        }
        ("GET", "/rustfs/admin/v5/scanner/config") | ("PUT", "/rustfs/admin/v5/scanner/config") => {
            Answer::ok(r#"{"can_update":true}"#)
        }
        ("GET", "/rustfs/admin/v5/scanner/progress") => Answer::ok(r#"{"state":"idle"}"#),
        ("GET", "/rustfs/admin/v5/configSections/scanner")
        | ("PATCH", "/rustfs/admin/v5/configSections/scanner?updateMask=values")
        | ("POST", "/rustfs/admin/v5/configSections/scanner:reset") => {
            Answer::ok(r#"{"name":"configSections/scanner"}"#)
        }
        ("PATCH", "/rustfs/admin/v5/configuration?updateMask=sections") => {
            Answer::ok(r#"{"name":"configuration"}"#)
        }
        ("PATCH", "/rustfs/admin/v5/kms/config?updateMask=defaultKey") => {
            Answer::ok(r#"{"name":"kms/config","defaultKey":"k1"}"#)
        }
        ("GET", "/rustfs/admin/v5/tiers/cold/mutations/m1")
        | ("POST", "/rustfs/admin/v5/tiers/cold/mutations/m1:cancel") => {
            Answer::ok(r#"{"name":"tiers/cold/mutations/m1"}"#)
        }
        ("GET", "/rustfs/admin/v5/siteReplication/adminEndpoint?deploymentId=d1")
        | ("PUT", "/rustfs/admin/v5/siteReplication/adminEndpoint") => {
            Answer::ok(r#"{"deploymentId":"d1","revision":2}"#)
        }
        ("GET", "/rustfs/admin/v5/siteReplication/repairStatus") => {
            Answer::ok(r#"{"name":"siteReplication/repairStatus"}"#)
        }
        ("POST", "/rustfs/admin/v5/siteReplication:testNetwork") => {
            Answer::ok(r#"{"name":"operations/net-1","done":false}"#)
        }
        (m, t) => panic!("unexpected {m} {t}"),
    });
    let srv = server(&admin, &admin).await;

    assert!(!srv.admin_background_heal_status().await.starts_with('❌'));
    assert!(
        !srv.admin_get_heal_summary(Parameters(AdminGetHealSummaryRequest { view: None }))
            .await
            .starts_with('❌')
    );
    assert!(
        !srv.admin_get_heal_job(Parameters(AdminGetHealJobRequest {
            job_id: "j1".into(),
            page_size: None,
            page_token: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_cancel_heal_job(Parameters(AdminCancelHealJobRequest {
            job_id: "j1".into(),
            etag: "e1".into(),
            request_id: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_list_node_heal_responsibilities(Parameters(
            AdminListNodeHealResponsibilitiesRequest {
                node: "n1".into(),
                filter: None,
                page_size: None,
                page_token: None,
            }
        ))
        .await
        .starts_with('❌')
    );
    let resp_act = || AdminHealResponsibilityActionRequest {
        responsibility_id: "r1".into(),
        expected_revision: "1".into(),
        expected_bucket_incarnation_id: "inc-1".into(),
        request_id: None,
    };
    assert!(
        !srv.admin_refresh_heal_responsibility(Parameters(resp_act()))
            .await
            .starts_with('❌')
    );
    assert!(
        !srv.admin_recheck_heal_responsibility(Parameters(resp_act()))
            .await
            .starts_with('❌')
    );
    assert!(
        !srv.admin_accept_heal_unverified_risk(Parameters(AdminAcceptHealUnverifiedRiskRequest {
            responsibility_id: "r1".into(),
            expected_revision: "1".into(),
            expected_bucket_incarnation_id: "inc-1".into(),
            acknowledge_unverified_data_risk: true,
            acknowledge_unknown_source_incarnation: None,
            acknowledge_bucket_incarnation_mismatch: None,
            reason: "approved".into(),
            reference: "INC-1".into(),
            request_id: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_inspect_delete_residue(Parameters(AdminInspectDeleteResidueRequest {
            bucket_name: "b".into(),
            object: "k".into(),
            pool: 0,
            set: 1,
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_list_delete_residues(Parameters(AdminListDeleteResiduesRequest {
            bucket_name: Some("b".into()),
            filter: None,
            view: None,
            page_size: None,
            page_token: None,
            cursor: None,
            limit: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_get_delete_residue(Parameters(AdminGetDeleteResidueRequest {
            residue_id: "res-1".into(),
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_discard_delete_residue(Parameters(AdminDiscardDeleteResidueRequest {
            residue_id: "res-1".into(),
            expected_fingerprint: "fp-1".into(),
            view: None,
            request_id: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(!srv.admin_get_scanner_config().await.starts_with('❌'));
    assert!(
        !srv.admin_update_scanner_config(Parameters(AdminUpdateScannerConfigRequest {
            speed: Some("fast".into()),
            max_concurrent_set_scans: None,
            max_concurrent_disk_scans: None,
            walkers_per_disk: None,
            disk_io_budget_iops: None,
            disk_io_budget_bytes_per_sec: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(!srv.admin_get_scanner_progress().await.starts_with('❌'));
    assert!(
        !srv.admin_get_config_section(Parameters(AdminGetConfigSectionRequest {
            section: "scanner".into(),
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_update_config_section(Parameters(AdminUpdateConfigSectionRequest {
            section: "scanner".into(),
            etag: "e1".into(),
            update_mask: "values".into(),
            values: Some(json!({"speed":"fast"})),
            secrets: None,
            request_id: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_reset_config_section(Parameters(AdminResetConfigSectionRequest {
            section: "scanner".into(),
            etag: "e1".into(),
            keys: vec!["speed".into()],
            request_id: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_update_configuration(Parameters(AdminUpdateConfigurationRequest {
            etag: "e1".into(),
            update_mask: "sections".into(),
            sections: vec![],
            request_id: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_kms_update_config(Parameters(AdminKmsUpdateConfigRequest {
            etag: "e1".into(),
            default_key: "k1".into(),
            update_mask: None,
            request_id: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_get_tier_mutation(Parameters(AdminGetTierMutationRequest {
            tier: "cold".into(),
            mutation_id: "m1".into(),
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_cancel_tier_mutation(Parameters(AdminCancelTierMutationRequest {
            tier: "cold".into(),
            mutation_id: "m1".into(),
            etag: "e1".into(),
            request_id: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_get_site_admin_endpoint(Parameters(AdminGetSiteAdminEndpointRequest {
            deployment_id: "d1".into(),
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_register_site_admin_endpoint(Parameters(
            AdminRegisterSiteAdminEndpointRequest {
                data_endpoint: "https://s3.example.com".into(),
                admin_endpoint: "https://admin.example.com".into(),
                data_ca_cert_pem: None,
                admin_ca_cert_pem: None,
                access_key: "ak".into(),
                secret_key: "sk".into(),
                expected_deployment_id: "d1".into(),
                expected_revision: 1,
            }
        ))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_site_replication_repair_status(Parameters(
            AdminSiteReplicationRepairStatusRequest {
                operation_id: None,
                site: None,
            }
        ))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_test_site_network(Parameters(AdminTestSiteNetworkRequest {
            sites: vec!["replicationSites/d1".into()],
            duration: "5s".into(),
            request_id: None,
        }))
        .await
        .starts_with('❌')
    );
    assert_eq!(admin.requests().len(), 26);
}

#[tokio::test]
async fn v5_buckets_objects_kv_legacy_repair_and_vectors_routes() {
    let admin = FakeS3::start(|req| match (req.method.as_str(), req.target.as_str()) {
        ("POST", "/rustfs/admin/v5/buckets:provision")
        | ("POST", "/rustfs/admin/v5/bucketSetups/s1:resume")
        | ("POST", "/rustfs/admin/v5/buckets/b1/replication:saveRule")
        | ("POST", "/rustfs/admin/v5/buckets/b1/objectDeletions?requestId=req-del")
        | ("POST", "/rustfs/admin/v5/objectTransfers?requestId=req-xfer")
        | ("POST", "/rustfs/admin/v5/legacyReplicaMetadata:repair") => {
            Answer::ok(r#"{"name":"operations/op-b","done":false}"#)
        }
        ("DELETE", "/rustfs/admin/v5/buckets/b1?etag=e1") => Answer::ok(""),
        ("GET", "/rustfs/admin/v5/buckets/b1/settings?view=FULL")
        | ("PATCH", "/rustfs/admin/v5/buckets/b1/settings?updateMask=tags")
        | ("POST", "/rustfs/admin/v5/buckets/b1/settings:clear") => {
            Answer::ok(r#"{"name":"buckets/b1/settings"}"#)
        }
        ("GET", "/rustfs/admin/v5/buckets/b1/lifecycle")
        | ("POST", "/rustfs/admin/v5/buckets/b1/lifecycle:saveRule")
        | ("POST", "/rustfs/admin/v5/buckets/b1/lifecycle:removeRule") => {
            Answer::ok(r#"{"name":"buckets/b1/lifecycle"}"#)
        }
        ("GET", "/rustfs/admin/v5/buckets/b1/notifications")
        | ("POST", "/rustfs/admin/v5/buckets/b1/notifications:saveRule")
        | ("POST", "/rustfs/admin/v5/buckets/b1/notifications:removeRule") => {
            Answer::ok(r#"{"name":"buckets/b1/notifications"}"#)
        }
        ("GET", "/rustfs/admin/v5/buckets/b1/replication") => {
            Answer::ok(r#"{"name":"buckets/b1/replication"}"#)
        }
        ("POST", "/rustfs/admin/v5/buckets/b1/replication:removeRule") => {
            Answer::ok(r#"{"state":"SUCCEEDED","ruleId":"r1"}"#)
        }
        ("POST", "/rustfs/admin/v5/buckets/b1/integrityJobs") => {
            Answer::ok(r#"{"name":"buckets/b1/integrityJobs/ij1"}"#)
        }
        ("GET", "/rustfs/admin/v5/buckets/b1/kvOverview?includeSample=true") => {
            Answer::ok(r#"{"name":"buckets/b1/kvOverview","bindingEtag":"e1"}"#)
        }
        ("POST", "/rustfs/admin/v5/buckets/b1/kvEntries:verifyRead") => {
            Answer::ok(r#"{"ok":true}"#)
        }
        ("GET", "/rustfs/admin/v5/buckets/b1/objectEntries?prefix=p%2F") => {
            Answer::ok(r#"{"objectEntries":[]}"#)
        }
        ("POST", "/rustfs/admin/v5/buckets/b1/objectVersions:search") => {
            Answer::ok(r#"{"objectVersions":[]}"#)
        }
        ("POST", "/rustfs/admin/v5/buckets/b1/objects:inspect") => {
            Answer::ok(r#"{"object":"k1","revision":"rev1"}"#)
        }
        ("POST", "/rustfs/admin/v5/buckets/b1/objects:modifyTags") => {
            Answer::ok(r#"{"object":"k1","etag":"e2","tags":[]}"#)
        }
        ("GET", "/rustfs/admin/v5/legacyReplicaMetadata?bucket=b1") => {
            Answer::ok(r#"{"name":"legacyReplicaMetadata","planId":"p1","etag":"e1","count":"0"}"#)
        }
        ("POST", "/rustfs/admin/v5/buckets/b1:repairReplicaMetadata")
        | ("POST", "/rustfs/admin/v5/buckets/b1:repairReplicaTags") => {
            Answer::ok(r#"{"accepted":true}"#)
        }
        ("POST", "/rustfs/admin/v5/vectorBuckets/vb1/indexes/idx1/vectors:checkKeys") => {
            Answer::ok(r#"{"present":[true]}"#)
        }
        ("POST", "/rustfs/admin/v5/vectorBuckets/vb1/indexes/idx1/vectors:queryByKey") => {
            Answer::ok(r#"{"matches":[],"distanceMetric":"cosine"}"#)
        }
        (m, t) => panic!("unexpected {m} {t}"),
    });
    let srv = server(&admin, &admin).await;

    assert!(
        !srv.admin_provision_bucket(Parameters(AdminProvisionBucketRequest {
            bucket_name: "b1".into(),
            versioning: true,
            object_lock: false,
            retention: None,
            quota: None,
            request_id: Some("r1".into()),
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_resume_bucket_provisioning(Parameters(AdminResumeBucketProvisioningRequest {
            setup_id: "s1".into(),
            etag: "e1".into(),
            request_id: Some("r2".into()),
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_delete_bucket(Parameters(AdminDeleteBucketRequest {
            bucket_name: "b1".into(),
            etag: "e1".into(),
            request_id: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_get_bucket_settings(Parameters(AdminGetBucketSettingsRequest {
            bucket_name: "b1".into(),
            view: Some("FULL".into()),
            sections: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_update_bucket_settings(Parameters(AdminUpdateBucketSettingsRequest {
            bucket_name: "b1".into(),
            update_mask: "tags".into(),
            body: json!({"etag":"e1","tags":[]}),
            request_id: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_clear_bucket_setting(Parameters(AdminClearBucketSettingRequest {
            bucket_name: "b1".into(),
            body: json!({"section":"tags","etag":"e1"}),
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_get_bucket_lifecycle(Parameters(AdminBucketNameRequest {
            bucket_name: "b1".into(),
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_save_bucket_lifecycle_rule(Parameters(AdminSaveBucketLifecycleRuleRequest {
            bucket_name: "b1".into(),
            kind: "STANDARD".into(),
            intent: "CREATE".into(),
            rule_id: None,
            etag: "e1".into(),
            rule: json!({}),
            request_id: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_remove_bucket_lifecycle_rule(Parameters(
            AdminRemoveBucketLifecycleRuleRequest {
                bucket_name: "b1".into(),
                kind: "STANDARD".into(),
                rule_id: "r1".into(),
                etag: "e1".into(),
                request_id: None,
            }
        ))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_get_bucket_notifications(Parameters(AdminBucketNameRequest {
            bucket_name: "b1".into(),
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_save_bucket_notification_rule(Parameters(
            AdminSaveBucketNotificationRuleRequest {
                bucket_name: "b1".into(),
                intent: "CREATE".into(),
                rule_id: None,
                etag: "e1".into(),
                rule: json!({}),
            }
        ))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_remove_bucket_notification_rule(Parameters(
            AdminRemoveBucketNotificationRuleRequest {
                bucket_name: "b1".into(),
                rule_id: "r1".into(),
                etag: "e1".into(),
            }
        ))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_get_bucket_replication(Parameters(AdminBucketNameRequest {
            bucket_name: "b1".into(),
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_save_bucket_replication_rule(Parameters(
            AdminSaveBucketReplicationRuleRequest {
                bucket_name: "b1".into(),
                intent: "CREATE".into(),
                rule_id: None,
                etag: "e1".into(),
                rule: json!({}),
                destination: json!({}),
                request_id: Some("r3".into()),
            }
        ))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_remove_bucket_replication_rule(Parameters(
            AdminRemoveBucketReplicationRuleRequest {
                bucket_name: "b1".into(),
                rule_id: "r1".into(),
                etag: "e1".into(),
                request_id: None,
            }
        ))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_create_integrity_job(Parameters(AdminCreateIntegrityJobRequest {
            bucket_name: "b1".into(),
            mode: "AUDIT".into(),
            prefix: None,
            version_id: None,
            request_id: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_get_kv_overview(Parameters(AdminGetKvOverviewRequest {
            bucket_name: "b1".into(),
            include_sample: Some(true),
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_verify_kv_entry_read(Parameters(AdminVerifyKvEntryReadRequest {
            bucket_name: "b1".into(),
            key: "k1".into(),
            binding_etag: "e1".into(),
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_list_object_entries(Parameters(AdminListObjectEntriesRequest {
            bucket_name: "b1".into(),
            prefix: Some("p/".into()),
            delimiter: None,
            deleted_view: None,
            search: None,
            page_size: None,
            page_token: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_search_object_versions(Parameters(AdminSearchObjectVersionsRequest {
            bucket_name: "b1".into(),
            object: "k1".into(),
            page_size: None,
            page_token: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_inspect_object_metadata(Parameters(AdminInspectObjectMetadataRequest {
            bucket_name: "b1".into(),
            object: "k1".into(),
            version_id: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_modify_object_tags(Parameters(AdminModifyObjectTagsRequest {
            bucket_name: "b1".into(),
            object: "k1".into(),
            version_id: None,
            etag: "e1".into(),
            upsert: Some(vec![json!({"key":"a","value":"b"})]),
            remove: None,
            request_id: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_create_object_deletion(Parameters(AdminCreateObjectDeletionRequest {
            bucket_name: "b1".into(),
            body: json!({"scope":"EXACT","object":"k1","allVersions":false,"confirm":true}),
            request_id: Some("req-del".into()),
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_create_object_transfer(Parameters(AdminCreateObjectTransferRequest {
            source_bucket: "b1".into(),
            source_object: "k1".into(),
            source_version_id: None,
            destination_bucket: "b2".into(),
            destination_object: "k2".into(),
            mode: "COPY".into(),
            expected_source_content_etag: None,
            request_id: Some("req-xfer".into()),
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_get_legacy_replica_metadata(Parameters(AdminGetLegacyReplicaMetadataRequest {
            bucket_name: "b1".into(),
            prefix: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_repair_legacy_replica_metadata(Parameters(
            AdminRepairLegacyReplicaMetadataRequest {
                plan_id: "p1".into(),
                etag: "e1".into(),
                validate_only: true,
                request_id: None,
            }
        ))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_repair_replica_metadata(Parameters(AdminRepairReplicaMetadataRequest {
            bucket_name: "b1".into(),
            object: "k1".into(),
            version_id: "v1".into(),
            expected_digest: "d1".into(),
            metadata: json!({}),
            reason: "fix".into(),
            request_id: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_repair_replica_tags(Parameters(AdminRepairReplicaTagsRequest {
            bucket_name: "b1".into(),
            object: "k1".into(),
            version_id: "v1".into(),
            expected_digest: "d1".into(),
            tags: vec![json!({"key":"a","value":"b"})],
            request_id: None,
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_check_vector_keys(Parameters(AdminCheckVectorKeysRequest {
            vector_bucket_name: "vb1".into(),
            index_name: "idx1".into(),
            keys: vec!["vk1".into()],
        }))
        .await
        .starts_with('❌')
    );
    assert!(
        !srv.admin_query_vectors_by_key(Parameters(AdminQueryVectorsByKeyRequest {
            vector_bucket_name: "vb1".into(),
            index_name: "idx1".into(),
            key: "vk1".into(),
            top_k: 5,
            filter: None,
            text: None,
            return_metadata: Some(true),
            page_size: None,
            page_token: None,
        }))
        .await
        .starts_with('❌')
    );
    assert_eq!(admin.requests().len(), 30);
}

#[tokio::test]
async fn admin_read_rejects_empty_body_and_operation_receipts_stay_honest() {
    // 1. Missing read body must be rejected (never synthesized as `{}`).
    let empty_read = FakeS3::start(|_| Answer::ok(""));
    let srv = server(&empty_read, &empty_read).await;
    let out = srv.admin_get_server_license().await;
    assert!(
        out.starts_with('❌') && out.contains("Missing response"),
        "{out}"
    );
    assert_eq!(empty_read.requests().len(), 1);

    // 2. Pending rebalance receipt reports pending + operation name, no auto-retry.
    let pending = FakeS3::start(|r| {
        assert_eq!(r.target, "/rustfs/admin/v5/cluster:startRebalance");
        Answer::ok(
            r#"{"name":"operations/rebalance-1","done":false,"metadata":{"state":"RUNNING"}}"#,
        )
    });
    let srv = server(&pending, &pending).await;
    let out = srv.admin_rebalance_start().await;
    assert!(
        out.contains("Rebalance start submitted (pending)!")
            && out.contains("operations/rebalance-1")
            && out.contains("**Done:** false"),
        "{out}"
    );
    assert_eq!(pending.requests().len(), 1);

    // 3. Terminal failed operation receipt is preserved by admin_get_operation.
    let failed_op = FakeS3::start(|r| {
        assert_eq!(r.target, "/rustfs/admin/v5/operations/op-fail");
        Answer::ok(
            r#"{"name":"operations/op-fail","done":true,"metadata":{"state":"FAILED"},"error":{"code":500,"status":"INTERNAL","message":"disk full"}}"#,
        )
    });
    let srv = server(&failed_op, &failed_op).await;
    let out = srv
        .admin_get_operation(Parameters(AdminOperationIdRequest {
            operation_id: "op-fail".into(),
        }))
        .await;
    assert!(
        out.contains("Operation retrieved (failed)")
            && out.contains("operations/op-fail")
            && out.contains("disk full"),
        "{out}"
    );

    // 4. Mismatched operation receipt name is rejected.
    let mismatch = FakeS3::start(|_| {
        Answer::ok(r#"{"name":"operations/other","done":true,"metadata":{"state":"SUCCEEDED"}}"#)
    });
    let srv = server(&mismatch, &mismatch).await;
    let out = srv
        .admin_get_operation(Parameters(AdminOperationIdRequest {
            operation_id: "expected".into(),
        }))
        .await;
    assert!(out.starts_with('❌'), "{out}");

    // 5. Completed mutation with non-zero failed counter is rejected with no retry.
    let partial_mut = FakeS3::start(|_| {
        Answer::ok(
            r#"{"name":"operations/b1","done":true,"metadata":{"state":"SUCCEEDED"},"response":{"failed":1,"unconfirmed":0}}"#,
        )
    });
    let srv = server(&partial_mut, &partial_mut).await;
    let out = srv
        .admin_batch_delete_users(Parameters(AdminBatchIamRequest {
            requests: vec![json!({"name":"users/u1","etag":"\"e1\""})],
            request_id: Some("r1".into()),
        }))
        .await;
    assert!(out.starts_with('❌') && out.contains("failed"), "{out}");
    assert_eq!(partial_mut.requests().len(), 1);
}

#[tokio::test]
async fn background_heal_renders_complete_and_partial_omitted_counters_honestly() {
    let complete = FakeS3::start(|r| {
        assert_eq!(r.target, "/rustfs/admin/v5/backgroundHeal");
        Answer::ok(
            r#"{"name":"backgroundHeal","state":"IDLE","partial":false,"queueLength":"0","activeTasks":"0","healedItems":"42","coverage":{"expected":"4","responded":"4","unknown":"0"}}"#,
        )
    });
    let srv = server(&complete, &complete).await;
    let out = srv.admin_background_heal_status().await;
    assert!(
        out.contains("**Queue length:** 0")
            && out.contains("**Healed items:** 42")
            && out.contains("**Partial:** false")
            && !out.contains("partial view"),
        "{out}"
    );

    let partial = FakeS3::start(|r| {
        assert_eq!(r.target, "/rustfs/admin/v5/backgroundHeal");
        Answer::ok(
            r#"{"name":"backgroundHeal","state":"DEGRADED","partial":true,"coverage":{"expected":"4","responded":"2","unknown":"2"}}"#,
        )
    });
    let srv = server(&partial, &partial).await;
    let out = srv.admin_background_heal_status().await;
    assert!(
        out.contains("**Queue length:** unknown")
            && out.contains("**Active tasks:** unknown")
            && out.contains("**Healed items:** unknown")
            && out.contains("**Partial:** true")
            && out.contains("partial view"),
        "{out}"
    );
}

#[tokio::test]
async fn capability_cache_invalidates_and_refreshes_across_rolling_upgrade() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let phase = Arc::new(AtomicUsize::new(0));
    let phase_srv = Arc::clone(&phase);
    let endpoint = FakeS3::start(move |r| {
        let p = phase_srv.load(Ordering::SeqCst);
        if r.target == "/rustfs/admin/v5/apiCapabilities" {
            let body = if p == 0 {
                r#"{"name":"apiCapabilities","apiVersion":"v5","methods":["GetKmsKey"],"features":[]}"#
            } else {
                r#"{"name":"apiCapabilities","apiVersion":"v5","methods":["GetKmsKey"],"features":["STRICT_PATH_SEGMENTS"]}"#
            };
            return Answer::ok(body);
        }
        if p == 1 {
            // Simulate backend rolled over to STRICT_PATH_SEGMENTS and rejects
            // the legacy-signed request with 403.
            phase_srv.store(2, Ordering::SeqCst);
            return Answer::with_headers(
                403,
                r#"{"error":{"code":403,"status":"PERMISSION_DENIED"}}"#,
                [("Content-Type", "application/json")],
            );
        }
        Answer::ok(r#"{"name":"kmsKeys/a%2Fb","state":"ENABLED"}"#)
    });
    let srv = server(&endpoint, &endpoint).await;

    // Call 1: discovers apiCapabilities (non-strict) and caches it.
    let out1 = srv
        .admin_get_kms_key(Parameters(AdminKmsGetKeyRequest {
            key_id: "a/b".into(),
            include_impact: None,
        }))
        .await;
    assert!(!out1.starts_with('❌'), "{out1}");
    assert_eq!(
        endpoint
            .requests()
            .iter()
            .filter(|r| r.target == "/rustfs/admin/v5/apiCapabilities")
            .count(),
        1
    );

    // Call 2: hits cache (no second apiCapabilities call).
    let out2 = srv
        .admin_get_kms_key(Parameters(AdminKmsGetKeyRequest {
            key_id: "a/b".into(),
            include_impact: None,
        }))
        .await;
    assert!(!out2.starts_with('❌'), "{out2}");
    assert_eq!(
        endpoint
            .requests()
            .iter()
            .filter(|r| r.target == "/rustfs/admin/v5/apiCapabilities")
            .count(),
        1
    );

    // Backend rolls over -> Call 3 receives 403 -> invalidates cache (no auto-retry).
    phase.store(1, Ordering::SeqCst);
    let out3 = srv
        .admin_get_kms_key(Parameters(AdminKmsGetKeyRequest {
            key_id: "a/b".into(),
            include_impact: None,
        }))
        .await;
    assert!(out3.starts_with('❌'), "{out3}");

    // Call 4: re-discovers apiCapabilities (now STRICT_PATH_SEGMENTS) and succeeds.
    let out4 = srv
        .admin_get_kms_key(Parameters(AdminKmsGetKeyRequest {
            key_id: "a/b".into(),
            include_impact: None,
        }))
        .await;
    assert!(!out4.starts_with('❌'), "{out4}");
    assert_eq!(
        endpoint
            .requests()
            .iter()
            .filter(|r| r.target == "/rustfs/admin/v5/apiCapabilities")
            .count(),
        2
    );
}

#[test]
fn new_admin_tools_enforce_read_only_credentials_and_bucket_allowlist_guards() {
    use super::guard::ToolGuard;
    use rmcp::model::CallToolRequestParams;

    let call = |name: &'static str, args: serde_json::Value| -> CallToolRequestParams {
        serde_json::from_value(json!({"name": name, "arguments": args})).unwrap()
    };

    let readonly = ToolGuard::new(true, true, Vec::new(), Vec::new());
    assert!(
        readonly
            .check_request(&call("admin_get_operation", json!({"operation_id":"op-1"})))
            .is_ok()
    );
    assert!(
        readonly
            .check_request(&call("admin_get_heal_summary", json!({})))
            .is_ok()
    );
    assert!(
        readonly
            .check_request(&call("admin_get_api_capabilities", json!({})))
            .is_ok()
    );
    assert!(
        readonly
            .check_request(&call(
                "admin_freeze_node",
                json!({"node":"n1","etag":"e1","reason":"m"})
            ))
            .is_err()
    );
    assert!(
        readonly
            .check_request(&call("admin_enroll_account_mfa", json!({})))
            .is_err()
    );

    let restricted = ToolGuard::new(false, true, vec!["allowed-b".into()], Vec::new());
    // Bucket-scoped tools allow listed buckets and reject others.
    assert!(
        restricted
            .check_request(&call(
                "admin_provision_bucket",
                json!({"bucket_name":"allowed-b","versioning":true,"object_lock":false})
            ))
            .is_ok()
    );
    assert!(
        restricted
            .check_request(&call(
                "admin_provision_bucket",
                json!({"bucket_name":"other-b","versioning":true,"object_lock":false})
            ))
            .is_err()
    );
    // Cluster-wide, credential-managing, and vector tools are refused under --allowed-buckets.
    assert!(
        restricted
            .check_request(&call(
                "admin_freeze_node",
                json!({"node":"n1","etag":"e1","reason":"m"})
            ))
            .is_err()
    );
    assert!(
        restricted
            .check_request(&call("admin_enroll_account_mfa", json!({})))
            .is_err()
    );
    assert!(
        restricted
            .check_request(&call(
                "admin_check_vector_keys",
                json!({"vector_bucket_name":"vb","index_name":"i","keys":["k"]})
            ))
            .is_err()
    );
}
