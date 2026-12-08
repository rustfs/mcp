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

/// Request payload for listing the accessible buckets.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListBucketsRequest {
    #[serde(default)]
    #[schemars(description = "Optional prefix: only buckets whose names begin with it are listed")]
    pub prefix: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional maximum number of buckets to return per page")]
    pub max_buckets: Option<i32>,
    #[serde(default)]
    #[schemars(
        description = "Optional token from a previous truncated response's next_continuation_token, to fetch the next page"
    )]
    pub continuation_token: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional region: only buckets in it are listed")]
    pub bucket_region: Option<String>,
}

/// Request payload for creating a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CreateBucketRequest {
    #[schemars(description = "Name of the S3 bucket to create")]
    pub bucket_name: String,
    #[serde(default)]
    #[schemars(
        description = "Optional: create the bucket with Object Lock enabled, which also turns on versioning. Object Lock can only be enabled when the bucket is created and cannot be turned off afterwards (default: false)"
    )]
    pub object_lock_enabled: Option<bool>,
}

/// Request payload for checking that a bucket exists.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct HeadBucketRequest {
    #[schemars(description = "Name of the S3 bucket to check")]
    pub bucket_name: String,
}

/// Request payload for reading a bucket's region.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketLocationRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for reading a bucket policy.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketPolicyRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for replacing a bucket policy.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutBucketPolicyRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(
        description = "The complete bucket policy as a JSON resource policy document (Version + Statement array). Replaces the current policy"
    )]
    pub policy: std::collections::BTreeMap<String, serde_json::Value>,
}

/// Request payload for removing a bucket policy.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteBucketPolicyRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for reading whether a bucket's policy grants public access.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketPolicyStatusRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for reading a bucket's public access block configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetPublicAccessBlockRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for setting the public access block configuration of a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutPublicAccessBlockRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[serde(default)]
    #[schemars(
        description = "Reject new ACLs that grant public access and object/bucket puts that carry a public ACL (default false)"
    )]
    pub block_public_acls: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Ignore public ACLs on existing objects and buckets while authorizing requests (default false)"
    )]
    pub ignore_public_acls: Option<bool>,
    #[serde(default)]
    #[schemars(description = "Reject bucket policies that grant public access (default false)")]
    pub block_public_policy: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Restrict access to the bucket to authorized users and service principals only, whatever the bucket policy allows (default false)"
    )]
    pub restrict_public_buckets: Option<bool>,
}

/// Request payload for removing a bucket's public access block configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeletePublicAccessBlockRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for reading a bucket's ownership controls.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketOwnershipControlsRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for setting who owns the objects uploaded to a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutBucketOwnershipControlsRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(
        description = "Who owns the objects uploaded to the bucket: \"BucketOwnerPreferred\" (the bucket owner unless the upload carries an ACL saying otherwise), \"ObjectWriter\" (the uploading account), or \"BucketOwnerEnforced\" (the bucket owner always, with ACLs disabled - the default of new AWS S3 buckets)"
    )]
    pub object_ownership: crate::s3_client::BucketObjectOwnership,
}

/// Request payload for removing a bucket's ownership controls.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteBucketOwnershipControlsRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for reading a bucket's request payment configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketRequestPaymentRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for setting who pays for the requests to a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutBucketRequestPaymentRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(
        description = "Who pays for the requests to the bucket: \"BucketOwner\" (the default) or \"Requester\". Only AWS S3 enforces requester pays, where callers must then authenticate and cover the request and data-transfer costs and anonymous access is disabled; RustFS stores the setting without enforcing it"
    )]
    pub payer: crate::s3_client::BucketPayer,
}

/// Request payload for reading a bucket's transfer acceleration configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketAccelerateConfigurationRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for setting the transfer acceleration status of a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutBucketAccelerateConfigurationRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(
        description = "Acceleration status to set: \"Enabled\" lets requests use the bucket's acceleration endpoints (on AWS S3, billed accelerated data-transfer charges on top of storage), \"Suspended\" stops using them while keeping the endpoints reserved"
    )]
    pub status: crate::s3_client::BucketAccelerateStatus,
}

/// Request payload for deleting a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteBucketRequest {
    #[schemars(description = "Name of the S3 bucket to delete")]
    pub bucket_name: String,
}

/// Request payload for reading a bucket's logging configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketLoggingRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for enabling server access logging of a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutBucketLoggingRequest {
    #[schemars(description = "Name of the S3 bucket whose requests are recorded")]
    pub bucket_name: String,
    #[schemars(
        description = "Bucket the access logs are written to, e.g. 'my-logs'; it should exist and allow the logging service to write to it"
    )]
    pub target_bucket: String,
    #[serde(default)]
    #[schemars(
        description = "Optional prefix of the keys the logs are stored under, e.g. 'logs/' (default: the root of the target bucket)"
    )]
    pub target_prefix: Option<String>,
}

/// Request payload for disabling server access logging of a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteBucketLoggingRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for reading a bucket's default encryption configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketEncryptionRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for setting the default encryption of a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutBucketEncryptionRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(
        description = "Server-side encryption algorithm for new objects: 'AES256' (SSE-S3), 'aws:kms' (SSE-KMS), or 'aws:kms:dsse' (dual-layer server-side encryption with KMS); exact spelling, case-sensitive"
    )]
    pub sse_algorithm: String,
    #[serde(default)]
    #[schemars(
        description = "Optional KMS key ID, ARN, or alias; only used with the 'aws:kms' and 'aws:kms:dsse' algorithms"
    )]
    pub kms_key_id: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional Bucket Key setting, which reduces KMS request costs; only supported with the 'aws:kms' algorithm (S3 does not apply Bucket Keys to 'AES256' or 'aws:kms:dsse')"
    )]
    pub bucket_key_enabled: Option<bool>,
}

/// Request payload for removing the default encryption of a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteBucketEncryptionRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for reading a bucket's access control policy.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketAclRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for applying a canned ACL to a bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutBucketAclRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(
        description = "Canned ACL to apply: 'private' (only the owner has access), 'public-read' (everyone may read), 'public-read-write' (everyone may read and write), or 'authenticated-read' (any authenticated account may read)"
    )]
    pub acl: crate::s3_client::CannedAcl,
}

/// Request payload for reading an object version's access control policy.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetObjectAclRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(description = "S3 object key (path/filename in the bucket)")]
    pub object_key: String,
    #[serde(default)]
    #[schemars(
        description = "Optional version ID to read the ACL of a specific version (default: the current version)"
    )]
    pub version_id: Option<String>,
}

/// Request payload for applying a canned ACL to an object version.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutObjectAclRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(description = "S3 object key (path/filename in the bucket)")]
    pub object_key: String,
    #[schemars(
        description = "Canned ACL to apply: 'private' (only the owner has access), 'public-read' (everyone may read), 'public-read-write' (everyone may read and write), 'authenticated-read' (any authenticated account may read), 'bucket-owner-read' (the bucket owner may read), or 'bucket-owner-full-control' (the bucket owner gets full control)"
    )]
    pub acl: crate::s3_client::CannedAcl,
    #[serde(default)]
    #[schemars(
        description = "Optional version ID to set the ACL of a specific version (default: the current version)"
    )]
    pub version_id: Option<String>,
}

/// Request payload for reading a bucket's tags.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketTaggingRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for replacing a bucket's tags.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutBucketTaggingRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(
        description = "Tags to attach (key-value pairs, at most 50; keys up to 128 and values up to 256 characters). Replaces every existing tag of the bucket"
    )]
    pub tags: std::collections::HashMap<String, String>,
}

/// Request payload for removing a bucket's tags.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteBucketTaggingRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bucket_encryption_request_deserialization() {
        let get: GetBucketEncryptionRequest =
            serde_json::from_str(r#"{"bucket_name": "test-bucket"}"#).unwrap();
        assert_eq!(get.bucket_name, "test-bucket");

        let minimal: PutBucketEncryptionRequest =
            serde_json::from_str(r#"{"bucket_name": "test-bucket", "sse_algorithm": "AES256"}"#)
                .unwrap();
        assert_eq!(minimal.bucket_name, "test-bucket");
        assert_eq!(minimal.sse_algorithm, "AES256");
        assert!(minimal.kms_key_id.is_none());
        assert!(minimal.bucket_key_enabled.is_none());

        let full: PutBucketEncryptionRequest = serde_json::from_str(
            r#"{
            "bucket_name": "test-bucket",
            "sse_algorithm": "aws:kms",
            "kms_key_id": "arn:aws:kms:us-east-1:111122223333:key/abc",
            "bucket_key_enabled": true
        }"#,
        )
        .unwrap();
        assert_eq!(full.sse_algorithm, "aws:kms");
        assert_eq!(
            full.kms_key_id,
            Some("arn:aws:kms:us-east-1:111122223333:key/abc".to_string())
        );
        assert_eq!(full.bucket_key_enabled, Some(true));

        let delete: DeleteBucketEncryptionRequest =
            serde_json::from_str(r#"{"bucket_name": "test-bucket"}"#).unwrap();
        assert_eq!(delete.bucket_name, "test-bucket");
    }

    #[test]
    fn test_put_bucket_encryption_request_requires_algorithm() {
        // An explicit false is kept apart from an unset Bucket Key.
        let disabled: PutBucketEncryptionRequest = serde_json::from_str(
            r#"{"bucket_name": "test-bucket", "sse_algorithm": "AES256", "bucket_key_enabled": false}"#,
        )
        .unwrap();
        assert_eq!(disabled.bucket_key_enabled, Some(false));

        assert!(
            serde_json::from_str::<PutBucketEncryptionRequest>(r#"{"bucket_name": "test-bucket"}"#)
                .is_err()
        );
    }

    #[test]
    fn test_bucket_creation() {
        let request: CreateBucketRequest =
            serde_json::from_str(r#"{"bucket_name": "test-bucket"}"#).unwrap();
        assert_eq!(request.bucket_name, "test-bucket");
        // Object Lock stays off unless it is asked for.
        assert_eq!(request.object_lock_enabled, None);

        let request: CreateBucketRequest =
            serde_json::from_str(r#"{"bucket_name": "test-bucket", "object_lock_enabled": true}"#)
                .unwrap();
        assert_eq!(request.object_lock_enabled, Some(true));
    }

    #[test]
    fn test_bucket_deletion() {
        let request = DeleteBucketRequest {
            bucket_name: "test-bucket".to_string(),
        };
        assert_eq!(request.bucket_name, "test-bucket");
    }

    #[test]
    fn test_bucket_policy_request_deserialization() {
        let request: PutBucketPolicyRequest = serde_json::from_str(
            r#"{
            "bucket_name": "public-bucket",
            "policy": {
                "Version": "2012-10-17",
                "Statement": [
                    {
                        "Sid": "PublicRead",
                        "Effect": "Allow",
                        "Principal": "*",
                        "Action": ["s3:GetObject"],
                        "Resource": ["arn:aws:s3:::public-bucket/*"]
                    }
                ]
            }
        }"#,
        )
        .unwrap();
        assert_eq!(request.bucket_name, "public-bucket");
        let serialized = serde_json::to_string(&request.policy).unwrap();
        assert!(serialized.contains(r#""Effect":"Allow""#));
        assert!(serialized.contains(r#""Principal":"*""#));
        assert!(serialized.contains(r#""Action":["s3:GetObject"]"#));

        // A policy that is not a JSON object is rejected by the schema.
        assert!(
            serde_json::from_str::<PutBucketPolicyRequest>(
                r#"{"bucket_name": "b", "policy": "not an object"}"#
            )
            .is_err()
        );
        assert!(serde_json::from_str::<PutBucketPolicyRequest>(r#"{"bucket_name": "b"}"#).is_err());
    }

    #[test]
    fn test_bucket_inspection_request_deserialization() {
        let head: HeadBucketRequest = serde_json::from_str(r#"{"bucket_name": "b"}"#).unwrap();
        let location: GetBucketLocationRequest =
            serde_json::from_str(r#"{"bucket_name": "b"}"#).unwrap();
        let get: GetBucketPolicyRequest = serde_json::from_str(r#"{"bucket_name": "b"}"#).unwrap();
        let delete: DeleteBucketPolicyRequest =
            serde_json::from_str(r#"{"bucket_name": "b"}"#).unwrap();

        for bucket_name in [
            head.bucket_name,
            location.bucket_name,
            get.bucket_name,
            delete.bucket_name,
        ] {
            assert_eq!(bucket_name, "b");
        }
    }

    #[test]
    fn test_acl_request_deserialization() {
        let bucket: PutBucketAclRequest =
            serde_json::from_str(r#"{"bucket_name": "b", "acl": "public-read"}"#).unwrap();
        assert_eq!(bucket.bucket_name, "b");
        assert_eq!(bucket.acl, crate::s3_client::CannedAcl::PublicRead);

        let object: PutObjectAclRequest = serde_json::from_str(
            r#"{"bucket_name": "b", "object_key": "k", "acl": "bucket-owner-read", "version_id": "v1"}"#,
        )
        .unwrap();
        assert_eq!(object.object_key, "k");
        assert_eq!(object.acl, crate::s3_client::CannedAcl::BucketOwnerRead);
        assert_eq!(object.version_id.as_deref(), Some("v1"));

        let get: GetObjectAclRequest =
            serde_json::from_str(r#"{"bucket_name": "b", "object_key": "k"}"#).unwrap();
        assert!(get.version_id.is_none());

        // A canned ACL outside the six S3 defines is rejected up front.
        let error = serde_json::from_str::<PutBucketAclRequest>(
            r#"{"bucket_name": "b", "acl": "everyone"}"#,
        )
        .err()
        .expect("an unknown canned ACL must be rejected");
        assert!(error.to_string().contains("unknown variant"), "{error}");
    }

    #[test]
    fn test_bucket_logging_request_deserialization() {
        let put: PutBucketLoggingRequest = serde_json::from_str(
            r#"{"bucket_name": "b", "target_bucket": "my-logs", "target_prefix": "logs/"}"#,
        )
        .unwrap();
        assert_eq!(put.bucket_name, "b");
        assert_eq!(put.target_bucket, "my-logs");
        assert_eq!(put.target_prefix.as_deref(), Some("logs/"));

        let put: PutBucketLoggingRequest =
            serde_json::from_str(r#"{"bucket_name": "b", "target_bucket": "my-logs"}"#).unwrap();
        assert!(put.target_prefix.is_none());

        let get: GetBucketLoggingRequest = serde_json::from_str(r#"{"bucket_name": "b"}"#).unwrap();
        assert_eq!(get.bucket_name, "b");
        let delete: DeleteBucketLoggingRequest =
            serde_json::from_str(r#"{"bucket_name": "b"}"#).unwrap();
        assert_eq!(delete.bucket_name, "b");
    }

    #[test]
    fn test_bucket_tagging_request_deserialization() {
        let get: GetBucketTaggingRequest = serde_json::from_str(r#"{"bucket_name": "b"}"#).unwrap();
        assert_eq!(get.bucket_name, "b");

        let put: PutBucketTaggingRequest =
            serde_json::from_str(r#"{"bucket_name": "b", "tags": {"cost-center": "42"}}"#).unwrap();
        assert_eq!(put.tags.get("cost-center"), Some(&"42".to_string()));

        let delete: DeleteBucketTaggingRequest =
            serde_json::from_str(r#"{"bucket_name": "b"}"#).unwrap();
        assert_eq!(delete.bucket_name, "b");
    }
}
