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

use anyhow::{Context, Result};
use std::{
    fs::Permissions,
    io::ErrorKind,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;
use tokio::io::{AsyncWriteExt, BufWriter};
use tracing::info;

use super::types::GetObjectOptions;
use super::{S3Client, get_object::GetChecksumReceipt};

impl S3Client {
    /// Download an S3 object and publish the file after a successful transfer.
    pub async fn download_object_to_file(
        &self,
        bucket_name: &str,
        object_key: &str,
        local_path: &str,
        options: GetObjectOptions,
    ) -> Result<(u64, String)> {
        let (bytes, path, _) = self
            .download_object_with_receipt(bucket_name, object_key, local_path, options)
            .await?;
        Ok((bytes, path))
    }

    pub(crate) async fn download_object_with_receipt(
        &self,
        bucket_name: &str,
        object_key: &str,
        local_path: &str,
        options: GetObjectOptions,
    ) -> Result<(u64, String, Option<GetChecksumReceipt>)> {
        info!(
            "Downloading object: s3://{}/{} -> {}",
            bucket_name, object_key, local_path
        );

        let checksum_requested = GetChecksumReceipt::requested(&options);
        let response = self
            .send_get_object(bucket_name, object_key, options)
            .await?;

        let destination = PathBuf::from(local_path);
        let (staged, destination, permissions) =
            tokio::task::spawn_blocking(move || stage_download(&destination))
                .await
                .context("Download staging task failed")?
                .with_context(|| format!("Failed to prepare local file: {local_path}"))?;
        let (file, staged_path) = staged.into_parts();
        let mut file = BufWriter::with_capacity(64 * 1024, tokio::fs::File::from_std(file));

        let checksum = GetChecksumReceipt::from_response(checksum_requested, &response);
        let write_result: Result<u64> = async {
            let mut byte_stream = response.body;
            let mut total_bytes = 0u64;

            while let Some(chunk) = byte_stream
                .try_next()
                .await
                .context("Failed to read object content")?
            {
                file.write_all(&chunk)
                    .await
                    .with_context(|| format!("Failed to write to local file: {local_path}"))?;
                total_bytes += chunk.len() as u64;
            }

            file.flush().await.context("Failed to flush file to disk")?;
            let file = file.into_inner();
            if let Some(permissions) = permissions {
                file.set_permissions(permissions)
                    .await
                    .context("Failed to preserve download file permissions")?;
            }
            file.sync_data()
                .await
                .context("Failed to sync download file to disk")?;
            drop(file);
            Ok(total_bytes)
        }
        .await;

        let total_bytes = match write_result {
            Ok(bytes) => bytes,
            Err(error) => {
                remove_staged_path(staged_path).await;
                return Err(error);
            }
        };

        let absolute_path = destination.to_string_lossy().into_owned();
        tokio::task::spawn_blocking(move || {
            staged_path
                .persist(destination)
                .map_err(|error| error.error)
        })
        .await
        .context("Download publication task failed")?
        .with_context(|| format!("Failed to publish completed download: {local_path}"))?;

        info!(
            "Object downloaded successfully: {} bytes from s3://{}/{} to {}",
            total_bytes, bucket_name, object_key, absolute_path
        );

        Ok((total_bytes, absolute_path, checksum))
    }
}

/// Remove a staged temporary file on the blocking pool so async worker threads
/// never execute synchronous filesystem unlink calls.
pub(crate) async fn remove_staged_path(staged_path: tempfile::TempPath) {
    let _ = tokio::task::spawn_blocking(move || drop(staged_path)).await;
}

/// Stage next to the destination so publication can replace it atomically.
/// Resolve existing symlinks to retain the normal file-write behavior.
/// Shared with the downloads that come back from other GETs (the torrent
/// file of an object).
pub(crate) fn stage_download(path: &Path) -> Result<(NamedTempFile, PathBuf, Option<Permissions>)> {
    stage_download_inner(path, true)
}

/// Stage next to the destination while refusing symlink targets (used when
/// writing sensitive credential archives such as IAM exports).
pub(crate) fn stage_download_no_symlink(
    path: &Path,
) -> Result<(NamedTempFile, PathBuf, Option<Permissions>)> {
    stage_download_inner(path, false)
}

fn stage_download_inner(
    path: &Path,
    allow_symlink: bool,
) -> Result<(NamedTempFile, PathBuf, Option<Permissions>)> {
    let filename = path.file_name().context("Download path must name a file")?;
    let requested_parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(requested_parent)?;

    let (destination, permissions) = match std::fs::symlink_metadata(path) {
        Ok(path_metadata) => {
            if path_metadata.file_type().is_symlink() && !allow_symlink {
                anyhow::bail!("Download target must not be a symbolic link");
            }
            let destination = if allow_symlink {
                std::fs::canonicalize(path)?
            } else {
                // Keep the basename for publication even if the file at that
                // name changes after the symlink check.
                std::fs::canonicalize(requested_parent)?.join(filename)
            };
            let regular = if path_metadata.file_type().is_symlink() {
                std::fs::metadata(&destination)?.is_file()
            } else {
                path_metadata.is_file()
            };
            anyhow::ensure!(regular, "Download target must be a regular file");
            // Probe the existing target without truncating it. Nonblocking
            // open avoids waiting on a FIFO, and O_NOFOLLOW prevents following
            // a symlink swapped in after canonicalize.
            let mut options = std::fs::OpenOptions::new();
            options.write(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt as _;
                options.custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW);
            }
            let target = options.open(&destination)?;
            let metadata = target.metadata()?;
            anyhow::ensure!(metadata.is_file(), "Download target must be a regular file");
            (destination, Some(metadata.permissions()))
        }
        Err(error) if error.kind() == ErrorKind::NotFound => (
            std::fs::canonicalize(requested_parent)?.join(filename),
            None,
        ),
        Err(error) => return Err(error.into()),
    };
    let directory = destination
        .parent()
        .context("Download target must have a parent directory")?;
    Ok((NamedTempFile::new_in(directory)?, destination, permissions))
}

#[cfg(test)]
mod backend_tests {
    use super::*;
    use crate::s3_client::fake_s3::{Answer, FakeS3};

    #[tokio::test]
    async fn failed_checksum_preserves_destination_and_removes_staging_file() {
        let backend = FakeS3::start(|_| {
            Answer::with_headers(
                200,
                "different bytes",
                [(
                    "x-amz-checksum-sha256",
                    "zqI91Lh+iwDRn7nMqu+T6XNTxzU+IHDzuvBa6zmV3/Q=",
                )],
            )
        });
        let client = S3Client::for_endpoint(backend.endpoint());
        let dir = tempfile::tempdir().unwrap();
        let destination = dir.path().join("object.txt");
        tokio::fs::write(&destination, b"old object").await.unwrap();

        let error = client
            .download_object_to_file(
                "bucket",
                "object.txt",
                destination.to_str().unwrap(),
                GetObjectOptions {
                    checksum_mode: true,
                    ..Default::default()
                },
            )
            .await
            .unwrap_err();
        assert!(
            format!("{error:#}")
                .to_ascii_lowercase()
                .contains("checksum"),
            "{error:#}"
        );
        assert_eq!(tokio::fs::read(destination).await.unwrap(), b"old object");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[tokio::test]
    async fn successful_download_replaces_existing_content() {
        let backend = FakeS3::start(|_| Answer::ok("new"));
        let client = S3Client::for_endpoint(backend.endpoint());
        let dir = tempfile::tempdir().unwrap();
        let destination = dir.path().join("object.txt");
        tokio::fs::write(&destination, b"longer old object")
            .await
            .unwrap();
        let (bytes, published) = client
            .download_object_to_file(
                "bucket",
                "object.txt",
                destination.to_str().unwrap(),
                GetObjectOptions::default(),
            )
            .await
            .unwrap();
        assert_eq!(bytes, 3);
        assert_eq!(
            PathBuf::from(published),
            destination.canonicalize().unwrap()
        );
        assert_eq!(tokio::fs::read(destination).await.unwrap(), b"new");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_download_sends_etag_preconditions_and_get_options() {
        let endpoint = FakeS3::start(|_| Answer::ok("hello"));
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let tmp = std::env::temp_dir().join(format!(
            "rustfs-mcp-download-test-{}.txt",
            std::process::id()
        ));
        let path = tmp.to_string_lossy().to_string();

        let options = GetObjectOptions {
            if_match: Some("\"etag-1\"".to_string()),
            if_none_match: Some("\"etag-2\"".to_string()),
            checksum_mode: true,
            response_content_type: Some("text/plain".into()),
            ..GetObjectOptions::default()
        };
        let (bytes, _) = client
            .download_object_to_file("bucket", "doc.txt", &path, options)
            .await
            .unwrap();
        let _ = std::fs::remove_file(&tmp);

        assert_eq!(bytes, 5);
        let requests = endpoint.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].header("if-match"), Some("\"etag-1\""));
        assert_eq!(requests[0].header("if-none-match"), Some("\"etag-2\""));
        assert_eq!(requests[0].header("x-amz-checksum-mode"), Some("ENABLED"));
        assert_eq!(
            requests[0].query("response-content-type"),
            Some("text/plain")
        );
    }

    /// The base64-encoded 32-byte key `01234567890123456789012345678901`.
    const SSE_KEY: &str = "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MEA=";
    /// Its MD5, base64-encoded.
    const SSE_KEY_MD5: &str = "V3TvT/tj7W6+pjtmO2Hfkw==";

    #[tokio::test(flavor = "multi_thread")]
    async fn test_download_carries_sse_c_headers_and_refuses_bad_pairs() {
        let endpoint = FakeS3::start(|_| Answer::ok("hello"));
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let tmp = std::env::temp_dir().join(format!(
            "rustfs-mcp-download-sse-{}.txt",
            std::process::id()
        ));
        let path = tmp.to_string_lossy().to_string();

        // A valid pair travels as the three SSE-C headers.
        let options = GetObjectOptions {
            sse_customer_algorithm: Some("AES256".to_string()),
            sse_customer_key: Some(SSE_KEY.to_string()),
            ..GetObjectOptions::default()
        };
        let (bytes, _) = client
            .download_object_to_file("bucket", "doc.txt", &path, options)
            .await
            .unwrap();
        let _ = std::fs::remove_file(&tmp);
        assert_eq!(bytes, 5);

        let request = &endpoint.requests()[0];
        assert_eq!(
            request.header("x-amz-server-side-encryption-customer-algorithm"),
            Some("AES256")
        );
        assert_eq!(
            request.header("x-amz-server-side-encryption-customer-key"),
            Some(SSE_KEY)
        );
        assert_eq!(
            request.header("x-amz-server-side-encryption-customer-key-md5"),
            Some(SSE_KEY_MD5)
        );

        // A key-only download is refused before anything is sent.
        let options = GetObjectOptions {
            sse_customer_key: Some(SSE_KEY.to_string()),
            ..GetObjectOptions::default()
        };
        let error = client
            .download_object_to_file("bucket", "doc.txt", &path, options)
            .await
            .unwrap_err()
            .to_string();
        assert!(error.contains("go together"), "{error}");
        assert_eq!(
            endpoint.requests().len(),
            1,
            "the refused download must not reach the endpoint"
        );
    }
}
