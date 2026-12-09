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
    const VERSION_QUERY: &str = "?versionId=";
    let version_len = source_version_id.map_or(0, |version| VERSION_QUERY.len() + version.len());
    let mut source =
        String::with_capacity(source_bucket.len() + 1 + source_key.len() + version_len);
    if source_bucket.starts_with("arn:") {
        // S3 Access Point ARNs contain `:` and `/` delimiters; still escape
        // `?`, `#`, whitespace, and other reserved characters.
        append_encoded(&mut source, source_bucket, b":/");
    } else {
        append_encoded(&mut source, source_bucket, b"");
    }
    source.push('/');
    append_encoded(&mut source, source_key, b"/");
    if let Some(version_id) = source_version_id {
        source.push_str(VERSION_QUERY);
        append_encoded(&mut source, version_id, b"");
    }
    source
}

/// Encode the UTF-8 bytes directly into the final header. A slash can
/// delimit the key path and is escaped inside the opaque version ID.
fn append_encoded(encoded: &mut String, value: &str, delimiters: &[u8]) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for byte in value.bytes() {
        let unreserved =
            matches!(byte, b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~');
        if unreserved || delimiters.contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push('%');
            encoded.push(char::from(HEX[usize::from(byte >> 4)]));
            encoded.push(char::from(HEX[usize::from(byte & 0x0f)]));
        }
    }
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
        assert_eq!(
            copy_source_header("src", "key", Some("a/b=c")),
            "src/key?versionId=a%2Fb%3Dc"
        );
    }

    #[test]
    fn test_encode_copy_source_key() {
        assert_eq!(
            copy_source_header("src", "plain-key.txt", None),
            "src/plain-key.txt"
        );
        assert_eq!(
            copy_source_header("src", "path/with spaces/file name.json", None),
            "src/path/with%20spaces/file%20name.json"
        );
        assert_eq!(
            copy_source_header("src", "unicode/文件.txt", None),
            "src/unicode/%E6%96%87%E4%BB%B6.txt"
        );
        assert_eq!(
            copy_source_header("src", "special~chars_-.,()", None),
            "src/special~chars_-.%2C%28%29"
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

    #[test]
    fn test_copy_source_header_encodes_bucket_and_preserves_access_point_arn() {
        assert_eq!(
            copy_source_header("evil/other?versionId=1#frag", "k.txt", None),
            "evil%2Fother%3FversionId%3D1%23frag/k.txt"
        );
        assert_eq!(
            copy_source_header(
                "arn:aws:s3:us-east-1:123456789012:accesspoint/my-ap/object",
                "k.txt",
                None
            ),
            "arn:aws:s3:us-east-1:123456789012:accesspoint/my-ap/object/k.txt"
        );
    }
}
