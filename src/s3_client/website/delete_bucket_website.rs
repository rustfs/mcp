use anyhow::{Context, Result};
use tracing::info;

use super::super::S3Client;

impl S3Client {
    /// Delete a bucket's website configuration.
    ///
    /// S3 provides a dedicated `DeleteBucketWebsite` operation, unlike
    /// the standard empty PUT used for notification and logging settings.
    pub async fn delete_bucket_website(&self, bucket_name: &str) -> Result<()> {
        info!(
            "Deleting the website configuration of bucket '{}'",
            bucket_name
        );

        self.client
            .delete_bucket_website()
            .bucket(bucket_name)
            .send()
            .await
            .context(format!(
                "Failed to delete the website configuration of bucket '{bucket_name}'"
            ))?;

        info!("Website configuration of bucket '{}' deleted", bucket_name);

        Ok(())
    }
}
