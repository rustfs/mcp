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
use aws_sdk_s3::types::EncodingType;
use std::borrow::Cow;
use tracing::debug;

use super::S3Client;
use super::metadata_listing::{ListingMetadataCapture, ListingMetadataOverlay, request_metadata};
use super::types::{ListObjectsOptions, ListObjectsResult, ListedChecksum, ObjectInfo};

impl S3Client {
    /// List objects in a bucket with optional pagination/filtering.
    pub async fn list_objects_v2(
        &self,
        bucket_name: &str,
        options: ListObjectsOptions,
    ) -> Result<ListObjectsResult> {
        let (result, _, _) = self
            .list_objects_v2_page(bucket_name, options, false)
            .await?;
        Ok(result)
    }

    pub(crate) async fn list_objects_v2_page(
        &self,
        bucket_name: &str,
        options: ListObjectsOptions,
        include_metadata: bool,
    ) -> Result<(
        ListObjectsResult,
        Vec<ListedChecksum>,
        ListingMetadataOverlay,
    )> {
        debug!(
            "Listing objects in bucket '{}' with options: {:?}",
            bucket_name, options
        );

        let mut request = self.client.list_objects_v2().bucket(bucket_name);

        if let Some(prefix) = options.prefix {
            request = request.prefix(prefix);
        }

        if let Some(delimiter) = options.delimiter {
            request = request.delimiter(delimiter);
        }

        if let Some(max_keys) = options.max_keys {
            request = request.max_keys(max_keys);
        }

        if let Some(continuation_token) = options.continuation_token {
            request = request.continuation_token(continuation_token);
        }

        if let Some(start_after) = options.start_after {
            request = request.start_after(start_after);
        }

        // `encoding-type=url` makes the backend URL-encode the keys and
        // prefixes of its XML answer - the only way keys with characters
        // XML cannot carry can be listed at all.
        let request_url_encoding = requests_url_encoding(options.encoding_type.as_deref())?;
        if request_url_encoding {
            request = request.encoding_type(EncodingType::Url);
        }

        // Unlike AWS S3's default, naming the owner costs an extra query.
        request = request.fetch_owner(options.fetch_owner);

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
        .with_context(|| format!("Failed to list objects in bucket '{bucket_name}'"))?;
        let overlay = capture.map(|capture| capture.take()).unwrap_or_default();

        // A backend may ignore the request option. The response marker
        // determines whether a literal "%XX" is an escape or part of a key.
        let key = |value: String| {
            if response.encoding_type == Some(EncodingType::Url) {
                decode_listed_name(value)
            } else {
                value
            }
        };
        let (objects, checksums): (Vec<_>, Vec<_>) = response
            .contents
            .unwrap_or_default()
            .into_iter()
            .map(|obj| {
                let checksum =
                    ListedChecksum::from_sdk(obj.checksum_algorithm(), obj.checksum_type());
                let last_modified = obj.last_modified.and_then(|dt| {
                    dt.fmt(aws_sdk_s3::primitives::DateTimeFormat::DateTime)
                        .ok()
                });
                let owner = obj
                    .owner
                    .and_then(|owner| match (owner.display_name, owner.id) {
                        (Some(name), Some(id)) => Some(format!("{name} ({id})")),
                        (name, id) => name.or(id),
                    });

                let entry = ObjectInfo {
                    key: key(obj.key.unwrap_or_else(|| "unknown".to_string())),
                    size: obj.size,
                    last_modified,
                    etag: obj.e_tag,
                    storage_class: obj.storage_class.map(|class| class.as_str().to_string()),
                    owner,
                };
                (entry, checksum)
            })
            .unzip();

        let common_prefixes: Vec<String> = response
            .common_prefixes
            .unwrap_or_default()
            .into_iter()
            .filter_map(|cp| cp.prefix)
            .map(key)
            .collect();

        let key_count = response.key_count.unwrap_or_else(|| {
            i32::try_from(objects.len() + common_prefixes.len()).unwrap_or(i32::MAX)
        });
        let result = ListObjectsResult {
            objects,
            common_prefixes,
            is_truncated: response.is_truncated.unwrap_or_default(),
            next_continuation_token: response.next_continuation_token,
            max_keys: response.max_keys,
            key_count,
        };

        debug!(
            "Found {} objects and {} common prefixes in bucket '{}'",
            result.objects.len(),
            result.common_prefixes.len(),
            bucket_name
        );

        Ok((result, checksums, overlay))
    }
}

/// Validate the optional encoding setting shared by S3 listings.
pub(super) fn requests_url_encoding(encoding: Option<&str>) -> Result<bool> {
    match encoding.map(str::trim) {
        None | Some("") => Ok(false),
        Some(encoding) if encoding.eq_ignore_ascii_case("url") => Ok(true),
        Some(other) => anyhow::bail!(
            "Invalid encoding_type '{other}': it is \"url\" (the default is to omit it)"
        ),
    }
}

/// Decode a key or prefix marked as URL-encoded (`encoding-type=url` uses
/// form-urlencoded spaces `+` alongside percent-escapes `%20` / `%2B`); a
/// name that does not decode as UTF-8 comes back as it is rather than
/// failing the listing.
pub(super) fn decode_listed_name(value: String) -> String {
    let plus_as_space = if value.contains('+') {
        Cow::Owned(value.replace('+', " "))
    } else {
        Cow::Borrowed(value.as_str())
    };
    match urlencoding::decode(&plus_as_space) {
        Ok(Cow::Owned(decoded)) => decoded,
        Ok(Cow::Borrowed(_)) => match plus_as_space {
            Cow::Owned(decoded) => decoded,
            Cow::Borrowed(_) => value,
        },
        Err(_) => value,
    }
}

/// The listing options of the data-path parity work travel on the wire,
/// and a fetched owner is named in the answer.
#[cfg(test)]
mod listing_option_tests {
    use super::*;
    use crate::s3_client::fake_s3::{Answer, FakeS3};

    #[tokio::test(flavor = "multi_thread")]
    async fn test_encoding_type_and_fetch_owner_reach_the_query() {
        let endpoint = FakeS3::start(|_| {
            Answer::ok(
                "<ListBucketResult><IsTruncated>false</IsTruncated>\
                 <Contents><Key>doc.txt</Key><Owner><ID>owner-1</ID>\
                 <DisplayName>rustfs</DisplayName></Owner></Contents>\
                 </ListBucketResult>",
            )
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let page = client
            .list_objects_v2(
                "bucket",
                ListObjectsOptions {
                    encoding_type: Some("url".to_string()),
                    fetch_owner: true,
                    ..ListObjectsOptions::default()
                },
            )
            .await
            .unwrap();

        let request = &endpoint.requests()[0];
        assert_eq!(request.query("encoding-type"), Some("url"));
        assert_eq!(request.query("fetch-owner"), Some("true"));
        assert_eq!(page.objects[0].owner.as_deref(), Some("rustfs (owner-1)"));
    }

    /// The response controls decoding, including whether a literal escape is a key.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_url_encoded_listings_answer_raw_keys() {
        let endpoint = FakeS3::start(|request| {
            // Model a backend that ignores the encoding request for one prefix.
            let encoding = if request.query("prefix") == Some("legacy") {
                ""
            } else {
                "<EncodingType>url</EncodingType>"
            };
            Answer::ok(format!(
                "<ListBucketResult><IsTruncated>false</IsTruncated>{encoding}\
                 <Contents><Key>dir%20a/my%20file%20%E6%96%87%E5%AD%97.txt</Key>\
                 <Size>3</Size></Contents>\
                 <Contents><Key>100%25%20real.txt</Key><Size>4</Size></Contents>\
                 <Contents><Key>a%2Bb.txt</Key><Size>5</Size></Contents>\
                 <Contents><Key>broken%2.txt</Key><Size>6</Size></Contents>\
                 <CommonPrefixes><Prefix>dir%20a/</Prefix></CommonPrefixes>\
                 <NextContinuationToken>abc%3D==</NextContinuationToken>\
                 </ListBucketResult>"
            ))
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let page = client
            .list_objects_v2(
                "bucket",
                ListObjectsOptions {
                    encoding_type: Some("url".to_string()),
                    ..ListObjectsOptions::default()
                },
            )
            .await
            .unwrap();

        let keys: Vec<&str> = page.objects.iter().map(|o| o.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "dir a/my file 文字.txt",
                "100% real.txt",
                "a+b.txt",
                // A name that does not decode is passed on as it is.
                "broken%2.txt",
            ]
        );
        assert_eq!(page.common_prefixes, ["dir a/"]);
        // The token is opaque: it goes back exactly as it came.
        assert_eq!(page.next_continuation_token.as_deref(), Some("abc%3D=="));

        // A backend that ignores the request may return a literal percent escape.
        let page = client
            .list_objects_v2(
                "bucket",
                ListObjectsOptions {
                    prefix: Some("legacy".into()),
                    encoding_type: Some("url".into()),
                    ..ListObjectsOptions::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(
            page.objects[0].key,
            "dir%20a/my%20file%20%E6%96%87%E5%AD%97.txt"
        );
        assert_eq!(page.common_prefixes, ["dir%20a/"]);
        assert_eq!(page.objects[2].key, "a%2Bb.txt");
    }

    /// Any spelling of `url` goes out as `url`; anything else is refused
    /// before the listing, since no backend has another encoding type.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_encoding_type_takes_url_in_any_spelling_and_nothing_else() {
        let endpoint = FakeS3::start(|_| {
            Answer::ok("<ListBucketResult><IsTruncated>false</IsTruncated></ListBucketResult>")
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        client
            .list_objects_v2(
                "bucket",
                ListObjectsOptions {
                    encoding_type: Some(" URL ".to_string()),
                    ..ListObjectsOptions::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(endpoint.requests()[0].query("encoding-type"), Some("url"));

        for other in ["base64", "xml", "json"] {
            let error = client
                .list_objects_v2(
                    "bucket",
                    ListObjectsOptions {
                        encoding_type: Some(other.to_string()),
                        ..ListObjectsOptions::default()
                    },
                )
                .await
                .expect_err("no backend has this encoding type")
                .to_string();
            assert!(
                error.contains(&format!("Invalid encoding_type '{other}'")),
                "{error}"
            );
        }
        assert_eq!(
            endpoint.requests().len(),
            1,
            "only the valid listing was sent"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_decode_listed_name_handles_form_plus_and_key_count_fallback() {
        assert_eq!(
            decode_listed_name("dir+a/my+file.txt".to_string()),
            "dir a/my file.txt"
        );
        assert_eq!(decode_listed_name("a%2Bb.txt".to_string()), "a+b.txt");
        assert_eq!(decode_listed_name("a+b%2Bc.txt".to_string()), "a b+c.txt");

        let endpoint = FakeS3::start(|_| {
            Answer::ok(
                "<ListBucketResult><IsTruncated>false</IsTruncated>\
                 <EncodingType>url</EncodingType>\
                 <Contents><Key>dir+one/file+name.txt</Key><Size>1</Size></Contents>\
                 <CommonPrefixes><Prefix>sub+dir/</Prefix></CommonPrefixes>\
                 </ListBucketResult>",
            )
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());
        let page = client
            .list_objects_v2(
                "bucket",
                ListObjectsOptions {
                    encoding_type: Some("url".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(page.objects[0].key, "dir one/file name.txt");
        assert_eq!(page.common_prefixes, ["sub dir/"]);
        assert_eq!(page.key_count, 2);
    }
}
