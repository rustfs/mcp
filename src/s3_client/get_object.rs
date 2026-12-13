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
use aws_sdk_s3::operation::get_object::GetObjectOutput;
use aws_sdk_s3::types::ChecksumMode;
use std::sync::{Arc, Mutex};
use tracing::{debug, info};

use super::types::{DetectedFileType, GetObjectOptions, GetObjectResult};
use super::{Checksum, S3Client, object_attributes::checksums_from_fields};

pub(crate) enum InlineObjectContent {
    Text(String),
    InvalidUtf8,
    NonText(String),
}

pub(crate) struct InlineObject {
    pub content: InlineObjectContent,
    pub content_type: String,
    pub size: usize,
    pub checksum: Option<GetChecksumReceipt>,
}

/// Backend checksum metadata from a successful full-object GET.
pub(crate) struct GetChecksumReceipt {
    pub checksums: Vec<Checksum>,
    pub checksum_type: Option<String>,
    pub version_id: Option<String>,
}

impl GetChecksumReceipt {
    pub(super) fn requested(options: &GetObjectOptions) -> bool {
        options.checksum_mode && options.range.is_none() && options.part_number.is_none()
    }

    pub(super) fn from_response(requested: bool, response: &GetObjectOutput) -> Option<Self> {
        // A selected part may carry the whole object's checksum in RustFS.
        // Also exclude a partial response signaled by the backend itself.
        if !requested || response.content_range().is_some() {
            return None;
        }
        let checksums = checksums_from_fields([
            ("CRC32", response.checksum_crc32()),
            ("CRC32C", response.checksum_crc32_c()),
            ("CRC64NVME", response.checksum_crc64_nvme()),
            ("SHA1", response.checksum_sha1()),
            ("SHA256", response.checksum_sha256()),
            ("SHA512", response.checksum_sha512()),
            ("MD5", response.checksum_md5()),
            ("XXHASH64", response.checksum_xxhash64()),
            ("XXHASH3", response.checksum_xxhash3()),
            ("XXHASH128", response.checksum_xxhash128()),
        ]);
        let checksum_type = response
            .checksum_type()
            .map(|kind| kind.as_str().to_string());
        if checksums.is_empty() && checksum_type.is_none() {
            return None;
        }
        Some(Self {
            checksums,
            checksum_type,
            version_id: response.version_id().map(str::to_string),
        })
    }
}

impl S3Client {
    /// Fetch object content and metadata from S3.
    pub async fn get_object(
        &self,
        bucket_name: &str,
        object_key: &str,
        options: GetObjectOptions,
    ) -> Result<GetObjectResult> {
        let (response, content) = self
            .read_bounded_object(bucket_name, object_key, options)
            .await?;
        let detected_type = Self::detect_file_type(response.content_type.as_deref(), &content);
        let content_type = response
            .content_type
            .unwrap_or_else(|| "application/octet-stream".to_string());
        let text_content = if matches!(detected_type, DetectedFileType::Text) {
            std::str::from_utf8(&content).ok().map(str::to_owned)
        } else {
            None
        };
        Ok(GetObjectResult {
            bucket: bucket_name.to_string(),
            key: object_key.to_string(),
            content_type,
            content_length: content.len() as u64,
            last_modified: response.last_modified.and_then(|date| {
                date.fmt(aws_sdk_s3::primitives::DateTimeFormat::DateTime)
                    .ok()
            }),
            etag: response.e_tag,
            version_id: response.version_id,
            detected_type,
            content: Some(content),
            text_content,
        })
    }

    /// Project a bounded GET into the content and metadata used by MCP read mode.
    pub(crate) async fn read_inline_object(
        &self,
        bucket_name: &str,
        object_key: &str,
        options: GetObjectOptions,
    ) -> Result<InlineObject> {
        let checksum_requested = GetChecksumReceipt::requested(&options);
        let (response, content) = self
            .read_bounded_object(bucket_name, object_key, options)
            .await?;
        let size = content.len();
        let checksum = GetChecksumReceipt::from_response(checksum_requested, &response);
        let detected_type = Self::detect_file_type(response.content_type.as_deref(), &content);
        let content_type = response
            .content_type
            .unwrap_or_else(|| "application/octet-stream".to_string());
        let content = match detected_type {
            DetectedFileType::Text => String::from_utf8(content)
                .map(InlineObjectContent::Text)
                .unwrap_or(InlineObjectContent::InvalidUtf8),
            DetectedFileType::NonText(mime) => InlineObjectContent::NonText(mime),
        };
        Ok(InlineObject {
            content,
            content_type,
            size,
            checksum,
        })
    }

    async fn read_bounded_object(
        &self,
        bucket_name: &str,
        object_key: &str,
        options: GetObjectOptions,
    ) -> Result<(GetObjectOutput, Vec<u8>)> {
        info!("Getting object: s3://{}/{}", bucket_name, object_key);

        let max_size = options.max_content_size.unwrap_or(10 * 1024 * 1024);
        let mut response = self
            .send_get_object(bucket_name, object_key, options)
            .await?;
        let declared_size = response
            .content_length
            .and_then(|size| u64::try_from(size).ok());
        if declared_size.is_some_and(|size| size > max_size as u64) {
            anyhow::bail!("Object size exceeds maximum allowed size of {max_size} bytes");
        }

        // The default MCP read fits in one reservation. Larger or unknown
        // lengths grow as data arrives.
        let initial_capacity = declared_size.unwrap_or_default().min(1024 * 1024) as usize;
        let mut content = Vec::with_capacity(initial_capacity);
        while let Some(chunk) = response
            .body
            .try_next()
            .await
            .context("Failed to read object content")?
        {
            if chunk.len() > max_size - content.len() {
                anyhow::bail!("Object size exceeds maximum allowed size of {max_size} bytes");
            }
            content.extend_from_slice(&chunk);
        }

        debug!(
            "Object retrieved successfully: {} bytes from s3://{}/{}",
            content.len(),
            bucket_name,
            object_key
        );
        Ok((response, content))
    }

    /// Build the same validated GET for memory reads and file downloads.
    pub(super) async fn send_get_object(
        &self,
        bucket_name: &str,
        object_key: &str,
        options: GetObjectOptions,
    ) -> Result<GetObjectOutput> {
        use super::upload_options::parse_amz_date;

        let sse_key_md5 = super::validate_sse_customer_pair(
            options.sse_customer_algorithm.as_deref(),
            options.sse_customer_key.as_deref(),
            options.sse_customer_key_md5.as_deref(),
        )?;
        if sse_key_md5.is_some() {
            self.ensure_sse_c_transport()?;
        }
        if let Some(range) = &options.range {
            validate_range_header(range)?;
            // The backend answers a part read with a byte range with
            // `400 InvalidArgument` instead of applying the range inside
            // the part, so the combination is refused before anything is
            // sent: pick the part, or pick the byte range, not both.
            if options.part_number.is_some() {
                anyhow::bail!(
                    "range and part_number are mutually exclusive: a part read cannot also \
                     carry a byte range; send part_number to read one part, or range to read \
                     a byte range of the whole object"
                );
            }
        }
        if let Some(part_number) = options.part_number {
            // Anything outside the range is a typo the backend answers with
            // a bare `InvalidArgument`.
            super::ensure_part_number(part_number)?;
        }
        // The Object Lambda read travels beside the part read, not through
        // it: the server transforms the whole object (or the requested
        // range), never one stored part of a multipart object.
        if let Some(lambda_arn) = options.lambda_arn.as_deref() {
            validate_lambda_arn(lambda_arn)?;
            if options.part_number.is_some() {
                anyhow::bail!(
                    "lambda_arn and part_number are mutually exclusive: the Object Lambda \
                     read transforms the object server-side, not one stored part; send \
                     lambda_arn alone, or part_number for a plain part read"
                );
            }
            // RustFS admits an Object Lambda read only on a path-style
            // `/{bucket}/{object}` request target: a virtual-hosted target
            // falls through to the ordinary S3 read and answers the plain
            // object, which would look like a transform that never ran.
            anyhow::ensure!(
                self.path_style,
                "lambda_arn needs a path-style request target: configure --endpoint-url or \
                 force-path-style, or drop lambda_arn; the server answers a virtual-hosted \
                 Object Lambda read as a plain S3 read"
            );
        }
        let modified_since = options
            .if_modified_since
            .as_deref()
            .map(parse_amz_date)
            .transpose()
            .context("Failed to parse if_modified_since date")?;
        let unmodified_since = options
            .if_unmodified_since
            .as_deref()
            .map(parse_amz_date)
            .transpose()
            .context("Failed to parse if_unmodified_since date")?;
        let response_expires = options
            .response_expires
            .as_deref()
            .map(parse_amz_date)
            .transpose()
            .context("Failed to parse response_expires date")?;

        // The SDK does not model the Object Lambda `lambdaArn` member, so
        // the append below happens on the assembled request target; a
        // failure there is collected here to refuse the plain-object answer.
        let failed_append = Arc::new(Mutex::new(None::<String>));

        let response = self
            .client
            .get_object()
            .bucket(bucket_name)
            .key(object_key)
            .set_version_id(options.version_id)
            .set_part_number(options.part_number)
            .set_range(options.range)
            .set_if_match(options.if_match)
            .set_if_none_match(options.if_none_match)
            .set_if_modified_since(modified_since)
            .set_if_unmodified_since(unmodified_since)
            .set_response_content_type(options.response_content_type)
            .set_response_content_language(options.response_content_language)
            .set_response_expires(response_expires)
            .set_response_cache_control(options.response_cache_control)
            .set_response_content_disposition(options.response_content_disposition)
            .set_response_content_encoding(options.response_content_encoding)
            .set_checksum_mode(options.checksum_mode.then_some(ChecksumMode::Enabled))
            .set_sse_customer_algorithm(options.sse_customer_algorithm)
            .set_sse_customer_key(options.sse_customer_key)
            .set_sse_customer_key_md5(sse_key_md5)
            .customize()
            .mutate_request({
                // The SDK does not model the RustFS Object Lambda `lambdaArn`
                // query member, so it is appended to the request target
                // before it is signed, exactly like the torrent's
                // unmodeled `versionId`. A failed append is remembered: the
                // read that then goes out is the plain object, and the
                // caller must not see it as a transform.
                let lambda_arn = options
                    .lambda_arn
                    .as_deref()
                    .map(urlencoding::encode)
                    .map(|encoded| encoded.into_owned());
                let remember = Arc::clone(&failed_append);
                move |request| {
                    if let Some(encoded) = &lambda_arn {
                        let full = request.uri().to_string();
                        let target = match full.split_once('?') {
                            Some((prefix, query)) => {
                                format!("{prefix}?{query}&lambdaArn={encoded}")
                            }
                            None => format!("{full}?lambdaArn={encoded}"),
                        };
                        match target.parse::<http::Uri>() {
                            Ok(new_uri) => *request.uri_mut() = new_uri.into(),
                            Err(error) => {
                                *remember.lock().expect("the append lock is sound") =
                                    Some(error.to_string());
                            }
                        }
                    }
                }
            })
            .send()
            .await
            .map_err(|error| {
                let resource = format!("s3://{bucket_name}/{object_key}");
                super::conditional_read_failure(&error, &resource).unwrap_or_else(|| {
                    anyhow::Error::new(error)
                        .context(format!("Failed to get object from {resource}"))
                })
            })?;
        // The append runs before the request is signed; if it could not
        // produce a request target, the answer above is the plain object —
        // not the Object Lambda transform — so it is refused outright.
        if let Some(error) = failed_append
            .lock()
            .expect("the append lock is sound")
            .take()
        {
            anyhow::bail!(
                "Failed to append lambdaArn to the request target ({error}): the read would \
                 return the plain object instead of the Object Lambda transform, so its \
                 answer was discarded"
            );
        }
        Ok(response)
    }
}

/// Check the shape of the RustFS Object Lambda target ARN before a read:
/// `arn:<partition>:<service>:<region>:<account>:<target>`, exactly six
/// non-empty `:`-separated members, whose target names a webhook target
/// (`webhook` or `webhook-<name>`). The server refuses anything else;
/// refusing here keeps the answer precise about which member is wrong.
fn validate_lambda_arn(lambda_arn: &str) -> Result<()> {
    let invalid = |reason: &str| {
        anyhow::bail!(
            "Invalid lambda_arn '{lambda_arn}': {reason}. The Object Lambda target ARN is \
             arn:<partition>:<service>:<region>:<account>:<target>, and the target must \
             name a webhook target (`webhook` or `webhook-<name>`) the server has \
             configured and enabled"
        )
    };
    if lambda_arn.trim() != lambda_arn || lambda_arn.is_empty() {
        return invalid("it is empty or carries leading/trailing whitespace");
    }
    if !lambda_arn.starts_with("arn:") {
        return invalid("it does not start with 'arn:'");
    }
    let members: Vec<&str> = lambda_arn.split(':').collect();
    if members.len() != 6 {
        return invalid(&format!(
            "it has {} members where the shape takes 6",
            members.len()
        ));
    }
    let empty_members: Vec<usize> = members
        .iter()
        .enumerate()
        .filter_map(|(index, member)| member.is_empty().then_some(index))
        .collect();
    if !empty_members.is_empty() {
        let named = ["partition", "service", "region", "account", "target"];
        let rendered = empty_members
            .iter()
            .map(|index| named[*index - 1])
            .collect::<Vec<_>>()
            .join(", ");
        return invalid(&format!("its {rendered} member(s) are empty"));
    }
    let target = members[5];
    if target != "webhook" && !(target.starts_with("webhook-") && target.len() > "webhook-".len()) {
        return invalid(&format!(
            "its target '{target}' does not name a webhook target"
        ));
    }
    Ok(())
}

/// Check the spelling of the `Range` header of a read. S3 serves one byte
/// range per request — `bytes=<first>-<last>`, `bytes=<first>-`, or
/// `bytes=-<suffix>` — and answers anything else with an `InvalidRange`
/// that does not say why; the error here does.
fn validate_range_header(range: &str) -> Result<()> {
    let invalid = || {
        anyhow::anyhow!(
            "Invalid range '{range}': expected one byte range such as bytes=0-1023, \
             bytes=1024-, or bytes=-1024"
        )
    };
    // Digits only: a sign, a comma, or a space makes it no byte number.
    let bytes = |number: &str| {
        number
            .bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| number.parse::<u64>().ok())
            .flatten()
    };

    let Some(spec) = range.strip_prefix("bytes=") else {
        return Err(invalid());
    };
    let Some((first, last)) = spec.split_once('-') else {
        return Err(invalid());
    };
    match (first.is_empty(), last.is_empty()) {
        (false, false) => match (bytes(first), bytes(last)) {
            (Some(first), Some(last)) if first <= last => Ok(()),
            (Some(_), Some(last)) => Err(anyhow::anyhow!(
                "Invalid range '{range}': the last byte ({last}) comes before the first one"
            )),
            _ => Err(invalid()),
        },
        (false, true) => bytes(first).map(|_| ()).ok_or_else(invalid),
        (true, false) => bytes(last)
            .filter(|&length| length > 0)
            .map(|_| ())
            .ok_or_else(invalid),
        (true, true) => Err(invalid()),
    }
}

#[cfg(test)]
mod range_tests {
    use super::*;

    #[test]
    fn test_range_header_spelling() {
        for range in ["bytes=0-1023", "bytes=1024-", "bytes=-1024", "bytes=0-0"] {
            validate_range_header(range).unwrap_or_else(|error| panic!("{range}: {error}"));
        }

        // No unit, several ranges, reversed bounds, signs, and typos.
        for range in [
            "0-1023",
            "bytes=0-1,5-9",
            "bytes=5-3",
            "bytes=",
            "bytes=-",
            "bytes=-0",
            "bytes=+5-9",
            "bytes= 5-9",
            "bytes=a-b",
            "items=0-1",
        ] {
            assert!(validate_range_header(range).is_err(), "{range}");
        }

        let error = validate_range_header("bytes=5-3").unwrap_err().to_string();
        assert!(error.contains("comes before the first one"), "{error}");
    }
}

#[cfg(test)]
mod body_tests {
    use super::*;
    use crate::s3_client::fake_s3::{Answer, FakeS3};

    #[tokio::test]
    async fn test_read_limit_with_declared_and_chunked_lengths() {
        let endpoint = FakeS3::start(|request| {
            if request.key == "chunked" {
                Answer::chunked(200, "hello")
            } else {
                Answer::ok("hello")
            }
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        for key in ["declared", "chunked"] {
            let options = GetObjectOptions {
                max_content_size: Some(4),
                ..Default::default()
            };
            let error = client.get_object("bucket", key, options).await.unwrap_err();
            assert!(
                error
                    .to_string()
                    .contains("maximum allowed size of 4 bytes")
            );
        }

        let options = GetObjectOptions {
            max_content_size: Some(5),
            ..Default::default()
        };
        let public = client
            .get_object("bucket", "chunked", options.clone())
            .await
            .unwrap();
        assert_eq!(public.content.as_deref(), Some(b"hello".as_slice()));
        assert_eq!(public.text_content.as_deref(), Some("hello"));
        assert_eq!(public.content_length, 5);
        let mcp = client
            .read_inline_object("bucket", "chunked", options)
            .await
            .unwrap();
        assert_eq!(mcp.size, 5);
        assert!(matches!(mcp.content, InlineObjectContent::Text(text) if text == "hello"));
    }
}

/// A part read names the part on the wire in both modes; a part number
/// outside 1-10000 is refused before it reaches the backend.
#[cfg(test)]
mod part_number_tests {
    use super::*;
    use crate::s3_client::fake_s3::{Answer, FakeS3};

    #[tokio::test(flavor = "multi_thread")]
    async fn test_part_number_travels_on_the_wire_in_both_modes() {
        let endpoint = FakeS3::start(|_| Answer::ok("hello"));
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let options = GetObjectOptions {
            part_number: Some(7),
            ..GetObjectOptions::default()
        };
        let object = client
            .get_object("bucket", "big.bin", options.clone())
            .await
            .unwrap();
        assert_eq!(object.content.as_deref(), Some(b"hello".as_slice()));

        let tmp = std::env::temp_dir().join(format!(
            "rustfs-mcp-part-download-{}.txt",
            std::process::id()
        ));
        let (bytes, _) = client
            .download_object_to_file("bucket", "big.bin", &tmp.to_string_lossy(), options)
            .await
            .unwrap();
        let _ = std::fs::remove_file(&tmp);
        assert_eq!(bytes, 5);

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].query("partNumber"), Some("7"));
        assert_eq!(requests[1].query("partNumber"), Some("7"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_part_number_out_of_range_is_refused_before_sending() {
        let endpoint = FakeS3::start(|_| Answer::ok("hello"));
        let client = S3Client::for_endpoint(endpoint.endpoint());

        for part_number in [0, -1, 10001] {
            let error = client
                .get_object(
                    "bucket",
                    "big.bin",
                    GetObjectOptions {
                        part_number: Some(part_number),
                        ..GetObjectOptions::default()
                    },
                )
                .await
                .expect_err("only parts 1 to 10000 exist")
                .to_string();
            assert!(
                error.contains("part_number must be between 1 and 10000"),
                "{error}"
            );
        }
        assert!(
            endpoint.requests().is_empty(),
            "no request may leave for a bad part number"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_part_number_with_a_range_is_refused_in_both_modes() {
        let endpoint = FakeS3::start(|_| Answer::ok("hello"));
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let memory_error = client
            .get_object(
                "bucket",
                "big.bin",
                GetObjectOptions {
                    part_number: Some(2),
                    range: Some("bytes=0-1023".to_string()),
                    ..GetObjectOptions::default()
                },
            )
            .await
            .expect_err("a part read cannot also carry a byte range")
            .to_string();
        assert!(
            memory_error.contains("range and part_number are mutually exclusive"),
            "{memory_error}"
        );

        let download_error = client
            .download_object_to_file(
                "bucket",
                "big.bin",
                "/tmp/rustfs-mcp-part-range-refused.txt",
                GetObjectOptions {
                    part_number: Some(2),
                    range: Some("bytes=0-1023".to_string()),
                    ..GetObjectOptions::default()
                },
            )
            .await
            .expect_err("the download mode refuses the combination too")
            .to_string();
        assert!(
            download_error.contains("range and part_number are mutually exclusive"),
            "{download_error}"
        );

        assert!(
            endpoint.requests().is_empty(),
            "the refused combination must not reach the backend"
        );
    }
}

/// The response-header overrides and the checksum mode travel on the wire
/// the way S3 spells them.
#[cfg(test)]
mod override_tests {
    use super::*;
    use crate::s3_client::fake_s3::{Answer, FakeS3};

    #[tokio::test(flavor = "multi_thread")]
    async fn test_response_overrides_and_checksum_mode_travel_as_query_and_header() {
        let endpoint = FakeS3::start(|_| Answer::ok("hello"));
        let client = S3Client::for_endpoint(endpoint.endpoint());

        client
            .get_object(
                "bucket",
                "doc.txt",
                GetObjectOptions {
                    response_content_type: Some("application/x-probe".to_string()),
                    response_content_disposition: Some("attachment; filename=x".to_string()),
                    response_expires: Some("Sat, 05 Jan 2030 00:00:00 GMT".to_string()),
                    checksum_mode: true,
                    ..GetObjectOptions::default()
                },
            )
            .await
            .unwrap();

        let request = &endpoint.requests()[0];
        assert_eq!(
            request.query("response-content-type"),
            Some("application/x-probe")
        );
        assert_eq!(
            request.query("response-content-disposition"),
            Some("attachment; filename=x")
        );
        assert!(
            request.query("response-expires").is_some(),
            "the expires override reaches the query string"
        );
        assert_eq!(request.header("x-amz-checksum-mode"), Some("ENABLED"));
    }
}

/// The conditional dates take the HTTP date a listing reports as readily
/// as ISO 8601; a date or a range that does not parse never leaves.
#[cfg(test)]
mod date_tests {
    use super::*;
    use crate::s3_client::fake_s3::{Answer, FakeS3};

    #[tokio::test(flavor = "multi_thread")]
    async fn test_conditional_dates_accept_the_http_date_a_listing_reports() {
        let endpoint = FakeS3::start(|_| Answer::ok("hello"));
        let client = S3Client::for_endpoint(endpoint.endpoint());

        client
            .get_object(
                "bucket",
                "doc.txt",
                GetObjectOptions {
                    if_modified_since: Some("Sat, 05 Jan 2030 00:00:00 GMT".to_string()),
                    if_unmodified_since: Some("2030-01-01T08:00:00+08:00".to_string()),
                    range: Some("bytes=0-4".to_string()),
                    ..GetObjectOptions::default()
                },
            )
            .await
            .expect("the conditional read is sent");

        let request = &endpoint.requests()[0];
        assert_eq!(
            request.header("if-modified-since"),
            Some("Sat, 05 Jan 2030 00:00:00 GMT")
        );
        assert!(
            request.header("if-unmodified-since").is_some(),
            "an ISO 8601 date with its offset travels too"
        );
        assert_eq!(request.header("range"), Some("bytes=0-4"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_unparseable_dates_and_ranges_fail_before_sending() {
        let endpoint = FakeS3::start(|_| Answer::ok("hello"));
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let error = client
            .get_object(
                "bucket",
                "doc.txt",
                GetObjectOptions {
                    if_modified_since: Some("yesterday".to_string()),
                    ..GetObjectOptions::default()
                },
            )
            .await
            .expect_err("no date, no request")
            .to_string();
        assert!(
            error.contains("Failed to parse if_modified_since date"),
            "{error}"
        );

        let error = client
            .get_object(
                "bucket",
                "doc.txt",
                GetObjectOptions {
                    range: Some("bytes=5-3".to_string()),
                    ..GetObjectOptions::default()
                },
            )
            .await
            .expect_err("a reversed range, no request")
            .to_string();
        assert!(error.contains("Invalid range 'bytes=5-3'"), "{error}");

        assert!(endpoint.requests().is_empty(), "nothing was sent");
    }
}

/// SSE-C reads travel as the validated pair, or they do not travel at all.
#[cfg(test)]
mod sse_c_tests {
    use super::*;
    use crate::s3_client::fake_s3::{Answer, FakeS3};

    /// The base64-encoded 32-byte key `01234567890123456789012345678901`.
    const SSE_KEY: &str = "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MEA=";
    /// Its MD5, base64-encoded.
    const SSE_KEY_MD5: &str = "V3TvT/tj7W6+pjtmO2Hfkw==";

    #[tokio::test(flavor = "multi_thread")]
    async fn test_sse_c_pair_travels_as_headers_with_locally_computed_md5() {
        let endpoint = FakeS3::start(|_| Answer::ok("hello"));
        let client = S3Client::for_endpoint(endpoint.endpoint());

        client
            .get_object(
                "bucket",
                "doc.txt",
                GetObjectOptions {
                    sse_customer_algorithm: Some("AES256".to_string()),
                    sse_customer_key: Some(SSE_KEY.to_string()),
                    ..GetObjectOptions::default()
                },
            )
            .await
            .unwrap();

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
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_half_specified_and_misspelled_sse_c_reads_fail_before_sending() {
        let endpoint = FakeS3::start(|_| Answer::ok("hello"));
        let client = S3Client::for_endpoint(endpoint.endpoint());

        async fn refuse(
            label: &str,
            client: &S3Client,
            endpoint: &FakeS3,
            options: GetObjectOptions,
        ) -> String {
            let error = client
                .get_object("bucket", "doc.txt", options)
                .await
                .expect_err(label)
                .to_string();
            assert_eq!(
                endpoint.requests().len(),
                0,
                "{label}: nothing may reach the endpoint"
            );
            error
        }

        let error = refuse(
            "key without algorithm",
            &client,
            &endpoint,
            GetObjectOptions {
                sse_customer_key: Some(SSE_KEY.to_string()),
                ..GetObjectOptions::default()
            },
        )
        .await;
        assert!(error.contains("go together"), "{error}");

        let error = refuse(
            "algorithm without key",
            &client,
            &endpoint,
            GetObjectOptions {
                sse_customer_algorithm: Some("AES256".to_string()),
                ..GetObjectOptions::default()
            },
        )
        .await;
        assert!(error.contains("go together"), "{error}");

        let error = refuse(
            "non-AES256 algorithm",
            &client,
            &endpoint,
            GetObjectOptions {
                sse_customer_algorithm: Some("aws:kms".to_string()),
                sse_customer_key: Some(SSE_KEY.to_string()),
                ..GetObjectOptions::default()
            },
        )
        .await;
        assert!(error.contains("AES256"), "{error}");

        let error = refuse(
            "key that does not decode to 32 bytes",
            &client,
            &endpoint,
            GetObjectOptions {
                sse_customer_algorithm: Some("AES256".to_string()),
                sse_customer_key: Some("c2hvcnQ=".to_string()),
                ..GetObjectOptions::default()
            },
        )
        .await;
        assert!(error.contains("32 bytes"), "{error}");

        // A key MD5 without the key is no SSE-C read: the digest is
        // derived from the key, so it cannot stand in for one.
        let error = refuse(
            "key MD5 without the key",
            &client,
            &endpoint,
            GetObjectOptions {
                sse_customer_key_md5: Some(SSE_KEY_MD5.to_string()),
                ..GetObjectOptions::default()
            },
        )
        .await;
        assert!(
            error.contains("sse_customer_key_md5 is the MD5 of sse_customer_key"),
            "{error}"
        );
    }
}
