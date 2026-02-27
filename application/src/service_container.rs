//! Service container — wires infrastructure adapters to domain ports.
//!
//! Provides a single entry point for constructing all application services
//! with their infrastructure dependencies already injected.

use std::path::Path;
use std::sync::Arc;

use synthetic_data_core::config::GenerationConfig;
use synthetic_data_core::domain::*;
use synthetic_data_core::plugins::{PluginRegistry, TransformContext, TransformPipeline};
use synthetic_data_core::ports::{DataExporterPort, DataGeneratorPort};
use synthetic_data_core::Result;
use synthetic_data_infrastructure::config::yaml::{
    convert_config_to_schema, parse_from_file, validate_config,
};
use synthetic_data_infrastructure::plugins::register_builtin_plugins;

/// Holds parsed configuration and provides high-level use case methods.
///
/// This is the main entry point for the application layer. CLI and API
/// boundaries create a `ServiceContainer` and call its methods.
pub struct ServiceContainer {
    config: GenerationConfig,
    registry: PluginRegistry,
    transform_pipeline: TransformPipeline,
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

        // Build plugin registry with all built-in plugins
        let mut registry = PluginRegistry::new();
        register_builtin_plugins(&mut registry, seed)?;

        // Build transform pipeline from config
        let transform_pipeline = Self::build_pipeline(&config, &registry)?;

        Ok(Self {
            config,
            registry,
            transform_pipeline,
        })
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

    /// Run the full generate → transform → export pipeline for every schema in the config.
    ///
    /// For each schema defined in the YAML configuration:
    /// 1. Converts YAML schema config to domain DataSchema
    /// 2. Generates the configured number of rows
    /// 3. Applies transform pipeline (if configured)
    /// 4. Exports to the configured format and path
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

        let exporter = self.registry.get_exporter(format).cloned().ok_or_else(|| {
            synthetic_data_core::CoreError::Export {
                message: format!(
                    "Unsupported export format: '{}'. Available: {:?}",
                    format,
                    self.registry.list_exporter_names()
                ),
            }
        })?;

        let generator = self
            .registry
            .get_generator("default")
            .cloned()
            .ok_or_else(|| synthetic_data_core::CoreError::Generation {
                message: "No 'default' generator registered".to_string(),
            })?;

        let mut results = Vec::with_capacity(self.config.schemas.len());

        for schema_config in &self.config.schemas {
            let result = self
                .generate_schema(
                    schema_config,
                    &generator,
                    &exporter,
                    format,
                    output_dir_override,
                )
                .await?;
            results.push(result);
        }

        Ok(results)
    }

    /// Generate, transform, and export a single schema.
    async fn generate_schema(
        &self,
        schema_config: &synthetic_data_core::config::SchemaConfig,
        generator: &Arc<dyn DataGeneratorPort>,
        exporter: &Arc<dyn DataExporterPort>,
        format: &str,
        output_dir_override: Option<&Path>,
    ) -> Result<GenerationResult> {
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

        // Ensure parent dir exists
        if let Some(parent) = Path::new(&output_path).parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                synthetic_data_core::CoreError::Export {
                    message: format!("Failed to create output directory: {}", e),
                }
            })?;
        }

        // Export
        let export_result = exporter.export_dataset(&dataset, &output_path).await?;

        Ok(GenerationResult {
            schema_name: schema_config.name.clone(),
            row_count,
            export_path: export_result.data_path,
            schema_path: export_result.schema_path,
            file_size_bytes: export_result.file_size_bytes,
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
