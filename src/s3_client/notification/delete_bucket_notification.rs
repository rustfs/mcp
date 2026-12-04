use anyhow::{Context, Result};
use aws_sdk_s3::types::NotificationConfiguration;
use tracing::info;

use super::super::S3Client;

impl S3Client {
    /// Remove every notification rule of a bucket. Returns whether a
    /// configuration was actually removed: a bucket that delivers no
    /// notifications has nothing to clear, and writing an empty
    /// configuration over it would only ask the backend to store one -
    /// which RustFS refuses with an error until a notification target is
    /// configured.
    ///
    /// The clearing write is an empty `put_bucket_notification_configuration`
    /// request rather than S3's own DELETE operation: S3 treats both alike,
    /// while some S3-compatible servers have no handler for the DELETE -
    /// RustFS 1.0.6 answers it by deleting an empty bucket.
    pub async fn delete_bucket_notification(&self, bucket_name: &str) -> Result<bool> {
        info!(
            "Removing the notification configuration of bucket '{}'",
            bucket_name
        );

        // The read also refuses a bucket with an EventBridge configuration,
        // so clearing cannot silently disable EventBridge delivery.
        let current = self
            .get_bucket_notification(bucket_name)
            .await
            .context(format!(
                "Failed to read the notification configuration of bucket \
                 '{bucket_name}' before removing it"
            ))?;
        if current.rules.is_empty() {
            info!(
                "Bucket '{}' has no notification rules; nothing to remove",
                bucket_name
            );
            return Ok(false);
        }

        self.client
            .put_bucket_notification_configuration()
            .bucket(bucket_name)
            .notification_configuration(NotificationConfiguration::builder().build())
            .send()
            .await
            .context(format!(
                "Failed to remove the notification configuration of bucket '{bucket_name}'"
            ))?;

        info!(
            "Notification configuration of bucket '{}' removed",
            bucket_name
        );

        Ok(true)
    }
}

#[cfg(test)]
mod backend_tests {
    use super::*;
    use crate::s3_client::fake_s3::{Answer, FakeS3, OK};

    #[tokio::test(flavor = "multi_thread")]
    async fn test_clear_skips_the_write_when_nothing_is_set() {
        // RustFS answers an unset configuration with an empty element; AWS
        // S3 answers NoSuchNotificationConfiguration, which the getter
        // already reports as no rules.
        let endpoint =
            FakeS3::start(
                |request| match (request.method.as_str(), request.has("notification")) {
                    ("GET", true) => Answer::ok("<NotificationConfiguration/>"),
                    _ => OK,
                },
            );
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let removed = client.delete_bucket_notification("quiet").await.unwrap();
        assert!(!removed);

        // Nothing but the read went out.
        assert!(endpoint.requests().iter().all(|r| r.method == "GET"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_clear_sends_an_empty_configuration_over_a_set_one() {
        let endpoint =
            FakeS3::start(
                |request| match (request.method.as_str(), request.has("notification")) {
                    ("GET", true) => Answer::ok(
                        "<NotificationConfiguration><QueueConfiguration>\
                     <Id>r1</Id><Queue>arn:rustfs:sqs::primary:hook</Queue>\
                     <Event>s3:ObjectCreated:*</Event></QueueConfiguration>\
                     </NotificationConfiguration>",
                    ),
                    _ => OK,
                },
            );
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let removed = client.delete_bucket_notification("busy").await.unwrap();
        assert!(removed);

        let requests = endpoint.requests();
        let puts: Vec<_> = requests
            .iter()
            .filter(|request| request.method == "PUT")
            .collect();
        assert_eq!(puts.len(), 1);
        assert!(puts[0].has("notification"));
        assert!(!puts[0].body_text().contains("QueueConfiguration"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_clear_refuses_an_event_bridge_configuration() {
        let endpoint =
            FakeS3::start(
                |request| match (request.method.as_str(), request.has("notification")) {
                    ("GET", true) => Answer::ok(
                        "<NotificationConfiguration><EventBridgeConfiguration/>\
                     </NotificationConfiguration>",
                    ),
                    _ => OK,
                },
            );
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let error = client
            .delete_bucket_notification("eventbridge")
            .await
            .unwrap_err();
        assert!(format!("{error:#}").contains("EventBridge"), "{error:#}");

        // The clearing write never went out.
        assert!(endpoint.requests().iter().all(|r| r.method == "GET"));
    }
}
