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

//! The `x-amz-copy-source` header, spelled the same by `CopyObject` and
//! `UploadPartCopy`.

/// Build the `x-amz-copy-source` header value for an object or, when a
/// version ID is given, for one specific version of it.
pub(super) fn copy_source_header(
    source_bucket: &str,
    source_key: &str,
    source_version_id: Option<&str>,
) -> String {
    let source = format!("{source_bucket}/{}", encode_copy_source_key(source_key));
    match source_version_id {
        // The `?` follows the encoded key, so a `?` or `#` inside the key
        // cannot be mistaken for the query. A version ID is an opaque token,
        // so its `/` is encoded like any other reserved character.
        Some(version_id) => format!(
            "{source}?versionId={}",
            encode_copy_source_version(version_id)
        ),
        None => source,
    }
}

/// Percent-encode an S3 object key for the `x-amz-copy-source` header,
/// preserving `/` path separators. Unreserved characters
/// (`A-Z a-z 0-9 - _ . ~`) are kept as-is; everything else becomes `%XX`.
pub(super) fn encode_copy_source_key(key: &str) -> String {
    percent_encode(key, true)
}

/// Percent-encode a version ID for the `versionId` part of the
/// `x-amz-copy-source` header. A version ID is an opaque token, so `/` is
/// encoded like any other reserved character.
pub(super) fn encode_copy_source_version(version_id: &str) -> String {
    percent_encode(version_id, false)
}

/// Percent-encode `value`, keeping unreserved characters
/// (`A-Z a-z 0-9 - _ . ~`) and, when `keep_slash` is set, `/`.
pub(super) fn percent_encode(value: &str, keep_slash: bool) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        let unreserved =
            matches!(byte, b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~');
        if unreserved || (keep_slash && byte == b'/') {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_copy_source_header() {
        assert_eq!(
            copy_source_header("src", "plain.txt", None),
            "src/plain.txt"
        );
        assert_eq!(
            copy_source_header("src", "with spaces/文件.txt", None),
            "src/with%20spaces/%E6%96%87%E4%BB%B6.txt"
        );

        // A version ID is opaque: `/` and other reserved characters are encoded.
        assert_eq!(
            copy_source_header(
                "src",
                "a.txt",
                Some("3sL4kqtJlcpXroDTDmJ+rmSpXd3dIbrHY+MTRCxf3vjVBH40Nr8X8gdRQBpUMLUo")
            ),
            "src/a.txt?versionId=3sL4kqtJlcpXroDTDmJ%2BrmSpXd3dIbrHY%2BMTRCxf3vjVBH40Nr8X8gdRQBpUMLUo"
        );
        assert_eq!(encode_copy_source_version("a/b=c"), "a%2Fb%3Dc");
    }

    #[test]
    fn test_encode_copy_source_key() {
        assert_eq!(encode_copy_source_key("plain-key.txt"), "plain-key.txt");
        assert_eq!(
            encode_copy_source_key("path/with spaces/file name.json"),
            "path/with%20spaces/file%20name.json"
        );
        assert_eq!(
            encode_copy_source_key("unicode/文件.txt"),
            "unicode/%E6%96%87%E4%BB%B6.txt"
        );
        assert_eq!(
            encode_copy_source_key("special~chars_-.,()"),
            "special~chars_-.%2C%28%29"
        );
    }

    /// A `?` or `#` in a key cannot be mistaken for the query that names the
    /// version: the two together still address one version of one key.
    #[test]
    fn test_copy_source_header_keeps_the_version_unambiguous() {
        assert_eq!(
            copy_source_header("src", "a?b#c.txt", Some("v/1")),
            "src/a%3Fb%23c.txt?versionId=v%2F1"
        );
        assert_eq!(copy_source_header("src", "a,b;c", None), "src/a%2Cb%3Bc");
    }
}
