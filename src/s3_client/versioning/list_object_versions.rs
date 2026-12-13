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
use aws_sdk_s3::primitives::{DateTime, DateTimeFormat};
use serde::{Deserialize, Serialize};
use tracing::debug;

use super::super::S3Client;
use super::super::list_objects::{decode_listed_name, requests_url_encoding};
use super::super::metadata_listing::{
    ListingMetadataCapture, ListingMetadataOverlay, request_metadata,
};
use super::super::types::ListedChecksum;
use aws_sdk_s3::types::EncodingType;

/// Options for `list_object_versions`.
#[derive(Debug, Clone, Default)]
pub struct ListObjectVersionsOptions {
    pub prefix: Option<String>,
    pub delimiter: Option<String>,
    pub max_keys: Option<i32>,
    pub key_marker: Option<String>,
    pub version_id_marker: Option<String>,
    pub encoding_type: Option<String>,
}

/// One entry in an object-versions listing: either a stored version or a
/// delete marker of an object.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionEntry {
    pub key: String,
    pub version_id: Option<String>,
    /// Whether the entry is the current one: what a plain read of `key`
    /// resolves to.
    pub is_latest: bool,
    /// Whether the entry is a delete marker, which hides the older versions
    /// of `key`, instead of a stored version.
    pub is_delete_marker: bool,
    pub last_modified: Option<String>,
    /// Size, ETag, and storage class of a stored version; `None` for a
    /// delete marker.
    pub size: Option<i64>,
    pub etag: Option<String>,
    pub storage_class: Option<String>,
}

/// Result payload for `list_object_versions`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListObjectVersionsResult {
    /// Versions and delete markers, grouped by key with the newest entry first.
    pub entries: Vec<VersionEntry>,
    pub common_prefixes: Vec<String>,
    pub is_truncated: bool,
    pub next_key_marker: Option<String>,
    pub next_version_id_marker: Option<String>,
    pub max_keys: Option<i32>,
}

/// The parts of a listing entry other than its key and timestamp.
#[derive(Debug, Clone, PartialEq, Eq)]
struct EntryBody {
    version_id: Option<String>,
    is_latest: bool,
    is_delete_marker: bool,
    size: Option<i64>,
    etag: Option<String>,
    storage_class: Option<String>,
    checksum: ListedChecksum,
}

/// Display each page by key, with the service's latest flag first for each key,
/// then by descending timestamp. The SDK presents versions and delete markers
/// in separate arrays, so a stable sort preserves only per-array order on ties.
/// Equal-time historical entries from different arrays do not establish a
/// relative age or preserve the exact XML order.
fn order_by_key_then_newest(entries: &mut [(String, Option<DateTime>, EntryBody)]) {
    entries.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| b.2.is_latest.cmp(&a.2.is_latest))
            .then_with(|| b.1.cmp(&a.1))
    });
}

fn format_timestamp(dt: &DateTime) -> Option<String> {
    dt.fmt(DateTimeFormat::DateTime).ok()
}

impl S3Client {
    /// List one page of versions and delete markers, with latest entries first per key.
    pub async fn list_object_versions(
        &self,
        bucket_name: &str,
        options: ListObjectVersionsOptions,
    ) -> Result<ListObjectVersionsResult> {
        let (result, _, _) = self
            .list_object_versions_page(bucket_name, options, false)
            .await?;
        Ok(result)
    }

    pub(crate) async fn list_object_versions_page(
        &self,
        bucket_name: &str,
        options: ListObjectVersionsOptions,
        include_metadata: bool,
    ) -> Result<(
        ListObjectVersionsResult,
        Vec<ListedChecksum>,
        ListingMetadataOverlay,
    )> {
        debug!(
            "Listing object versions in bucket '{}' with options: {:?}",
            bucket_name, options
        );

        let mut request = self.client.list_object_versions().bucket(bucket_name);

        if let Some(prefix) = options.prefix {
            request = request.prefix(prefix);
        }

        if let Some(delimiter) = options.delimiter {
            request = request.delimiter(delimiter);
        }

        if requests_url_encoding(options.encoding_type.as_deref())? {
            request = request.encoding_type(EncodingType::Url);
        }

        if let Some(max_keys) = options.max_keys {
            anyhow::ensure!(
                (0..=1000).contains(&max_keys),
                "max_keys must be between 0 and 1000, got {max_keys}"
            );
            request = request.max_keys(max_keys);
        }

        if let Some(key_marker) = options.key_marker {
            request = request.key_marker(key_marker);
        }

        if let Some(version_id_marker) = options.version_id_marker {
            request = request.version_id_marker(version_id_marker);
        }

        let capture = include_metadata.then(ListingMetadataCapture::default);
        let response = if let Some(capture) = &capture {
            request
                .customize()
                .map_request(request_metadata)
                .interceptor(capture.clone())
                .send()
                .await
        } else {
            request.send().await
        }
        .with_context(|| format!("Failed to list object versions in bucket '{bucket_name}'"))?;
        let overlay = capture.map(|capture| capture.take()).unwrap_or_default();

        // Backends may ignore encoding-type; decode only with an explicit echo.
        let name = |value: &str| {
            let value = value.to_string();
            if response.encoding_type() == Some(&EncodingType::Url) {
                decode_listed_name(value)
            } else {
                value
            }
        };

        // Collect both SDK arrays into a single page for display. The server's
        // continuation markers are independent of this display ordering.
        let mut ordered: Vec<(String, Option<DateTime>, EntryBody)> = Vec::new();

        ordered.extend(response.versions().iter().map(|version| {
            (
                name(version.key().unwrap_or("unknown")),
                version.last_modified().copied(),
                EntryBody {
                    version_id: version.version_id().map(|v| v.to_string()),
                    is_latest: version.is_latest().unwrap_or(false),
                    is_delete_marker: false,
                    size: version.size(),
                    etag: version.e_tag().map(|e| e.to_string()),
                    storage_class: version.storage_class().map(|sc| sc.as_str().to_string()),
                    checksum: ListedChecksum::from_sdk(
                        version.checksum_algorithm(),
                        version.checksum_type(),
                    ),
                },
            )
        }));

        ordered.extend(response.delete_markers().iter().map(|marker| {
            (
                name(marker.key().unwrap_or("unknown")),
                marker.last_modified().copied(),
                EntryBody {
                    version_id: marker.version_id().map(|v| v.to_string()),
                    is_latest: marker.is_latest().unwrap_or(false),
                    is_delete_marker: true,
                    size: None,
                    etag: None,
                    storage_class: None,
                    checksum: ListedChecksum::default(),
                },
            )
        }));

        order_by_key_then_newest(&mut ordered);

        let (entries, checksums): (Vec<_>, Vec<_>) = ordered
            .into_iter()
            .map(|(key, last_modified, body)| {
                (
                    VersionEntry {
                        key,
                        version_id: body.version_id,
                        is_latest: body.is_latest,
                        is_delete_marker: body.is_delete_marker,
                        last_modified: last_modified.as_ref().and_then(format_timestamp),
                        size: body.size,
                        etag: body.etag,
                        storage_class: body.storage_class,
                    },
                    body.checksum,
                )
            })
            .unzip();

        let common_prefixes: Vec<String> = response
            .common_prefixes()
            .iter()
            .filter_map(|cp| cp.prefix())
            .map(name)
            .collect();

        let result = ListObjectVersionsResult {
            entries,
            common_prefixes,
            is_truncated: response.is_truncated().unwrap_or(false),
            next_key_marker: response.next_key_marker().map(name),
            next_version_id_marker: response.next_version_id_marker().map(|m| m.to_string()),
            max_keys: response.max_keys(),
        };

        debug!(
            "Found {} version(s)/delete marker(s) and {} common prefixes in bucket '{}'",
            result.entries.len(),
            result.common_prefixes.len(),
            bucket_name
        );

        Ok((result, checksums, overlay))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::s3_client::fake_s3::{Answer, FakeS3};

    #[tokio::test(flavor = "multi_thread")]
    async fn test_versions_url_encoding_preserves_grouping_and_pagination() {
        const KEY: &str = "文 +%20.txt";
        const WIRE: &str = "%E6%96%87%20%2B%2520.txt";
        const ID: &str = "opaque%2B+==";
        let endpoint = FakeS3::start(|request| {
            if request.query("key-marker") == Some(KEY)
                && request.query("version-id-marker") == Some(ID)
            {
                return Answer::ok(
                    "<ListVersionsResult><EncodingType>url</EncodingType><IsTruncated>false</IsTruncated>\
                     <Version><Key>%E9%BB%91%2Bnext</Key><VersionId>last</VersionId></Version>\
                     </ListVersionsResult>",
                );
            }
            let echo = if request.bucket == "encoded" {
                "<EncodingType>url</EncodingType>"
            } else {
                ""
            };
            Answer::ok(format!(
                "<ListVersionsResult>{echo}<IsTruncated>true</IsTruncated>\
                 <NextKeyMarker>{WIRE}</NextKeyMarker><NextVersionIdMarker>{ID}</NextVersionIdMarker>\
                 <Version><Key>{WIRE}</Key><VersionId>{ID}</VersionId><IsLatest>false</IsLatest></Version>\
                 <Version><Key>ASCII</Key><VersionId>first</VersionId><IsLatest>true</IsLatest></Version>\
                 <DeleteMarker><Key>{WIRE}</Key><VersionId>del%2B</VersionId><IsLatest>true</IsLatest></DeleteMarker>\
                 <CommonPrefixes><Prefix>dir%20%2B%2520%2F</Prefix></CommonPrefixes>\
                 </ListVersionsResult>"
            ))
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());
        let options = ListObjectVersionsOptions {
            encoding_type: Some("url".into()),
            ..Default::default()
        };
        let first = client
            .list_object_versions("encoded", options.clone())
            .await
            .unwrap();
        assert!(first.is_truncated);
        assert_eq!(
            first
                .entries
                .iter()
                .map(|entry| entry.key.as_str())
                .collect::<Vec<_>>(),
            ["ASCII", KEY, KEY]
        );
        assert!(first.entries[1].is_delete_marker);
        assert_eq!(first.entries[1].version_id.as_deref(), Some("del%2B"));
        assert_eq!(first.entries[2].version_id.as_deref(), Some(ID));
        assert_eq!(first.common_prefixes, ["dir +%20/"]);
        assert_eq!(first.next_key_marker.as_deref(), Some(KEY));
        assert_eq!(first.next_version_id_marker.as_deref(), Some(ID));

        let second = client
            .list_object_versions(
                "encoded",
                ListObjectVersionsOptions {
                    key_marker: first.next_key_marker,
                    version_id_marker: first.next_version_id_marker,
                    ..options.clone()
                },
            )
            .await
            .unwrap();
        assert!(!second.is_truncated);
        assert_eq!(second.entries[0].key, "黑+next");

        let ignored = client
            .list_object_versions("ignored", options)
            .await
            .unwrap();
        assert_eq!(ignored.entries[0].key, WIRE);
        assert_eq!(ignored.common_prefixes, ["dir%20%2B%2520%2F"]);
        assert_eq!(ignored.next_key_marker.as_deref(), Some(WIRE));
        client
            .list_object_versions("ignored", Default::default())
            .await
            .unwrap();

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 4);
        assert!(requests.iter().all(|r| r.has("versions")));
        assert!(
            requests[..3]
                .iter()
                .all(|r| r.query("encoding-type") == Some("url"))
        );
        assert_eq!(requests[1].query("key-marker"), Some(KEY));
        assert_eq!(requests[1].query("version-id-marker"), Some(ID));
        assert_eq!(requests[3].query("encoding-type"), None);
    }

    #[tokio::test]
    async fn test_versions_mixed_historical_tie_keeps_entries_and_server_markers() {
        const MARKER: &str = "opaque%2B+==";
        let endpoint = FakeS3::start(|_| {
            Answer::ok(format!(
                "<ListVersionsResult><IsTruncated>true</IsTruncated>\
                 <Version><Key>file</Key><VersionId>latest</VersionId>\
                 <IsLatest>true</IsLatest><LastModified>2026-11-25T10:00:01Z</LastModified></Version>\
                 <DeleteMarker><Key>file</Key><VersionId>delete%2B+</VersionId>\
                 <IsLatest>false</IsLatest><LastModified>2026-11-25T10:00:00Z</LastModified></DeleteMarker>\
                 <Version><Key>file</Key><VersionId>version%2F=</VersionId>\
                 <IsLatest>false</IsLatest><LastModified>2026-11-25T10:00:00Z</LastModified></Version>\
                 <NextKeyMarker>file</NextKeyMarker><NextVersionIdMarker>{MARKER}</NextVersionIdMarker>\
                 </ListVersionsResult>"
            ))
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());
        let page = client
            .list_object_versions("bucket", Default::default())
            .await
            .unwrap();

        assert_eq!(page.entries.len(), 3);
        let latest = &page.entries[0];
        assert!(latest.is_latest && !latest.is_delete_marker);
        assert_eq!(latest.version_id.as_deref(), Some("latest"));
        assert!(page.entries[1..].iter().all(|entry| !entry.is_latest));
        assert!(page.entries[1..].iter().any(|entry| {
            entry.is_delete_marker && entry.version_id.as_deref() == Some("delete%2B+")
        }));
        assert!(page.entries[1..].iter().any(|entry| {
            !entry.is_delete_marker && entry.version_id.as_deref() == Some("version%2F=")
        }));
        assert_eq!(page.entries[1].last_modified, page.entries[2].last_modified);
        assert!(page.entries[1].last_modified.is_some());
        assert!(page.is_truncated);
        assert_eq!(page.next_key_marker.as_deref(), Some("file"));
        assert_eq!(page.next_version_id_marker.as_deref(), Some(MARKER));
    }

    fn timestamp(secs: i64) -> Option<DateTime> {
        Some(DateTime::from_secs(secs))
    }

    /// A listing entry body for the ordering tests; `version_id` doubles as
    /// the label assertions read back.
    fn body(is_latest: bool, is_delete_marker: bool, label: &str) -> EntryBody {
        EntryBody {
            version_id: Some(label.to_string()),
            is_latest,
            is_delete_marker,
            size: None,
            etag: None,
            storage_class: None,
            checksum: ListedChecksum::default(),
        }
    }

    #[test]
    fn test_list_object_versions_options_default() {
        let options = ListObjectVersionsOptions::default();
        assert!(options.prefix.is_none());
        assert!(options.delimiter.is_none());
        assert!(options.max_keys.is_none());
        assert!(options.key_marker.is_none());
        assert!(options.version_id_marker.is_none());
        assert!(options.encoding_type.is_none());
    }

    #[test]
    fn test_order_by_key_then_newest_interleaves_versions_and_markers() {
        // Versions and delete markers arrive in separate lists; each list is
        // ordered newest first.
        let mut entries = vec![
            (
                "a.txt".to_string(),
                timestamp(300),
                body(false, false, "a v3"),
            ),
            (
                "a.txt".to_string(),
                timestamp(100),
                body(false, false, "a v1"),
            ),
            (
                "b.txt".to_string(),
                timestamp(50),
                body(true, false, "b v1"),
            ),
            (
                "a.txt".to_string(),
                timestamp(400),
                body(true, true, "a marker"),
            ),
            (
                "a.txt".to_string(),
                timestamp(200),
                body(false, true, "a marker old"),
            ),
        ];

        order_by_key_then_newest(&mut entries);

        let labels: Vec<&str> = entries
            .iter()
            .map(|(_, _, body)| body.version_id.as_deref().unwrap())
            .collect();
        assert_eq!(labels, ["a marker", "a v3", "a marker old", "a v1", "b v1"]);
    }

    #[test]
    fn test_order_by_key_then_newest_resolves_latest_tie_with_is_latest() {
        // A PUT followed by a DELETE of one key inside the same second: both
        // entries share the timestamp, and S3 hands the stored version over
        // first. The delete marker is what a plain read resolves to, so it
        // must lead.
        let mut entries = vec![
            (
                "k".to_string(),
                timestamp(100),
                body(false, false, "stored version"),
            ),
            (
                "k".to_string(),
                timestamp(100),
                body(true, true, "delete marker"),
            ),
        ];

        order_by_key_then_newest(&mut entries);

        assert_eq!(entries[0].2.version_id.as_deref(), Some("delete marker"));
        assert!(entries[0].2.is_latest);
    }

    #[test]
    fn test_order_by_key_then_newest_keeps_relative_order_on_ties() {
        let mut entries = vec![
            (
                "k".to_string(),
                timestamp(10),
                body(false, false, "first listed"),
            ),
            (
                "k".to_string(),
                timestamp(10),
                body(false, false, "second listed"),
            ),
            ("k".to_string(), timestamp(20), body(true, false, "newest")),
        ];

        order_by_key_then_newest(&mut entries);

        let labels: Vec<&str> = entries
            .iter()
            .map(|(_, _, body)| body.version_id.as_deref().unwrap())
            .collect();
        assert_eq!(labels, ["newest", "first listed", "second listed"]);
    }

    #[test]
    fn test_order_by_key_then_newest_sorts_missing_timestamps_last() {
        let mut entries = vec![
            ("k".to_string(), None, body(false, false, "no timestamp")),
            ("k".to_string(), timestamp(1), body(true, false, "oldest")),
        ];

        order_by_key_then_newest(&mut entries);

        // The current entry leads even against an entry with no timestamp:
        // is_latest is the authoritative signal for what a read resolves to.
        let labels: Vec<&str> = entries
            .iter()
            .map(|(_, _, body)| body.version_id.as_deref().unwrap())
            .collect();
        assert_eq!(labels, ["oldest", "no timestamp"]);
    }

    #[test]
    fn test_version_entry_serialization() {
        let entry = VersionEntry {
            key: "docs/report.pdf".to_string(),
            version_id: Some("v2".to_string()),
            is_latest: true,
            is_delete_marker: false,
            last_modified: Some("2026-11-25T10:00:00Z".to_string()),
            size: Some(2048),
            etag: Some("\"abc\"".to_string()),
            storage_class: Some("STANDARD".to_string()),
        };

        let json = serde_json::to_string(&entry).unwrap();
        let deserialized: VersionEntry = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, entry);
    }

    #[tokio::test]
    async fn test_list_object_versions_rejects_invalid_max_keys() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        let endpoint = FakeS3::start(|_| Answer::ok("<ListVersionsResult/>"));
        let client = S3Client::for_endpoint(endpoint.endpoint());
        for bad in [-1, 1001] {
            let err = client
                .list_object_versions(
                    "bucket",
                    ListObjectVersionsOptions {
                        max_keys: Some(bad),
                        ..Default::default()
                    },
                )
                .await
                .unwrap_err()
                .to_string();
            assert!(err.contains("max_keys must be between 0 and 1000"), "{err}");
        }
        client
            .list_object_versions(
                "bucket",
                ListObjectVersionsOptions {
                    max_keys: Some(0),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        let requests = endpoint.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].query("max-keys"), Some("0"));
    }
}
