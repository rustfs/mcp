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
use tracing::debug;

use super::S3Client;
use super::list_objects::{decode_listed_name, requests_url_encoding};
use super::types::{ListObjectsV1Options, ListObjectsV1Result, ListedChecksum, ObjectInfo};
use aws_sdk_s3::types::EncodingType;

impl S3Client {
    /// List objects with the legacy ListObjects V1 API, whose truncated
    /// pages continue on a key `marker`.
    pub async fn list_objects_v1(
        &self,
        bucket_name: &str,
        options: ListObjectsV1Options,
    ) -> Result<ListObjectsV1Result> {
        let (result, _) = self
            .list_objects_v1_with_checksums(bucket_name, options)
            .await?;
        Ok(result)
    }

    pub(crate) async fn list_objects_v1_with_checksums(
        &self,
        bucket_name: &str,
        options: ListObjectsV1Options,
    ) -> Result<(ListObjectsV1Result, Vec<ListedChecksum>)> {
        debug!(
            "Listing objects (V1) in bucket '{}' with options: {:?}",
            bucket_name, options
        );

        let mut request = self.client.list_objects().bucket(bucket_name);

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
            request = request.max_keys(max_keys);
        }

        if let Some(marker) = options.marker {
            request = request.marker(marker);
        }

        let response = request
            .send()
            .await
            .with_context(|| format!("Failed to list objects in bucket '{bucket_name}'"))?;

        // Backends may ignore encoding-type; decode only with an explicit echo.
        let name = |value: &str| {
            let value = value.to_string();
            if response.encoding_type() == Some(&EncodingType::Url) {
                decode_listed_name(value)
            } else {
                value
            }
        };

        // V1 answers the owner of every object; it is named the same way
        // the V2 listing names a fetched owner.
        let (objects, checksums): (Vec<_>, Vec<_>) = response
            .contents()
            .iter()
            .map(|obj| {
                let last_modified = obj.last_modified.and_then(|dt| {
                    dt.fmt(aws_sdk_s3::primitives::DateTimeFormat::DateTime)
                        .ok()
                });
                let owner =
                    obj.owner
                        .clone()
                        .and_then(|owner| match (owner.display_name, owner.id) {
                            (Some(name), Some(id)) => Some(format!("{name} ({id})")),
                            (name, id) => name.or(id),
                        });

                let checksum =
                    ListedChecksum::from_sdk(obj.checksum_algorithm(), obj.checksum_type());
                let entry = ObjectInfo {
                    key: name(obj.key().unwrap_or("unknown")),
                    size: obj.size,
                    last_modified,
                    etag: obj.e_tag.clone(),
                    storage_class: obj
                        .storage_class
                        .as_ref()
                        .map(|class| class.as_str().to_string()),
                    owner,
                };
                (entry, checksum)
            })
            .unzip();

        let common_prefixes: Vec<String> = response
            .common_prefixes()
            .iter()
            .filter_map(|cp| cp.prefix())
            .map(name)
            .collect();

        let result = ListObjectsV1Result {
            objects,
            common_prefixes,
            is_truncated: response.is_truncated().unwrap_or_default(),
            next_marker: response.next_marker().map(name),
            max_keys: response.max_keys(),
        };

        debug!(
            "Found {} objects and {} common prefixes in bucket '{}' (V1)",
            result.objects.len(),
            result.common_prefixes.len(),
            bucket_name
        );

        Ok((result, checksums))
    }
}

/// The legacy listing travels on marker pagination: the request names the
/// page start with `marker`, and a truncated page names its `NextMarker`
/// — or only its last key, which serves as the next one.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::s3_client::fake_s3::{Answer, FakeS3};

    #[tokio::test(flavor = "multi_thread")]
    async fn test_v1_options_travel_as_query_parameters() {
        let endpoint = FakeS3::start(|_| {
            Answer::ok("<ListBucketResult><IsTruncated>false</IsTruncated></ListBucketResult>")
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        client
            .list_objects_v1(
                "bucket",
                ListObjectsV1Options {
                    prefix: Some("reports/2026/".to_string()),
                    delimiter: Some("/".to_string()),
                    max_keys: Some(50),
                    marker: Some("reports/2026/entry-9".to_string()),
                    encoding_type: None,
                },
            )
            .await
            .unwrap();

        let request = &endpoint.requests()[0];
        assert_eq!(request.bucket, "bucket");
        assert_eq!(request.query("prefix"), Some("reports/2026/"));
        assert_eq!(request.query("delimiter"), Some("/"));
        assert_eq!(request.query("max-keys"), Some("50"));
        assert_eq!(request.query("marker"), Some("reports/2026/entry-9"));
        assert_eq!(request.query("encoding-type"), None);
        assert!(
            !request.has("continuation-token") && !request.has("list-type"),
            "the legacy listing does not carry V2 query parameters"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_v1_decodes_explicit_next_marker_only_when_declared() {
        const KEY: &str = "a +文%20";
        const WIRE: &str = "a%20%2B%E6%96%87%2520";
        let endpoint = FakeS3::start(|request| {
            let echo = if request.bucket == "encoded" {
                "<EncodingType>url</EncodingType>"
            } else {
                ""
            };
            Answer::ok(format!(
                "<ListBucketResult>{echo}<IsTruncated>true</IsTruncated>\
                 <NextMarker>{WIRE}</NextMarker><Contents><Key>{WIRE}</Key><Size>1</Size></Contents>\
                 </ListBucketResult>"
            ))
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());
        for (bucket, expected) in [("encoded", KEY), ("ignored", WIRE)] {
            let page = client
                .list_objects_v1(
                    bucket,
                    ListObjectsV1Options {
                        encoding_type: Some("url".into()),
                        ..Default::default()
                    },
                )
                .await
                .unwrap();
            assert_eq!(page.objects[0].key, expected);
            assert_eq!(page.next_marker.as_deref(), Some(expected));
        }
        assert!(
            endpoint
                .requests()
                .iter()
                .all(|r| r.query("encoding-type") == Some("url"))
        );
    }

    /// A page comes back as objects and common prefixes; the V1 answer
    /// names every object's owner, and `NextMarker` continues the page.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_v1_page_names_owners_and_carries_the_next_marker() {
        let endpoint = FakeS3::start(|_| {
            Answer::ok(
                "<ListBucketResult><Name>bucket</Name><Prefix>reports/</Prefix>\
                 <Marker>reports/a.txt</Marker><MaxKeys>2</MaxKeys>\
                 <IsTruncated>true</IsTruncated><NextMarker>reports/b.txt</NextMarker>\
                 <Contents><Key>reports/b.txt</Key><Size>3</Size>\
                 <LastModified>2030-01-05T00:00:00.000Z</LastModified>\
                 <ETag>&quot;etag-b&quot;</ETag><StorageClass>STANDARD</StorageClass>\
                 <Owner><ID>owner-1</ID><DisplayName>rustfs</DisplayName></Owner></Contents>\
                 <CommonPrefixes><Prefix>reports/2026/</Prefix></CommonPrefixes>\
                 </ListBucketResult>",
            )
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let page = client
            .list_objects_v1(
                "bucket",
                ListObjectsV1Options {
                    prefix: Some("reports/".to_string()),
                    ..ListObjectsV1Options::default()
                },
            )
            .await
            .unwrap();

        assert_eq!(page.objects.len(), 1);
        assert_eq!(page.objects[0].key, "reports/b.txt");
        assert_eq!(page.objects[0].size, Some(3));
        assert_eq!(
            page.objects[0].last_modified.as_deref(),
            Some("2030-01-05T00:00:00Z")
        );
        assert_eq!(page.objects[0].etag.as_deref(), Some("\"etag-b\""));
        assert_eq!(page.objects[0].storage_class.as_deref(), Some("STANDARD"));
        assert_eq!(page.objects[0].owner.as_deref(), Some("rustfs (owner-1)"));
        assert_eq!(page.common_prefixes, ["reports/2026/"]);
        assert!(page.is_truncated);
        assert_eq!(page.next_marker.as_deref(), Some("reports/b.txt"));
        assert_eq!(page.max_keys, Some(2));
    }

    /// A truncated delimiter page can carry no `NextMarker`; the fields
    /// stay empty and the last returned key names the next marker.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_v1_truncated_page_without_a_next_marker_reports_none() {
        let endpoint = FakeS3::start(|_| {
            Answer::ok(
                "<ListBucketResult><IsTruncated>true</IsTruncated><MaxKeys>1</MaxKeys>\
                 <Contents><Key>doc.txt</Key></Contents>\
                 </ListBucketResult>",
            )
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let page = client
            .list_objects_v1("bucket", ListObjectsV1Options::default())
            .await
            .unwrap();

        assert!(page.is_truncated);
        assert_eq!(page.next_marker, None);
        assert_eq!(page.objects[0].key, "doc.txt");
        // No owner element, no owner in the answer.
        assert_eq!(page.objects[0].owner, None);
    }

    /// An error answer of the backend comes back with its context, the
    /// way every data-path read reports a failure.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_v1_listing_reports_a_failed_answer_with_context() {
        let endpoint = FakeS3::start(|_| {
            Answer::error(404, "NoSuchBucket", "The specified bucket does not exist")
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let error = client
            .list_objects_v1("missing", ListObjectsV1Options::default())
            .await
            .expect_err("the bucket does not exist")
            .to_string();
        assert!(
            error.contains("Failed to list objects in bucket 'missing'"),
            "{error}"
        );
    }
}
