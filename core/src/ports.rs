//! Port interfaces following Clean Architecture principles
//!
//! Ports define the interfaces between the domain layer and the outside world.
//! They are implemented by adapters in the infrastructure layer.

use crate::{domain::*, Result};
use async_trait::async_trait;
use futures::Stream;
use std::pin::Pin;

/// Data generator port - generates synthetic data based on specifications
///
/// This trait defines the interface for generating synthetic data.
/// Implementations should be provided by the infrastructure layer.
///
/// # Thread Safety
///
/// Implementations must be `Send + Sync` to be used in multi-threaded contexts.
#[async_trait]
pub trait DataGeneratorPort: Send + Sync {
    /// Generate a single value based on field definition
    ///
    /// # Arguments
    ///
    /// * `field` - The field definition specifying how to generate the value
    ///
    /// # Returns
    ///
    /// A generated `DataValue` matching the field definition
    async fn generate_value(&self, field: &FieldDefinition) -> Result<DataValue>;

    /// Generate multiple values efficiently
    ///
    /// This method should be optimized for batch generation.
    ///
    /// # Arguments
    ///
    /// * `field` - The field definition
    /// * `count` - Number of values to generate
    ///
    /// # Returns
    ///
    /// A vector of generated values
    async fn generate_values(
        &self,
        field: &FieldDefinition,
        count: usize,
    ) -> Result<Vec<DataValue>>;

    /// Generate a complete row based on schema
    ///
    /// Generates all fields in the schema according to their definitions.
    ///
    /// # Arguments
    ///
    /// * `schema` - The schema defining the row structure
    ///
    /// # Returns
    ///
    /// A complete `DataRow` with all fields generated
    async fn generate_row(&self, schema: &DataSchema) -> Result<DataRow>;

    /// Generate multiple rows efficiently
    ///
    /// This method should be optimized for batch generation and may use parallelism.
    ///
    /// # Arguments
    ///
    /// * `schema` - The schema defining the row structure
    /// * `count` - Number of rows to generate
    ///
    /// # Returns
    ///
    /// A vector of generated rows
    async fn generate_rows(&self, schema: &DataSchema, count: usize) -> Result<Vec<DataRow>>;

    /// Generate rows as a stream of batches for memory-bounded streaming
    ///
    /// Returns a `Stream` that yields batches of rows. Memory usage is bounded
    /// to approximately `batch_size * row_size` regardless of total count.
    ///
    /// # Arguments
    ///
    /// * `schema` - The schema defining the row structure
    /// * `count` - Total number of rows to generate
    /// * `batch_size` - Number of rows per batch
    async fn generate_rows_stream(
        &self,
        schema: &DataSchema,
        count: usize,
        batch_size: usize,
    ) -> Result<Pin<Box<dyn Stream<Item = Result<Vec<DataRow>>> + Send>>>;
}

/// Data validation port - validates data against schemas and business rules.
///
/// **\[NOT IMPLEMENTED\]** No adapter implements this trait. The `ValidationConfig` YAML
/// section is parsed but has no effect. Field-level validation exists in
/// `FieldConstraint::validate()` but is separate from this port.
#[async_trait]
pub trait DataValidatorPort: Send + Sync {
    /// Validate a single value against field definition
    async fn validate_value(&self, value: &DataValue, field: &FieldDefinition) -> Result<bool>;

    /// Validate a row against schema
    async fn validate_row(&self, row: &DataRow, schema: &DataSchema) -> Result<Vec<String>>;

    /// Validate an entire dataset
    async fn validate_dataset(&self, dataset: &DataSet) -> Result<QualityReport>;
}

/// Data exporter port - exports datasets to various formats
///
/// This trait defines the interface for exporting generated data.
/// All exporters MUST generate and include JSON Schema with the exported data.
///
/// # Thread Safety
///
/// Implementations must be `Send + Sync` to be used in multi-threaded contexts.
#[async_trait]
pub trait DataExporterPort: Send + Sync {
    /// Export a dataset to a file or stream
    ///
    /// # Arguments
    ///
    /// * `dataset` - The dataset to export
    /// * `output_path` - Path where the data should be written
    ///
    /// # Returns
    ///
    /// Path to the exported data file and path to the JSON Schema file
    async fn export_dataset(&self, dataset: &DataSet, output_path: &str) -> Result<ExportResult>;

    /// Export dataset with explicit JSON Schema output path
    ///
    /// # Arguments
    ///
    /// * `dataset` - The dataset to export
    /// * `output_path` - Path where the data should be written
    /// * `schema_path` - Path where the JSON Schema should be written
    ///
    /// # Returns
    ///
    /// Path to the exported data file and path to the JSON Schema file
    async fn export_with_schema(
        &self,
        dataset: &DataSet,
        output_path: &str,
        schema_path: Option<&str>,
    ) -> Result<ExportResult>;
}

/// Result of an export operation
#[derive(Debug, Clone)]
pub struct ExportResult {
    /// Path to the exported data file
    pub data_path: String,
    /// Path to the JSON Schema file
    pub schema_path: String,
    /// Number of rows exported
    pub row_count: usize,
    /// File size in bytes
    pub file_size_bytes: u64,
}

/// Streaming sink port - pushes generated data to external consumers
///
/// Implementations handle the lifecycle of streaming sessions including
/// session management, backpressure, and delivery guarantees.
#[async_trait]
pub trait StreamingSinkPort: Send + Sync {
    /// Start a new streaming session
    async fn start_session(&self, config: StreamConfig) -> Result<StreamSession>;

    /// Send a batch of rows to connected consumers
    async fn send_batch(
        &self,
        session_id: uuid::Uuid,
        rows: Vec<DataRow>,
        schema: &DataSchema,
    ) -> Result<StreamSendResult>;

    /// End a streaming session, draining any pending data
    async fn end_session(&self, session_id: uuid::Uuid) -> Result<StreamSessionSummary>;

    /// Check if the sink is healthy and ready to accept data
    async fn health_check(&self) -> Result<bool>;
}

/// Configuration for a streaming session
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct StreamConfig {
    /// Schema for the data being streamed
    pub schema: DataSchema,
    /// Rate limiting configuration
    pub rate_limit: Option<RateLimit>,
    /// Number of rows per batch
    pub batch_size: usize,
    /// Wire format for serialization
    pub format: StreamFormat,
    /// How to handle slow consumers
    pub backpressure: BackpressureStrategy,
}

/// Wire format for streaming
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum StreamFormat {
    Json,
    JsonLines,
    Binary,
}

/// Strategy for handling backpressure from slow consumers
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum BackpressureStrategy {
    /// Block the generator until the consumer catches up
    Block,
    /// Drop excess rows when buffer is full
    Drop { max_buffer: usize },
    /// Sample rows at a given ratio when under pressure
    Sample { ratio: f64 },
}

/// Rate limiting for streaming delivery
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RateLimit {
    /// Maximum rows delivered per second
    pub rows_per_second: usize,
    /// Burst size (token bucket)
    pub burst_size: Option<usize>,
}

/// An active streaming session
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct StreamSession {
    /// Unique session identifier
    pub id: uuid::Uuid,
    /// When the session was started
    pub started_at: chrono::DateTime<chrono::Utc>,
    /// Configuration used for this session
    pub config: StreamConfig,
}

/// Result of sending a batch of rows
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct StreamSendResult {
    /// Number of rows successfully sent
    pub rows_sent: usize,
    /// Number of rows dropped due to backpressure
    pub rows_dropped: usize,
    /// Latency of the send operation in milliseconds
    pub latency_ms: u64,
}

/// Summary when a streaming session ends
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct StreamSessionSummary {
    /// The session that ended
    pub session_id: uuid::Uuid,
    /// Total rows delivered during the session
    pub total_rows: usize,
    /// Total session duration in milliseconds
    pub duration_ms: u64,
}

/// Object storage port - abstracts reading/writing to any storage backend
///
/// Implementations provide access to local filesystem, S3/MinIO, GCS, etc.
/// This separates "what format" (exporter) from "where it goes" (storage).
#[async_trait]
pub trait ObjectStoragePort: Send + Sync {
    /// Write data to the given path
    async fn put(&self, path: &str, data: Vec<u8>) -> Result<StoragePutResult>;

    /// Read data from the given path
    async fn get(&self, path: &str) -> Result<Vec<u8>>;

    /// Check if a path exists
    async fn exists(&self, path: &str) -> Result<bool>;

    /// Delete the object at the given path
    async fn delete(&self, path: &str) -> Result<()>;

    /// Return the storage scheme (e.g., "file", "s3")
    fn scheme(&self) -> &str;
}

/// Result of a storage put operation
#[derive(Debug, Clone)]
pub struct StoragePutResult {
    /// Final path where data was written
    pub path: String,
    /// Size in bytes
    pub size_bytes: u64,
}

/// Repository port for persisting schemas and datasets.
///
/// **\[NOT IMPLEMENTED\]** No adapter implements this trait. Generated data flows
/// directly from generator to exporter without intermediate persistence.
///
/// # Thread Safety
///
/// Implementations must be `Send + Sync` to be used in multi-threaded contexts.
#[async_trait]
pub trait RepositoryPort: Send + Sync {
    /// Schema operations
    async fn save_schema(&self, schema: &DataSchema) -> Result<()>;
    async fn load_schema(&self, id: uuid::Uuid) -> Result<Option<DataSchema>>;
    async fn delete_schema(&self, id: uuid::Uuid) -> Result<()>;
    async fn list_schemas(&self) -> Result<Vec<DataSchema>>;

    /// Dataset operations
    async fn save_dataset(&self, dataset: &DataSet) -> Result<()>;
    async fn load_dataset(&self, id: uuid::Uuid) -> Result<Option<DataSet>>;
    async fn delete_dataset(&self, id: uuid::Uuid) -> Result<()>;
    async fn list_datasets(&self) -> Result<Vec<DataSet>>;

    /// Batch operations for performance
    async fn save_rows(&self, dataset_id: uuid::Uuid, rows: &[DataRow]) -> Result<()>;
    async fn load_rows(
        &self,
        dataset_id: uuid::Uuid,
        limit: Option<usize>,
        offset: Option<usize>,
    ) -> Result<Vec<DataRow>>;
}

/// Configuration port for loading settings and parameters.
///
/// **\[NOT IMPLEMENTED\]** Config loading is done directly via `parse_from_file()`
/// in `ServiceContainer`, bypassing this port entirely.
pub trait ConfigurationPort: Send + Sync {
    /// Load configuration from various sources
    fn load_config(&self) -> Result<GenerationConfig>;

    /// Validate configuration
    fn validate_config(&self, config: &GenerationConfig) -> Result<()>;

    /// Get default configuration
    fn default_config(&self) -> GenerationConfig;
}

/// Metrics and monitoring port.
///
/// `PrometheusMetrics` implements this trait and is wired into
/// `ServiceContainer` to collect generation and export statistics.
#[async_trait]
pub trait MetricsPort: Send + Sync {
    /// Record generation metrics
    async fn record_generation_time(&self, duration_ms: u64, rows_generated: usize);

    /// Record validation metrics
    async fn record_validation_result(&self, success: bool, errors_found: usize);

    /// Record export metrics
    async fn record_export_operation(&self, format: &str, size_bytes: usize, duration_ms: u64);

    /// Get performance statistics
    async fn get_performance_stats(&self) -> Result<PerformanceStats>;
}

/// Performance statistics
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PerformanceStats {
    /// Average generation time per row in milliseconds
    pub avg_generation_time_per_row_ms: f64,

    /// Total rows generated
    pub total_rows_generated: usize,

    /// Total validation operations
    pub total_validations: usize,

    /// Validation success rate
    pub validation_success_rate: f64,

    /// Export operations count
    pub export_operations: usize,

    /// Average export speed in MB/s
    pub avg_export_speed_mbps: f64,
}

/// Generation configuration
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct GenerationConfig {
    /// Maximum memory usage in bytes
    pub max_memory_bytes: usize,

    /// Number of worker threads
    pub worker_threads: usize,

    /// Batch size for generation
    pub batch_size: usize,

    /// Enable validation during generation
    pub enable_validation: bool,

    /// Random seed for reproducible generation
    pub random_seed: Option<u64>,

    /// Quality thresholds
    pub quality_thresholds: QualityThresholds,

    /// Export settings
    pub export_settings: ExportSettings,
}

/// Quality validation thresholds
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct QualityThresholds {
    /// Minimum overall quality score (0.0 to 1.0)
    pub min_quality_score: f64,

    /// Maximum null percentage allowed
    pub max_null_percentage: f64,

    /// Minimum type consistency required
    pub min_type_consistency: f64,

    /// Maximum constraint violations allowed
    pub max_constraint_violations: usize,
}

/// Export format settings
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ExportSettings {
    /// Default export format
    pub default_format: String,

    /// CSV specific settings
    pub csv_delimiter: String,

    /// JSON formatting options
    pub json_pretty_print: bool,

    /// Compression settings
    pub enable_compression: bool,

    /// Maximum file size before splitting
    pub max_file_size_bytes: usize,
}

impl Default for GenerationConfig {
    fn default() -> Self {
        Self {
            max_memory_bytes: 1024 * 1024 * 1024, // 1GB
            worker_threads: num_cpus::get(),
            batch_size: 1000,
            enable_validation: true,
            random_seed: None,
            quality_thresholds: QualityThresholds {
                min_quality_score: 0.8,
                max_null_percentage: 0.1,
                min_type_consistency: 0.95,
                max_constraint_violations: 10,
            },
            export_settings: ExportSettings {
                default_format: "csv".to_string(),
                csv_delimiter: ",".to_string(),
                json_pretty_print: true,
                enable_compression: false,
                max_file_size_bytes: 100 * 1024 * 1024, // 100MB
            },
        }
    }
}

impl GenerationConfig {
    /// Validate configuration values and return errors if invalid
    ///
    /// # Returns
    ///
    /// `Ok(())` if configuration is valid, `Err(CoreError)` with validation messages if invalid
    ///
    /// # Example
    ///
    /// ```rust
    /// use synthetic_data_core::ports::*;
    ///
    /// let mut config = GenerationConfig::default();
    /// config.max_memory_bytes = 0; // Invalid
    ///
    /// if let Err(e) = config.validate() {
    ///     println!("Configuration error: {}", e);
    /// }
    /// ```
    pub fn validate(&self) -> crate::Result<()> {
        // Validate memory limits
        if self.max_memory_bytes == 0 {
            return Err(crate::CoreError::Configuration {
                message: "max_memory_bytes must be greater than 0".to_string(),
            });
        }

        if self.max_memory_bytes > 1024 * 1024 * 1024 * 1024 {
            // 1TB
            return Err(crate::CoreError::Configuration {
                message: "max_memory_bytes exceeds maximum allowed (1TB)".to_string(),
            });
        }

        // Validate thread count
        if self.worker_threads == 0 {
            return Err(crate::CoreError::Configuration {
                message: "worker_threads must be greater than 0".to_string(),
            });
        }

        if self.worker_threads > 128 {
            return Err(crate::CoreError::Configuration {
                message: "worker_threads exceeds maximum allowed (128)".to_string(),
            });
        }

        // Validate batch size
        if self.batch_size == 0 {
            return Err(crate::CoreError::Configuration {
                message: "batch_size must be greater than 0".to_string(),
            });
        }

        if self.batch_size > 1_000_000 {
            return Err(crate::CoreError::Configuration {
                message: "batch_size exceeds maximum allowed (1,000,000)".to_string(),
            });
        }

        // Validate quality thresholds
        if self.quality_thresholds.min_quality_score < 0.0
            || self.quality_thresholds.min_quality_score > 1.0
        {
            return Err(crate::CoreError::Configuration {
                message: "min_quality_score must be between 0.0 and 1.0".to_string(),
            });
        }

        if self.quality_thresholds.max_null_percentage < 0.0
            || self.quality_thresholds.max_null_percentage > 1.0
        {
            return Err(crate::CoreError::Configuration {
                message: "max_null_percentage must be between 0.0 and 1.0".to_string(),
            });
        }

        if self.quality_thresholds.min_type_consistency < 0.0
            || self.quality_thresholds.min_type_consistency > 1.0
        {
            return Err(crate::CoreError::Configuration {
                message: "min_type_consistency must be between 0.0 and 1.0".to_string(),
            });
        }

        // Validate export settings
        if self.export_settings.csv_delimiter.is_empty() {
            return Err(crate::CoreError::Configuration {
                message: "csv_delimiter cannot be empty".to_string(),
            });
        }

        if self.export_settings.max_file_size_bytes == 0 {
            return Err(crate::CoreError::Configuration {
                message: "max_file_size_bytes must be greater than 0".to_string(),
            });
        }

        Ok(())
    }

    /// Create a validated configuration with safe defaults
    ///
    /// This method creates a default configuration and validates it,
    /// ensuring it's safe to use.
    pub fn validated_default() -> crate::Result<Self> {
        let config = Self::default();
        config.validate()?;
        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_validation_success() {
        let config = GenerationConfig::default();
        assert!(config.validate().is_ok());
    }

    #[test]
    fn test_config_validation_invalid_memory() {
        let config = GenerationConfig {
            max_memory_bytes: 0,
            ..Default::default()
        };
        assert!(config.validate().is_err());

        let config = GenerationConfig {
            max_memory_bytes: 1024 * 1024 * 1024 * 1024 + 1,
            ..Default::default()
        }; // > 1TB
        assert!(config.validate().is_err());
    }

    #[test]
    fn test_config_validation_invalid_threads() {
        let config = GenerationConfig {
            worker_threads: 0,
            ..Default::default()
        };
        assert!(config.validate().is_err());

        let config = GenerationConfig {
            worker_threads: 129,
            ..Default::default()
        }; // > 128
        assert!(config.validate().is_err());
    }

    #[test]
    fn test_config_validation_invalid_batch_size() {
        let config = GenerationConfig {
            batch_size: 0,
            ..Default::default()
        };
        assert!(config.validate().is_err());

        let config = GenerationConfig {
            batch_size: 1_000_001,
            ..Default::default()
        }; // > 1M
        assert!(config.validate().is_err());
    }

    #[test]
    fn test_config_validation_invalid_quality_thresholds() {
        let mut config = GenerationConfig::default();
        config.quality_thresholds.min_quality_score = -0.1;
        assert!(config.validate().is_err());

        config.quality_thresholds.min_quality_score = 1.1;
        assert!(config.validate().is_err());

        config.quality_thresholds.min_quality_score = 0.8; // Reset
        config.quality_thresholds.max_null_percentage = -0.1;
        assert!(config.validate().is_err());

        config.quality_thresholds.max_null_percentage = 1.1;
        assert!(config.validate().is_err());
    }

    #[test]
    fn test_config_validation_invalid_export_settings() {
        let mut config = GenerationConfig::default();
        config.export_settings.csv_delimiter = String::new();
        assert!(config.validate().is_err());

        config.export_settings.csv_delimiter = ",".to_string(); // Reset
        config.export_settings.max_file_size_bytes = 0;
        assert!(config.validate().is_err());
    }

    #[test]
    fn test_validated_default() {
        let config = GenerationConfig::validated_default();
        assert!(config.is_ok());
    }
}
