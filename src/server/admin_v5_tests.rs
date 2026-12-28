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
