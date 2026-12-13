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

//! The RustFS metadata-listing extension
//! (`GET /{bucket}?list-type=2&metadata=true` and
//! `GET /{bucket}?versions&metadata=true`).
//!
//! The extension rides the standard listings: the query members are the
//! standard ones plus `metadata=true`, and each entry of the answer carries
//! three extra elements the typed S3 SDK parser drops — the user metadata
//! (`UserMetadata`, or `MetadataEntry` children for keys that are not XML
//! names), the URL-encoded user tags (`UserTags`), and the erasure-coding
//! layout (`Internal` with `K` data and `M` parity blocks).
//!
//! Responsible for: building the raw listing query that mirrors an SDK
//! request's page (`v2_query` / `versions_query`), parsing the document's
//! extension elements (`parse_listing_metadata`), and the
//! [`ListingMetadataOverlay`] the server merges into its answer. The signed
//! raw GET itself lives on the admin client's transport
//! (`AdminClient::get_raw_document`); the overlay is keyed by key (V2) and
//! by key + version id (versions), and a failed fetch degrades to a note
//! instead of failing the listing.
//!
//! Not responsible for: issuing the SDK listing (the typed result stays the
//! source of truth), the transport, or the answer's rendering.

use std::collections::BTreeMap;

use crate::s3_client::types::ListObjectsOptions;
use crate::s3_client::versioning::ListObjectVersionsOptions;

/// The extension elements of one listing entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ListedEntryMetadata {
    /// The object's user metadata, as the backend stored it. Keys that are
    /// not XML names arrive as `MetadataEntry` children and are folded in
    /// here like the direct ones.
    pub user_metadata: BTreeMap<String, String>,
    /// The user tags, decoded from the backend's URL-encoded form
    /// (e.g. `env=prod&project=alpha`).
    pub user_tags: Option<String>,
    /// The erasure-coding layout: `K` data and `M` parity blocks.
    pub internal: Option<(String, String)>,
}

impl ListedEntryMetadata {
    /// Whether the backend reported any extension element for this entry.
    fn is_empty(&self) -> bool {
        self.user_metadata.is_empty() && self.user_tags.is_none() && self.internal.is_none()
    }
}

/// The extension elements of one raw listing page, joinable against the
/// typed listing result.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ListingMetadataOverlay {
    /// V2 listings: keyed by the decoded object key.
    pub by_key: BTreeMap<String, ListedEntryMetadata>,
    /// Version listings: keyed by (decoded key, version id).
    pub by_version: BTreeMap<(String, String), ListedEntryMetadata>,
    /// Why the extension is not part of this answer. The listing itself
    /// stays the typed result; the note explains what was not fetched.
    pub note: Option<String>,
}

impl ListingMetadataOverlay {
    pub(crate) fn unavailable(note: impl Into<String>) -> Self {
        Self {
            by_key: BTreeMap::new(),
            by_version: BTreeMap::new(),
            note: Some(note.into()),
        }
    }

    /// The extension elements of one V2 object, when the backend reported
    /// any for its key.
    pub(crate) fn for_key(&self, key: &str) -> Option<&ListedEntryMetadata> {
        self.by_key.get(key).filter(|meta| !meta.is_empty())
    }

    /// The extension elements of one version or delete-marker entry.
    pub(crate) fn for_version(
        &self,
        key: &str,
        version_id: Option<&str>,
    ) -> Option<&ListedEntryMetadata> {
        let version_id = version_id?;
        self.by_version
            .get(&(key.to_string(), version_id.to_string()))
            .filter(|meta| !meta.is_empty())
    }
}

/// The raw query of the V2 metadata listing: the same members as the SDK
/// request, so both name the same page, plus `metadata=true`.
pub(crate) fn v2_query(options: &ListObjectsOptions) -> String {
    let mut query = String::from("list-type=2&metadata=true");
    if let Some(prefix) = &options.prefix {
        query.push_str("&prefix=");
        push_encoded(&mut query, prefix);
    }
    if let Some(delimiter) = &options.delimiter {
        query.push_str("&delimiter=");
        push_encoded(&mut query, delimiter);
    }
    if let Some(max_keys) = options.max_keys {
        query.push_str(&format!("&max-keys={max_keys}"));
    }
    if let Some(token) = &options.continuation_token {
        query.push_str("&continuation-token=");
        push_encoded(&mut query, token);
    }
    if let Some(start_after) = &options.start_after {
        query.push_str("&start-after=");
        push_encoded(&mut query, start_after);
    }
    // Mirror the SDK request's encoding choice so the opaque continuation
    // token names the same page shape; the overlay keys are decoded when
    // the document was URL-encoded, exactly like the typed result's.
    if options.encoding_type.as_deref() == Some("url") {
        query.push_str("&encoding-type=url");
    }
    if options.fetch_owner {
        query.push_str("&fetch-owner=true");
    }
    query
}

/// The raw query of the versions metadata listing.
pub(crate) fn versions_query(options: &ListObjectVersionsOptions) -> String {
    let mut query = String::from("versions&metadata=true");
    if let Some(prefix) = &options.prefix {
        query.push_str("&prefix=");
        push_encoded(&mut query, prefix);
    }
    if let Some(delimiter) = &options.delimiter {
        query.push_str("&delimiter=");
        push_encoded(&mut query, delimiter);
    }
    if let Some(max_keys) = options.max_keys {
        query.push_str(&format!("&max-keys={max_keys}"));
    }
    if let Some(marker) = &options.key_marker {
        query.push_str("&key-marker=");
        push_encoded(&mut query, marker);
    }
    if let Some(marker) = &options.version_id_marker {
        query.push_str("&version-id-marker=");
        push_encoded(&mut query, marker);
    }
    if options.encoding_type.as_deref() == Some("url") {
        query.push_str("&encoding-type=url");
    }
    query
}

fn push_encoded(query: &mut String, value: &str) {
    let encoded = urlencoding::encode(value);
    query.push_str(&encoded);
}

/// One entry of the raw document while it is being parsed.
#[derive(Debug, Default)]
struct RawEntry {
    key: String,
    version_id: Option<String>,
    is_delete_marker: bool,
    metadata: ListedEntryMetadata,
    /// The pending key of a `MetadataEntry` child until its value closes.
    pending_metadata_key: Option<String>,
}

impl RawEntry {
    fn sort_key(&self) -> (String, String) {
        (
            self.key.clone(),
            self.version_id.clone().unwrap_or_default(),
        )
    }
}

/// Parse the extension elements out of a raw listing document
/// (`ListBucketResult` or `ListVersionsResult`). Standard members are
/// skipped; every `Contents`, `Version`, and `DeleteMarker` entry
/// contributes its `UserMetadata` / `MetadataEntry`, `UserTags`, and
/// `Internal` children. The document's keys are decoded when it was
/// requested with `encoding-type=url` (`url_encoded_keys`), so the overlay
/// keys match the typed result's decoded keys; `UserTags` is always the
/// backend's URL-encoded tag string and is decoded either way.
pub(crate) fn parse_listing_metadata(
    xml: &str,
    url_encoded_keys: bool,
) -> Result<ListingMetadataOverlay, String> {
    use quick_xml::Reader;
    use quick_xml::events::Event;

    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    // The open element names, with the text accumulated under each one.
    // Text is decided by the path an element sits at, which keeps the
    // `Key` inside a `MetadataEntry` apart from the entry's own `Key`.
    let mut stack: Vec<(String, String)> = Vec::new();
    let mut entry: Option<RawEntry> = None;
    let mut overlay = ListingMetadataOverlay::default();

    // Entries without any extension element are not recorded: absence in
    // the overlay is how "the backend reported nothing for this entry"
    // (permission-cropped or unset) reaches the answer.
    let finish_entry = |entry: RawEntry, overlay: &mut ListingMetadataOverlay| {
        if entry.metadata.is_empty() {
            return;
        }
        if entry.is_delete_marker || entry.version_id.is_some() {
            overlay.by_version.insert(entry.sort_key(), entry.metadata);
        } else {
            overlay.by_key.insert(entry.key, entry.metadata);
        }
    };

    loop {
        match reader.read_event() {
            Ok(Event::Start(start)) => {
                let name = name_of(&start);
                if entry.is_none()
                    && matches!(name.as_str(), "Contents" | "Version" | "DeleteMarker")
                {
                    entry = Some(RawEntry {
                        is_delete_marker: name == "DeleteMarker",
                        ..Default::default()
                    });
                }
                stack.push((name, String::new()));
            }
            Ok(Event::Text(text)) => {
                if let Some((_, buffer)) = stack.last_mut() {
                    match quick_xml::escape::unescape(&text) {
                        Ok(value) => buffer.push_str(&value),
                        Err(error) => return Err(format!("escaped text: {error}")),
                    }
                }
            }
            Ok(Event::End(_)) => {
                let Some((name, text)) = stack.pop() else {
                    continue;
                };
                // The stack after popping is the parent path of the closed
                // element; the text is decided by where the element sat.
                let parent = stack.last().map(|(name, _)| name.as_str()).unwrap_or("");
                let grandparent = stack
                    .iter()
                    .rev()
                    .nth(1)
                    .map(|(name, _)| name.as_str())
                    .unwrap_or("");
                if let Some(current) = entry.as_mut() {
                    match name.as_str() {
                        "VersionId" => current.version_id = Some(text),
                        "Key" if parent == "MetadataEntry" => {
                            current.pending_metadata_key = Some(text);
                        }
                        "Key" => {
                            current.key = if url_encoded_keys {
                                percent_decode(&text)
                            } else {
                                text
                            };
                        }
                        "Value" if parent == "MetadataEntry" => {
                            if let Some(key) = current.pending_metadata_key.take() {
                                current.metadata.user_metadata.insert(key, text);
                            }
                        }
                        "String" if parent == "Value" && grandparent == "MetadataEntry" => {
                            if let Some(key) = current.pending_metadata_key.take() {
                                current.metadata.user_metadata.insert(key, text);
                            }
                        }
                        "UserTags" => current.metadata.user_tags = Some(percent_decode(&text)),
                        "K" | "M" if parent == "Internal" => {
                            let internal = current
                                .metadata
                                .internal
                                .get_or_insert_with(|| (String::new(), String::new()));
                            if name == "K" {
                                internal.0 = text;
                            } else {
                                internal.1 = text;
                            }
                        }
                        key_name if parent == "UserMetadata" => {
                            current
                                .metadata
                                .user_metadata
                                .insert(key_name.to_string(), text);
                        }
                        _ => {}
                    }
                }
                if matches!(name.as_str(), "Contents" | "Version" | "DeleteMarker")
                    && let Some(finished) = entry.take()
                {
                    finish_entry(finished, &mut overlay);
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => return Err(format!("malformed listing document: {error}")),
        }
    }

    Ok(overlay)
}

fn name_of(element: &quick_xml::events::BytesStart<'_>) -> String {
    element.name().as_ref().to_string()
}

/// Percent-decode a URL-encoded key or value of the raw document. Invalid
/// escapes survive unchanged, like the typed listing's decoder treats them.
fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && let (Some(&high), Some(&low)) = (bytes.get(index + 1), bytes.get(index + 2))
            && let Some(byte) = hex_byte(high, low)
        {
            out.push(byte);
            index += 3;
            continue;
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_byte(high: u8, low: u8) -> Option<u8> {
    let high = (high as char).to_digit(16)?;
    let low = (low as char).to_digit(16)?;
    Some(((high << 4) | low) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    const V2_DOCUMENT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<ListBucketResult xmlns="http://s3.amazonaws.com/doc/2006-03-01/">
<Name>demo-bucket</Name><Prefix>logs/</Prefix><KeyCount>3</KeyCount><MaxKeys>1000</MaxKeys><IsTruncated>false</IsTruncated>
<Contents><Key>logs/obj-a.txt</Key><LastModified>2025-01-03T00:00:00Z</LastModified><ETag>&quot;a1&quot;</ETag><Size>11</Size>
<UserMetadata><project>alpha</project><env>prod</env></UserMetadata>
<UserTags>env%3Dprod%26project%3Dalpha</UserTags>
<Internal><K>4</K><M>2</M></Internal>
</Contents>
<Contents><Key>logs/plain.txt</Key><LastModified>2025-01-04T00:00:00Z</LastModified><ETag>&quot;b2&quot;</ETag><Size>5</Size></Contents>
<Contents><Key>logs/weird%20key.txt</Key><LastModified>2025-01-05T00:00:00Z</LastModified><ETag>&quot;c3&quot;</ETag><Size>7</Size>
<UserMetadata><MetadataEntry><Key>bad name</Key><Value><String>value one</String></Value></MetadataEntry></UserMetadata>
</Contents>
</ListBucketResult>"#;

    const VERSIONS_DOCUMENT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<ListVersionsResult xmlns="http://s3.amazonaws.com/doc/2006-03-01/">
<Name>demo-bucket</Name><IsTruncated>false</IsTruncated>
<Version><Key>doc.txt</Key><VersionId>v1</VersionId><IsLatest>true</IsLatest><Size>9</Size>
<UserMetadata><team>core</team></UserMetadata><Internal><K>2</K><M>1</M></Internal>
</Version>
<DeleteMarker><Key>gone.txt</Key><VersionId>v0</VersionId><IsLatest>true</IsLatest>
<UserTags>a%3Db</UserTags>
</DeleteMarker>
</ListVersionsResult>"#;

    #[test]
    fn v2_document_yields_the_extension_elements_by_decoded_key() {
        let overlay = parse_listing_metadata(V2_DOCUMENT, true).expect("document parses");

        let first = overlay
            .for_key("logs/obj-a.txt")
            .expect("metadata reported");
        assert_eq!(
            first.user_metadata.get("project").map(String::as_str),
            Some("alpha")
        );
        assert_eq!(
            first.user_metadata.get("env").map(String::as_str),
            Some("prod")
        );
        assert_eq!(first.user_tags.as_deref(), Some("env=prod&project=alpha"));
        assert_eq!(
            first.internal.as_ref(),
            Some(&("4".to_string(), "2".to_string()))
        );

        // An entry without extension elements is absent from the overlay.
        assert!(overlay.for_key("logs/plain.txt").is_none());

        // MetadataEntry children fold in like direct ones, without eating the
        // object key, and the URL-encoded key decodes.
        let weird = overlay
            .for_key("logs/weird key.txt")
            .expect("metadata reported");
        assert_eq!(
            weird.user_metadata.get("bad name").map(String::as_str),
            Some("value one")
        );
        assert!(weird.user_tags.is_none());
        assert!(weird.internal.is_none());
    }

    #[test]
    fn versions_document_keys_entries_by_key_and_version() {
        let overlay = parse_listing_metadata(VERSIONS_DOCUMENT, true).expect("document parses");

        let version = overlay
            .for_version("doc.txt", Some("v1"))
            .expect("metadata reported");
        assert_eq!(
            version.user_metadata.get("team").map(String::as_str),
            Some("core")
        );
        assert_eq!(
            version.internal.as_ref(),
            Some(&("2".to_string(), "1".to_string()))
        );

        let marker = overlay
            .for_version("gone.txt", Some("v0"))
            .expect("metadata reported");
        assert_eq!(marker.user_tags.as_deref(), Some("a=b"));

        // Version entries never land in the key-only index.
        assert!(overlay.for_key("doc.txt").is_none());
    }

    #[test]
    fn a_document_without_extensions_yields_an_empty_overlay() {
        let document = r#"<ListBucketResult><Name>b</Name><IsTruncated>false</IsTruncated>
<Contents><Key>a.txt</Key><Size>1</Size></Contents></ListBucketResult>"#;
        let overlay = parse_listing_metadata(document, false).expect("document parses");
        assert!(overlay.by_key.is_empty());
        assert!(overlay.by_version.is_empty());
        assert!(overlay.note.is_none());
    }

    #[test]
    fn queries_mirror_the_sdk_members_and_ask_for_url_encoding() {
        let options = ListObjectsOptions {
            prefix: Some("logs/".to_string()),
            delimiter: Some("/".to_string()),
            max_keys: Some(25),
            continuation_token: Some("opaque/1".to_string()),
            start_after: Some("logs/a".to_string()),
            encoding_type: Some("url".to_string()),
            fetch_owner: true,
        };
        let query = v2_query(&options);
        assert!(query.starts_with("list-type=2&metadata=true&"));
        for member in [
            "prefix=logs%2F",
            "delimiter=%2F",
            "max-keys=25",
            "continuation-token=opaque%2F1",
            "start-after=logs%2Fa",
            "encoding-type=url",
            "fetch-owner=true",
        ] {
            assert!(query.contains(member), "{member} missing from {query}");
        }

        let versions = versions_query(&ListObjectVersionsOptions {
            prefix: Some("logs/".to_string()),
            delimiter: None,
            max_keys: Some(10),
            key_marker: Some("logs/a".to_string()),
            version_id_marker: Some("v 1".to_string()),
            encoding_type: Some("url".to_string()),
        });
        for member in [
            "versions&metadata=true",
            "prefix=logs%2F",
            "max-keys=10",
            "key-marker=logs%2Fa",
            "version-id-marker=v%201",
            "encoding-type=url",
        ] {
            assert!(
                versions.contains(member),
                "{member} missing from {versions}"
            );
        }
    }

    #[test]
    fn an_unencoded_document_keeps_its_keys_verbatim() {
        let document = r#"<ListBucketResult><Name>b</Name><IsTruncated>false</IsTruncated>
<Contents><Key>logs/a b.txt</Key>
<UserMetadata><k>v</k></UserMetadata>
<UserTags>env%3Dprod</UserTags>
</Contents></ListBucketResult>"#;
        let overlay = parse_listing_metadata(document, false).expect("document parses");
        let meta = overlay.for_key("logs/a b.txt").expect("metadata reported");
        assert_eq!(meta.user_metadata.get("k").map(String::as_str), Some("v"));
        // Tags stay decoded: their URL encoding is the backend's wire form,
        // independent of the listing's key encoding.
        assert_eq!(meta.user_tags.as_deref(), Some("env=prod"));
    }

    #[test]
    fn percent_decode_decodes_valid_escapes_and_keeps_invalid_ones() {
        assert_eq!(percent_decode("a%20b%2Fc"), "a b/c");
        assert_eq!(percent_decode("100% done %2"), "100% done %2");
        assert_eq!(percent_decode("plain"), "plain");
    }
}
