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

//! Notes of the transfer acceleration tools.

use crate::s3_client::BucketAccelerateStatus;

/// What the acceleration status means for the requests to a bucket. Only
/// AWS S3 serves acceleration endpoints; the note never lets the setting
/// pass for a speedup on the other backends.
pub(super) fn status_note(status: BucketAccelerateStatus) -> String {
    match status {
        BucketAccelerateStatus::Enabled => {
            "Transfer acceleration is enabled: on AWS S3, requests can use the bucket's \
             acceleration endpoints, which route transfers over the AWS edge network and bill \
             accelerated data-transfer charges on top of storage. RustFS stores the setting \
             without serving acceleration endpoints, and MinIO does not implement the setting \
             and answers NotImplemented, so the setting does not change how fast transfers run \
             on them."
                .to_string()
        }
        BucketAccelerateStatus::Suspended => {
            "Transfer acceleration is suspended: the bucket keeps its acceleration endpoints \
             reserved on AWS S3, but no request uses them and nothing is billed for \
             accelerated transfer. RustFS stores the setting without acting on it, and MinIO \
             does not implement the setting and answers NotImplemented."
                .to_string()
        }
    }
}

/// What "never configured" means for the requests to a bucket.
pub(super) fn unset_note() -> String {
    "This bucket has no acceleration configuration set, which means transfer acceleration is not \
     enabled. AWS S3, RustFS, and MinIO answer the read with an empty configuration (MinIO \
     rejects writes with NotImplemented); set one with put_bucket_accelerate_configuration."
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_status_note_names_the_backend_that_serves_acceleration() {
        let enabled = status_note(BucketAccelerateStatus::Enabled);
        assert!(enabled.starts_with("Transfer acceleration is enabled: on AWS S3"));
        assert!(enabled.contains("accelerated data-transfer charges"));
        assert!(
            enabled.contains("RustFS stores the setting without serving acceleration endpoints")
        );
        assert!(enabled.contains("MinIO does not implement the setting"));

        let suspended = status_note(BucketAccelerateStatus::Suspended);
        assert!(suspended.starts_with("Transfer acceleration is suspended"));
        assert!(suspended.contains("nothing is billed"));
    }

    #[test]
    fn test_unset_note_points_at_the_setter() {
        assert!(unset_note().contains("put_bucket_accelerate_configuration"));
    }
}
