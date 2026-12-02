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

//! Notes of the ownership controls tools.

use crate::s3_client::BucketObjectOwnership;

/// What the ownership means for the objects of a bucket and for the ACL
/// tools. AWS S3 defaults new buckets to BucketOwnerEnforced; MinIO and
/// RustFS answer NotImplemented / store the setting, so the note never
/// lets a stored setting pass for ownership the backend enforces.
pub(super) fn ownership_note(ownership: BucketObjectOwnership) -> String {
    match ownership {
        BucketObjectOwnership::BucketOwnerPreferred => {
            "New objects belong to the bucket owner when they are uploaded without an ACL that \
             says otherwise, and ACLs keep working: put_bucket_acl and put_object_acl change who \
             can reach the objects. AWS S3 enforces this; MinIO and RustFS do not implement the \
             setting and answer NotImplemented."
                .to_string()
        }
        BucketObjectOwnership::ObjectWriter => {
            "The account that uploads an object keeps owning it, so cross-account writers own \
             their objects. ACLs keep working: put_bucket_acl and put_object_acl change who can \
             reach the objects. AWS S3 enforces this; MinIO and RustFS do not implement the \
             setting and answer NotImplemented."
                .to_string()
        }
        BucketObjectOwnership::BucketOwnerEnforced => {
            "ACLs are disabled for this bucket: every object belongs to the bucket owner, \
             put_bucket_acl and put_object_acl are rejected on AWS S3, and ACL grants stop \
             affecting access there. This is the default of new AWS S3 buckets; sharing is done \
             with the bucket policy (put_bucket_policy). MinIO and RustFS do not implement the \
             setting and answer NotImplemented."
                .to_string()
        }
    }
}

/// What "no ownership controls" means for the requests to a bucket.
pub(super) fn unset_note() -> String {
    "No ownership controls are set on this bucket, so it keeps whatever ownership behavior its \
     creation defaulted to and ACLs apply. Set one with put_bucket_ownership_controls."
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ownership_note_matches_the_setting_and_names_the_backends() {
        let enforced = ownership_note(BucketObjectOwnership::BucketOwnerEnforced);
        assert!(enforced.starts_with("ACLs are disabled for this bucket"));
        assert!(enforced.contains("put_bucket_policy"));
        assert!(enforced.contains("the default of new AWS S3 buckets"));

        for ownership in [
            BucketObjectOwnership::BucketOwnerPreferred,
            BucketObjectOwnership::ObjectWriter,
        ] {
            let note = ownership_note(ownership);
            assert!(note.contains("ACLs keep working"), "{ownership:?}: {note}");
            assert!(
                note.contains("MinIO and RustFS do not implement the setting"),
                "{note}"
            );
        }
    }

    #[test]
    fn test_unset_note_points_at_the_setter() {
        assert!(unset_note().contains("put_bucket_ownership_controls"));
    }
}
