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

//! Notes of the restore tool.

use crate::s3_client::RestoreTier;

/// What the restore means for the archived version and what it costs. The
/// retrieve bills per retrieved GiB on AWS S3; the tiers trade speed for
/// cost, and MinIO answers the restore for an object it never transitioned
/// to a remote tier with InvalidObjectState.
pub(super) fn restore_note(days: i32, tier: RestoreTier) -> String {
    let speed = match tier {
        RestoreTier::Expedited => {
            "Expedited retrieves in minutes on AWS S3, for archives up to 250 MB, at the most \
             expensive rate."
        }
        RestoreTier::Standard => {
            "Standard retrieves in hours (typically 3-5 on AWS S3) at the standard rate."
        }
        RestoreTier::Bulk => {
            "Bulk retrieves in half a day or more on AWS S3 at the cheapest rate, without a cap \
             on the retrievals per day."
        }
    };

    format!(
        "The storage backend retrieves the archived copy in the background; {speed} Once the \
         copy is in place, the version is readable for {days} days and its HEAD reports the \
         expiry (restore_expiry on head_object), after which only the archive remains. \
         Requesting the restore again refreshes the copy. An object that was never archived \
         answers InvalidObjectState instead of starting a retrieve, and one already being \
         restored answers RestoreAlreadyInProgress."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_restore_note_matches_the_tier_and_names_the_errors() {
        for (tier, expected) in [
            (RestoreTier::Expedited, "Expedited retrieves in minutes"),
            (RestoreTier::Standard, "Standard retrieves in hours"),
            (RestoreTier::Bulk, "Bulk retrieves in half a day or more"),
        ] {
            let note = restore_note(7, tier);
            assert!(note.contains(expected), "{tier:?}: {note}");
            assert!(note.contains("for 7 days"), "{note}");
            assert!(note.contains("InvalidObjectState"), "{note}");
            assert!(note.contains("RestoreAlreadyInProgress"), "{note}");
            assert!(note.contains("restore_expiry on head_object"), "{note}");
        }
    }
}
