//! S3/MinIO object storage adapter
//!
//! Uses the `object_store` crate for S3-compatible storage access.
//! Works with both AWS S3 and MinIO out of the box.

use async_trait::async_trait;
use bytes::Bytes;
use object_store::aws::AmazonS3Builder;
use object_store::ObjectStore;
use synthetic_data_core::{
    config::S3Config,
    ports::{ObjectStoragePort, StoragePutResult},
    CoreError, Result,
};

/// S3/MinIO storage implementation of `ObjectStoragePort`
pub struct S3ObjectStorage {
    store: Box<dyn ObjectStore>,
    bucket: String,
}

impl S3ObjectStorage {
    /// Build from an `S3Config`. For MinIO, set `endpoint`, `force_path_style`,
    /// and `allow_http` in the config.
    pub fn from_config(config: &S3Config) -> Result<Self> {
        let bucket = config
            .bucket
            .clone()
            .unwrap_or_else(|| "syngen".to_string());

        let mut builder = AmazonS3Builder::new().with_bucket_name(&bucket);

        if let Some(region) = &config.region {
            builder = builder.with_region(region);
        } else {
            builder = builder.with_region("us-east-1");
        }

        if let Some(endpoint) = &config.endpoint {
            builder = builder.with_endpoint(endpoint);
        }

        if let Some(key) = &config.access_key_id {
            builder = builder.with_access_key_id(key);
        }

        if let Some(secret) = &config.secret_access_key {
            builder = builder.with_secret_access_key(secret);
        }

        if config.force_path_style.unwrap_or(false) {
            builder = builder.with_virtual_hosted_style_request(false);
        }

        if config.allow_http.unwrap_or(false) {
            builder = builder.with_allow_http(true);
        }

        let store = builder.build().map_err(|e| CoreError::Storage {
            message: format!("Failed to build S3 client for bucket '{}': {}", bucket, e),
        })?;

        Ok(Self {
            store: Box::new(store),
            bucket,
        })
    }

    /// Construct directly from an `ObjectStore` implementation (useful for testing)
    pub fn from_store(store: Box<dyn ObjectStore>, bucket: String) -> Self {
        Self { store, bucket }
    }
}

impl std::fmt::Debug for S3ObjectStorage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("S3ObjectStorage")
            .field("bucket", &self.bucket)
            .finish()
    }
}

/// Parse an `s3://bucket/key` URI into (bucket, key).
/// Returns `None` if the URI doesn't start with `s3://`.
pub fn parse_s3_uri(uri: &str) -> Option<(String, String)> {
    let rest = uri.strip_prefix("s3://")?;
    let (bucket, key) = rest.split_once('/').unwrap_or((rest, ""));
    Some((bucket.to_string(), key.to_string()))
}

/// Convert a key string to an `object_store::path::Path`.
fn to_object_path(key: &str) -> object_store::path::Path {
    object_store::path::Path::from(key)
}

#[async_trait]
impl ObjectStoragePort for S3ObjectStorage {
    async fn put(&self, path: &str, data: Vec<u8>) -> Result<StoragePutResult> {
        let key = extract_key(path, &self.bucket);
        let size = data.len() as u64;

        self.store
            .put(&to_object_path(&key), Bytes::from(data).into())
            .await
            .map_err(|e| CoreError::Storage {
                message: format!("S3 PUT s3://{}/{} failed: {}", self.bucket, key, e),
            })?;

        Ok(StoragePutResult {
            path: format!("s3://{}/{}", self.bucket, key),
            size_bytes: size,
        })
    }

    async fn get(&self, path: &str) -> Result<Vec<u8>> {
        let key = extract_key(path, &self.bucket);

        let result =
            self.store
                .get(&to_object_path(&key))
                .await
                .map_err(|e| CoreError::Storage {
                    message: format!("S3 GET s3://{}/{} failed: {}", self.bucket, key, e),
                })?;

        let bytes = result.bytes().await.map_err(|e| CoreError::Storage {
            message: format!("S3 read bytes s3://{}/{} failed: {}", self.bucket, key, e),
        })?;

        Ok(bytes.to_vec())
    }

    async fn exists(&self, path: &str) -> Result<bool> {
        let key = extract_key(path, &self.bucket);

        match self.store.head(&to_object_path(&key)).await {
            Ok(_) => Ok(true),
            Err(object_store::Error::NotFound { .. }) => Ok(false),
            Err(e) => Err(CoreError::Storage {
                message: format!("S3 HEAD s3://{}/{} failed: {}", self.bucket, key, e),
            }),
        }
    }

    async fn delete(&self, path: &str) -> Result<()> {
        let key = extract_key(path, &self.bucket);

        self.store
            .delete(&to_object_path(&key))
            .await
            .map_err(|e| CoreError::Storage {
                message: format!("S3 DELETE s3://{}/{} failed: {}", self.bucket, key, e),
            })?;

        Ok(())
    }

    fn scheme(&self) -> &str {
        "s3"
    }
}

/// Extract the key portion from a path. If the path is a full `s3://bucket/key`
/// URI, strip the bucket prefix. Otherwise, treat the whole string as the key.
fn extract_key(path: &str, _bucket: &str) -> String {
    if let Some((_, key)) = parse_s3_uri(path) {
        key
    } else {
        // Bare key (no scheme) — use as-is
        path.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_s3_uri() {
        let (bucket, key) = parse_s3_uri("s3://my-bucket/path/to/file.json").unwrap();
        assert_eq!(bucket, "my-bucket");
        assert_eq!(key, "path/to/file.json");
    }

    #[test]
    fn test_parse_s3_uri_no_key() {
        let (bucket, key) = parse_s3_uri("s3://my-bucket").unwrap();
        assert_eq!(bucket, "my-bucket");
        assert_eq!(key, "");
    }

    #[test]
    fn test_parse_s3_uri_not_s3() {
        assert!(parse_s3_uri("file:///tmp/test").is_none());
        assert!(parse_s3_uri("/tmp/test").is_none());
    }

    #[test]
    fn test_extract_key_with_uri() {
        assert_eq!(
            extract_key("s3://bucket/data/file.json", "bucket"),
            "data/file.json"
        );
    }

    #[test]
    fn test_extract_key_bare() {
        assert_eq!(extract_key("data/file.json", "bucket"), "data/file.json");
    }
}
