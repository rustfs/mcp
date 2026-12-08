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
use std::path::PathBuf;
use tokio::io::{AsyncWriteExt, BufWriter};
use tracing::info;

use super::S3Client;
use super::download_object::stage_download;

impl S3Client {
    /// Fetch the torrent file of an object (or one of its versions) and
    /// publish it after a successful transfer.
    pub async fn get_object_torrent(
        &self,
        bucket_name: &str,
        object_key: &str,
        version_id: Option<&str>,
        local_path: &str,
    ) -> Result<(u64, String)> {
        info!(
            "Fetching torrent: s3://{}/{} -> {}",
            bucket_name, object_key, local_path
        );

        // The S3 API supports a torrent of a specific version, but the
        // GetObjectTorrent builder of this SDK version does not model the
        // parameter, so the version ID is appended to the query string of
        // the request before it is signed.
        if let Some(version_id) = version_id {
            let encoded = urlencoding::encode(version_id);
            format!("/?versionId={encoded}")
                .parse::<http::Uri>()
                .context("Failed to encode version_id for the torrent request")?;
        }

        let response = self
            .client
            .get_object_torrent()
            .bucket(bucket_name)
            .key(object_key)
            .customize()
            .mutate_request({
                let version_id = version_id.map(str::to_string);
                move |request| {
                    if let Some(version_id) = &version_id {
                        let encoded = urlencoding::encode(version_id);
                        // The URI travels as a full absolute string: the
                        // version ID is appended to its query, whatever
                        // the endpoint looks like.
                        let full = request.uri();
                        let target = match full.split_once('?') {
                            Some((prefix, query)) => {
                                format!("{prefix}?{query}&versionId={encoded}")
                            }
                            None => format!("{full}?versionId={encoded}"),
                        };
                        // The target parses: the URI was valid and the
                        // value is percent-encoded (and checked) above.
                        if let Ok(new_uri) = target.parse::<http::Uri>() {
                            *request.uri_mut() = new_uri.into();
                        }
                    }
                }
            })
            .send()
            .await
            .map_err(|error| {
                anyhow::Error::new(error).context(format!(
                    "Failed to fetch the torrent of s3://{bucket_name}/{object_key}"
                ))
            })?;

        let destination = PathBuf::from(local_path);
        let (staged, destination, permissions) =
            tokio::task::spawn_blocking(move || stage_download(&destination))
                .await
                .context("Torrent staging task failed")?
                .with_context(|| format!("Failed to prepare local file: {local_path}"))?;
        let (file, staged_path) = staged.into_parts();
        let mut file = BufWriter::with_capacity(64 * 1024, tokio::fs::File::from_std(file));

        let write_result: Result<u64> = async {
            let mut byte_stream = response.body;
            let mut total_bytes = 0u64;

            while let Some(chunk) = byte_stream
                .try_next()
                .await
                .context("Failed to read torrent content")?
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
                .context("Failed to sync torrent file to disk")?;
            drop(file);
            Ok(total_bytes)
        }
        .await;

        let total_bytes = match write_result {
            Ok(bytes) => bytes,
            Err(error) => {
                super::remove_staged_path(staged_path).await;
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
        .context("Torrent publication task failed")?
        .with_context(|| format!("Failed to publish completed download: {local_path}"))?;

        info!(
            "Torrent fetched successfully: {} bytes from s3://{}/{} to {}",
            total_bytes, bucket_name, object_key, absolute_path
        );

        Ok((total_bytes, absolute_path))
    }
}

/// The torrent of an object (or one of its versions) arrives as a body to
/// write to a local file; the request names the version on the wire and
/// the file lands where the caller asked.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::s3_client::fake_s3::{Answer, FakeS3};

    /// A bencode-ish body stands in for a real torrent file.
    const TORRENT_BODY: &str = "d8:announce3:fooe";

    #[tokio::test(flavor = "multi_thread")]
    async fn test_torrent_is_written_to_the_requested_file() {
        let endpoint = FakeS3::start(|_| Answer::ok(TORRENT_BODY));
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let dir = tempfile::tempdir().unwrap();
        let destination = dir.path().join("doc.txt.torrent");

        let (bytes, published) = client
            .get_object_torrent("bucket", "doc.txt", None, destination.to_str().unwrap())
            .await
            .unwrap();

        assert_eq!(bytes, TORRENT_BODY.len() as u64);
        assert_eq!(
            PathBuf::from(published),
            destination.canonicalize().unwrap()
        );
        assert_eq!(
            tokio::fs::read(&destination).await.unwrap(),
            TORRENT_BODY.as_bytes()
        );
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);

        let request = &endpoint.requests()[0];
        assert_eq!(request.method, "GET");
        assert_eq!(request.bucket, "bucket");
        assert_eq!(request.key, "doc.txt");
        assert!(
            request.has("torrent"),
            "the torrent subresource is requested"
        );
    }

    /// A version ID travels on the wire as the `versionId` subresource,
    /// even though the SDK builder does not model the parameter.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_torrent_names_the_version_on_the_wire() {
        let endpoint = FakeS3::start(|_| Answer::ok(TORRENT_BODY));
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let dir = tempfile::tempdir().unwrap();
        let destination = dir.path().join("v1.torrent");

        client
            .get_object_torrent(
                "bucket",
                "doc.txt",
                Some("version id 1"),
                destination.to_str().unwrap(),
            )
            .await
            .unwrap();

        // The value arrives percent-encoded and as one parameter.
        let request = &endpoint.requests()[0];
        assert_eq!(request.query("versionId"), Some("version id 1"));
        assert!(request.has("torrent"));
        assert_eq!(
            request.header("x-amz-checksum-mode"),
            None,
            "a torrent read sends no extra read options"
        );
    }

    /// A failed answer (the key does not exist) is reported with its
    /// context and leaves the destination untouched.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_torrent_failure_leaves_the_destination_untouched() {
        let endpoint =
            FakeS3::start(|_| Answer::error(404, "NoSuchKey", "The specified key does not exist."));
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let dir = tempfile::tempdir().unwrap();
        let destination = dir.path().join("absent.torrent");

        let error = client
            .get_object_torrent("bucket", "absent.txt", None, destination.to_str().unwrap())
            .await
            .expect_err("the key does not exist");
        let error = format!("{error:#}");
        assert!(
            error.contains("Failed to fetch the torrent of s3://bucket/absent.txt"),
            "{error}"
        );
        assert!(error.contains("NoSuchKey"), "{error}");
        assert_eq!(
            std::fs::read_dir(dir.path()).unwrap().count(),
            0,
            "no staging file is left behind"
        );
    }
}
