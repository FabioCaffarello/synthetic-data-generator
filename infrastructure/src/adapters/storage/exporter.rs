//! Storage-backed exporter decorator
//!
//! Wraps any `DataExporterPort` to support remote destinations (S3/MinIO).
//! For local paths, delegates directly to the inner exporter.
//! For S3 paths, exports to a temporary directory, then uploads the results.

use async_trait::async_trait;
use std::sync::Arc;
use synthetic_data_core::{
    domain::DataSet,
    ports::{DataExporterPort, ExportResult, ObjectStoragePort},
    CoreError, Result,
};

/// Decorator that adds remote storage support to any `DataExporterPort`.
///
/// The inner exporter always writes to local filesystem. For remote paths
/// (e.g., `s3://`), this decorator:
/// 1. Creates a temporary directory
/// 2. Calls the inner exporter with a local temp path
/// 3. Reads the produced files
/// 4. Uploads them via the `ObjectStoragePort`
/// 5. Returns `ExportResult` with the remote paths
pub struct StorageBackedExporter {
    inner: Arc<dyn DataExporterPort>,
    storage: Arc<dyn ObjectStoragePort>,
}

impl StorageBackedExporter {
    pub fn new(inner: Arc<dyn DataExporterPort>, storage: Arc<dyn ObjectStoragePort>) -> Self {
        Self { inner, storage }
    }
}

#[async_trait]
impl DataExporterPort for StorageBackedExporter {
    async fn export_dataset(&self, dataset: &DataSet, output_path: &str) -> Result<ExportResult> {
        if self.storage.scheme() == "file" {
            // Local path — delegate directly
            return self.inner.export_dataset(dataset, output_path).await;
        }

        // Remote path — export to temp, then upload
        self.export_via_staging(dataset, output_path, None).await
    }

    async fn export_with_schema(
        &self,
        dataset: &DataSet,
        output_path: &str,
        schema_path: Option<&str>,
    ) -> Result<ExportResult> {
        if self.storage.scheme() == "file" {
            return self
                .inner
                .export_with_schema(dataset, output_path, schema_path)
                .await;
        }

        self.export_via_staging(dataset, output_path, schema_path)
            .await
    }
}

impl StorageBackedExporter {
    /// Export to a temp dir, then upload all produced files to remote storage.
    async fn export_via_staging(
        &self,
        dataset: &DataSet,
        remote_data_path: &str,
        remote_schema_path: Option<&str>,
    ) -> Result<ExportResult> {
        // Create temporary staging directory
        let staging_dir = tempfile::tempdir().map_err(|e| CoreError::Storage {
            message: format!("Failed to create staging directory: {}", e),
        })?;

        // Derive a local filename from the remote path
        let filename = remote_data_path.rsplit('/').next().unwrap_or("data");
        let local_data_path = staging_dir.path().join(filename);
        let local_data_str = local_data_path.to_string_lossy().to_string();

        // Local schema path for staging
        let local_schema_path = if let Some(rsp) = remote_schema_path {
            let schema_filename = rsp.rsplit('/').next().unwrap_or("schema.json");
            Some(
                staging_dir
                    .path()
                    .join(schema_filename)
                    .to_string_lossy()
                    .to_string(),
            )
        } else {
            None
        };

        // Run the inner exporter against local staging paths
        let local_result = self
            .inner
            .export_with_schema(dataset, &local_data_str, local_schema_path.as_deref())
            .await?;

        // Upload data file
        let data_bytes =
            std::fs::read(&local_result.data_path).map_err(|e| CoreError::Storage {
                message: format!(
                    "Failed to read staged data file {}: {}",
                    local_result.data_path, e
                ),
            })?;

        let data_put = self.storage.put(remote_data_path, data_bytes).await?;

        // Upload schema file
        let schema_bytes =
            std::fs::read(&local_result.schema_path).map_err(|e| CoreError::Storage {
                message: format!(
                    "Failed to read staged schema file {}: {}",
                    local_result.schema_path, e
                ),
            })?;

        // Derive remote schema path if not explicitly provided
        let final_remote_schema = if let Some(rsp) = remote_schema_path {
            rsp.to_string()
        } else {
            // Mirror what the exporter chose (e.g., data.json → data.schema.json)
            let local_schema_filename = local_result
                .schema_path
                .rsplit('/')
                .next()
                .unwrap_or("schema.json");
            // Replace the data filename in the remote path with the schema filename
            if let Some(prefix) = remote_data_path.rsplit_once('/') {
                format!("{}/{}", prefix.0, local_schema_filename)
            } else {
                local_schema_filename.to_string()
            }
        };

        let schema_put = self.storage.put(&final_remote_schema, schema_bytes).await?;

        Ok(ExportResult {
            data_path: data_put.path,
            schema_path: schema_put.path,
            row_count: local_result.row_count,
            file_size_bytes: local_result.file_size_bytes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::storage::local::LocalFileStorage;
    use crate::capabilities::exporters::json::JsonExporter;
    use synthetic_data_core::domain::*;

    #[tokio::test]
    async fn test_local_passthrough() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path().join("test.json");

        let exporter = StorageBackedExporter::new(
            Arc::new(JsonExporter::new(true)),
            Arc::new(LocalFileStorage::new()),
        );

        let (dataset, _ctx) = make_test_dataset();

        let result = exporter
            .export_dataset(&dataset, output.to_str().unwrap())
            .await
            .unwrap();

        assert_eq!(result.row_count, 2);
        assert!(std::path::Path::new(&result.data_path).exists());
        assert!(std::path::Path::new(&result.schema_path).exists());
    }

    fn make_test_dataset() -> (DataSet, GenerationContext) {
        let mut schema = DataSchema::new("test".to_string(), "1.0".to_string());
        schema
            .add_field(FieldDefinition {
                name: "id".to_string(),
                field_type: FieldType::Integer {
                    min: None,
                    max: None,
                },
                constraints: vec![],
                required: true,
                default: None,
                description: None,
            })
            .unwrap();

        let ctx = GenerationContext::from_schema(&schema);
        let mut dataset = DataSet::new("test".to_string(), schema);

        for i in 0..2 {
            let mut row = DataRow::new();
            row.set_field("id".to_string(), DataValue::Integer(i), Some(&ctx));
            dataset.add_row(row).unwrap();
        }

        (dataset, ctx)
    }
}
