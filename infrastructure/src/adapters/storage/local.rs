//! Local filesystem storage adapter

use async_trait::async_trait;
use std::path::Path;
use synthetic_data_core::{
    ports::{ObjectStoragePort, StoragePutResult},
    CoreError, Result,
};

/// Local filesystem implementation of `ObjectStoragePort`
pub struct LocalFileStorage;

impl LocalFileStorage {
    pub fn new() -> Self {
        Self
    }
}

impl Default for LocalFileStorage {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ObjectStoragePort for LocalFileStorage {
    async fn put(&self, path: &str, data: Vec<u8>) -> Result<StoragePutResult> {
        let path = strip_file_scheme(path);

        // Ensure parent directory exists
        if let Some(parent) = Path::new(path).parent() {
            std::fs::create_dir_all(parent).map_err(|e| CoreError::Storage {
                message: format!("Failed to create directory {}: {}", parent.display(), e),
            })?;
        }

        let size = data.len() as u64;
        std::fs::write(path, &data).map_err(|e| CoreError::Storage {
            message: format!("Failed to write {}: {}", path, e),
        })?;

        Ok(StoragePutResult {
            path: path.to_string(),
            size_bytes: size,
        })
    }

    async fn get(&self, path: &str) -> Result<Vec<u8>> {
        let path = strip_file_scheme(path);
        std::fs::read(path).map_err(|e| CoreError::Storage {
            message: format!("Failed to read {}: {}", path, e),
        })
    }

    async fn exists(&self, path: &str) -> Result<bool> {
        let path = strip_file_scheme(path);
        Ok(Path::new(path).exists())
    }

    async fn delete(&self, path: &str) -> Result<()> {
        let path = strip_file_scheme(path);
        if Path::new(path).exists() {
            std::fs::remove_file(path).map_err(|e| CoreError::Storage {
                message: format!("Failed to delete {}: {}", path, e),
            })?;
        }
        Ok(())
    }

    fn scheme(&self) -> &str {
        "file"
    }
}

/// Strip `file://` prefix if present
fn strip_file_scheme(path: &str) -> &str {
    path.strip_prefix("file://").unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_put_get_delete() {
        let storage = LocalFileStorage::new();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.txt");
        let path_str = path.to_str().unwrap();

        // Put
        let result = storage
            .put(path_str, b"hello world".to_vec())
            .await
            .unwrap();
        assert_eq!(result.size_bytes, 11);

        // Exists
        assert!(storage.exists(path_str).await.unwrap());

        // Get
        let data = storage.get(path_str).await.unwrap();
        assert_eq!(data, b"hello world");

        // Delete
        storage.delete(path_str).await.unwrap();
        assert!(!storage.exists(path_str).await.unwrap());
    }

    #[tokio::test]
    async fn test_put_creates_parent_dirs() {
        let storage = LocalFileStorage::new();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a/b/c/test.txt");
        let path_str = path.to_str().unwrap();

        storage.put(path_str, b"nested".to_vec()).await.unwrap();
        assert!(storage.exists(path_str).await.unwrap());
    }

    #[tokio::test]
    async fn test_file_scheme_stripped() {
        let storage = LocalFileStorage::new();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("scheme_test.txt");
        let uri = format!("file://{}", path.to_str().unwrap());

        storage.put(&uri, b"via scheme".to_vec()).await.unwrap();
        assert!(path.exists());
    }

    #[test]
    fn test_scheme() {
        assert_eq!(LocalFileStorage::new().scheme(), "file");
    }
}
