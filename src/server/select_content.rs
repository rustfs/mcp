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

//! Notes of the select tool.

use crate::s3_client::SelectContentResult;

/// What running the query meant, and what to do with a truncated answer.
pub(super) fn result_note(result: &SelectContentResult, cap: i64) -> String {
    let mut note = String::new();

    if result.truncated {
        note.push_str(&format!(
            "The records stopped at the {} byte cap of this tool, not at the end of the query: \
             narrow the expression (a WHERE clause, fewer columns), or run the query again with \
             a higher max_output_bytes (up to {}). A scan range (CSV objects only) keeps the \
             query off the parts of the object you do not need. ",
            result.records.len(),
            crate::s3_client::SELECT_MAX_OUTPUT_BYTES_LIMIT
        ));
    }

    if let Some(stats) = &result.stats {
        if let Some(returned) = stats.bytes_returned {
            note.push_str(&format!("The query returned {returned} bytes. "));
        }
        if let Some(scanned) = stats.bytes_scanned {
            note.push_str(&format!("{scanned} bytes were read from the object. "));
        }
    }

    if note.is_empty() {
        note.push_str(&format!(
            "The records are capped at {cap} bytes per query; run narrower expressions or set \
             max_output_bytes higher (up to {}) for more. ",
            crate::s3_client::SELECT_MAX_OUTPUT_BYTES_LIMIT
        ));
    }

    note.push_str(
        "S3 Select runs on the storage backend: RustFS answers it for CSV, JSON, and Parquet \
         objects, and compressed ones (gzip, bzip2). AWS S3 answers it but has deprecated the \
         service for new customers. MinIO does not implement it and answers NotImplemented.",
    );

    note
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::s3_client::SelectStats;

    fn result(
        truncated: bool,
        records_len: usize,
        stats: Option<SelectStats>,
    ) -> SelectContentResult {
        SelectContentResult {
            bucket: "data".to_string(),
            key: "log.csv".to_string(),
            expression: "SELECT * FROM S3Object".to_string(),
            records: "x".repeat(records_len),
            truncated,
            stats,
        }
    }

    #[test]
    fn test_result_note_tells_a_truncated_answer_what_to_do() {
        let truncated = result(true, 1000, None);
        let note = result_note(&truncated, 1024);
        assert!(note.contains("stopped at the 1000 byte cap"), "{note}");
        assert!(note.contains("narrow the expression"), "{note}");
        assert!(note.contains("5242880"), "{note}");
        assert!(note.contains("MinIO does not implement it"), "{note}");

        let complete = result(
            false,
            10,
            Some(SelectStats {
                bytes_scanned: Some(2048),
                bytes_processed: Some(2048),
                bytes_returned: Some(10),
            }),
        );
        let note = result_note(&complete, 1024);
        assert!(!note.contains("cap of this tool"), "{note}");
        assert!(note.contains("returned 10 bytes"), "{note}");
        assert!(note.contains("2048 bytes were read"), "{note}");
        assert!(
            note.contains("RustFS answers it for CSV, JSON, and Parquet"),
            "{note}"
        );

        let empty = result(false, 0, None);
        let note = result_note(&empty, 1024);
        assert!(note.contains("capped at 1024 bytes"), "{note}");
    }
}
