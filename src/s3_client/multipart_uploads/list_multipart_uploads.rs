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
use aws_sdk_s3::operation::list_multipart_uploads::ListMultipartUploadsOutput;
use aws_sdk_s3::primitives::{DateTime, DateTimeFormat};
use aws_sdk_s3::types::EncodingType;
use serde::{Deserialize, Serialize};
use tracing::debug;

use super::super::S3Client;
use super::super::list_objects::{decode_listed_name, requests_url_encoding};
use super::super::types::ListedChecksum;

/// Largest page size the S3 ListMultipartUploads API returns.
const MAX_PAGE_UPLOADS: i32 = 1000;

/// Options for `list_multipart_uploads`.
#[derive(Debug, Clone, Default)]
pub struct ListMultipartUploadsOptions {
    pub prefix: Option<String>,
    pub delimiter: Option<String>,
    pub encoding_type: Option<String>,
    pub max_uploads: Option<i32>,
    pub key_marker: Option<String>,
    pub upload_id_marker: Option<String>,
}

/// One in-progress multipart upload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultipartUploadInfo {
    pub key: String,
    pub upload_id: String,
    pub initiated: Option<String>,
    pub storage_class: Option<String>,
}

/// Result payload for one page of `list_multipart_uploads`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListMultipartUploadsResult {
    pub uploads: Vec<MultipartUploadInfo>,
    pub common_prefixes: Vec<String>,
    /// Whether more uploads exist beyond this page.
    pub is_truncated: bool,
    /// Markers selecting the next page when `is_truncated` is set.
    pub next_key_marker: Option<String>,
    pub next_upload_id_marker: Option<String>,
    pub max_uploads: Option<i32>,
}

/// Reject a page size outside the range S3 accepts. Backends differ on larger
/// values (some clamp, some fail), so the range is enforced before the call.
fn ensure_page_size(max_uploads: Option<i32>) -> Result<()> {
    match max_uploads {
        None | Some(1..=MAX_PAGE_UPLOADS) => Ok(()),
        Some(max_uploads) => {
            anyhow::bail!("max_uploads must be between 1 and {MAX_PAGE_UPLOADS}, got {max_uploads}")
        }
    }
}

fn format_timestamp(dt: &DateTime) -> Option<String> {
    dt.fmt(DateTimeFormat::DateTime).ok()
}

/// Convert one page of S3's listing into the result payload.
fn to_list_result(response: &ListMultipartUploadsOutput) -> ListMultipartUploadsResult {
    // Decode only when the endpoint declares URL encoding. A literal %XX
    // from a backend that ignores the option must remain part of the name.
    let name = |value: &str| {
        let value = value.to_string();
        if response.encoding_type() == Some(&EncodingType::Url) {
            decode_listed_name(value)
        } else {
            value
        }
    };
    let uploads = response
        .uploads()
        .iter()
        .map(|upload| MultipartUploadInfo {
            key: name(upload.key().unwrap_or("unknown")),
            upload_id: upload.upload_id().unwrap_or("unknown").to_string(),
            initiated: upload.initiated().and_then(format_timestamp),
            // Some backends (MinIO) send an empty storage class for an
            // in-progress upload; report that as absent rather than blank.
            storage_class: upload
                .storage_class()
                .map(|sc| sc.as_str())
                .filter(|sc| !sc.is_empty())
                .map(str::to_string),
        })
        .collect();

    let common_prefixes: Vec<String> = response
        .common_prefixes()
        .iter()
        .filter_map(|cp| cp.prefix())
        .map(name)
        .collect();

    ListMultipartUploadsResult {
        uploads,
        common_prefixes,
        is_truncated: response.is_truncated().unwrap_or(false),
        // The SDK encodes the decoded key marker again when sending the next
        // request. Upload IDs are opaque and must not be decoded.
        next_key_marker: response.next_key_marker().map(name),
        next_upload_id_marker: response.next_upload_id_marker().map(|m| m.to_string()),
        max_uploads: response.max_uploads(),
    }
}

impl S3Client {
    /// List the in-progress multipart uploads of a bucket, one page per call.
    ///
    /// When the page is truncated the result carries the markers that select
    /// the next page; paging through them is left to the caller.
    pub async fn list_multipart_uploads(
        &self,
        bucket_name: &str,
        options: ListMultipartUploadsOptions,
    ) -> Result<ListMultipartUploadsResult> {
        let (result, _) = self
            .list_multipart_uploads_with_checksums(bucket_name, options)
            .await?;
        Ok(result)
    }

    pub(crate) async fn list_multipart_uploads_with_checksums(
        &self,
        bucket_name: &str,
        options: ListMultipartUploadsOptions,
    ) -> Result<(ListMultipartUploadsResult, Vec<ListedChecksum>)> {
        debug!(
            "Listing multipart uploads in bucket '{}' with options: {:?}",
            bucket_name, options
        );

        ensure_page_size(options.max_uploads)?;

        let mut request = self.client.list_multipart_uploads().bucket(bucket_name);

        if let Some(prefix) = options.prefix {
            request = request.prefix(prefix);
        }

        if let Some(delimiter) = options.delimiter {
            request = request.delimiter(delimiter);
        }

        if requests_url_encoding(options.encoding_type.as_deref())? {
            request = request.encoding_type(EncodingType::Url);
        }

        if let Some(max_uploads) = options.max_uploads {
            request = request.max_uploads(max_uploads);
        }

        if let Some(key_marker) = options.key_marker {
            request = request.key_marker(key_marker);
        }

        if let Some(upload_id_marker) = options.upload_id_marker {
            request = request.upload_id_marker(upload_id_marker);
        }

        let response = request.send().await.context(format!(
            "Failed to list multipart uploads in bucket '{bucket_name}'"
        ))?;

        let result = to_list_result(&response);
        let checksums = response
            .uploads()
            .iter()
            .map(|upload| {
                ListedChecksum::from_sdk(upload.checksum_algorithm(), upload.checksum_type())
            })
            .collect();

        debug!(
            "Found {} in-progress multipart upload(s) and {} common prefixes in bucket '{}'",
            result.uploads.len(),
            result.common_prefixes.len(),
            bucket_name
        );

        Ok((result, checksums))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::s3_client::fake_s3::{Answer, FakeS3};
    use aws_sdk_s3::types::{CommonPrefix, MultipartUpload, StorageClass};

    #[test]
    fn test_list_multipart_uploads_options_default() {
        let options = ListMultipartUploadsOptions::default();
        assert!(options.prefix.is_none());
        assert!(options.delimiter.is_none());
        assert!(options.encoding_type.is_none());
        assert!(options.max_uploads.is_none());
        assert!(options.key_marker.is_none());
        assert!(options.upload_id_marker.is_none());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_url_encoding_round_trips_pagination_markers() {
        const KEY: &str = "dir a/+文%20.txt";
        const WIRE_KEY: &str = "dir%20a%2F%2B%E6%96%87%2520.txt";
        const UPLOAD_ID: &str = "opaque%2B+==";
        let endpoint = FakeS3::start(|request| {
            let xml = if request.bucket == "no-echo" {
                format!(
                    "<NextKeyMarker>{WIRE_KEY}</NextKeyMarker>\
                     <Upload><Key>{WIRE_KEY}</Key><UploadId>{UPLOAD_ID}</UploadId></Upload>\
                     <CommonPrefixes><Prefix>dir%20a%2F</Prefix></CommonPrefixes>"
                )
            } else if request.query("key-marker") == Some(KEY)
                && request.query("upload-id-marker") == Some(UPLOAD_ID)
            {
                "<EncodingType>url</EncodingType><IsTruncated>false</IsTruncated>\
                 <Upload><Key>next%2B%20key</Key><UploadId>next-id</UploadId></Upload>"
                    .to_string()
            } else {
                format!(
                    "<EncodingType>url</EncodingType><IsTruncated>true</IsTruncated>\
                     <NextKeyMarker>{WIRE_KEY}</NextKeyMarker>\
                     <NextUploadIdMarker>{UPLOAD_ID}</NextUploadIdMarker>\
                     <Upload><Key>{WIRE_KEY}</Key><UploadId>{UPLOAD_ID}</UploadId></Upload>\
                     <CommonPrefixes><Prefix>dir%20a%2F</Prefix></CommonPrefixes>"
                )
            };
            Answer::ok(format!(
                "<ListMultipartUploadsResult>{xml}</ListMultipartUploadsResult>"
            ))
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());
        let options = ListMultipartUploadsOptions {
            encoding_type: Some(" URL ".into()),
            ..Default::default()
        };

        let first = client
            .list_multipart_uploads("bucket", options.clone())
            .await
            .unwrap();
        assert!(first.is_truncated);
        assert_eq!(first.uploads[0].key, KEY);
        assert_eq!(first.uploads[0].upload_id, UPLOAD_ID);
        assert_eq!(first.common_prefixes, ["dir a/"]);
        assert_eq!(first.next_key_marker.as_deref(), Some(KEY));
        assert_eq!(first.next_upload_id_marker.as_deref(), Some(UPLOAD_ID));

        let second = client
            .list_multipart_uploads(
                "bucket",
                ListMultipartUploadsOptions {
                    key_marker: first.next_key_marker,
                    upload_id_marker: first.next_upload_id_marker,
                    ..options.clone()
                },
            )
            .await
            .unwrap();
        assert!(!second.is_truncated);
        assert_eq!(second.uploads[0].key, "next+ key");

        let legacy = client
            .list_multipart_uploads("no-echo", options)
            .await
            .unwrap();
        assert_eq!(legacy.uploads[0].key, WIRE_KEY);
        assert_eq!(legacy.common_prefixes, ["dir%20a%2F"]);
        assert_eq!(legacy.next_key_marker.as_deref(), Some(WIRE_KEY));
        client
            .list_multipart_uploads("no-echo", Default::default())
            .await
            .unwrap();

        let invalid = client
            .list_multipart_uploads(
                "bucket",
                ListMultipartUploadsOptions {
                    encoding_type: Some("base64".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap_err();
        assert!(invalid.to_string().contains("Invalid encoding_type"));

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 4);
        assert!(requests.iter().all(|request| request.has("uploads")));
        for request in &requests[..3] {
            assert_eq!(request.query("encoding-type"), Some("url"));
        }
        assert_eq!(requests[0].query("key-marker"), None);
        assert_eq!(requests[1].query("key-marker"), Some(KEY));
        assert_eq!(requests[1].query("upload-id-marker"), Some(UPLOAD_ID));
        assert_eq!(requests[3].query("encoding-type"), None);
    }

    #[test]
    fn test_multipart_upload_info_serialization() {
        let info = MultipartUploadInfo {
            key: "videos/a.mp4".to_string(),
            upload_id: "upl-1".to_string(),
            initiated: Some("2026-11-25T10:00:00Z".to_string()),
            storage_class: Some("STANDARD".to_string()),
        };

        let json = serde_json::to_string(&info).unwrap();
        let deserialized: MultipartUploadInfo = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, info);
    }

    #[test]
    fn test_ensure_page_size_accepts_one_to_max_and_none() {
        assert!(ensure_page_size(None).is_ok());
        assert!(ensure_page_size(Some(1)).is_ok());
        assert!(ensure_page_size(Some(MAX_PAGE_UPLOADS)).is_ok());
    }

    #[test]
    fn test_ensure_page_size_rejects_other_values() {
        for max_uploads in [0, -1, MAX_PAGE_UPLOADS + 1] {
            let error = ensure_page_size(Some(max_uploads)).unwrap_err();
            assert!(
                error.to_string().contains("between 1 and 1000"),
                "{max_uploads}: {error}"
            );
        }
    }

    #[test]
    fn test_to_list_result_maps_one_page() {
        let first = MultipartUpload::builder()
            .key("videos/a.mp4")
            .upload_id("upl-1")
            .initiated(DateTime::from_secs(1_000_000_000))
            .storage_class(StorageClass::Standard)
            .build();
        // S3 may leave out the timestamp and the storage class.
        let second = MultipartUpload::builder()
            .key("videos/b.mp4")
            .upload_id("upl-2")
            .build();
        // MinIO sends the storage class as an empty element.
        let third = MultipartUpload::builder()
            .key("videos/c.mp4")
            .upload_id("upl-3")
            .storage_class(StorageClass::from(""))
            .build();

        let output = ListMultipartUploadsOutput::builder()
            .set_uploads(Some(vec![first, second, third]))
            .common_prefixes(CommonPrefix::builder().prefix("backups/").build())
            .is_truncated(true)
            .next_key_marker("videos/c.mp4")
            .next_upload_id_marker("upl-3")
            .max_uploads(3)
            .build();

        assert_eq!(
            to_list_result(&output),
            ListMultipartUploadsResult {
                uploads: vec![
                    MultipartUploadInfo {
                        key: "videos/a.mp4".to_string(),
                        upload_id: "upl-1".to_string(),
                        initiated: Some("2001-09-09T01:46:40Z".to_string()),
                        storage_class: Some("STANDARD".to_string()),
                    },
                    MultipartUploadInfo {
                        key: "videos/b.mp4".to_string(),
                        upload_id: "upl-2".to_string(),
                        initiated: None,
                        storage_class: None,
                    },
                    MultipartUploadInfo {
                        key: "videos/c.mp4".to_string(),
                        upload_id: "upl-3".to_string(),
                        initiated: None,
                        storage_class: None,
                    },
                ],
                common_prefixes: vec!["backups/".to_string()],
                is_truncated: true,
                next_key_marker: Some("videos/c.mp4".to_string()),
                next_upload_id_marker: Some("upl-3".to_string()),
                max_uploads: Some(3),
            }
        );
    }

    #[test]
    fn test_to_list_result_of_an_empty_page() {
        let output = ListMultipartUploadsOutput::builder()
            .max_uploads(1000)
            .build();

        let result = to_list_result(&output);
        assert!(result.uploads.is_empty());
        assert!(result.common_prefixes.is_empty());
        assert!(!result.is_truncated);
        assert!(result.next_key_marker.is_none());
        assert!(result.next_upload_id_marker.is_none());
        assert_eq!(result.max_uploads, Some(1000));
    }

    #[test]
    fn test_to_list_result_falls_back_for_missing_fields() {
        let output = ListMultipartUploadsOutput::builder()
            .uploads(MultipartUpload::builder().build())
            .build();

        let result = to_list_result(&output);
        assert_eq!(result.uploads[0].key, "unknown");
        assert_eq!(result.uploads[0].upload_id, "unknown");
        assert!(result.uploads[0].initiated.is_none());
        assert!(result.uploads[0].storage_class.is_none());
    }
}
