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

use rustfs_mcp::{Config, admin_client::AdminClient};

#[path = "../src/s3_client/fake_s3.rs"]
#[expect(
    dead_code,
    reason = "this test uses only the GET behavior of the shared fixture"
)]
mod fake_s3;
use fake_s3::{Answer, FakeS3};

#[tokio::test]
async fn test_signed_admin_request_keeps_query_out_of_trace_logs() {
    const MARKER: &str = "example-query-marker";
    let logs = tempfile::NamedTempFile::new().unwrap();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_ansi(false)
        .with_writer(logs.reopen().unwrap())
        .finish();
    // A dedicated test binary can install its subscriber before any admin
    // callsites run. Parallel lib tests could otherwise cache no interest
    // in callsites first reached without the scoped test subscriber.
    tracing::subscriber::set_global_default(subscriber).unwrap();

    let endpoint = FakeS3::start(|_| Answer::ok("{}"));
    let client = AdminClient::new(&Config {
        access_key_id: Some("AKIDEXAMPLE".into()),
        secret_access_key: Some("example-secret-key".into()),
        admin_endpoint_url: Some(endpoint.endpoint().into()),
        force_path_style: true,
        ..Config::default()
    })
    .unwrap();
    let path = format!("/rustfs/admin/v5/cluster?marker={MARKER}");
    client
        .get_json(&path)
        .await
        .expect("signed request succeeds");

    let requests = endpoint.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].target, path);
    assert!(requests[0].header("authorization").is_some());
    let logs = std::fs::read_to_string(logs.path()).unwrap();
    assert!(logs.contains("Admin request: GET /rustfs/admin/v5/cluster"));
    assert!(!logs.contains(MARKER));
}
