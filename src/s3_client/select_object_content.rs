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
use aws_sdk_s3::types::{
    CompressionType, CsvInput, CsvOutput, FileHeaderInfo, InputSerialization, JsonInput,
    JsonOutput, JsonType, OutputSerialization, ParquetInput, ScanRange,
    SelectObjectContentEventStream,
};
use serde::{Deserialize, Serialize};
use tracing::{debug, info};

use super::{S3Client, validate_sse_pair};

/// The highest cap on the records a select keeps in its answer. A query on
/// a large object can return far more than a tool response should carry,
/// so the records stop being collected at the cap and the answer says so.
pub const SELECT_MAX_OUTPUT_BYTES_LIMIT: i64 = 5 * 1_048_576;
/// The lowest cap worth asking for.
pub const SELECT_MIN_OUTPUT_BYTES_LIMIT: i64 = 1_024;
/// The cap a caller that leaves it out gets.
pub const SELECT_DEFAULT_OUTPUT_BYTES: i64 = 1_048_576;

/// The format the object is stored in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub enum SelectInputFormat {
    /// Character-separated values.
    #[serde(rename = "csv")]
    Csv,
    /// A JSON document or one JSON value per line.
    #[serde(rename = "json")]
    Json,
    /// Parquet columns.
    #[serde(rename = "parquet")]
    Parquet,
}

impl SelectInputFormat {
    /// The name S3 uses for the format.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::Json => "json",
            Self::Parquet => "parquet",
        }
    }
}

/// The compression the object is stored with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub enum SelectCompression {
    #[serde(rename = "none")]
    None,
    #[serde(rename = "gzip")]
    Gzip,
    #[serde(rename = "bzip2")]
    Bzip2,
}

/// The format the query results are rendered in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub enum SelectOutputFormat {
    #[serde(rename = "csv")]
    Csv,
    #[serde(rename = "json")]
    Json,
}

impl SelectOutputFormat {
    /// The name S3 uses for the format.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::Json => "json",
        }
    }

    /// The format an omitting caller gets: what the object is stored in,
    /// or CSV for a Parquet object, which never reads back as Parquet.
    pub fn default_for(input_format: SelectInputFormat) -> Self {
        match input_format {
            SelectInputFormat::Csv | SelectInputFormat::Parquet => Self::Csv,
            SelectInputFormat::Json => Self::Json,
        }
    }
}

/// How the rows of a CSV object are laid out.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectCsvOptions {
    /// The character separating the fields of a row; `,` when left out.
    #[serde(default)]
    pub field_delimiter: Option<String>,
    /// Whether the first row names the columns (`use`, the default), the
    /// object has no header row (`none`), or the first row is data the
    /// query must skip (`ignore`).
    #[serde(default)]
    pub file_header_info: Option<String>,
}

/// How a JSON object is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub enum SelectJsonType {
    /// One JSON value per line.
    #[serde(rename = "lines")]
    Lines,
    /// The whole object is one JSON document.
    #[serde(rename = "document")]
    Document,
}

/// The per-record statistics the storage backend reports for a query.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectStats {
    pub bytes_scanned: Option<i64>,
    pub bytes_processed: Option<i64>,
    pub bytes_returned: Option<i64>,
}

/// Result payload for a select query.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelectContentResult {
    pub bucket: String,
    pub key: String,
    /// The SQL expression the storage backend ran.
    pub expression: String,
    /// The records the query returned, as text.
    pub records: String,
    /// Whether the records stopped arriving at the output cap rather than
    /// at the end of the query.
    pub truncated: bool,
    /// What the query touched, when the storage backend reports it.
    pub stats: Option<SelectStats>,
}

/// An event can split a UTF-8 character, so the cap applies to the joined bytes.
fn append_records(records: &mut Vec<u8>, event: &[u8], cap: usize) -> bool {
    let count = event.len().min(cap - records.len());
    records.extend_from_slice(&event[..count]);
    count < event.len()
}

fn decode_records(records: Vec<u8>, cap: usize, truncated: bool) -> (String, bool) {
    let invalid = match String::from_utf8(records) {
        Ok(text) => return (text, truncated),
        Err(invalid) => invalid,
    };
    let mut text = String::with_capacity(invalid.as_bytes().len());
    let mut chunks = invalid.as_bytes().utf8_chunks().peekable();
    while let Some(chunk) = chunks.next() {
        let valid = chunk.valid();
        let end = valid.floor_char_boundary(cap - text.len());
        text.push_str(&valid[..end]);
        if end < valid.len() {
            return (text, true);
        }
        if chunk.invalid().is_empty() {
            continue;
        }
        if truncated
            && chunks.peek().is_none()
            && str::from_utf8(chunk.invalid()).is_err_and(|error| error.error_len().is_none())
        {
            break;
        }
        if cap - text.len() < '�'.len_utf8() {
            return (text, true);
        }
        text.push('�');
    }
    (text, truncated)
}

/// The input serialization of a select request. The CSV header setting is
/// validated here: an unknown spelling fails before anything is sent.
fn input_serialization(
    input_format: SelectInputFormat,
    compression: SelectCompression,
    csv_options: Option<&SelectCsvOptions>,
    json_type: Option<SelectJsonType>,
) -> Result<InputSerialization> {
    let compression = match compression {
        SelectCompression::None => CompressionType::None,
        SelectCompression::Gzip => CompressionType::Gzip,
        SelectCompression::Bzip2 => CompressionType::Bzip2,
    };

    match input_format {
        SelectInputFormat::Csv => {
            let csv_options = csv_options.cloned().unwrap_or_default();
            let mut csv = CsvInput::builder()
                .allow_quoted_record_delimiter(true)
                .field_delimiter(
                    csv_options
                        .field_delimiter
                        .unwrap_or_else(|| ",".to_string()),
                );
            if let Some(header_info) = &csv_options.file_header_info {
                csv = csv.file_header_info(match header_info.to_ascii_lowercase().as_str() {
                    "use" => FileHeaderInfo::Use,
                    "none" => FileHeaderInfo::None,
                    "ignore" => FileHeaderInfo::Ignore,
                    _ => {
                        return Err(anyhow::anyhow!(
                            "Invalid file_header_info '{header_info}': the first row is named by \
                             \"use\", absent with \"none\", or skipped with \"ignore\""
                        ));
                    }
                });
            } else {
                // The documented default: the first row names the columns, so
                // queries can use them without passing the option. The
                // backends' own default is "none", so the setting is always
                // sent for CSV.
                csv = csv.file_header_info(FileHeaderInfo::Use);
            }
            Ok(InputSerialization::builder()
                .csv(csv.build())
                .compression_type(compression)
                .build())
        }
        SelectInputFormat::Json => {
            let json_type = match json_type.unwrap_or(SelectJsonType::Lines) {
                SelectJsonType::Lines => JsonType::Lines,
                SelectJsonType::Document => JsonType::Document,
            };
            Ok(InputSerialization::builder()
                .json(JsonInput::builder().r#type(json_type).build())
                .compression_type(compression)
                .build())
        }
        SelectInputFormat::Parquet => Ok(InputSerialization::builder()
            .parquet(ParquetInput::builder().build())
            .compression_type(compression)
            .build()),
    }
}

/// The output serialization of a select request.
fn output_serialization(output_format: SelectOutputFormat) -> OutputSerialization {
    match output_format {
        SelectOutputFormat::Csv => OutputSerialization::builder()
            .csv(
                CsvOutput::builder()
                    .quote_fields(aws_sdk_s3::types::QuoteFields::Asneeded)
                    .build(),
            )
            .build(),
        SelectOutputFormat::Json => OutputSerialization::builder()
            .json(JsonOutput::builder().build())
            .build(),
    }
}

impl S3Client {
    /// Run a SQL query against an object on the storage backend, keeping
    /// the records the query returns up to a cap of bytes.
    ///
    /// The parameters are validated locally first — a non-empty SQL
    /// expression, the formats, a scan range that makes sense, options that
    /// belong to the object's format — so a mistake fails before any
    /// request is sent. The scan range works on CSV objects only, the way
    /// S3 defines it. An answer that ends without its End event is an
    /// error, not a query that returned what it sent.
    #[allow(clippy::too_many_arguments)]
    pub async fn select_object_content(
        &self,
        bucket_name: &str,
        object_key: &str,
        expression: &str,
        input_format: SelectInputFormat,
        compression: SelectCompression,
        csv_options: &Option<SelectCsvOptions>,
        json_type: Option<SelectJsonType>,
        output_format: Option<SelectOutputFormat>,
        scan_range: Option<(i64, i64)>,
        max_output_bytes: Option<i64>,
    ) -> Result<SelectContentResult> {
        self.select_object_content_with_sse_customer_key(
            bucket_name,
            object_key,
            expression,
            input_format,
            compression,
            csv_options,
            json_type,
            output_format,
            scan_range,
            max_output_bytes,
            None,
            None,
        )
        .await
    }

    /// Run an S3 Select query with an optional SSE-C algorithm and customer key.
    /// Both arguments are required for an SSE-C object; the key MD5 is computed locally.
    #[allow(clippy::too_many_arguments)]
    pub async fn select_object_content_with_sse_customer_key(
        &self,
        bucket_name: &str,
        object_key: &str,
        expression: &str,
        input_format: SelectInputFormat,
        compression: SelectCompression,
        csv_options: &Option<SelectCsvOptions>,
        json_type: Option<SelectJsonType>,
        output_format: Option<SelectOutputFormat>,
        scan_range: Option<(i64, i64)>,
        max_output_bytes: Option<i64>,
        sse_customer_algorithm: Option<&str>,
        sse_customer_key: Option<&str>,
    ) -> Result<SelectContentResult> {
        let sse = validate_sse_pair("sse_customer", sse_customer_algorithm, sse_customer_key)?;
        if sse.is_some() {
            self.ensure_sse_c_transport()?;
        }
        info!(
            "Running a select query on s3://{}/{} ({:?} input)",
            bucket_name, object_key, input_format
        );

        if expression.trim().is_empty() {
            return Err(anyhow::anyhow!(
                "Invalid select expression: the SQL expression must not be empty"
            ));
        }

        let max_output_bytes = max_output_bytes.unwrap_or(SELECT_DEFAULT_OUTPUT_BYTES);
        if !(SELECT_MIN_OUTPUT_BYTES_LIMIT..=SELECT_MAX_OUTPUT_BYTES_LIMIT)
            .contains(&max_output_bytes)
        {
            return Err(anyhow::anyhow!(
                "Invalid max_output_bytes {max_output_bytes}: the cap stays between \
                 {SELECT_MIN_OUTPUT_BYTES_LIMIT} and {SELECT_MAX_OUTPUT_BYTES_LIMIT} bytes"
            ));
        }

        if let Some((start, end)) = scan_range {
            if start < 0 || end <= start {
                return Err(anyhow::anyhow!(
                    "Invalid scan range ({start}, {end}): the end must come after the start, \
                     and neither may be negative"
                ));
            }
            if input_format != SelectInputFormat::Csv {
                return Err(anyhow::anyhow!(
                    "A scan range works on CSV objects only, and this object is read as {}",
                    input_format.as_str()
                ));
            }
            if compression != SelectCompression::None {
                return Err(anyhow::anyhow!(
                    "A scan range works on uncompressed objects only, and this object is read as \
                     compressed"
                ));
            }
        }

        // The per-format options have to match the object: RustFS answers
        // a Parquet object named as compressed with InvalidRequestParameter,
        // and silently ignores an option of another format, which would run
        // the query against a layout the object does not have.
        if input_format == SelectInputFormat::Parquet && compression != SelectCompression::None {
            return Err(anyhow::anyhow!(
                "A Parquet object is not read as compressed: leave input_compression at \"none\" \
                 for input_format \"parquet\""
            ));
        }
        if csv_options.is_some() && input_format != SelectInputFormat::Csv {
            return Err(anyhow::anyhow!(
                "csv_field_delimiter and csv_file_header_info apply to CSV objects only, and this \
                 object is read as {}",
                input_format.as_str()
            ));
        }
        if json_type.is_some() && input_format != SelectInputFormat::Json {
            return Err(anyhow::anyhow!(
                "json_type applies to JSON objects only, and this object is read as {}",
                input_format.as_str()
            ));
        }

        let output_format =
            output_format.unwrap_or_else(|| SelectOutputFormat::default_for(input_format));
        let input_serialization =
            input_serialization(input_format, compression, csv_options.as_ref(), json_type)?;

        let mut request = self
            .client
            .select_object_content()
            .bucket(bucket_name)
            .key(object_key)
            .expression(expression)
            .expression_type(aws_sdk_s3::types::ExpressionType::Sql)
            .input_serialization(input_serialization)
            .output_serialization(output_serialization(output_format));

        if let Some((start, end)) = scan_range {
            request = request.scan_range(ScanRange::builder().start(start).end(end).build());
        }

        if let Some(sse) = sse {
            request = request
                .sse_customer_algorithm(sse.algorithm)
                .sse_customer_key(sse.key)
                .sse_customer_key_md5(sse.key_md5.as_str());
        }

        let response = request.send().await.context(format!(
            "Failed to run the select query on s3://{bucket_name}/{object_key}"
        ))?;

        // The records arrive as an event stream; collect them until the
        // query ends or the cap cuts the collection short.
        let mut payload = response.payload;
        let cap = max_output_bytes as usize;
        let mut records = Vec::new();
        let mut stats = None;
        let mut truncated = false;
        let mut reached_end = false;

        loop {
            let Some(event) = payload.recv().await.map_err(|err| {
                anyhow::Error::new(err).context(format!(
                    "Failed to read the select answer of s3://{bucket_name}/{object_key}"
                ))
            })?
            else {
                break;
            };

            match event {
                SelectObjectContentEventStream::Stats(event) => {
                    if let Some(details) = event.details() {
                        stats = Some(SelectStats {
                            bytes_scanned: details.bytes_scanned(),
                            bytes_processed: details.bytes_processed(),
                            bytes_returned: details.bytes_returned(),
                        });
                    }
                }
                SelectObjectContentEventStream::End(_) => {
                    reached_end = true;
                    break;
                }
                SelectObjectContentEventStream::Records(event) => {
                    if let Some(bytes) = event.payload()
                        && append_records(&mut records, bytes.as_ref(), cap)
                    {
                        truncated = true;
                        // The answer is of no further use to a truncated
                        // reader; dropping the receiver closes the stream.
                        break;
                    }
                }
                _ => {}
            }
        }

        // The cap ends the collection on purpose. Anything else that stops
        // the answer before its End event is the backend cutting it short:
        // backends send the event after the last record (RustFS too, with or
        // without rows), so its absence means the answer is not the query's.
        if !reached_end && !truncated {
            anyhow::bail!(
                "Failed to read the select answer of s3://{bucket_name}/{object_key}: the storage \
                 backend ended it without an End event{}",
                if records.is_empty() {
                    " and without returning any record"
                } else {
                    "; the records it returned are incomplete"
                }
            );
        }
        drop(payload);
        let (records, truncated) = decode_records(records, cap, truncated);
        let result = SelectContentResult {
            bucket: bucket_name.to_string(),
            key: object_key.to_string(),
            expression: expression.to_string(),
            records,
            truncated,
            stats,
        };
        debug!(
            "Select returned {} bytes (truncated: {})",
            result.records.len(),
            result.truncated
        );

        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(flavor = "multi_thread")]
    async fn test_select_validates_and_sends_sse_customer_key() {
        use crate::s3_client::fake_s3::{Answer, FakeS3};

        const KEY: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
        const MD5: &str = "cLyPS3KoaSFGi/joRB3OUQ==";
        let endpoint = FakeS3::start(|_| Answer::error(403, "AccessDenied", "Denied by test"));
        let client = S3Client::for_endpoint(endpoint.endpoint());
        let call = |algorithm, key| {
            client.select_object_content_with_sse_customer_key(
                "data",
                "log.csv",
                "SELECT * FROM S3Object",
                SelectInputFormat::Csv,
                SelectCompression::None,
                &None,
                None,
                None,
                None,
                None,
                algorithm,
                key,
            )
        };
        let invalid = call(Some("AES256"), Some("not-base64")).await.unwrap_err();
        assert!(invalid.to_string().contains("sse_customer_key"));
        assert!(!invalid.to_string().contains("not-base64"));
        let missing = call(None, Some(KEY)).await.unwrap_err();
        assert!(missing.to_string().contains("go together"));
        assert!(endpoint.requests().is_empty());

        let response = call(Some("AES256"), Some(KEY)).await.unwrap_err();
        assert!(format!("{response:#}").contains("AccessDenied"));
        let requests = endpoint.requests();
        assert_eq!(requests.len(), 1);
        let request = &requests[0];
        assert!(request.has("select"));
        assert_eq!(
            request.header("x-amz-server-side-encryption-customer-algorithm"),
            Some("AES256")
        );
        assert_eq!(
            request.header("x-amz-server-side-encryption-customer-key"),
            Some(KEY)
        );
        assert_eq!(
            request.header("x-amz-server-side-encryption-customer-key-md5"),
            Some(MD5)
        );
        assert!(!request.body_text().contains(KEY));
    }

    /// The error and everything behind it, the way a tool response shows it.
    fn shown(error: anyhow::Error) -> String {
        format!("{error:#}")
    }

    #[test]
    fn test_output_format_defaults_to_what_the_object_stored() {
        assert_eq!(
            SelectOutputFormat::default_for(SelectInputFormat::Csv),
            SelectOutputFormat::Csv
        );
        assert_eq!(
            SelectOutputFormat::default_for(SelectInputFormat::Json),
            SelectOutputFormat::Json
        );
        // A Parquet object never reads back as Parquet.
        assert_eq!(
            SelectOutputFormat::default_for(SelectInputFormat::Parquet),
            SelectOutputFormat::Csv
        );
        assert_eq!(SelectOutputFormat::Json.as_str(), "json");
        assert_eq!(SelectInputFormat::Parquet.as_str(), "parquet");
    }

    #[test]
    fn test_records_at_the_exact_cap_and_past_it() {
        let mut records = Vec::new();
        assert!(!append_records(&mut records, b"a,b\n", 8));
        assert!(!append_records(&mut records, b"c,d\n", 8));
        assert_eq!(records, b"a,b\nc,d\n");
        assert!(append_records(&mut records, b"extra", 8));
        assert_eq!(
            decode_records(records, 8, true),
            ("a,b\nc,d\n".into(), true)
        );
    }

    #[test]
    fn test_record_cap_preserves_utf8_split_across_events() {
        let bytes = "a中文".as_bytes();
        let mut records = Vec::new();
        assert!(!append_records(&mut records, &bytes[..2], 5));
        assert!(append_records(&mut records, &bytes[2..], 5));
        assert_eq!(decode_records(records, 5, true), ("a中".into(), true));

        let mut records = Vec::new();
        assert!(!append_records(&mut records, &bytes[..2], bytes.len()));
        assert!(!append_records(&mut records, &bytes[2..], bytes.len()));
        assert_eq!(
            decode_records(records, bytes.len(), false),
            ("a中文".into(), false)
        );
    }

    #[test]
    fn test_lossy_text_is_bounded_after_replacement() {
        assert_eq!(
            decode_records(b"a\xffb".to_vec(), 3, false),
            ("a".into(), true)
        );
        assert_eq!(
            decode_records(b"a\xffb".to_vec(), 5, false),
            ("a�b".into(), false)
        );
    }

    #[test]
    fn test_accepts_case_insensitive_csv_header_setting() {
        let options = SelectCsvOptions {
            field_delimiter: None,
            file_header_info: Some("USE".into()),
        };
        assert!(
            input_serialization(
                SelectInputFormat::Csv,
                SelectCompression::None,
                Some(&options),
                None
            )
            .is_ok()
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_validation_refuses_bad_parameters_before_sending() {
        let endpoint = crate::s3_client::fake_s3::FakeS3::start(|_| crate::s3_client::fake_s3::OK);
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let csv_options = Some(SelectCsvOptions {
            field_delimiter: None,
            file_header_info: None,
        });

        // An empty expression is refused without a request.
        let error = shown(
            client
                .select_object_content(
                    "data",
                    "log.csv",
                    "  ",
                    SelectInputFormat::Csv,
                    SelectCompression::None,
                    &csv_options,
                    None,
                    None,
                    None,
                    None,
                )
                .await
                .unwrap_err(),
        );
        assert!(error.starts_with("Invalid select expression:"), "{error}");

        // The output cap keeps its bounds.
        let error = shown(
            client
                .select_object_content(
                    "data",
                    "log.csv",
                    "SELECT * FROM S3Object",
                    SelectInputFormat::Csv,
                    SelectCompression::None,
                    &csv_options,
                    None,
                    None,
                    None,
                    Some(1),
                )
                .await
                .unwrap_err(),
        );
        assert!(error.starts_with("Invalid max_output_bytes 1:"), "{error}");
        let error = shown(
            client
                .select_object_content(
                    "data",
                    "log.csv",
                    "SELECT * FROM S3Object",
                    SelectInputFormat::Csv,
                    SelectCompression::None,
                    &csv_options,
                    None,
                    None,
                    None,
                    Some(SELECT_MAX_OUTPUT_BYTES_LIMIT + 1),
                )
                .await
                .unwrap_err(),
        );
        assert!(error.contains("the cap stays between"), "{error}");

        // A scan range is for uncompressed CSV only.
        let error = shown(
            client
                .select_object_content(
                    "data",
                    "log.json",
                    "SELECT * FROM S3Object",
                    SelectInputFormat::Json,
                    SelectCompression::None,
                    &None,
                    None,
                    None,
                    Some((0, 100)),
                    None,
                )
                .await
                .unwrap_err(),
        );
        assert!(
            error.contains("A scan range works on CSV objects only"),
            "{error}"
        );
        let error = shown(
            client
                .select_object_content(
                    "data",
                    "log.csv.gz",
                    "SELECT * FROM S3Object",
                    SelectInputFormat::Csv,
                    SelectCompression::Gzip,
                    &csv_options,
                    None,
                    None,
                    Some((0, 100)),
                    None,
                )
                .await
                .unwrap_err(),
        );
        assert!(error.contains("uncompressed objects only"), "{error}");
        let error = shown(
            client
                .select_object_content(
                    "data",
                    "log.csv",
                    "SELECT * FROM S3Object",
                    SelectInputFormat::Csv,
                    SelectCompression::None,
                    &csv_options,
                    None,
                    None,
                    Some((100, 50)),
                    None,
                )
                .await
                .unwrap_err(),
        );
        assert!(
            error.starts_with("Invalid scan range (100, 50):"),
            "{error}"
        );

        // An unknown CSV header spelling is refused before anything is sent.
        let bad_csv = Some(SelectCsvOptions {
            field_delimiter: None,
            file_header_info: Some("guess".to_string()),
        });
        let error = shown(
            client
                .select_object_content(
                    "data",
                    "log.csv",
                    "SELECT * FROM S3Object",
                    SelectInputFormat::Csv,
                    SelectCompression::None,
                    &bad_csv,
                    None,
                    None,
                    None,
                    None,
                )
                .await
                .unwrap_err(),
        );
        assert!(
            error.starts_with("Invalid file_header_info 'guess':"),
            "{error}"
        );

        // A Parquet object is never compressed, and an option of another
        // format has nothing to do in the request.
        let error = shown(
            client
                .select_object_content(
                    "data",
                    "log.parquet",
                    "SELECT * FROM S3Object",
                    SelectInputFormat::Parquet,
                    SelectCompression::Gzip,
                    &None,
                    None,
                    None,
                    None,
                    None,
                )
                .await
                .unwrap_err(),
        );
        assert!(
            error.starts_with("A Parquet object is not read as compressed:"),
            "{error}"
        );

        let semicolon = Some(SelectCsvOptions {
            field_delimiter: Some(";".to_string()),
            file_header_info: None,
        });
        for (input_format, csv_options, json_type, expected) in [
            (
                SelectInputFormat::Json,
                &semicolon,
                None,
                "csv_field_delimiter and csv_file_header_info apply to CSV objects only, and \
                 this object is read as json",
            ),
            (
                SelectInputFormat::Parquet,
                &None,
                Some(SelectJsonType::Document),
                "json_type applies to JSON objects only, and this object is read as parquet",
            ),
        ] {
            let error = shown(
                client
                    .select_object_content(
                        "data",
                        "log",
                        "SELECT * FROM S3Object",
                        input_format,
                        SelectCompression::None,
                        csv_options,
                        json_type,
                        None,
                        None,
                        None,
                    )
                    .await
                    .unwrap_err(),
            );
            assert!(error.starts_with(expected), "{error}");
        }

        // Not one request went out for any of it.
        assert!(endpoint.requests().is_empty());
    }

    /// The events of a select answer, framed the way the wire carries them:
    /// the lengths, their CRC, the headers, the payload, the message CRC.
    mod framed {
        /// The CRC32 of the event stream framing, as ZIP files compute it.
        fn crc32(bytes: &[u8]) -> [u8; 4] {
            let mut crc = u32::MAX;
            for byte in bytes {
                crc ^= u32::from(*byte);
                for _ in 0..8 {
                    crc = (crc >> 1) ^ (0xEDB8_8320 & 0u32.wrapping_sub(crc & 1));
                }
            }
            (!crc).to_be_bytes()
        }

        fn event(event_type: &str, content_type: Option<&str>, payload: &[u8]) -> Vec<u8> {
            fn header(name: &str, value: &str) -> Vec<u8> {
                let mut header = vec![name.len() as u8];
                header.extend_from_slice(name.as_bytes());
                header.push(7); // a string value
                header.extend_from_slice(&(value.len() as u16).to_be_bytes());
                header.extend_from_slice(value.as_bytes());
                header
            }

            let mut headers = [
                header(":message-type", "event"),
                header(":event-type", event_type),
            ]
            .concat();
            if let Some(content_type) = content_type {
                headers.extend(header(":content-type", content_type));
            }

            let mut frame = Vec::new();
            frame.extend_from_slice(&((16 + headers.len() + payload.len()) as u32).to_be_bytes());
            frame.extend_from_slice(&(headers.len() as u32).to_be_bytes());
            frame.extend_from_slice(&crc32(&frame));
            frame.extend_from_slice(&headers);
            frame.extend_from_slice(payload);
            frame.extend_from_slice(&crc32(&frame));
            frame
        }

        pub(super) fn records(payload: &[u8]) -> Vec<u8> {
            event("Records", Some("application/octet-stream"), payload)
        }

        /// The statistics event, the way RustFS sends it.
        pub(super) fn stats() -> Vec<u8> {
            event(
                "Stats",
                Some("text/xml"),
                br#"<?xml version="1.0" encoding="UTF-8"?><Stats><BytesProcessed>29</BytesProcessed><BytesReturned>12</BytesReturned><BytesScanned>29</BytesScanned></Stats>"#,
            )
        }

        pub(super) fn cont() -> Vec<u8> {
            event("Cont", None, b"")
        }

        pub(super) fn end() -> Vec<u8> {
            event("End", None, b"")
        }

        #[test]
        fn test_event_matches_the_wire_layout() {
            // total = 16 + headers + payload; both CRCs are verified by the
            // SDK's decoder in the tests that use these frames.
            let frame = end();
            assert_eq!(
                u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize,
                frame.len()
            );
            let stats = stats();
            assert_eq!(
                u32::from_be_bytes(stats[..4].try_into().unwrap()) as usize,
                stats.len()
            );
        }
    }

    /// The query of the tests below, against an endpoint that answers with
    /// the given event stream.
    async fn select(body: Vec<u8>, max_output_bytes: Option<i64>) -> Result<SelectContentResult> {
        let endpoint = crate::s3_client::fake_s3::FakeS3::start(move |_| {
            crate::s3_client::fake_s3::Answer::binary(body.clone())
        });
        S3Client::for_endpoint(endpoint.endpoint())
            .select_object_content(
                "data",
                "t.csv",
                "SELECT * FROM S3Object",
                SelectInputFormat::Csv,
                SelectCompression::None,
                &None,
                None,
                None,
                None,
                max_output_bytes,
            )
            .await
    }

    /// A complete answer: the records of every event, the statistics, and
    /// nothing from the events in between.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_answer_is_collected_until_its_end_event() {
        let result = select(
            [
                framed::records(b"ada,3\n"),
                framed::cont(),
                framed::records(b"lin,5\n"),
                framed::stats(),
                framed::end(),
            ]
            .concat(),
            None,
        )
        .await
        .unwrap();
        assert_eq!(result.records, "ada,3\nlin,5\n");
        assert!(!result.truncated);
        assert_eq!(
            result.stats,
            Some(SelectStats {
                bytes_scanned: Some(29),
                bytes_processed: Some(29),
                bytes_returned: Some(12),
            })
        );

        // A query without a row answers with the statistics and the end
        // alone, the way RustFS does: that is a complete, empty answer.
        let result = select([framed::stats(), framed::end()].concat(), None)
            .await
            .unwrap();
        assert_eq!(result.records, "");
        assert!(!result.truncated);
        assert!(result.stats.is_some());
    }

    /// The records stop at the cap, and the answer says so.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_answer_stops_at_the_cap() {
        let result = select(
            [
                framed::records(&vec![b'x'; 2_000]),
                framed::records(b"tail\n"),
                framed::end(),
            ]
            .concat(),
            Some(SELECT_MIN_OUTPUT_BYTES_LIMIT),
        )
        .await
        .unwrap();
        assert!(result.truncated);
        assert_eq!(result.records.len(), SELECT_MIN_OUTPUT_BYTES_LIMIT as usize);
    }

    /// An answer that ends without its End event is not the query's answer,
    /// with or without records: it used to be reported as a query that
    /// returned nothing, or as one cut off at the cap.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_answer_cut_short_is_an_error() {
        for body in [Vec::new(), framed::stats()] {
            let error = shown(select(body.clone(), None).await.unwrap_err());
            assert!(
                error.starts_with(
                    "Failed to read the select answer of s3://data/t.csv: the storage backend \
                     ended it without an End event and without returning any record"
                ),
                "{body:?}: {error}"
            );
        }

        let error = shown(select(framed::records(b"ada,3\n"), None).await.unwrap_err());
        assert!(
            error.starts_with(
                "Failed to read the select answer of s3://data/t.csv: the storage backend \
                 ended it without an End event; the records it returned are incomplete"
            ),
            "{error}"
        );
    }

    /// The select request against an endpoint that answers with a complete
    /// event stream, so the wire shape is checked together with the answer.
    #[tokio::test(flavor = "multi_thread")]
    async fn test_select_addresses_the_object_with_the_query_document() {
        let endpoint = crate::s3_client::fake_s3::FakeS3::start(|_| {
            crate::s3_client::fake_s3::Answer::binary(
                [framed::records(b"ada,3\n"), framed::end()].concat(),
            )
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let csv_options = Some(SelectCsvOptions {
            field_delimiter: Some(";".to_string()),
            file_header_info: Some("none".to_string()),
        });
        let result = client
            .select_object_content(
                "data",
                "log.csv",
                "SELECT s._2 FROM S3Object s",
                SelectInputFormat::Csv,
                SelectCompression::Gzip,
                &csv_options,
                None,
                Some(SelectOutputFormat::Json),
                None,
                None,
            )
            .await
            .unwrap();
        assert_eq!(result.records, "ada,3\n");
        assert!(!result.truncated);
        assert_eq!(result.expression, "SELECT s._2 FROM S3Object s");

        let requests = endpoint.requests();
        assert_eq!(requests.len(), 1);
        let request = &requests[0];
        assert_eq!(request.method, "POST");
        assert_eq!(request.bucket, "data");
        assert_eq!(request.key, "log.csv");
        assert!(request.has("select"));
        let body = request.body_text();
        assert!(
            body.contains("<Expression>SELECT s._2 FROM S3Object s</Expression>"),
            "{body}"
        );
        assert!(
            body.contains("<ExpressionType>SQL</ExpressionType>"),
            "{body}"
        );
        assert!(body.contains("<CSV><FileHeaderInfo>NONE</FileHeaderInfo><FieldDelimiter>;</FieldDelimiter><AllowQuotedRecordDelimiter>true</AllowQuotedRecordDelimiter></CSV>"), "{body}");
        assert!(
            body.contains("<CompressionType>GZIP</CompressionType>"),
            "{body}"
        );
        assert!(body.contains("<JSON>"), "{body}");
    }

    /// Without the option the first row names the columns: the documented
    /// default is sent explicitly, because the backends' own default is
    /// "none" and queries by column name would fail on them (RustFS answers
    /// a named column with `EvaluatorBindingDoesNotExist`).
    #[tokio::test(flavor = "multi_thread")]
    async fn test_csv_defaults_to_a_named_first_row() {
        let endpoint = crate::s3_client::fake_s3::FakeS3::start(|_| {
            crate::s3_client::fake_s3::Answer::binary(framed::end())
        });
        let client = S3Client::for_endpoint(endpoint.endpoint());

        let csv_options = Some(SelectCsvOptions {
            field_delimiter: None,
            file_header_info: None,
        });
        client
            .select_object_content(
                "data",
                "log.csv",
                "SELECT * FROM S3Object",
                SelectInputFormat::Csv,
                SelectCompression::None,
                &csv_options,
                None,
                None,
                None,
                None,
            )
            .await
            .unwrap();

        let body = endpoint.requests()[0].body_text();
        assert!(
            body.contains("<FileHeaderInfo>USE</FileHeaderInfo>"),
            "{body}"
        );
    }
}
