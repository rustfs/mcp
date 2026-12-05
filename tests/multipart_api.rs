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

use rmcp::handler::server::wrapper::Parameters;
use rustfs_mcp::{
    RustfsMcpServer, S3Client,
    server::{
        CompleteMultipartUploadRequest, CompletedPartWithChecksum, InitiateMultipartUploadRequest,
        ListPartsRequest, UploadPartCopyRequest, UploadPartRequest,
    },
};

#[test]
fn legacy_multipart_requests_are_still_constructible() {
    let _ = InitiateMultipartUploadRequest {
        bucket_name: String::new(),
        object_key: String::new(),
        content_type: None,
        storage_class: None,
        cache_control: None,
        metadata: None,
        server_side_encryption: None,
        kms_key_id: None,
        tagging: None,
        content_disposition: None,
        content_encoding: None,
        content_language: None,
        checksum_algorithm: None,
        object_lock_mode: None,
        object_lock_retain_until_date: None,
        object_lock_legal_hold_status: None,
        website_redirect_location: None,
        expires: None,
    };
    let _ = UploadPartRequest {
        local_file_path: String::new(),
        bucket_name: String::new(),
        object_key: String::new(),
        upload_id: String::new(),
        part_number: 1,
        checksum_algorithm: None,
    };
    let _ = UploadPartCopyRequest {
        bucket_name: String::new(),
        object_key: String::new(),
        upload_id: String::new(),
        part_number: 1,
        source_bucket: String::new(),
        source_key: String::new(),
        source_version_id: None,
        range: None,
        copy_source_sse_customer_algorithm: None,
        copy_source_sse_customer_key: None,
    };
    let _ = ListPartsRequest {
        bucket_name: String::new(),
        object_key: String::new(),
        upload_id: String::new(),
    };
    let complete = CompleteMultipartUploadRequest::<CompletedPartWithChecksum> {
        bucket_name: String::new(),
        object_key: String::new(),
        upload_id: String::new(),
        parts: Vec::new(),
    };
    // Type-check the existing handler call without contacting a backend.
    let _ = |server: &RustfsMcpServer| {
        drop(server.complete_multipart_upload_tool(Parameters(complete)));
    };
}

#[test]
fn multipart_sse_c_is_available_to_library_callers() {
    // This integration test builds against the public crate surface.
    let _ = S3Client::upload_part_with_sse;
    let _ = S3Client::upload_part_copy_with_encryption;
    let _ = S3Client::list_parts_with_sse;
    let _ = S3Client::complete_multipart_upload_with_sse;
}
