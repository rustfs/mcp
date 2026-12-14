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

//! Request payloads of the S3 Vectors tools. Vector buckets are their own
//! namespace next to S3 buckets: every selector names a vector bucket with
//! `vector_bucket_name` or its ARN, never both, and index operations take
//! either the index ARN or the vector bucket together with the index name.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The server-side encryption of a new vector bucket or index.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct VectorEncryptionConfiguration {
    #[serde(default)]
    #[schemars(
        description = "'AES256' (SSE-S3, the backend default) or 'aws:kms' (SSE-KMS); exactly these two, case-insensitive"
    )]
    pub sse_type: String,
    #[serde(default)]
    #[schemars(
        description = "KMS key ARN required when sse_type is 'aws:kms' and refused otherwise"
    )]
    pub kms_key_arn: Option<String>,
}

/// One vector of a `put_vectors` batch.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct PutVectorItem {
    #[schemars(
        description = "The key of the vector within the index, unique among the vectors of the call"
    )]
    pub key: String,
    #[schemars(
        description = "The vector data as {\"float32\": [...]}; 1-4096 numbers, all finite, matching the index dimension"
    )]
    pub data: VectorFloat32Data,
    #[serde(default)]
    #[schemars(
        description = "Optional metadata as a JSON object stored alongside the vector; keys listed in the index's non_filterable_metadata_keys are not filterable in queries"
    )]
    pub metadata: Option<serde_json::Value>,
}

/// Vector data in the protocol's only wire format.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct VectorFloat32Data {
    #[serde(default)]
    #[schemars(
        description = "The components as 32-bit floating point numbers (1-4096, all finite)"
    )]
    pub float32: Vec<f32>,
}

/// Request payload for creating a vector bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CreateVectorBucketRequest {
    #[schemars(
        description = "Name of the vector bucket to create, 3-63 characters of lowercase letters, digits, and hyphens (no dots)"
    )]
    pub vector_bucket_name: String,
    #[serde(default)]
    #[schemars(
        description = "Server-side encryption for the bucket: {\"sse_type\": \"AES256\"|\"aws:kms\", \"kms_key_arn\": ...}; omitted uses the backend default (AES256)"
    )]
    pub encryption: Option<VectorEncryptionConfiguration>,
    #[serde(default)]
    #[schemars(
        description = "1-50 tags as key/value pairs (keys ≤128, values ≤256 characters); with tags the call also needs the s3vectors:TagResource permission (AWS documents this, and RustFS enforces the same rule)"
    )]
    pub tags: Option<std::collections::BTreeMap<String, String>>,
}

/// Request payload for reading one vector bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetVectorBucketRequest {
    #[serde(default)]
    #[schemars(
        description = "Name of the vector bucket; exactly one of this or vector_bucket_arn"
    )]
    pub vector_bucket_name: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "ARN of the vector bucket; exactly one of this or vector_bucket_name"
    )]
    pub vector_bucket_arn: Option<String>,
}

/// Request payload for listing vector buckets.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListVectorBucketsRequest {
    #[serde(default)]
    #[schemars(description = "Maximum buckets per page, 1-500")]
    pub max_results: Option<i32>,
    #[serde(default)]
    #[schemars(description = "Token from a previous truncated response")]
    pub next_token: Option<String>,
    #[serde(default)]
    #[schemars(description = "Only buckets whose names begin with this prefix")]
    pub prefix: Option<String>,
}

/// Request payload for deleting a vector bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteVectorBucketRequest {
    #[serde(default)]
    #[schemars(
        description = "Name of the vector bucket; exactly one of this or vector_bucket_arn"
    )]
    pub vector_bucket_name: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "ARN of the vector bucket; exactly one of this or vector_bucket_name"
    )]
    pub vector_bucket_arn: Option<String>,
}

/// Request payload for reading a vector bucket policy.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetVectorBucketPolicyRequest {
    #[serde(default)]
    #[schemars(
        description = "Name of the vector bucket; exactly one of this or vector_bucket_arn"
    )]
    pub vector_bucket_name: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "ARN of the vector bucket; exactly one of this or vector_bucket_name"
    )]
    pub vector_bucket_arn: Option<String>,
}

/// Request payload for replacing a vector bucket policy.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutVectorBucketPolicyRequest {
    #[serde(default)]
    #[schemars(
        description = "Name of the vector bucket; exactly one of this or vector_bucket_arn"
    )]
    pub vector_bucket_name: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "ARN of the vector bucket; exactly one of this or vector_bucket_name"
    )]
    pub vector_bucket_arn: Option<String>,
    #[schemars(
        description = "The policy document as a JSON string, 1-20 KiB as sent; it replaces the previous policy"
    )]
    pub policy: String,
}

/// Request payload for deleting a vector bucket policy.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteVectorBucketPolicyRequest {
    #[serde(default)]
    #[schemars(
        description = "Name of the vector bucket; exactly one of this or vector_bucket_arn"
    )]
    pub vector_bucket_name: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "ARN of the vector bucket; exactly one of this or vector_bucket_name"
    )]
    pub vector_bucket_arn: Option<String>,
}

/// Request payload for creating a vector index.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CreateVectorIndexRequest {
    #[serde(default)]
    #[schemars(
        description = "Vector bucket name for the index; exactly one of this or vector_bucket_arn"
    )]
    pub vector_bucket_name: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Vector bucket ARN for the index; exactly one of this or vector_bucket_name"
    )]
    pub vector_bucket_arn: Option<String>,
    #[schemars(description = "Name of the new index, 3-63 characters, dots allowed as separators")]
    pub index_name: String,
    #[schemars(
        description = "Dimension of the vectors the index stores, 1-4096; every vector of the index must match it exactly"
    )]
    pub dimension: i32,
    #[schemars(description = "'euclidean' or 'cosine' (case-insensitive)")]
    pub distance_metric: String,
    #[serde(default)]
    #[schemars(description = "Data type of the vectors; only 'float32' exists (default)")]
    pub data_type: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Metadata keys that queries cannot filter on, 1-10 distinct keys of up to 63 characters each, none blank"
    )]
    pub non_filterable_metadata_keys: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(
        description = "Server-side encryption for the index; omitted follows the bucket's configuration"
    )]
    pub encryption: Option<VectorEncryptionConfiguration>,
    #[serde(default)]
    #[schemars(
        description = "1-50 tags as key/value pairs (keys ≤128, values ≤256 characters); with tags the call also needs the s3vectors:TagResource permission (AWS documents this, and RustFS enforces the same rule)"
    )]
    pub tags: Option<std::collections::BTreeMap<String, String>>,
}

/// Request payload for reading one vector index.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetVectorIndexRequest {
    #[serde(default)]
    #[schemars(
        description = "ARN of the index; pass it alone, without the bucket and index names"
    )]
    pub index_arn: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Vector bucket name; pair with index_name, or pass index_arn instead"
    )]
    pub vector_bucket_name: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Name of the index; pair with vector_bucket_name, or pass index_arn instead"
    )]
    pub index_name: Option<String>,
}

/// Request payload for listing the vector indexes of a vector bucket.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListVectorIndexesRequest {
    #[serde(default)]
    #[schemars(description = "Vector bucket name; exactly one of this or vector_bucket_arn")]
    pub vector_bucket_name: Option<String>,
    #[serde(default)]
    #[schemars(description = "Vector bucket ARN; exactly one of this or vector_bucket_name")]
    pub vector_bucket_arn: Option<String>,
    #[serde(default)]
    #[schemars(description = "Maximum indexes per page, 1-500")]
    pub max_results: Option<i32>,
    #[serde(default)]
    #[schemars(description = "Token from a previous truncated response")]
    pub next_token: Option<String>,
    #[serde(default)]
    #[schemars(description = "Only indexes whose names begin with this prefix")]
    pub prefix: Option<String>,
}

/// Request payload for deleting a vector index.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteVectorIndexRequest {
    #[serde(default)]
    #[schemars(
        description = "ARN of the index; pass it alone, without the bucket and index names"
    )]
    pub index_arn: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Vector bucket name; pair with index_name, or pass index_arn instead"
    )]
    pub vector_bucket_name: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Name of the index; pair with vector_bucket_name, or pass index_arn instead"
    )]
    pub index_name: Option<String>,
}

/// Request payload for writing a batch of vectors (idempotent per key).
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutVectorsRequest {
    #[serde(default)]
    #[schemars(
        description = "ARN of the index; pass it alone, without the bucket and index names"
    )]
    pub index_arn: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Vector bucket name; pair with index_name, or pass index_arn instead"
    )]
    pub vector_bucket_name: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Name of the index; pair with vector_bucket_name, or pass index_arn instead"
    )]
    pub index_name: Option<String>,
    #[schemars(
        description = "1-500 vectors to write; a repeated key overwrites its vector in place, so the call is idempotent"
    )]
    pub vectors: Vec<PutVectorItem>,
}

/// Request payload for reading vectors by key.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetVectorsRequest {
    #[serde(default)]
    #[schemars(
        description = "ARN of the index; pass it alone, without the bucket and index names"
    )]
    pub index_arn: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Vector bucket name; pair with index_name, or pass index_arn instead"
    )]
    pub vector_bucket_name: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Name of the index; pair with vector_bucket_name, or pass index_arn instead"
    )]
    pub index_name: Option<String>,
    #[schemars(description = "1-100 keys to read")]
    pub keys: Vec<String>,
    #[serde(default)]
    #[schemars(description = "Include the vector data in the answer (default: false)")]
    pub return_data: Option<bool>,
    #[serde(default)]
    #[schemars(description = "Include the metadata in the answer (default: false)")]
    pub return_metadata: Option<bool>,
}

/// Request payload for listing vectors of an index.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListVectorsRequest {
    #[serde(default)]
    #[schemars(
        description = "ARN of the index; pass it alone, without the bucket and index names"
    )]
    pub index_arn: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Vector bucket name; pair with index_name, or pass index_arn instead"
    )]
    pub vector_bucket_name: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Name of the index; pair with vector_bucket_name, or pass index_arn instead"
    )]
    pub index_name: Option<String>,
    #[serde(default)]
    #[schemars(description = "Maximum vectors per page, 1-1000 (default: 500)")]
    pub max_results: Option<i32>,
    #[serde(default)]
    #[schemars(
        description = "Token from a previous truncated response. The next page repeats the first page's request with this token added: the same index, segments and return flags. The result snapshot behind it lives about 900 seconds on RustFS, and a rejected token is reported as invalid or expired"
    )]
    pub next_token: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Include the vector data in the answer (default: false). Asking for the data also needs the s3vectors:GetVectors permission: AWS documents this and answers 403 without it"
    )]
    pub return_data: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Include the metadata in the answer (default: false). Asking for the metadata also needs the s3vectors:GetVectors permission: AWS documents this and answers 403 without it"
    )]
    pub return_metadata: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Number of segments the index's vectors are split into for this listing, 1-16; pass segment_index with it (both together, or neither)"
    )]
    pub segment_count: Option<i32>,
    #[serde(default)]
    #[schemars(description = "The segment to list, 0 to segment_count-1; requires segment_count")]
    pub segment_index: Option<i32>,
}

/// Request payload for deleting vectors by key.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteVectorsRequest {
    #[serde(default)]
    #[schemars(
        description = "ARN of the index; pass it alone, without the bucket and index names"
    )]
    pub index_arn: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Vector bucket name; pair with index_name, or pass index_arn instead"
    )]
    pub vector_bucket_name: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Name of the index; pair with vector_bucket_name, or pass index_arn instead"
    )]
    pub index_name: Option<String>,
    #[schemars(description = "1-500 keys to delete")]
    pub keys: Vec<String>,
}

/// Request payload for a similarity search.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct QueryVectorsRequest {
    #[serde(default)]
    #[schemars(
        description = "ARN of the index; pass it alone, without the bucket and index names"
    )]
    pub index_arn: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Vector bucket name; pair with index_name, or pass index_arn instead"
    )]
    pub vector_bucket_name: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Name of the index; pair with vector_bucket_name, or pass index_arn instead"
    )]
    pub index_name: Option<String>,
    #[schemars(
        description = "The query vector as {\"float32\": [...]}, matching the index dimension, all values finite"
    )]
    pub query_vector: VectorFloat32Data,
    #[schemars(description = "Maximum matches to return, 1-10000")]
    pub top_k: i32,
    #[serde(default)]
    #[schemars(
        description = "Optional metadata filter as a JSON object (part of the server's metadata query language); keys listed as non-filterable cannot be filtered on. A filter also needs the s3vectors:GetVectors permission: AWS documents this and answers AccessDenied without it"
    )]
    pub filter: Option<serde_json::Value>,
    #[serde(default)]
    #[schemars(
        description = "Include the metadata of each match in the answer (default: false). Asking for the metadata also needs the s3vectors:GetVectors permission: AWS documents this and answers AccessDenied without it"
    )]
    pub return_metadata: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Include each match's similarity distance in the answer (default: false; the backend omits every distance unless this is set)"
    )]
    pub return_distance: Option<bool>,
    #[serde(default)]
    #[schemars(
        description = "Opaque token from a previous truncated answer. The next page repeats the first page's request with this token added: the same index, query_vector, top_k, filter and return flags. The token is bound to exactly that request, and a changed argument is rejected like an expired one. The result snapshot behind it lives about 900 seconds on RustFS and several minutes on AWS; writes between the pages are not reflected in it"
    )]
    pub next_token: Option<String>,
}

/// Request payload for listing the tags of a vector bucket or index.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListVectorResourceTagsRequest {
    #[schemars(description = "ARN of the vector bucket or index")]
    pub resource_arn: String,
}

/// Request payload for tagging a vector bucket or index.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TagVectorResourceRequest {
    #[schemars(description = "ARN of the vector bucket or index")]
    pub resource_arn: String,
    #[schemars(
        description = "1-50 tags as key/value pairs (keys ≤128, values ≤256 characters); existing keys are overwritten, others keep theirs"
    )]
    pub tags: std::collections::BTreeMap<String, String>,
}

/// Request payload for removing tags from a vector bucket or index.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct UntagVectorResourceRequest {
    #[schemars(description = "ARN of the vector bucket or index")]
    pub resource_arn: String,
    #[schemars(
        description = "1-50 tag keys to remove (each ≤128 characters); unknown keys are ignored, so the call is idempotent"
    )]
    pub tag_keys: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The selectors stay disjoint: an index call by ARN must not carry the
    /// bucket or index names, and a bucket call carries name or ARN.
    #[test]
    fn test_vector_requests_deserialize_selectors_and_batches() {
        let get: GetVectorBucketRequest = serde_json::from_value(serde_json::json!({
            "vector_bucket_arn": "arn:aws:s3vectors:us-east-1:123456789012:bucket/vec-prod"
        }))
        .unwrap();
        assert!(get.vector_bucket_name.is_none());
        assert!(get.vector_bucket_arn.is_some());

        let put: PutVectorsRequest = serde_json::from_value(serde_json::json!({
            "vector_bucket_name": "vec-prod",
            "index_name": "docs",
            "vectors": [
                {"key": "a", "data": {"float32": [0.25, -1.5]}, "metadata": {"team": "storage"}},
                {"key": "b", "data": {"float32": [1.0]}}
            ]
        }))
        .unwrap();
        assert_eq!(put.vectors.len(), 2);
        assert_eq!(put.vectors[0].data.float32, vec![0.25, -1.5]);
        assert_eq!(
            put.vectors[0].metadata.as_ref().and_then(|m| m.get("team")),
            Some(&serde_json::json!("storage"))
        );
        assert!(put.vectors[1].metadata.is_none());

        let query: QueryVectorsRequest = serde_json::from_value(serde_json::json!({
            "index_arn": "arn:aws:s3vectors:us-east-1:123456789012:index/vec-prod/docs",
            "query_vector": {"float32": [0.1, 0.2]},
            "top_k": 5,
            "filter": {"team": "storage"},
            "next_token": "opaque"
        }))
        .unwrap();
        assert_eq!(query.top_k, 5);
        assert!(query.filter.is_some());
        assert_eq!(query.next_token.as_deref(), Some("opaque"));

        // A float that JSON can carry but f32 cannot still parses; the
        // tools refuse it as non-finite before anything is signed.
        let data: VectorFloat32Data = serde_json::from_str(r#"{"float32": [1e48]}"#).unwrap();
        assert!(!data.float32[0].is_finite());
    }
}
