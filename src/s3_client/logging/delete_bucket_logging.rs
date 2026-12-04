use anyhow::{Context, Result};
use aws_sdk_s3::types::BucketLoggingStatus;
use tracing::info;

use super::super::S3Client;

impl S3Client {
    /// Disable server access logging for a bucket. Returns whether a
    /// configuration was actually removed: a bucket that records no access
    /// logs has nothing to clear, and writing an empty status over it would
    /// only ask the backend to store one.
    ///
    /// The clearing write is an empty `put_bucket_logging` request rather
    /// than S3's own DELETE operation: S3 treats both alike, while some
    /// S3-compatible servers have no handler for the DELETE - RustFS 1.0.6
    /// answers it by deleting an empty bucket.
    pub async fn delete_bucket_logging(&self, bucket_name: &str) -> Result<bool> {
        info!("Disabling access logging of bucket '{}'", bucket_name);

        let current = self.get_bucket_logging(bucket_name).await.context(format!(
            "Failed to read the logging configuration of bucket \
                 '{bucket_name}' before removing it"
        ))?;
        if current.configuration.is_none() {
            info!(
                "Bucket '{}' has no logging configuration; nothing to remove",
                bucket_name
            );
            return Ok(false);
        }

        self.client
            .put_bucket_logging()
            .bucket(bucket_name)
            .bucket_logging_status(BucketLoggingStatus::builder().build())
            .send()
            .await
            .context(format!(
                "Failed to remove the logging configuration of bucket '{bucket_name}'"
            ))?;

        info!("Access logging of bucket '{}' disabled", bucket_name);

        Ok(true)
    }
}

#[cfg(test)]
mod backend_tests {
    use super::*;
    use crate::s3_client::fake_s3::{Answer, FakeS3, OK};

    #[tokio::test(flavor = "multi_thread")]
    async fn test_clear_skips_the_write_when_nothing_is_set() {
        let endpoint =
            FakeS3::start(
                |request| match (request.method.as_str(), request.has("logging")) {
                    ("GET", true) => Answer::ok("<BucketLoggingStatus/>"),
                    _ => OK,
                },
            );
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let removed = client.delete_bucket_logging("quiet").await.unwrap();
        assert!(!removed);

        // Nothing but the read went out.
        assert!(endpoint.requests().iter().all(|r| r.method == "GET"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_clear_sends_an_empty_status_over_a_set_one() {
        let endpoint =
            FakeS3::start(
                |request| match (request.method.as_str(), request.has("logging")) {
                    ("GET", true) => Answer::ok(
                        "<BucketLoggingStatus><LoggingEnabled>\
                     <TargetBucket>logs</TargetBucket><TargetPrefix>access/</TargetPrefix>\
                     </LoggingEnabled></BucketLoggingStatus>",
                    ),
                    _ => OK,
                },
            );
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let removed = client.delete_bucket_logging("busy").await.unwrap();
        assert!(removed);

        let requests = endpoint.requests();
        let puts: Vec<_> = requests
            .iter()
            .filter(|request| request.method == "PUT")
            .collect();
        assert_eq!(puts.len(), 1);
        assert!(puts[0].has("logging"));
        assert!(!puts[0].body_text().contains("LoggingEnabled"));
    }
}
