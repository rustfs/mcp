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

/// Request payload for reading a bucket's notification configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketNotificationRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for replacing a bucket's notification configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutBucketNotificationRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(
        description = "The complete notification configuration; it replaces the current one. Each rule names a destination (lambda, queue, or topic), the ARN to deliver to, at least one S3 event, and an optional key prefix/suffix filter"
    )]
    pub rules: Vec<crate::s3_client::NotificationRule>,
}

/// Request payload for removing a bucket's notification configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteBucketNotificationRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for reading a bucket's website configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketWebsiteRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for replacing a bucket's website configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutBucketWebsiteRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[serde(default)]
    #[schemars(
        description = "Suffix of the key served when a request ends with '/', e.g. 'index.html'; required unless redirect_all_requests_to is set"
    )]
    pub index_document_suffix: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional key of the document served for errors, e.g. 'errors/404.html'"
    )]
    pub error_document_key: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Optional host that every request is redirected to instead of serving documents, as {\"host_name\": \"www.example.com\", \"protocol\": \"HTTPS\"}; cannot be combined with the other settings"
    )]
    pub redirect_all_requests_to: Option<crate::s3_client::RedirectAllRequestsTo>,
    #[serde(default)]
    #[schemars(
        description = "Optional rules that redirect requests whose key starts with a given prefix, each as {\"key_prefix_equals\": \"docs/\", \"replace_key_prefix_with\": \"documents/\"}"
    )]
    pub routing_rules: Vec<crate::s3_client::RoutingRule>,
}

/// Request payload for deleting a bucket's website configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteBucketWebsiteRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for reading a bucket's lifecycle configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketLifecycleRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for replacing a bucket's lifecycle configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutBucketLifecycleRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(
        description = "The complete lifecycle configuration (1-1000 rules); it replaces the current configuration. Every rule needs a status and at least one action"
    )]
    pub rules: Vec<crate::s3_client::LifecycleRule>,
}

/// Request payload for removing a bucket's lifecycle configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteBucketLifecycleRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for reading a bucket's replication configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketReplicationRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for replacing a bucket's replication configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutBucketReplicationRequest {
    #[schemars(description = "Name of the S3 bucket to replicate from")]
    pub bucket_name: String,
    #[schemars(
        description = "Who copies, as an ARN: an IAM role on AWS S3, e.g. \"arn:aws:iam::123456789012:role/replicator\"; on MinIO and RustFS the ARN of a replication target configured on the server, e.g. \"arn:rustfs:replication::<deployment-id>:<bucket>\""
    )]
    pub role: String,
    #[schemars(
        description = "The complete replication configuration (1-1000 rules); it replaces the current configuration. Every rule needs a status and a destination bucket that differs from this bucket, and the bucket needs versioning enabled. Buckets whose current configuration holds settings this tool does not model are refused (get_bucket_replication lists them)"
    )]
    pub rules: Vec<crate::s3_client::ReplicationRule>,
}

/// Request payload for removing a bucket's replication configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteBucketReplicationRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for reading a bucket's CORS configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetBucketCorsRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

/// Request payload for replacing a bucket's CORS configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutBucketCorsRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
    #[schemars(
        description = "Complete CORS configuration that replaces the current one: the rules deciding which origins, HTTP methods, and headers browsers may use (send every rule that should apply, at least one; use delete_bucket_cors to remove the configuration)"
    )]
    pub rules: Vec<crate::s3_client::CorsRule>,
}

/// Request payload for deleting a bucket's CORS configuration.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteBucketCorsRequest {
    #[schemars(description = "Name of the S3 bucket")]
    pub bucket_name: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bucket_notification_request_deserialization() {
        let put: PutBucketNotificationRequest = serde_json::from_str(
            r#"{
            "bucket_name": "b",
            "rules": [
                {
                    "destination": "queue",
                    "arn": "arn:rustfs:sqs::primary:webhook",
                    "events": ["s3:ObjectCreated:*"],
                    "prefix": "images/",
                    "suffix": ".jpg",
                    "id": "image-uploads"
                },
                {
                    "destination": "topic",
                    "arn": "arn:aws:sns:us-east-1:111122223333:my-topic",
                    "events": ["s3:ObjectRemoved:Delete"]
                }
            ]
        }"#,
        )
        .unwrap();
        assert_eq!(put.bucket_name, "b");
        assert_eq!(put.rules.len(), 2);
        assert_eq!(
            put.rules[0].destination,
            crate::s3_client::NotificationDestination::Queue
        );
        assert_eq!(put.rules[0].prefix.as_deref(), Some("images/"));
        assert_eq!(put.rules[0].id.as_deref(), Some("image-uploads"));
        // The optional fields default to None.
        assert_eq!(
            put.rules[1].destination,
            crate::s3_client::NotificationDestination::Topic
        );
        assert_eq!(
            put.rules[1].events,
            vec!["s3:ObjectRemoved:Delete".to_string()]
        );
        assert!(put.rules[1].prefix.is_none());
        assert!(put.rules[1].suffix.is_none());
        assert!(put.rules[1].id.is_none());

        let get: GetBucketNotificationRequest =
            serde_json::from_str(r#"{"bucket_name": "b"}"#).unwrap();
        assert_eq!(get.bucket_name, "b");
        let delete: DeleteBucketNotificationRequest =
            serde_json::from_str(r#"{"bucket_name": "b"}"#).unwrap();
        assert_eq!(delete.bucket_name, "b");
    }

    #[test]
    fn test_bucket_lifecycle_request_deserialization() {
        let put: PutBucketLifecycleRequest = serde_json::from_str(
            r#"{
            "bucket_name": "logs",
            "rules": [
                {
                    "id": "expire-logs",
                    "status": "enabled",
                    "prefix": "logs/",
                    "expiration": {"days": 30},
                    "abort_incomplete_multipart_upload_after_days": 7
                }
            ]
        }"#,
        )
        .unwrap();
        assert_eq!(put.bucket_name, "logs");
        assert_eq!(put.rules.len(), 1);
        assert_eq!(put.rules[0].id.as_deref(), Some("expire-logs"));
        assert_eq!(
            put.rules[0]
                .expiration
                .as_ref()
                .and_then(|expiration| expiration.days),
            Some(30)
        );
        assert_eq!(put.rules[0].transitions.len(), 0);

        // An unknown status is rejected.
        assert!(
            serde_json::from_str::<PutBucketLifecycleRequest>(
                r#"{"bucket_name": "b", "rules": [{"status": "on", "expiration": {"days": 30}}]}"#
            )
            .is_err()
        );

        let get: GetBucketLifecycleRequest =
            serde_json::from_str(r#"{"bucket_name": "logs"}"#).unwrap();
        let delete: DeleteBucketLifecycleRequest =
            serde_json::from_str(r#"{"bucket_name": "logs"}"#).unwrap();
        assert_eq!(get.bucket_name, "logs");
        assert_eq!(delete.bucket_name, "logs");
    }

    #[test]
    fn test_bucket_website_request_deserialization() {
        let put: PutBucketWebsiteRequest = serde_json::from_str(
            r#"{
            "bucket_name": "b",
            "index_document_suffix": "index.html",
            "error_document_key": "errors/404.html",
            "routing_rules": [
                {"key_prefix_equals": "docs/", "replace_key_prefix_with": "documents/"}
            ]
        }"#,
        )
        .unwrap();
        assert_eq!(put.bucket_name, "b");
        assert_eq!(put.index_document_suffix.as_deref(), Some("index.html"));
        assert_eq!(put.routing_rules.len(), 1);
        assert!(
            put.redirect_all_requests_to.is_none(),
            "documents and a redirect cannot be asked for together"
        );

        let redirect: PutBucketWebsiteRequest = serde_json::from_str(
            r#"{"bucket_name": "b", "redirect_all_requests_to": {"host_name": "www.example.com", "protocol": "HTTPS"}}"#,
        )
        .unwrap();
        let redirect = redirect.redirect_all_requests_to.unwrap();
        assert_eq!(redirect.host_name, "www.example.com");
        assert_eq!(
            redirect.protocol,
            Some(crate::s3_client::WebsiteProtocol::Https)
        );

        let get: GetBucketWebsiteRequest = serde_json::from_str(r#"{"bucket_name": "b"}"#).unwrap();
        assert_eq!(get.bucket_name, "b");
        let delete: DeleteBucketWebsiteRequest =
            serde_json::from_str(r#"{"bucket_name": "b"}"#).unwrap();
        assert_eq!(delete.bucket_name, "b");
    }

    #[test]
    fn test_bucket_cors_put_request_deserialization() {
        let full: PutBucketCorsRequest = serde_json::from_str(
            r#"{
            "bucket_name": "test-bucket",
            "rules": [
                {
                    "id": "app-uploads",
                    "allowed_methods": ["GET", "PUT", "POST"],
                    "allowed_origins": ["https://app.example.com"],
                    "allowed_headers": ["Content-Type", "X-Amz-Date"],
                    "expose_headers": ["ETag"],
                    "max_age_seconds": 3000
                },
                {
                    "id": null,
                    "allowed_methods": ["GET"],
                    "allowed_origins": ["*"],
                    "allowed_headers": [],
                    "expose_headers": [],
                    "max_age_seconds": null
                }
            ]
        }"#,
        )
        .unwrap();
        assert_eq!(full.bucket_name, "test-bucket");
        assert_eq!(full.rules.len(), 2);

        let first = &full.rules[0];
        assert_eq!(first.id.as_deref(), Some("app-uploads"));
        assert_eq!(
            first.allowed_methods,
            vec!["GET".to_string(), "PUT".to_string(), "POST".to_string()]
        );
        assert_eq!(
            first.allowed_origins,
            vec!["https://app.example.com".to_string()]
        );
        assert_eq!(
            first.allowed_headers,
            vec!["Content-Type".to_string(), "X-Amz-Date".to_string()]
        );
        assert_eq!(first.expose_headers, vec!["ETag".to_string()]);
        assert_eq!(first.max_age_seconds, Some(3000));

        let second = &full.rules[1];
        assert_eq!(second.id, None);
        assert_eq!(second.allowed_methods, vec!["GET".to_string()]);
        assert_eq!(second.allowed_origins, vec!["*".to_string()]);
        assert!(second.allowed_headers.is_empty());
        assert!(second.expose_headers.is_empty());
        assert_eq!(second.max_age_seconds, None);

        // allowed_headers and expose_headers are optional and default to empty.
        let minimal: PutBucketCorsRequest = serde_json::from_str(
            r#"{
            "bucket_name": "test-bucket",
            "rules": [
                {"allowed_methods": ["GET", "HEAD"], "allowed_origins": ["https://app.example.com"]}
            ]
        }"#,
        )
        .unwrap();
        assert_eq!(minimal.rules.len(), 1);
        assert_eq!(minimal.rules[0].id, None);
        assert_eq!(
            minimal.rules[0].allowed_methods,
            vec!["GET".to_string(), "HEAD".to_string()]
        );
        assert!(minimal.rules[0].allowed_headers.is_empty());
        assert!(minimal.rules[0].expose_headers.is_empty());
        assert_eq!(minimal.rules[0].max_age_seconds, None);

        // allowed_methods and allowed_origins are mandatory for every rule.
        assert!(
            serde_json::from_str::<PutBucketCorsRequest>(
                r#"{"bucket_name": "test-bucket", "rules": [{"allowed_origins": ["*"]}]}"#
            )
            .is_err()
        );
        assert!(
            serde_json::from_str::<PutBucketCorsRequest>(
                r#"{"bucket_name": "test-bucket", "rules": [{"allowed_methods": ["GET"]}]}"#
            )
            .is_err()
        );
    }

    #[test]
    fn test_bucket_cors_get_delete_request_deserialization() {
        let get: GetBucketCorsRequest =
            serde_json::from_str(r#"{"bucket_name": "test-bucket"}"#).unwrap();
        assert_eq!(get.bucket_name, "test-bucket");

        let delete: DeleteBucketCorsRequest =
            serde_json::from_str(r#"{"bucket_name": "test-bucket"}"#).unwrap();
        assert_eq!(delete.bucket_name, "test-bucket");
    }
}
