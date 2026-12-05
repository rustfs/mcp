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
use super::types::{ListObjectsOptions, ListObjectsResult, ObjectInfo};

impl S3Client {
    /// List objects in a bucket with optional pagination/filtering.
    pub async fn list_objects_v2(
        &self,
        bucket_name: &str,
        options: ListObjectsOptions,
    ) -> Result<ListObjectsResult> {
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
        // XML cannot carry can be listed at all. The SDK leaves them
        // encoded, so they are decoded back below: the caller always gets
        // keys in their raw, usable form.
        let url_encoded = match options.encoding_type.as_deref().map(str::trim) {
            None | Some("") => false,
            Some(encoding) if encoding.eq_ignore_ascii_case("url") => true,
            Some(other) => anyhow::bail!(
                "Invalid encoding_type '{other}': it is \"url\" (the default is to omit it)"
            ),
        };
        if url_encoded {
            request = request.encoding_type(aws_sdk_s3::types::EncodingType::Url);
        }

        // Unlike AWS S3's default, naming the owner costs an extra query.
        request = request.fetch_owner(options.fetch_owner);

        let response = request
            .send()
            .await
            .context(format!("Failed to list objects in bucket '{bucket_name}'"))?;

        let key = |value: &str| {
            if url_encoded {
                decode_listed_name(value)
            } else {
                value.to_string()
            }
        };
        let objects: Vec<ObjectInfo> = response
            .contents()
            .iter()
            .map(|obj| {
                let key = key(obj.key().unwrap_or("unknown"));
                let size = obj.size();
                let last_modified = obj.last_modified().and_then(|dt| {
                    dt.fmt(aws_sdk_s3::primitives::DateTimeFormat::DateTime)
                        .ok()
                });
                let etag = obj.e_tag().map(|e| e.to_string());
                let storage_class = obj.storage_class().map(|sc| sc.as_str().to_string());
                let owner = obj.owner().and_then(|owner| match owner.display_name() {
                    Some(name) => Some(match owner.id() {
                        Some(id) => format!("{name} ({id})"),
                        None => name.to_string(),
                    }),
                    None => owner.id().map(str::to_string),
                });

                ObjectInfo {
                    key,
                    size,
                    last_modified,
                    etag,
                    storage_class,
                    owner,
                }
            })
            .collect();

        let common_prefixes: Vec<String> = response
            .common_prefixes()
            .iter()
            .filter_map(|cp| cp.prefix())
            .map(key)
            .collect();

        let result = ListObjectsResult {
            objects,
            common_prefixes,
            is_truncated: response.is_truncated().unwrap_or(false),
            next_continuation_token: response.next_continuation_token().map(|t| t.to_string()),
            max_keys: response.max_keys(),
            key_count: response.key_count().unwrap_or(0),
        };

        debug!(
            "Found {} objects and {} common prefixes in bucket '{}'",
            result.objects.len(),
            result.common_prefixes.len(),
            bucket_name
        );

        Ok(result)
    }
}

/// Decode a key or prefix a listing asked for URL-encoded; a name that does
/// not decode comes back as it is rather than failing the listing.
fn decode_listed_name(value: &str) -> String {
    urlencoding::decode(value)
        .map(|decoded| decoded.into_owned())
        .unwrap_or_else(|_| value.to_string())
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

    /// Keys and prefixes a listing asked for URL-encoded come back decoded,
    /// in the form the other tools take them.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_url_encoded_listings_answer_raw_keys() {
        let endpoint = FakeS3::start(|_| {
            Answer::ok(
                "<ListBucketResult><IsTruncated>false</IsTruncated>\
                 <Contents><Key>dir%20a/my%20file%20%E6%96%87%E5%AD%97.txt</Key>\
                 <Size>3</Size></Contents>\
                 <Contents><Key>100%25%20real.txt</Key><Size>4</Size></Contents>\
                 <Contents><Key>a%2Bb.txt</Key><Size>5</Size></Contents>\
                 <Contents><Key>broken%2.txt</Key><Size>6</Size></Contents>\
                 <CommonPrefixes><Prefix>dir%20a/</Prefix></CommonPrefixes>\
                 <NextContinuationToken>abc%3D==</NextContinuationToken>\
                 </ListBucketResult>",
            )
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

        // Without the option nothing is decoded.
        let page = client
            .list_objects_v2("bucket", ListObjectsOptions::default())
            .await
            .unwrap();
        assert_eq!(
            page.objects[0].key,
            "dir%20a/my%20file%20%E6%96%87%E5%AD%97.txt"
        );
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
}
