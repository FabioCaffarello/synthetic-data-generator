//! Service container — wires infrastructure adapters to domain ports.
//!
//! Provides a single entry point for constructing all application services
//! with their infrastructure dependencies already injected.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use futures::StreamExt;
use synthetic_data_core::config::GenerationConfig;
use synthetic_data_core::domain::*;
use synthetic_data_core::plugins::{PluginRegistry, TransformContext, TransformPipeline};
use synthetic_data_core::ports::*;
use synthetic_data_core::Result;
use synthetic_data_infrastructure::adapters::storage::{StorageBackedExporter, StorageRouter};
use synthetic_data_infrastructure::capabilities::generators::{
    DefaultDataGenerator, ReferenceResolver,
};
use synthetic_data_infrastructure::capabilities::metrics::PrometheusMetrics;
use synthetic_data_infrastructure::config::yaml::{
    convert_config_to_schema, convert_correlations, extract_field_distributions, parse_from_file,
    validate_config,
};
use synthetic_data_infrastructure::plugins::register_builtin_plugins;
use synthetic_data_kafka::KafkaDeliveryConfig;

/// Holds parsed configuration and provides high-level use case methods.
///
/// This is the main entry point for the application layer. CLI and API
/// boundaries create a `ServiceContainer` and call its methods.
pub struct ServiceContainer {
    config: GenerationConfig,
    registry: PluginRegistry,
    transform_pipeline: TransformPipeline,
    metrics: Arc<PrometheusMetrics>,
}

/// Result of a generation + export pipeline run.
#[derive(Debug)]
pub struct GenerationResult {
    pub schema_name: String,
    pub row_count: usize,
    pub export_path: String,
    pub schema_path: String,
    pub file_size_bytes: u64,
}

/// Result of a Kafka streaming pipeline run (per schema).
#[derive(Debug)]
pub struct KafkaStreamResult {
    pub schema_name: String,
    pub rows_sent: usize,
    pub rows_dropped: usize,
    pub duration_ms: u64,
}

impl ServiceContainer {
    /// Load configuration from a YAML file, validate it, and build the container.
    pub fn from_yaml(path: &Path) -> Result<Self> {
        let config = parse_from_file(path)?;
        validate_config(&config)?;
        Self::build(config)
    }

    /// Build a container from an already-parsed config.
    pub fn from_config(config: GenerationConfig) -> Result<Self> {
        config.validate()?;
        Self::build(config)
    }

    /// Internal: build registry + pipeline from config.
    fn build(config: GenerationConfig) -> Result<Self> {
        let seed = config.generation.seed;

        // Warn about reserved configuration sections that are parsed but not enforced
        Self::warn_reserved_config(&config);

        // Build plugin registry with all built-in plugins
        let mut registry = PluginRegistry::new();
        register_builtin_plugins(&mut registry, seed)?;

        // Build transform pipeline from config
        let transform_pipeline = Self::build_pipeline(&config, &registry)?;

        let metrics = Arc::new(PrometheusMetrics::new());

        Ok(Self {
            config,
            registry,
            transform_pipeline,
            metrics,
        })
    }

    /// Emit warnings for reserved configuration sections that are parsed but have no effect.
    ///
    /// Every field accepted by the YAML parser that does **not** influence runtime
    /// behavior MUST produce a `tracing::warn!` here so the user is never silently
    /// misled about what the tool actually does.
    fn warn_reserved_config(config: &GenerationConfig) {
        // ── generation section ──────────────────────────────────────────
        // generation.parallelism is now wired — no warning needed.
        if let Some(par) = &config.generation.parallelism {
            if par.enabled {
                tracing::info!(
                    threads = par
                        .threads
                        .map_or_else(|| "auto (num_cpus)".to_string(), |n| n.to_string(),),
                    "generation.parallelism enabled — row assembly uses rayon thread pool"
                );
            } else {
                tracing::info!("generation.parallelism disabled — row assembly is sequential");
            }
        }
        if config.generation.memory.is_some() {
            tracing::warn!(
                "generation.memory is configured but [RESERVED]: \
                 memory limits are not enforced"
            );
        }
        if config.generation.streaming.is_some() {
            tracing::warn!(
                "generation.streaming is configured but [RESERVED]: \
                 this flag is only used by init templates and has no effect on the generation pipeline"
            );
        }
        if config.generation.rate.is_some() {
            tracing::warn!(
                "generation.rate is configured but [RESERVED]: \
                 generation rate limiting is not enforced — value is ignored"
            );
        }

        // ── validation section ──────────────────────────────────────────
        if config.validation.is_some() {
            tracing::warn!(
                "validation section is configured but [RESERVED]: \
                 no DataValidatorPort implementation exists — settings have no effect"
            );
        }

        // ── export section ──────────────────────────────────────────────
        if let Some(export) = &config.export {
            if export.output.partition_by.is_some() {
                tracing::warn!(
                    "export.output.partition_by is configured but [RESERVED]: \
                     no exporter supports partitioned output — value is ignored"
                );
            }
        }

        // ── integration section ─────────────────────────────────────────
        if let Some(integration) = &config.integration {
            // observability
            if let Some(obs) = &integration.observability {
                // metrics.enabled is now wired: PrometheusMetrics collects
                // generation and export stats during pipeline execution.
                // The metrics *endpoint* (Prometheus scrape path) is still reserved.
                if let Some(m) = &obs.metrics {
                    if m.endpoint.is_some() {
                        tracing::warn!(
                            "integration.observability.metrics.endpoint is configured but [RESERVED]: \
                             no HTTP metrics endpoint is exposed — stats are printed to stdout"
                        );
                    }
                }
                if obs.tracing.as_ref().is_some_and(|t| t.enabled) {
                    tracing::warn!(
                        "integration.observability.tracing is enabled but [RESERVED]: \
                         no OpenTelemetry integration exists"
                    );
                }
            }

            // kafka
            if let Some(kafka) = &integration.kafka {
                if kafka.schema_registry.is_some() {
                    tracing::warn!(
                        "integration.kafka.schema_registry is configured but [RESERVED]: \
                         no schema registry integration exists"
                    );
                }
                if kafka.dead_letter_topic.is_some() {
                    tracing::warn!(
                        "integration.kafka.dead_letter_topic is configured but [RESERVED]: \
                         no DLT error routing is implemented"
                    );
                }
                if kafka.transactional_id.is_some() {
                    tracing::warn!(
                        "integration.kafka.transactional_id is configured but [RESERVED]: \
                         no transactional producer workflow exists — value is ignored"
                    );
                }
                if kafka.format.is_some() {
                    tracing::warn!(
                        "integration.kafka.format is configured but [RESERVED]: \
                         messages always use the canonical envelope format — value is ignored"
                    );
                }
            }

            // streaming
            if let Some(streaming) = &integration.streaming {
                if streaming.backpressure.is_some() {
                    tracing::warn!(
                        "integration.streaming.backpressure is configured but [RESERVED]: \
                         backpressure strategy is not applied — default behavior is used"
                    );
                }
                if streaming.format.is_some() {
                    tracing::warn!(
                        "integration.streaming.format is configured but [RESERVED]: \
                         WebSocket messages are always JSON — value is ignored"
                    );
                }
                if streaming.batch_size.is_some() {
                    tracing::warn!(
                        "integration.streaming.batch_size is configured but [RESERVED]: \
                         batch size is not applied in WebSocket delivery — value is ignored"
                    );
                }
                if let Some(server) = &streaming.server {
                    if server.cors_origins.is_some() {
                        tracing::warn!(
                            "integration.streaming.server.cors_origins is configured but [RESERVED]: \
                             CORS is hardcoded to permissive — value is ignored"
                        );
                    }
                }
                if let Some(rate_limit) = &streaming.rate_limit {
                    if rate_limit.burst_size.is_some() {
                        tracing::warn!(
                            "integration.streaming.rate_limit.burst_size is configured but [RESERVED]: \
                             burst size is not applied by the rate limiter — value is ignored"
                        );
                    }
                }
            }
        }

        // ── per-schema reserved fields ──────────────────────────────────
        for schema in &config.schemas {
            if schema.constraints.is_some() {
                tracing::warn!(
                    schema_name = %schema.name,
                    "schemas[].constraints is configured but [RESERVED]: \
                     schema-level constraints (unique, foreign_key) are parsed but not enforced during generation"
                );
            }
            // correlations are now wired into the generation pipeline via
            // CorrelationEngine — no [RESERVED] warning needed.
            if schema.temporal.is_some() {
                tracing::warn!(
                    schema_name = %schema.name,
                    "schemas[].temporal is configured but [RESERVED]: \
                     temporal patterns are not applied during generation"
                );
            }
            if schema.quality_profile.is_some() {
                tracing::warn!(
                    schema_name = %schema.name,
                    "schemas[].quality_profile is configured but [RESERVED]: \
                     quality profiles have no effect on generation"
                );
            }

            // Per-field distribution on Integer/Float is now wired into the generation pipeline.
            // No warning needed — distributions are applied via DefaultDataGenerator.set_distributions().
        }
    }

    /// Build the transform pipeline from config.
    fn build_pipeline(
        config: &GenerationConfig,
        registry: &PluginRegistry,
    ) -> Result<TransformPipeline> {
        let mut pipeline = TransformPipeline::new();

        if let Some(plugins_config) = &config.plugins {
            if let Some(transforms) = &plugins_config.transforms {
                for tc in transforms {
                    let transform = registry.get_transform(&tc.name).ok_or_else(|| {
                        synthetic_data_core::CoreError::Plugin {
                            message: format!(
                                "Transform plugin '{}' is not registered. Available: {:?}",
                                tc.name,
                                registry.list_transform_names()
                            ),
                        }
                    })?;
                    pipeline.add(Arc::clone(transform));
                }
            }
        }

        Ok(pipeline)
    }

    /// Get a reference to the parsed config.
    pub fn config(&self) -> &GenerationConfig {
        &self.config
    }

    /// Mutable access to the config (e.g. for CLI overrides).
    pub fn config_mut(&mut self) -> &mut GenerationConfig {
        &mut self.config
    }

    /// Get a reference to the plugin registry.
    pub fn registry(&self) -> &PluginRegistry {
        &self.registry
    }

    /// Get a reference to the transform pipeline.
    pub fn transform_pipeline(&self) -> &TransformPipeline {
        &self.transform_pipeline
    }

    /// Get a reference to the metrics collector.
    pub fn metrics(&self) -> &PrometheusMetrics {
        &self.metrics
    }

    /// Retrieve aggregated performance statistics from the current run.
    pub async fn performance_stats(&self) -> synthetic_data_core::Result<PerformanceStats> {
        use synthetic_data_core::ports::MetricsPort;
        self.metrics.get_performance_stats().await
    }

    /// Run the full generate → transform → export pipeline for every schema in the config.
    ///
    /// Schemas are generated in topological order (parents before children) so that
    /// cross-schema Reference fields can be resolved from already-generated parent data.
    ///
    /// Storage routing is resolved from `integration.s3` config. If a remote output path
    /// (e.g. `s3://bucket/key`) is configured, the exporter is wrapped with a
    /// `StorageBackedExporter` to handle upload transparently.
    ///
    /// Returns a result per schema.
    pub async fn generate_all(
        &self,
        output_dir_override: Option<&Path>,
    ) -> Result<Vec<GenerationResult>> {
        let format = self
            .config
            .export
            .as_ref()
            .map(|e| e.format.as_str())
            .unwrap_or("json");

        let format_exporter = self.registry.get_exporter(format).cloned().ok_or_else(|| {
            synthetic_data_core::CoreError::Export {
                message: format!(
                    "Unsupported export format: '{}'. Available: {:?}",
                    format,
                    self.registry.list_exporter_names()
                ),
            }
        })?;

        // Build storage router from config (supports S3/MinIO when configured)
        let s3_config = self.config.integration.as_ref().and_then(|i| i.s3.as_ref());
        let storage_router =
            synthetic_data_infrastructure::adapters::storage::router::build_router(s3_config)?;

        // Build DAG and determine generation order
        let dag = SchemaDAG::from_schemas(&self.config.schemas)?;

        // Build schema lookup by name
        let schema_map: HashMap<&str, &synthetic_data_core::config::SchemaConfig> = self
            .config
            .schemas
            .iter()
            .map(|s| (s.name.as_str(), s))
            .collect();

        // Create reference resolver for cross-schema FK resolution
        let resolver = Arc::new(ReferenceResolver::new(self.config.generation.seed));

        // Create generator with resolver — keep concrete type for distribution wiring
        let mut generator = DefaultDataGenerator::with_seed(self.config.generation.seed);
        generator.set_reference_resolver(Arc::clone(&resolver));

        // Wire parallelism config into the generator
        if let Some(par) = &self.config.generation.parallelism {
            generator
                .set_parallelism(par.enabled, par.threads)
                .map_err(|e| synthetic_data_core::CoreError::Generation {
                    message: format!("Failed to configure parallelism thread pool: {}", e),
                })?;
        }

        let generator = Arc::new(generator);
        let generator_port: Arc<dyn DataGeneratorPort> = Arc::clone(&generator) as _;

        let mut results = Vec::with_capacity(self.config.schemas.len());

        for schema_name in dag.sorted_names() {
            let schema_config = schema_map.get(schema_name.as_str()).ok_or_else(|| {
                synthetic_data_core::CoreError::Schema {
                    message: format!("Schema '{}' not found in config", schema_name),
                }
            })?;

            // Wire per-field distributions for this schema
            let distributions = extract_field_distributions(schema_config)?;
            generator.set_distributions(distributions);

            // Wire per-schema field correlations
            let correlations = convert_correlations(schema_config)?;
            generator.set_correlations(correlations);

            let (result, rows) = self
                .generate_schema_with_rows(
                    schema_config,
                    &generator_port,
                    &format_exporter,
                    &storage_router,
                    format,
                    output_dir_override,
                )
                .await?;

            // Register generated values for fields that may be referenced by child schemas
            Self::register_schema_values(&resolver, schema_config, &rows);

            results.push(result);
        }

        Ok(results)
    }

    /// Register generated field values in the resolver cache so child schemas can reference them.
    fn register_schema_values(
        resolver: &ReferenceResolver,
        schema_config: &synthetic_data_core::config::SchemaConfig,
        rows: &[DataRow],
    ) {
        let data_schema_result = convert_config_to_schema(schema_config);
        let data_schema = match data_schema_result {
            Ok(ds) => ds,
            Err(_) => return,
        };

        let ctx = GenerationContext::from_schema(&data_schema);

        for field in &data_schema.fields {
            let values: Vec<DataValue> = rows
                .iter()
                .filter_map(|row| row.get_field_value(&field.name, Some(&ctx)).cloned())
                .collect();

            if !values.is_empty() {
                resolver.register_field_values(&schema_config.name, &field.name, values);
            }
        }
    }

    /// Generate, transform, and export a single schema. Returns the result and the generated rows.
    async fn generate_schema_with_rows(
        &self,
        schema_config: &synthetic_data_core::config::SchemaConfig,
        generator: &Arc<dyn DataGeneratorPort>,
        format_exporter: &Arc<dyn DataExporterPort>,
        storage_router: &StorageRouter,
        format: &str,
        output_dir_override: Option<&Path>,
    ) -> Result<(GenerationResult, Vec<DataRow>)> {
        let gen_start = std::time::Instant::now();

        // Convert YAML -> domain schema
        let data_schema = convert_config_to_schema(schema_config)?;

        // Generate rows
        let mut rows = generator
            .generate_rows(&data_schema, self.config.generation.row_count)
            .await?;

        // Apply transform pipeline
        if !self.transform_pipeline.is_empty() {
            let transform_ctx = TransformContext::new(&data_schema);
            rows = self.transform_pipeline.apply_batch(rows, &transform_ctx)?;
        }

        let row_count = rows.len();

        // Keep a clone for FK registration before moving into dataset
        let rows_for_cache = rows.clone();

        // Build dataset
        let mut dataset = DataSet::new(schema_config.name.clone(), data_schema);
        for row in rows {
            dataset.add_row(row)?;
        }

        // Resolve output path
        let output_path = resolve_output_path(
            output_dir_override,
            self.config.export.as_ref(),
            &schema_config.name,
            format,
        );

        // Resolve storage backend and wrap exporter for remote destinations
        let storage = storage_router.resolve(&output_path)?;
        let exporter: Arc<dyn DataExporterPort> = if StorageRouter::is_remote(&output_path) {
            Arc::new(StorageBackedExporter::new(
                Arc::clone(format_exporter),
                storage,
            ))
        } else {
            // Ensure parent dir exists for local paths
            if let Some(parent) = Path::new(&output_path).parent() {
                std::fs::create_dir_all(parent).map_err(|e| {
                    synthetic_data_core::CoreError::Export {
                        message: format!("Failed to create output directory: {}", e),
                    }
                })?;
            }
            Arc::clone(format_exporter)
        };

        // Export
        let export_start = std::time::Instant::now();
        let export_result = exporter.export_dataset(&dataset, &output_path).await?;
        let export_duration = export_start.elapsed();

        // Record metrics
        let gen_duration = gen_start.elapsed();
        self.metrics
            .record_generation_time(gen_duration.as_millis() as u64, row_count)
            .await;
        self.metrics
            .record_export_operation(
                format,
                export_result.file_size_bytes as usize,
                export_duration.as_millis() as u64,
            )
            .await;

        Ok((
            GenerationResult {
                schema_name: schema_config.name.clone(),
                row_count,
                export_path: export_result.data_path,
                schema_path: export_result.schema_path,
                file_size_bytes: export_result.file_size_bytes,
            },
            rows_for_cache,
        ))
    }

    /// Run the generate → transform → stream-to-Kafka pipeline for every schema in config.
    ///
    /// This is the canonical entry point for Kafka delivery. It:
    /// 1. Resolves `KafkaDeliveryConfig` from the YAML `integration.kafka` section
    /// 2. Builds a `KafkaSink` from the unified config
    /// 3. For each schema: generates rows in streaming batches, applies transforms,
    ///    and delivers each batch to Kafka with a canonical message envelope
    ///
    /// CLI overrides (bootstrap_servers, topic, batch_size) should be applied to
    /// the `KafkaDeliveryConfig` before calling this method.
    pub async fn stream_to_kafka(
        &self,
        delivery_config: &KafkaDeliveryConfig,
        row_count_override: Option<usize>,
        batch_size: usize,
    ) -> Result<Vec<KafkaStreamResult>> {
        let kafka_sink = delivery_config.build_sink()?;

        // Build DAG and determine generation order
        let dag = SchemaDAG::from_schemas(&self.config.schemas)?;
        let schema_map: HashMap<&str, &synthetic_data_core::config::SchemaConfig> = self
            .config
            .schemas
            .iter()
            .map(|s| (s.name.as_str(), s))
            .collect();

        // Create generator with resolver for cross-schema references
        let resolver = Arc::new(ReferenceResolver::new(self.config.generation.seed));
        let mut generator = DefaultDataGenerator::with_seed(self.config.generation.seed);
        generator.set_reference_resolver(Arc::clone(&resolver));

        // Wire parallelism config into the generator
        if let Some(par) = &self.config.generation.parallelism {
            generator
                .set_parallelism(par.enabled, par.threads)
                .map_err(|e| synthetic_data_core::CoreError::Generation {
                    message: format!("Failed to configure parallelism thread pool: {}", e),
                })?;
        }

        let generator = Arc::new(generator);
        let generator_port: Arc<dyn DataGeneratorPort> = Arc::clone(&generator) as _;

        let row_count = row_count_override.unwrap_or(self.config.generation.row_count);
        let mut results = Vec::with_capacity(self.config.schemas.len());

        for schema_name in dag.sorted_names() {
            let schema_config = schema_map.get(schema_name.as_str()).ok_or_else(|| {
                synthetic_data_core::CoreError::Schema {
                    message: format!("Schema '{}' not found in config", schema_name),
                }
            })?;

            // Wire per-field distributions for this schema
            let distributions = extract_field_distributions(schema_config)?;
            generator.set_distributions(distributions);

            // Wire per-schema field correlations
            let correlations = convert_correlations(schema_config)?;
            generator.set_correlations(correlations);

            let result = self
                .stream_schema(
                    schema_config,
                    &generator_port,
                    &kafka_sink,
                    row_count,
                    batch_size,
                )
                .await?;
            results.push(result);
        }

        Ok(results)
    }

    /// Stream a single schema to Kafka.
    async fn stream_schema(
        &self,
        schema_config: &synthetic_data_core::config::SchemaConfig,
        generator: &Arc<dyn DataGeneratorPort>,
        sink: &synthetic_data_kafka::KafkaSink,
        row_count: usize,
        batch_size: usize,
    ) -> Result<KafkaStreamResult> {
        let gen_start = std::time::Instant::now();
        let data_schema = convert_config_to_schema(schema_config)?;

        let stream_config = StreamConfig {
            schema: data_schema.clone(),
            rate_limit: None,
            batch_size,
            format: StreamFormat::Json,
            backpressure: BackpressureStrategy::Block,
        };

        let session = sink.start_session(stream_config).await?;

        let mut row_stream = generator
            .generate_rows_stream(&data_schema, row_count, batch_size)
            .await?;

        let has_transforms = !self.transform_pipeline.is_empty();
        let transform_ctx = TransformContext::new(&data_schema);

        let mut total_sent = 0usize;
        let mut total_dropped = 0usize;

        let mut batch_idx = 0u64;
        while let Some(batch_result) = row_stream.next().await {
            let gen_batch_start = std::time::Instant::now();
            let mut batch = batch_result?;
            let gen_batch_us = gen_batch_start.elapsed().as_micros();

            // Apply transforms if configured
            let transform_us = if has_transforms {
                let t_start = std::time::Instant::now();
                batch = self.transform_pipeline.apply_batch(batch, &transform_ctx)?;
                t_start.elapsed().as_micros()
            } else {
                0
            };

            let kafka_start = std::time::Instant::now();
            let result = sink.send_batch(session.id, batch, &data_schema).await?;
            let kafka_us = kafka_start.elapsed().as_micros();

            tracing::debug!(
                batch_idx,
                rows = result.rows_sent,
                gen_us = gen_batch_us,
                transform_us,
                kafka_us,
                "Pipeline batch breakdown"
            );

            total_sent += result.rows_sent;
            total_dropped += result.rows_dropped;

            // Record per-batch Kafka metrics
            self.metrics.record_kafka_batch(
                result.rows_sent as u64,
                result.rows_dropped as u64,
                result.latency_ms,
            );
            batch_idx += 1;
        }

        // Measure flush duration via end_session
        let flush_start = std::time::Instant::now();
        let summary = sink.end_session(session.id).await?;
        let flush_ms = flush_start.elapsed().as_millis() as u64;
        self.metrics.record_kafka_flush(flush_ms);

        // Record generation metrics for streamed rows
        let gen_duration = gen_start.elapsed();
        self.metrics
            .record_generation_time(gen_duration.as_millis() as u64, total_sent)
            .await;

        Ok(KafkaStreamResult {
            schema_name: schema_config.name.clone(),
            rows_sent: total_sent,
            rows_dropped: total_dropped,
            duration_ms: summary.duration_ms,
        })
    }

    /// Validate the currently loaded configuration (beyond parse-time checks).
    pub fn validate(&self) -> Result<Vec<String>> {
        let mut errors = Vec::new();

        for schema_config in &self.config.schemas {
            if let Err(e) = convert_config_to_schema(schema_config) {
                errors.push(format!("Schema '{}': {}", schema_config.name, e));
            }
        }

        if let Some(export) = &self.config.export {
            if !self.registry.has_exporter(&export.format) {
                errors.push(format!(
                    "Unsupported export format '{}'. Supported: {:?}",
                    export.format,
                    self.registry.list_exporter_names()
                ));
            }
        }

        if let Some(plugins_config) = &self.config.plugins {
            if let Some(transforms) = &plugins_config.transforms {
                for tc in transforms {
                    if self.registry.get_transform(&tc.name).is_none() {
                        errors.push(format!(
                            "Unknown transform plugin '{}'. Available: {:?}",
                            tc.name,
                            self.registry.list_transform_names()
                        ));
                    }
                }
            }
        }

        Ok(errors)
    }
}

/// Resolve the output file path from CLI override, config, or defaults.
fn resolve_output_path(
    output_dir_override: Option<&Path>,
    export_config: Option<&synthetic_data_core::config::ExportConfig>,
    schema_name: &str,
    format: &str,
) -> String {
    if let Some(output_dir) = output_dir_override {
        let dir = output_dir.to_string_lossy();
        if dir.contains("{schema_name}") {
            dir.replace("{schema_name}", schema_name)
        } else if output_dir.extension().is_some() {
            dir.to_string()
        } else {
            output_dir
                .join(format!("{}.{}", schema_name, format))
                .to_string_lossy()
                .to_string()
        }
    } else if let Some(export) = export_config {
        export.output.path.replace("{schema_name}", schema_name)
    } else {
        format!("./{}.{}", schema_name, format)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_resolve_output_path_default() {
        let path = resolve_output_path(None, None, "users", "json");
        assert_eq!(path, "./users.json");
    }

    #[test]
    fn test_resolve_output_path_with_dir_override() {
        let dir = PathBuf::from("/tmp/output");
        let path = resolve_output_path(Some(&dir), None, "users", "csv");
        assert_eq!(path, "/tmp/output/users.csv");
    }

    #[test]
    fn test_resolve_output_path_with_file_override() {
        let dir = PathBuf::from("/tmp/my_data.parquet");
        let path = resolve_output_path(Some(&dir), None, "users", "parquet");
        assert_eq!(path, "/tmp/my_data.parquet");
    }

    #[test]
    fn test_resolve_output_path_with_template() {
        let dir = PathBuf::from("/tmp/{schema_name}_data.json");
        let path = resolve_output_path(Some(&dir), None, "orders", "json");
        assert_eq!(path, "/tmp/orders_data.json");
    }
}
