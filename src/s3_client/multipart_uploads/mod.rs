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

//! Bucket-level multipart upload management: listing in-progress uploads
//! and uploading parts by copying existing objects.

mod list_multipart_uploads;
mod upload_part_copy;

pub use list_multipart_uploads::{
    ListMultipartUploadsOptions, ListMultipartUploadsResult, MultipartUploadInfo,
};
pub(crate) use upload_part_copy::PartCopySourceConditions;
pub use upload_part_copy::{CopiedPart, CopyRange};
