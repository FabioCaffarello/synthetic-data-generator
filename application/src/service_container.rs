//! Service container — wires infrastructure adapters to domain ports.
//!
//! Provides a single entry point for constructing all application services
//! with their infrastructure dependencies already injected.

use std::path::Path;
use std::sync::Arc;

use synthetic_data_core::config::GenerationConfig;
use synthetic_data_core::domain::*;
use synthetic_data_core::ports::DataGeneratorPort;
use synthetic_data_core::Result;
use synthetic_data_infrastructure::capabilities::exporters::DataExporterPort;
use synthetic_data_infrastructure::capabilities::generators::DefaultDataGenerator;
use synthetic_data_infrastructure::config::yaml::{
    convert_config_to_schema, parse_from_file, validate_config,
};

use crate::exporter_factory;

/// Holds parsed configuration and provides high-level use case methods.
///
/// This is the main entry point for the application layer. CLI and API
/// boundaries create a `ServiceContainer` and call its methods.
pub struct ServiceContainer {
    config: GenerationConfig,
    generator: Arc<DefaultDataGenerator>,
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
        let seed = config.generation.seed;
        Ok(Self {
            config,
            generator: Arc::new(DefaultDataGenerator::with_seed(seed)),
        })
    }

    /// Build a container from an already-parsed config.
    pub fn from_config(config: GenerationConfig) -> Result<Self> {
        config.validate()?;
        let seed = config.generation.seed;
        Ok(Self {
            config,
            generator: Arc::new(DefaultDataGenerator::with_seed(seed)),
        })
    }

    /// Get a reference to the parsed config.
    pub fn config(&self) -> &GenerationConfig {
        &self.config
    }

    /// Mutable access to the config (e.g. for CLI overrides).
    pub fn config_mut(&mut self) -> &mut GenerationConfig {
        &mut self.config
    }

    /// Run the full generate → export pipeline for every schema in the config.
    ///
    /// For each schema defined in the YAML configuration:
    /// 1. Converts YAML schema config to domain DataSchema
    /// 2. Generates the configured number of rows
    /// 3. Exports to the configured format and path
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

        let exporter = exporter_factory::create_exporter(format).ok_or_else(|| {
            synthetic_data_core::CoreError::Export {
                message: format!("Unsupported export format: '{}'", format),
            }
        })?;

        let mut results = Vec::with_capacity(self.config.schemas.len());

        for schema_config in &self.config.schemas {
            let result = self
                .generate_schema(schema_config, &exporter, format, output_dir_override)
                .await?;
            results.push(result);
        }

        Ok(results)
    }

    /// Generate and export a single schema.
    async fn generate_schema(
        &self,
        schema_config: &synthetic_data_core::config::SchemaConfig,
        exporter: &Arc<dyn DataExporterPort>,
        format: &str,
        output_dir_override: Option<&Path>,
    ) -> Result<GenerationResult> {
        // Convert YAML -> domain schema
        let data_schema = convert_config_to_schema(schema_config)?;

        // Generate rows
        let rows = self
            .generator
            .generate_rows(&data_schema, self.config.generation.row_count)
            .await?;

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
            if exporter_factory::create_exporter(&export.format).is_none() {
                errors.push(format!(
                    "Unsupported export format '{}'. Supported: {:?}",
                    export.format,
                    exporter_factory::supported_formats()
                ));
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
