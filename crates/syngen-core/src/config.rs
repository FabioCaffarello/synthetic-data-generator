//! Configuration domain models for YAML-based configuration
//!
//! This module defines the structure for parsing and validating YAML configuration files
//! that control all aspects of synthetic data generation.

use crate::{CoreError, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Top-level configuration structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerationConfig {
    /// Configuration version
    pub version: String,

    /// Metadata about the configuration
    pub metadata: Option<ConfigMetadata>,

    /// Generation settings
    pub generation: GenerationSettings,

    /// Schema definitions
    pub schemas: Vec<SchemaConfig>,

    /// Export configuration
    pub export: Option<ExportConfig>,

    /// Validation configuration
    pub validation: Option<ValidationConfig>,

    /// Integration settings
    pub integration: Option<IntegrationConfig>,

    /// Plugin configuration (optional — when absent, built-in defaults are used)
    pub plugins: Option<PluginsConfig>,
}

/// Plugin configuration section.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PluginsConfig {
    /// Transform plugins to apply between generation and export.
    pub transforms: Option<Vec<TransformPluginConfig>>,
}

/// Configuration for a single transform plugin.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransformPluginConfig {
    /// Transform plugin name (must match a registered transform).
    pub name: String,
    /// Plugin-specific options.
    pub options: Option<HashMap<String, serde_json::Value>>,
}

/// Metadata about the configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigMetadata {
    /// Configuration name
    pub name: Option<String>,

    /// Description
    pub description: Option<String>,

    /// Author
    pub author: Option<String>,

    /// Tags for categorization
    pub tags: Option<Vec<String>>,
}

/// Generation settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerationSettings {
    /// Random seed for reproducibility
    pub seed: Option<u64>,

    /// Number of rows to generate
    pub row_count: usize,

    /// Batch size for processing
    pub batch_size: Option<usize>,

    /// Parallelism settings for row assembly in the generation pipeline.
    /// When enabled, row assembly uses a rayon thread pool with configurable thread count.
    /// When absent or disabled, row assembly defaults to parallel with the global rayon pool.
    pub parallelism: Option<ParallelismConfig>,

    /// \[RESERVED\] Memory settings — parsed but not yet enforced.
    /// Values are accepted for forward compatibility but do not affect behavior.
    pub memory: Option<MemoryConfig>,

    /// \[RESERVED\] Streaming mode flag — only used by init templates, not by the generation pipeline.
    pub streaming: Option<bool>,

    /// \[RESERVED\] Generation rate (rows/sec) — only used by init templates, not enforced at runtime.
    pub rate: Option<usize>,
}

/// Parallelism configuration for row assembly in the generation pipeline.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParallelismConfig {
    /// Whether parallelism is enabled
    pub enabled: bool,

    /// Number of threads
    pub threads: Option<usize>,
}

/// \[RESERVED\] Memory configuration — parsed for forward compatibility but not enforced.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryConfig {
    /// Maximum memory in bytes
    pub max_bytes: Option<usize>,

    /// Memory strategy: "streaming" or "in-memory"
    pub strategy: Option<String>,
}

/// Schema configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchemaConfig {
    /// Schema name
    pub name: String,

    /// Schema version
    pub version: Option<String>,

    /// Field definitions
    pub fields: Vec<FieldConfig>,

    /// Schema dependencies
    pub dependencies: Option<Vec<SchemaDependency>>,

    /// \[RESERVED\] Schema-level constraints — parsed but not enforced during generation.
    /// Unique and ForeignKey constraints are accepted for forward compatibility only.
    pub constraints: Option<Vec<SchemaConstraintConfig>>,

    /// Correlation definitions between fields.
    /// Supported types: linear, categorical, derived.
    /// Wired into the generation pipeline via CorrelationEngine.
    pub correlations: Option<Vec<CorrelationConfig>>,

    /// \[RESERVED\] Temporal pattern configuration — parsed but not applied during generation.
    /// Converter functions exist but are not wired into the main pipeline.
    pub temporal: Option<TemporalConfig>,

    /// \[RESERVED\] Quality profile — parsed but has no effect on generation behavior.
    pub quality_profile: Option<String>,
}

/// Schema dependency
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchemaDependency {
    /// Referenced schema name
    pub schema: String,

    /// Relationship type
    pub relationship: String,

    /// Field name for the relationship
    pub field: Option<String>,
}

/// Schema-level constraint configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum SchemaConstraintConfig {
    #[serde(rename = "unique")]
    Unique { fields: Vec<String> },

    #[serde(rename = "foreign_key")]
    ForeignKey {
        field: String,
        reference_schema: String,
        reference_field: String,
    },
}

/// Field configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldConfig {
    /// Field name
    pub name: String,

    /// Field type
    #[serde(flatten)]
    pub field_type: FieldTypeConfig,

    /// Whether field is required
    pub required: Option<bool>,

    /// Field constraints
    pub constraints: Option<Vec<FieldConstraintConfig>>,

    /// Default value strategy
    pub default: Option<DefaultStrategyConfig>,

    /// Field description
    pub description: Option<String>,
}

/// Field type configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FieldTypeConfig {
    /// String type
    String {
        min_length: Option<usize>,
        max_length: Option<usize>,
        pattern: Option<StringPatternConfig>,
    },

    /// Integer type
    Integer {
        min: Option<i64>,
        max: Option<i64>,
        /// Per-field distribution override. Extracted by `extract_field_distributions()`
        /// and applied via `IntegerGenerator::generate_batch_with_distribution()`.
        /// Supported types: uniform, normal, lognormal, exponential, poisson, binomial, zipf.
        distribution: Option<DistributionConfig>,
    },

    /// Float type
    Float {
        min: Option<f64>,
        max: Option<f64>,
        precision: Option<u32>,
        /// Per-field distribution override. Extracted by `extract_field_distributions()`
        /// and applied via `FloatGenerator::generate_batch_with_distribution()`.
        /// Supported types: uniform, normal, lognormal, exponential, poisson, binomial, zipf.
        distribution: Option<DistributionConfig>,
    },

    /// Boolean type
    Boolean { true_probability: Option<f64> },

    /// DateTime type
    DateTime {
        range: Option<DateTimeRangeConfig>,
        format: Option<String>,
    },

    /// UUID type
    Uuid {
        version: Option<String>, // "random" or "time_based"
    },

    /// Reference to another field
    Reference { reference: ReferenceConfig },

    /// Array type
    Array {
        element_type: Box<FieldTypeConfig>,
        min_length: Option<usize>,
        max_length: Option<usize>,
    },

    /// Object type
    Object { fields: Vec<ObjectFieldConfig> },

    /// JSON type
    Json { schema: Option<serde_json::Value> },
}

/// String pattern configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum StringPatternConfig {
    /// Simple string pattern name
    Simple(String),

    /// Regex pattern
    Regex { regex: String },

    /// Template pattern
    Template { template: String },

    /// Enum values
    Enum { values: Vec<String> },
}

/// Distribution configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DistributionConfig {
    /// Distribution type
    #[serde(rename = "type")]
    pub dist_type: String, // "normal", "uniform", "lognormal", "exponential", "poisson", "binomial"

    /// Distribution parameters
    pub mean: Option<f64>,
    pub std_dev: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub lambda: Option<f64>, // For exponential/poisson
    pub n: Option<usize>,    // For binomial
    pub p: Option<f64>,      // For binomial
}

/// DateTime range configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DateTimeRangeConfig {
    /// Start date/time
    pub start: Option<String>,

    /// End date/time
    pub end: Option<String>,
}

/// Reference configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReferenceConfig {
    /// Referenced schema name
    pub schema: String,

    /// Referenced field name
    pub field: String,
}

/// Object field configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectFieldConfig {
    /// Field name
    pub name: String,

    /// Field type
    #[serde(flatten)]
    pub field_type: FieldTypeConfig,

    /// Whether field is required
    pub required: Option<bool>,
}

/// Field constraint configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FieldConstraintConfig {
    /// Simple constraint name
    Simple(String), // "unique", "not_null"

    /// Length constraint
    Length {
        min: Option<usize>,
        max: Option<usize>,
    },

    /// Range constraint
    Range { min: Option<f64>, max: Option<f64> },

    /// Pattern constraint
    Pattern { pattern: String },

    /// Enum constraint
    Enum { values: Vec<serde_json::Value> },
}

/// Default value strategy configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum DefaultStrategyConfig {
    /// Static value
    Static(serde_json::Value),

    /// Strategy name
    Strategy(String), // "generate", "current_timestamp", "counter"

    /// Counter strategy
    Counter { start: i64, step: i64 },

    /// Field reference
    FieldReference { field: String },
}

/// Export configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportConfig {
    /// Export format: "json", "parquet", "avro", "csv"
    pub format: String,

    /// Output settings
    pub output: OutputConfig,

    /// JSON Schema settings
    pub json_schema: Option<JsonSchemaConfig>,
}

/// Output configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputConfig {
    /// Output path (supports variables like {schema_name})
    pub path: String,

    /// \[RESERVED\] Partition columns — parsed but not used by any exporter.
    pub partition_by: Option<Vec<String>>,

    /// Compression: "gzip", "snappy", "zstd", "none"
    pub compression: Option<String>,
}

/// JSON Schema configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonSchemaConfig {
    /// Whether JSON Schema generation is enabled
    pub enabled: Option<bool>,

    /// Output path for JSON Schema
    pub output_path: Option<String>,

    /// JSON Schema draft version
    pub version: Option<String>, // "draft-07", "draft-06", etc.
}

/// \[RESERVED\] Validation configuration — parsed but not enforced.
/// No `DataValidatorPort` implementation exists yet. All fields are accepted
/// for forward compatibility but have no effect on generation or export behavior.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationConfig {
    /// Whether validation is enabled
    pub enabled: Option<bool>,

    /// Quality thresholds
    pub quality_thresholds: Option<QualityThresholdsConfig>,

    /// Validation checks to perform
    pub checks: Option<Vec<ValidationCheckConfig>>,
}

/// Quality thresholds configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QualityThresholdsConfig {
    /// Minimum quality score (0.0 to 1.0)
    pub min_score: Option<f64>,

    /// Maximum null percentage
    pub max_null_percentage: Option<f64>,

    /// Minimum type consistency
    pub min_type_consistency: Option<f64>,
}

/// Validation check configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ValidationCheckConfig {
    /// Simple check name
    Simple(String), // "uniqueness", "distribution", "referential_integrity"

    /// Check with options
    WithOptions {
        #[serde(rename = "type")]
        check_type: String,
        options: Option<HashMap<String, serde_json::Value>>,
    },
}

/// Correlation configuration between fields
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CorrelationConfig {
    /// Source field name
    pub source: String,
    /// Target field name
    pub target: String,
    /// Correlation type: "linear", "categorical", "derived"
    pub correlation_type: String,
    /// Parameters for the correlation
    pub params: Option<serde_json::Value>,
}

/// Temporal pattern configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemporalConfig {
    /// Pattern type: "uniform", "business_hours", "seasonal", "trend", "burst", "weekday_weighted"
    pub pattern: String,
    /// Timezone (e.g., "America/Sao_Paulo")
    pub timezone: Option<String>,
    /// Period in days (for seasonal)
    pub period_days: Option<u32>,
    /// Amplitude (for seasonal)
    pub amplitude: Option<f64>,
    /// Slope (for trend)
    pub slope: Option<f64>,
    /// Noise factor (for trend)
    pub noise: Option<f64>,
    /// Burst probability
    pub probability: Option<f64>,
    /// Burst size range
    pub burst_size_range: Option<(usize, usize)>,
    /// Day-of-week weights (Mon-Sun)
    pub weekday_weights: Option<Vec<f64>>,
}

/// Streaming configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamingConfig {
    /// Whether streaming is enabled
    pub enabled: bool,
    /// Server configuration
    pub server: Option<ServerConfig>,
    /// Rate limiting
    pub rate_limit: Option<RateLimitConfig>,
    /// \[RESERVED\] Backpressure strategy — parsed but not applied. Always uses default behavior.
    pub backpressure: Option<String>,
    /// \[RESERVED\] Stream format — parsed but not used. WebSocket messages are always JSON.
    pub format: Option<String>,
    /// Maximum concurrent sessions
    pub max_sessions: Option<usize>,
    /// \[RESERVED\] Batch size for streaming — parsed but not applied in WebSocket delivery.
    pub batch_size: Option<usize>,
}

/// Server configuration for streaming
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    /// Bind host (default "0.0.0.0")
    pub host: Option<String>,
    /// Port (default 8080)
    pub port: Option<u16>,
    /// \[RESERVED\] CORS allowed origins — parsed but not used. CORS is hardcoded to permissive.
    pub cors_origins: Option<Vec<String>>,
}

/// Rate limiting configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RateLimitConfig {
    /// Maximum rows per second
    pub rows_per_second: usize,
    /// \[RESERVED\] Burst size — parsed but not applied by the rate limiter.
    pub burst_size: Option<usize>,
}

/// Observability configuration.
///
/// `metrics.enabled` activates runtime metric collection (generation throughput,
/// export speed) via `PrometheusMetrics`. Stats are printed to stdout after each
/// pipeline run.
///
/// **\[RESERVED\]** `metrics.endpoint` (Prometheus scrape path) and `tracing`
/// (OpenTelemetry) are parsed but not wired.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObservabilityConfig {
    /// Metrics configuration
    pub metrics: Option<MetricsConfig>,
    /// Tracing configuration
    pub tracing: Option<TracingConfig>,
}

/// Metrics configuration.
///
/// When `enabled` is true, `PrometheusMetrics` collects generation and export
/// statistics during pipeline execution.
///
/// **\[RESERVED\]** `endpoint` is parsed but no HTTP metrics endpoint is exposed.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricsConfig {
    /// Whether metrics are enabled
    pub enabled: bool,
    /// \[RESERVED\] Metrics endpoint path — parsed but not served
    pub endpoint: Option<String>,
}

/// \[RESERVED\] Tracing configuration — not wired; no OpenTelemetry integration exists.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TracingConfig {
    /// Whether tracing is enabled
    pub enabled: bool,
    /// OTLP endpoint URL
    pub otlp_endpoint: Option<String>,
    /// Service name for traces
    pub service_name: Option<String>,
    /// Sample rate (0.0 to 1.0)
    pub sample_rate: Option<f64>,
}

/// Kafka security configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KafkaSecurityConfig {
    /// Security protocol: "PLAINTEXT", "SSL", "SASL_SSL"
    pub protocol: String,
    /// SASL mechanism
    pub sasl_mechanism: Option<String>,
    /// SASL username
    pub sasl_username: Option<String>,
    /// SASL password
    pub sasl_password: Option<String>,
}

/// Integration configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntegrationConfig {
    /// Kafka integration
    pub kafka: Option<KafkaConfig>,

    /// S3 integration
    pub s3: Option<S3Config>,

    /// Streaming configuration
    pub streaming: Option<StreamingConfig>,

    /// Observability configuration
    pub observability: Option<ObservabilityConfig>,
}

/// Kafka integration configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KafkaConfig {
    /// Whether Kafka integration is enabled
    pub enabled: Option<bool>,
    /// Bootstrap servers
    pub bootstrap_servers: Option<String>,
    /// Kafka topic
    pub topic: Option<String>,
    /// \[RESERVED\] Schema Registry URL — parsed but not used. No Avro schema registry integration exists.
    pub schema_registry: Option<String>,
    /// \[RESERVED\] Message format — parsed but not used. Messages always use the canonical envelope format.
    pub format: Option<String>,
    /// Partition strategy: "round_robin", "key_based", "hash", "random"
    pub partition_strategy: Option<String>,
    /// Partition key field name
    pub partition_key_field: Option<String>,
    /// Acknowledgments: "all", "1", "0"
    pub acks: Option<String>,
    /// Producer batch size
    pub batch_size: Option<usize>,
    /// Linger time in milliseconds
    pub linger_ms: Option<u64>,
    /// Compression: "gzip", "snappy", "lz4", "zstd"
    pub compression: Option<String>,
    /// \[RESERVED\] Transactional ID — parsed but not exercised. No transactional producer workflow exists.
    pub transactional_id: Option<String>,
    /// Security configuration
    pub security: Option<KafkaSecurityConfig>,
    /// \[RESERVED\] Dead letter topic — parsed but not used. No error routing to DLT is implemented.
    pub dead_letter_topic: Option<String>,
}

/// S3 integration configuration
///
/// Compatible with AWS S3 and MinIO. For MinIO, set `endpoint` to the MinIO
/// server URL and `force_path_style` to `true`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct S3Config {
    /// Whether S3 integration is enabled
    pub enabled: Option<bool>,

    /// S3 bucket name
    pub bucket: Option<String>,

    /// AWS region (default: "us-east-1")
    pub region: Option<String>,

    /// Custom endpoint URL (required for MinIO, e.g., "http://localhost:9000")
    pub endpoint: Option<String>,

    /// AWS access key ID (can also be set via AWS_ACCESS_KEY_ID env var)
    pub access_key_id: Option<String>,

    /// AWS secret access key (can also be set via AWS_SECRET_ACCESS_KEY env var)
    pub secret_access_key: Option<String>,

    /// Use path-style addressing (required for MinIO, default: false)
    pub force_path_style: Option<bool>,

    /// Allow non-TLS (HTTP) connections (required for local MinIO, default: false)
    pub allow_http: Option<bool>,
}

impl GenerationConfig {
    /// Validate the configuration
    pub fn validate(&self) -> Result<()> {
        // Validate version
        if self.version.is_empty() {
            return Err(CoreError::Validation {
                message: "Configuration version cannot be empty".to_string(),
            });
        }

        // Validate generation settings
        if self.generation.row_count == 0 {
            return Err(CoreError::Validation {
                message: "Row count must be greater than 0".to_string(),
            });
        }

        // Validate schemas
        if self.schemas.is_empty() {
            return Err(CoreError::Validation {
                message: "At least one schema must be defined".to_string(),
            });
        }

        // Check for duplicate schema names
        let mut schema_names = std::collections::HashSet::new();
        for schema in &self.schemas {
            if !schema_names.insert(&schema.name) {
                return Err(CoreError::Validation {
                    message: format!("Duplicate schema name: {}", schema.name),
                });
            }
        }

        // Validate each schema
        for schema in &self.schemas {
            schema.validate()?;
        }

        // Validate dependencies
        self.validate_dependencies()?;

        Ok(())
    }

    /// Validate schema dependencies
    fn validate_dependencies(&self) -> Result<()> {
        let schema_names: std::collections::HashSet<&String> =
            self.schemas.iter().map(|s| &s.name).collect();

        for schema in &self.schemas {
            if let Some(deps) = &schema.dependencies {
                for dep in deps {
                    if !schema_names.contains(&dep.schema) {
                        return Err(CoreError::Validation {
                            message: format!(
                                "Schema '{}' depends on non-existent schema '{}'",
                                schema.name, dep.schema
                            ),
                        });
                    }
                }
            }
        }

        Ok(())
    }
}

impl SchemaConfig {
    /// Validate the schema configuration
    pub fn validate(&self) -> Result<()> {
        if self.name.is_empty() {
            return Err(CoreError::Validation {
                message: "Schema name cannot be empty".to_string(),
            });
        }

        if self.fields.is_empty() {
            return Err(CoreError::Validation {
                message: format!("Schema '{}' must have at least one field", self.name),
            });
        }

        // Check for duplicate field names
        let mut field_names = std::collections::HashSet::new();
        for field in &self.fields {
            if !field_names.insert(&field.name) {
                return Err(CoreError::Validation {
                    message: format!(
                        "Schema '{}' has duplicate field name: {}",
                        self.name, field.name
                    ),
                });
            }
        }

        Ok(())
    }
}

impl Default for GenerationSettings {
    fn default() -> Self {
        Self {
            seed: None,
            row_count: 1000,
            batch_size: Some(1000),
            // Reserved fields default to None so that warn_reserved_config
            // only fires when the *user* explicitly configured them.
            parallelism: None,
            memory: None,
            streaming: None,
            rate: None,
        }
    }
}
