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

//! Notes of the public access block tools.

use crate::s3_client::PublicAccessBlockSettings;

/// What the four settings mean on the storage backend. AWS S3 enforces all
/// of them; RustFS enforces the policy-side ones and only stores the
/// ACL-side ones, so the note never lets a stored setting pass for a
/// restriction of access.
pub(super) fn settings_note(settings: &PublicAccessBlockSettings) -> String {
    let mut notes = Vec::new();

    if settings.block_public_acls {
        notes.push(
            "BlockPublicACLs: on AWS S3, new ACLs that grant public access are rejected. RustFS \
             stores the setting without rejecting them, so keep ACLs non-public yourself there \
             (put_bucket_acl)."
                .to_string(),
        );
    }
    if settings.ignore_public_acls {
        notes.push(
            "IgnorePublicACLs: on AWS S3, public ACLs on existing objects are ignored while \
             authorizing. RustFS stores the setting without acting on it, so revoke public ACLs \
             yourself there (put_object_acl / put_bucket_acl)."
                .to_string(),
        );
    }
    if settings.block_public_policy {
        notes.push(
            "BlockPublicPolicy: bucket policies that grant public access are rejected - on AWS S3 \
             and on RustFS, whose put_bucket_policy answers AccessDenied for a policy that \
             allows public principals while this setting is on."
                .to_string(),
        );
    }
    if settings.restrict_public_buckets {
        notes.push(
            "RestrictPublicBuckets: access stays restricted to authorized users and service \
             principals whatever the bucket policy allows - on AWS S3 and on RustFS, whose \
             authorization denies public access while this setting is on."
                .to_string(),
        );
    }

    if notes.is_empty() {
        "All four settings are off, which is the S3 default: public access is whatever the \
         bucket's ACLs and policy grant. This configuration is the same as having none, so \
         delete_public_access_block removes it outright."
            .to_string()
    } else {
        notes.join(" ")
    }
}

/// What "no configuration" means for the requests to a bucket.
pub(super) fn unset_note() -> String {
    "No public access block configuration is set on this bucket: public access is whatever the \
     bucket's ACLs and policy grant. Set one with put_public_access_block to keep public ACLs \
     and public policies out."
        .to_string()
}

/// What removing the configuration means for the requests to a bucket.
pub(super) fn delete_note() -> String {
    "With the configuration gone, public access is again whatever the bucket's ACLs and policy \
     grant. Read the configuration back with get_public_access_block and check the bucket \
     policy (get_bucket_policy) before relying on the bucket staying private."
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_settings_note_names_the_backend_that_enforces_each_setting() {
        let all = settings_note(&PublicAccessBlockSettings {
            block_public_acls: true,
            ignore_public_acls: true,
            block_public_policy: true,
            restrict_public_buckets: true,
        });
        // The ACL-side settings are AWS-only; the note says so.
        assert!(all.contains("BlockPublicACLs: on AWS S3"));
        assert!(all.contains("RustFS stores the setting without rejecting them"));
        assert!(all.contains("IgnorePublicACLs: on AWS S3"));
        assert!(all.contains("RustFS stores the setting without acting on it"));
        // The policy-side settings are enforced on both backends.
        assert!(all.contains("and on RustFS, whose put_bucket_policy answers AccessDenied"));
        assert!(all.contains("and on RustFS, whose authorization denies public access"));

        let none = settings_note(&PublicAccessBlockSettings::default());
        assert!(none.starts_with("All four settings are off"));
        assert!(none.contains("delete_public_access_block"));
    }

    #[test]
    fn test_unset_and_delete_notes_point_at_the_tools() {
        assert!(unset_note().contains("put_public_access_block"));
        assert!(delete_note().contains("get_public_access_block"));
        assert!(delete_note().contains("get_bucket_policy"));
    }
}
