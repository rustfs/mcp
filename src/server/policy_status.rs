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

//! Notes of the bucket policy status tool.

/// What a policy status means for who can reach the bucket. The status only
/// covers the policy: ACLs are their own way to make a bucket public.
pub(super) fn status_note(is_public: bool, policy_set: bool) -> String {
    if is_public {
        "The bucket policy grants public access: the accounts, everyone, or authenticated users \
         the policy allows can reach the bucket without your credentials. To keep public policies \
         out, set the bucket's public access block with put_public_access_block (BlockPublicPolicy), \
         which AWS S3 and RustFS both enforce on put_bucket_policy - or replace the policy with \
         put_bucket_policy."
            .to_string()
    } else if policy_set {
        "The bucket policy grants access to specific accounts but not to everyone, so the bucket \
         is not public through its policy. ACLs are a separate way to share a bucket: \
         get_bucket_acl shows whether they grant public access, and put_public_access_block \
         (BlockPublicACLs, IgnorePublicACLs) keeps public ACLs out on AWS S3."
            .to_string()
    } else {
        "No policy is set on this bucket, so it is not public through a policy. ACLs are a \
         separate way to share a bucket: get_bucket_acl shows whether they grant public access, \
         and put_public_access_block (BlockPublicACLs, IgnorePublicACLs) keeps public ACLs out \
         on AWS S3."
            .to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_status_note_matches_the_state_and_points_at_the_tools() {
        let public = status_note(true, true);
        assert!(public.starts_with("The bucket policy grants public access"));
        assert!(public.contains("put_public_access_block"));
        assert!(public.contains("put_bucket_policy"));

        let private_with_policy = status_note(false, true);
        assert!(
            private_with_policy.starts_with("The bucket policy grants access to specific accounts")
        );
        assert!(private_with_policy.contains("get_bucket_acl"));

        let no_policy = status_note(false, false);
        assert!(no_policy.starts_with("No policy is set on this bucket"));
        assert!(no_policy.contains("get_bucket_acl"));
    }
}
