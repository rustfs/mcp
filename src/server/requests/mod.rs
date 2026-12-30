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

mod admin_api;
mod admin_bucket;
mod admin_config;
mod admin_iam;
mod admin_iceberg;
mod admin_identity_providers;
mod admin_kms;
mod admin_lifecycle;
mod admin_maintenance;
mod admin_observability;
mod admin_plugins;
mod admin_replication;
mod admin_tiers;
mod admin_zip;
mod bucket;
mod bucket_configuration;
mod multipart;
mod object_listing;
mod object_lock;
mod object_reads;
mod object_writes;
mod presign;
mod replication_extensions;
mod sts;
mod vector;
mod versioning;

pub use admin_api::*;
pub use admin_bucket::*;
pub use admin_config::*;
pub use admin_iam::*;
pub use admin_iceberg::*;
pub use admin_identity_providers::*;
pub use admin_kms::*;
pub use admin_lifecycle::*;
pub use admin_maintenance::*;
pub use admin_observability::*;
pub use admin_plugins::*;
pub use admin_replication::*;
pub use admin_tiers::*;
pub use admin_zip::*;
pub use bucket::*;
pub use bucket_configuration::*;
pub use multipart::*;
pub use object_listing::*;
pub use object_lock::*;
pub use object_reads::*;
pub use object_writes::*;
pub use presign::*;
pub use replication_extensions::*;
pub use sts::*;
pub use vector::*;
pub use versioning::*;
