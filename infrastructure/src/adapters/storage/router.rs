//! URI-based storage routing
//!
//! Dispatches storage operations to the correct backend based on URI scheme:
//! - `s3://bucket/key` → S3ObjectStorage
//! - `file:///path` or relative/absolute paths → LocalFileStorage

use std::sync::Arc;
use synthetic_data_core::{config::S3Config, ports::ObjectStoragePort, CoreError, Result};

use super::local::LocalFileStorage;
use super::s3::S3ObjectStorage;

/// Routes storage operations to the correct backend based on URI scheme.
///
/// Holds a local storage backend (always available) and an optional S3 backend
/// (configured when S3Config is provided).
pub struct StorageRouter {
    local: Arc<LocalFileStorage>,
    s3: Option<Arc<S3ObjectStorage>>,
}

impl StorageRouter {
    /// Create a router with only local storage.
    pub fn local_only() -> Self {
        Self {
            local: Arc::new(LocalFileStorage::new()),
            s3: None,
        }
    }

    /// Create a router with local + S3 storage.
    pub fn with_s3(s3_config: &S3Config) -> Result<Self> {
        let s3 = S3ObjectStorage::from_config(s3_config)?;
        Ok(Self {
            local: Arc::new(LocalFileStorage::new()),
            s3: Some(Arc::new(s3)),
        })
    }

    /// Resolve which storage backend to use for a given path.
    pub fn resolve(&self, path: &str) -> Result<Arc<dyn ObjectStoragePort>> {
        if path.starts_with("s3://") {
            match &self.s3 {
                Some(s3) => Ok(s3.clone()),
                None => Err(CoreError::Storage {
                    message: format!(
                        "S3 path '{}' used but no S3 storage configured. \
                         Add integration.s3 section to your config.",
                        path
                    ),
                }),
            }
        } else {
            Ok(self.local.clone())
        }
    }

    /// Check whether a path targets a remote storage backend.
    pub fn is_remote(path: &str) -> bool {
        path.starts_with("s3://")
    }
}

/// Convenience: build a `StorageRouter` from an optional `S3Config`.
/// If S3 is configured and enabled, includes the S3 backend.
pub fn build_router(s3_config: Option<&S3Config>) -> Result<StorageRouter> {
    match s3_config {
        Some(cfg) if cfg.enabled.unwrap_or(false) => StorageRouter::with_s3(cfg),
        _ => Ok(StorageRouter::local_only()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_local_only_resolves_local_paths() {
        let router = StorageRouter::local_only();
        let storage = router.resolve("output/test.json").unwrap();
        assert_eq!(storage.scheme(), "file");
    }

    #[test]
    fn test_local_only_rejects_s3_paths() {
        let router = StorageRouter::local_only();
        let result = router.resolve("s3://bucket/key");
        assert!(result.is_err());
    }

    #[test]
    fn test_is_remote() {
        assert!(StorageRouter::is_remote("s3://bucket/key"));
        assert!(!StorageRouter::is_remote("output/test.json"));
        assert!(!StorageRouter::is_remote("file:///tmp/test.json"));
        assert!(!StorageRouter::is_remote("/absolute/path.json"));
    }

    #[test]
    fn test_build_router_no_config() {
        let router = build_router(None).unwrap();
        assert!(router.resolve("s3://bucket/key").is_err());
        assert!(router.resolve("test.json").is_ok());
    }

    #[test]
    fn test_build_router_disabled_s3() {
        let config = S3Config {
            enabled: Some(false),
            bucket: Some("test".into()),
            region: None,
            endpoint: None,
            access_key_id: None,
            secret_access_key: None,
            force_path_style: None,
            allow_http: None,
        };
        let router = build_router(Some(&config)).unwrap();
        assert!(router.resolve("s3://bucket/key").is_err());
    }

    #[test]
    fn test_build_router_enabled_s3() {
        let config = S3Config {
            enabled: Some(true),
            bucket: Some("syngen".into()),
            region: Some("us-east-1".into()),
            endpoint: Some("http://localhost:9000".into()),
            access_key_id: Some("minioadmin".into()),
            secret_access_key: Some("minioadmin".into()),
            force_path_style: Some(true),
            allow_http: Some(true),
        };
        let router = build_router(Some(&config)).unwrap();
        let storage = router.resolve("s3://syngen/data.json").unwrap();
        assert_eq!(storage.scheme(), "s3");
    }
}
