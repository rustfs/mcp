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

use crate::s3_client::list_objects::{decode_listed_name, requests_url_encoding};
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
    // Mirror the SDK request's encoding choice — the same setting, in
    // whatever spelling `requests_url_encoding` admits — so the opaque
    // continuation token names the same page shape. Whether the answer's
    // keys are URL-encoded is decided by the document's own `EncodingType`
    // element when the overlay is parsed.
    if matches!(
        requests_url_encoding(options.encoding_type.as_deref()),
        Ok(true)
    ) {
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
    if matches!(
        requests_url_encoding(options.encoding_type.as_deref()),
        Ok(true)
    ) {
        query.push_str("&encoding-type=url");
    }
    query
}

fn push_encoded(query: &mut String, value: &str) {
    let encoded = urlencoding::encode(value);
    query.push_str(&encoded);
}

/// One entry of the raw document while it is being parsed. The key stays
/// verbatim until the whole document closes: the document's own
/// `EncodingType` element decides the decoding, and RustFS writes it after
/// its V2 entries where AWS writes it before them.
#[derive(Debug, Default)]
struct RawEntry {
    key: String,
    version_id: Option<String>,
    is_delete_marker: bool,
    metadata: ListedEntryMetadata,
    /// The pending key of a `MetadataEntry` child until its value closes.
    pending_metadata_key: Option<String>,
}

/// The elements whose children form one listing entry.
fn is_entry_container(name: &str) -> bool {
    matches!(name, "Contents" | "Version" | "DeleteMarker")
}

/// Parse the extension elements out of a raw listing document
/// (`ListBucketResult` or `ListVersionsResult`). Standard members are
/// skipped; every `Contents`, `Version`, and `DeleteMarker` entry
/// contributes its `UserMetadata` / `MetadataEntry`, `UserTags`, and
/// `Internal` children — the entry-level names only as direct children of
/// the entry, so the same-named element under `UserMetadata` folds into
/// the user metadata instead of posing as an entry member. The document's
/// keys are decoded once the whole document closes, from the document's
/// own `EncodingType` element — the request's option does not decide this,
/// a backend may ignore it, and backends write the element before (AWS)
/// or after (RustFS) its entries — so the overlay keys match the typed
/// result's decoded keys; `UserTags` is always the backend's URL-encoded
/// tag string and is decoded either way.
pub(crate) fn parse_listing_metadata(xml: &str) -> Result<ListingMetadataOverlay, String> {
    use quick_xml::Reader;
    use quick_xml::events::Event;

    // No trimming: a value keeps its exact characters, and an entity
    // reference (`&amp;`) or CDATA section contributes its characters in
    // place, between the plain-text runs.
    let mut reader = Reader::from_str(xml);

    // The open element names, each with the text accumulated directly under
    // it and whether it opened any child. Text is decided by the path an
    // element sits at, which keeps the `Key` inside a `MetadataEntry` apart
    // from the entry's own `Key`, and lets a closed container (`MetadataEntry`)
    // be told apart from a leaf user-metadata key.
    let mut stack: Vec<(String, String, bool)> = Vec::new();
    let mut entry: Option<RawEntry> = None;
    let mut overlay = ListingMetadataOverlay::default();
    // Closed entries, held until the document closes: the decoding depends
    // on the document's own `EncodingType` element, which RustFS writes
    // after its V2 entries and AWS before them, so no entry can decide
    // before the document says how it named its keys.
    let mut closed_entries: Vec<RawEntry> = Vec::new();
    // The document's own answer to `encoding-type`: `url` in any spelling
    // makes its keys and prefixes percent-escapes.
    let mut url_encoded_keys = false;

    // Entries without any extension element are not recorded: absence in
    // the overlay is how "the backend reported nothing for this entry"
    // (permission-cropped or unset) reaches the answer.
    let finish_entry =
        |entry: RawEntry, overlay: &mut ListingMetadataOverlay, url_encoded_keys: bool| {
            if entry.metadata.is_empty() {
                return;
            }
            let key = if url_encoded_keys {
                decode_listed_name(entry.key)
            } else {
                entry.key
            };
            if entry.is_delete_marker || entry.version_id.is_some() {
                overlay
                    .by_version
                    .insert((key, entry.version_id.unwrap_or_default()), entry.metadata);
            } else {
                overlay.by_key.insert(key, entry.metadata);
            }
        };

    // Apply one closed (or self-closing) element to the entry being read:
    // `parent` / `grandparent` name where the element sat in the document,
    // `has_children` tells a container from a leaf. A self-closing element
    // carries neither text nor children, so it is decided the same way —
    // `<Value/>` answers a pending metadata key with an empty value instead
    // of leaving it dangling for the next element to fill.
    let apply_closed = |name: &str,
                        text: String,
                        parent: &str,
                        grandparent: &str,
                        has_children: bool,
                        current: &mut RawEntry| {
        match name {
            "VersionId" if is_entry_container(parent) => current.version_id = Some(text),
            "Key" if parent == "MetadataEntry" => {
                current.pending_metadata_key = Some(text);
            }
            // The object's own key is kept verbatim here and decoded when
            // the document closes, from the document's `EncodingType`.
            "Key" if is_entry_container(parent) => current.key = text,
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
            "UserTags" if is_entry_container(parent) => {
                // The tags ride the document in the backend's URL-encoded
                // form whatever the listing's key encoding is.
                current.metadata.user_tags = Some(decode_listed_name(text));
            }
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
            // The user metadata's direct children are its key/value pairs —
            // a leaf element names a key and its accumulated text is the
            // value. A container (`MetadataEntry`, or anything nested
            // deeper) has no value of its own and must not fold in under
            // its own name.
            key_name
                if parent == "UserMetadata" && key_name != "MetadataEntry" && !has_children =>
            {
                current
                    .metadata
                    .user_metadata
                    .insert(key_name.to_string(), text);
            }
            _ => {}
        }
    };

    loop {
        match reader.read_event() {
            Ok(Event::Start(start)) => {
                let name = name_of(&start);
                if let Some((_, _, has_children)) = stack.last_mut() {
                    *has_children = true;
                }
                if entry.is_none() && is_entry_container(&name) {
                    entry = Some(RawEntry {
                        is_delete_marker: name == "DeleteMarker",
                        ..Default::default()
                    });
                }
                stack.push((name, String::new(), false));
            }
            Ok(Event::Text(text)) => {
                if let Some((_, buffer, _)) = stack.last_mut() {
                    match quick_xml::escape::unescape(&text) {
                        Ok(value) => buffer.push_str(&value),
                        Err(error) => return Err(format!("escaped text: {error}")),
                    }
                }
            }
            Ok(Event::GeneralRef(reference)) => {
                if let Some((_, buffer, _)) = stack.last_mut() {
                    // quick-xml reports a reference (`&amp;`, `&#38;`, ...)
                    // as its own event, carrying the name between `&` and
                    // `;`; unescape it back to the characters it names so
                    // `env=test&amp;project=alpha` keeps its `&`.
                    let resolved = format!("&{};", reference.as_ref());
                    match quick_xml::escape::unescape(&resolved) {
                        Ok(value) => buffer.push_str(&value),
                        Err(error) => return Err(format!("escaped text: {error}")),
                    }
                }
            }
            Ok(Event::CData(cdata)) => {
                if let Some((_, buffer, _)) = stack.last_mut() {
                    // CDATA carries its characters raw, without escaping.
                    buffer.push_str(&cdata);
                }
            }
            Ok(Event::Empty(empty)) => {
                let name = name_of(&empty);
                // A self-closing element was never pushed: the stack top is
                // already its parent path.
                let parent = stack.last().map(|(name, _, _)| name.as_str()).unwrap_or("");
                let grandparent = stack
                    .iter()
                    .rev()
                    .nth(1)
                    .map(|(name, _, _)| name.as_str())
                    .unwrap_or("");
                if let Some(current) = entry.as_mut() {
                    apply_closed(&name, String::new(), parent, grandparent, false, current);
                }
                if is_entry_container(&name)
                    && let Some(finished) = entry.take()
                {
                    closed_entries.push(finished);
                }
            }
            Ok(Event::End(_)) => {
                let Some((name, text, has_children)) = stack.pop() else {
                    continue;
                };
                // The stack after popping is the parent path of the closed
                // element; the text is decided by where the element sat.
                let parent = stack.last().map(|(name, _, _)| name.as_str()).unwrap_or("");
                let grandparent = stack
                    .iter()
                    .rev()
                    .nth(1)
                    .map(|(name, _, _)| name.as_str())
                    .unwrap_or("");
                // Only the listing's own `EncodingType` element decides the
                // decoding — the one the document root carries — so a
                // user-metadata key of the same name cannot toggle it.
                if name == "EncodingType"
                    && matches!(parent, "ListBucketResult" | "ListVersionsResult")
                {
                    url_encoded_keys = text.trim().eq_ignore_ascii_case("url");
                }
                if let Some(current) = entry.as_mut() {
                    apply_closed(&name, text, parent, grandparent, has_children, current);
                }
                if is_entry_container(&name)
                    && let Some(finished) = entry.take()
                {
                    closed_entries.push(finished);
                }
            }
            Ok(Event::Eof) => {
                // The document has said how it named its keys: decode the
                // buffered entries once, whatever order the backend wrote
                // `EncodingType` in.
                for entry in closed_entries {
                    finish_entry(entry, &mut overlay, url_encoded_keys);
                }
                break;
            }
            Ok(_) => {}
            Err(error) => return Err(format!("malformed listing document: {error}")),
        }
    }

    Ok(overlay)
}

fn name_of(element: &quick_xml::events::BytesStart<'_>) -> String {
    element.name().as_ref().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    // The V2 document places `EncodingType` after the entries, like RustFS
    // serializes it; the versions document places it before them, like
    // RustFS serializes that one. Both orders must decode the same way.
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
<EncodingType>url</EncodingType>
</ListBucketResult>"#;

    const VERSIONS_DOCUMENT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<ListVersionsResult xmlns="http://s3.amazonaws.com/doc/2006-03-01/">
<Name>demo-bucket</Name><IsTruncated>false</IsTruncated><EncodingType>url</EncodingType>
<Version><Key>doc.txt</Key><VersionId>v1</VersionId><IsLatest>true</IsLatest><Size>9</Size>
<UserMetadata><team>core</team></UserMetadata><Internal><K>2</K><M>1</M></Internal>
</Version>
<DeleteMarker><Key>gone.txt</Key><VersionId>v0</VersionId><IsLatest>true</IsLatest>
<UserTags>a%3Db</UserTags>
</DeleteMarker>
</ListVersionsResult>"#;

    #[test]
    fn v2_document_yields_the_extension_elements_by_decoded_key() {
        let overlay = parse_listing_metadata(V2_DOCUMENT).expect("document parses");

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
        let overlay = parse_listing_metadata(VERSIONS_DOCUMENT).expect("document parses");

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
        let overlay = parse_listing_metadata(document).expect("document parses");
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
    fn a_document_without_its_own_encoding_type_keeps_its_keys_verbatim() {
        let document = r#"<ListBucketResult><Name>b</Name><IsTruncated>false</IsTruncated>
<Contents><Key>logs/a b.txt</Key>
<UserMetadata><k>v</k></UserMetadata>
<UserTags>env%3Dprod</UserTags>
</Contents></ListBucketResult>"#;
        let overlay = parse_listing_metadata(document).expect("document parses");
        let meta = overlay.for_key("logs/a b.txt").expect("metadata reported");
        assert_eq!(meta.user_metadata.get("k").map(String::as_str), Some("v"));
        // Tags stay decoded: their URL encoding is the backend's wire form,
        // independent of the listing's key encoding.
        assert_eq!(meta.user_tags.as_deref(), Some("env=prod"));
    }

    #[test]
    fn the_document_s_own_encoding_type_decodes_its_keys() {
        // The request's spelling does not decide the decoding; the answer's
        // `EncodingType` element does, in whatever case the backend writes.
        let document = r#"<ListBucketResult><Name>b</Name><IsTruncated>false</IsTruncated><EncodingType>URL</EncodingType>
<Contents><Key>logs/a b%2Bc.txt</Key>
<UserMetadata><k>v</k></UserMetadata>
</Contents></ListBucketResult>"#;
        let overlay = parse_listing_metadata(document).expect("document parses");
        // `+` decodes as the space it stands for in the URL-encoded form,
        // while an escaped plus (`%2B`) stays a plus.
        let meta = overlay
            .for_key("logs/a b+c.txt")
            .expect("metadata reported");
        assert_eq!(meta.user_metadata.get("k").map(String::as_str), Some("v"));
    }

    #[test]
    fn a_user_metadata_key_named_encoding_type_cannot_toggle_decoding() {
        let document = r#"<ListBucketResult><Name>b</Name><IsTruncated>false</IsTruncated>
<Contents><Key>logs/pose%20d.txt</Key>
<UserMetadata><EncodingType>url</EncodingType></UserMetadata>
</Contents></ListBucketResult>"#;
        let overlay = parse_listing_metadata(document).expect("document parses");
        // The element the entry carries is user metadata, not the
        // document's encoding answer: the key stays verbatim.
        let meta = overlay
            .for_key("logs/pose%20d.txt")
            .expect("metadata reported");
        assert_eq!(
            meta.user_metadata.get("EncodingType").map(String::as_str),
            Some("url")
        );
    }

    #[test]
    fn entities_and_cdata_reach_the_values_verbatim() {
        let document = r#"<ListBucketResult><Name>b</Name><IsTruncated>false</IsTruncated>
<Contents><Key>a&amp;b.txt</Key>
<UserMetadata><note>one &lt; two</note><project>  spaced  </project></UserMetadata>
<UserTags>env=test&amp;project=alpha%2Bone</UserTags>
</Contents></ListBucketResult>"#;
        let overlay = parse_listing_metadata(document).expect("document parses");

        // An entity reference in the key survives too, and no trimming:
        // a value keeps the spaces around it exactly.
        let meta = overlay.for_key("a&b.txt").expect("metadata reported");
        assert_eq!(
            meta.user_metadata.get("note").map(String::as_str),
            Some("one < two")
        );
        assert_eq!(
            meta.user_metadata.get("project").map(String::as_str),
            Some("  spaced  ")
        );
        // The reference in the tags survives, and the form-escaped `+`
        // (`%2B`) stays a plus.
        assert_eq!(
            meta.user_tags.as_deref(),
            Some("env=test&project=alpha+one")
        );
    }

    #[test]
    fn cdata_sections_reach_the_values_raw() {
        let document = r#"<ListBucketResult><Name>b</Name><IsTruncated>false</IsTruncated>
<Contents><Key>cdata.txt</Key>
<UserMetadata><c><![CDATA[raw <value> & "quoted"]]></c></UserMetadata>
</Contents></ListBucketResult>"#;
        let overlay = parse_listing_metadata(document).expect("document parses");
        let meta = overlay.for_key("cdata.txt").expect("metadata reported");
        assert_eq!(
            meta.user_metadata.get("c").map(String::as_str),
            Some(r#"raw <value> & "quoted""#)
        );
    }

    #[test]
    fn a_closed_metadata_entry_folds_in_without_a_phantom_key() {
        let document = r#"<ListBucketResult><Name>b</Name><IsTruncated>false</IsTruncated>
<Contents><Key>entry.txt</Key>
<UserMetadata><MetadataEntry><Key>bad name</Key><Value><String>value one</String></Value></MetadataEntry><MetadataEntry/></UserMetadata>
</Contents></ListBucketResult>"#;
        let overlay = parse_listing_metadata(document).expect("document parses");
        let meta = overlay.for_key("entry.txt").expect("metadata reported");
        // The closing `MetadataEntry` (open or self-closing) carries no
        // value of its own: only the entry's own key/value pair folds in.
        assert_eq!(meta.user_metadata.len(), 1);
        assert_eq!(
            meta.user_metadata.get("bad name").map(String::as_str),
            Some("value one")
        );
        assert!(!meta.user_metadata.contains_key("MetadataEntry"));
    }

    #[test]
    fn a_self_closing_value_answers_the_pending_key_and_the_next_entry_still_parses() {
        let document = r#"<ListBucketResult><Name>b</Name><IsTruncated>false</IsTruncated>
<Contents><Key>empty-value.txt</Key>
<UserMetadata><MetadataEntry><Key>empty</Key><Value/></MetadataEntry><MetadataEntry><Key>next</Key><Value><String>after</String></Value></MetadataEntry></UserMetadata>
</Contents></ListBucketResult>"#;
        let overlay = parse_listing_metadata(document).expect("document parses");
        let meta = overlay
            .for_key("empty-value.txt")
            .expect("metadata reported");
        // `<Value/>` answers the pending key with an empty value instead of
        // leaving it dangling, and the entry that follows keeps its own
        // value instead of inheriting the pending key.
        assert_eq!(meta.user_metadata.len(), 2);
        assert_eq!(
            meta.user_metadata.get("empty").map(String::as_str),
            Some("")
        );
        assert_eq!(
            meta.user_metadata.get("next").map(String::as_str),
            Some("after")
        );
    }

    #[test]
    fn user_metadata_children_cannot_pose_as_entry_members() {
        let document = r#"<ListBucketResult><Name>b</Name><IsTruncated>false</IsTruncated>
<Contents><Key>real-key.txt</Key><VersionId>v-real</VersionId>
<UserMetadata><Key>posing</Key><VersionId>v-posed</VersionId><UserTags>a%3Db</UserTags></UserMetadata>
</Contents></ListBucketResult>"#;
        let overlay = parse_listing_metadata(document).expect("document parses");
        // The entry is keyed, and its version stays, by the members the
        // entry container itself carried.
        let meta = overlay
            .for_version("real-key.txt", Some("v-real"))
            .expect("metadata reported");
        // The same-named elements under `UserMetadata` fold into the user
        // metadata as its own key/value pairs.
        assert_eq!(
            meta.user_metadata.get("Key").map(String::as_str),
            Some("posing")
        );
        assert_eq!(
            meta.user_metadata.get("VersionId").map(String::as_str),
            Some("v-posed")
        );
        // A nested `UserTags` is a plain user-metadata value: it is not the
        // backend's URL-encoded tag string and is not decoded as one.
        assert_eq!(
            meta.user_metadata.get("UserTags").map(String::as_str),
            Some("a%3Db")
        );
        assert!(meta.user_tags.is_none());
        assert!(overlay.for_version("posing", Some("v-posed")).is_none());
    }

    #[test]
    fn an_undecodable_name_comes_back_as_it_is_like_the_typed_listing_s() {
        let document = r#"<ListBucketResult><Name>b</Name><IsTruncated>false</IsTruncated><EncodingType>url</EncodingType>
<Contents><Key>100% done.txt</Key>
<UserMetadata><k>v</k></UserMetadata>
</Contents></ListBucketResult>"#;
        let overlay = parse_listing_metadata(document).expect("document parses");
        // `decode_listed_name` decodes the overlay keys, so an invalid
        // escape survives unchanged, exactly like the typed result's.
        let meta = overlay.for_key("100% done.txt").expect("metadata reported");
        assert_eq!(meta.user_metadata.get("k").map(String::as_str), Some("v"));
    }
}
