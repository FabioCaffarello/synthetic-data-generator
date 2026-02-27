//! Generate command - Generate synthetic data from YAML configuration

use clap::Parser;
use std::path::PathBuf;
use std::sync::Arc;
use synthetic_data_core::ports::DataGeneratorPort;
use synthetic_data_core::{domain::*, CoreError, Result};
use synthetic_data_infrastructure::capabilities::exporters::avro::AvroExporter;
use synthetic_data_infrastructure::capabilities::exporters::parquet::ParquetExporter;
use synthetic_data_infrastructure::capabilities::exporters::DataExporterPort;
use synthetic_data_infrastructure::capabilities::exporters::{CsvExporter, JsonExporter};
use synthetic_data_infrastructure::capabilities::generators::DefaultDataGenerator;
use synthetic_data_infrastructure::config::yaml::{
    convert_config_to_schema, parse_from_file, validate_config,
};

/// Generate synthetic data from YAML configuration
#[derive(Parser, Debug)]
pub struct GenerateCommand {
    /// Path to YAML configuration file
    #[arg(short, long)]
    pub config: PathBuf,

    /// Output directory (optional, uses config export settings if not provided)
    #[arg(short, long)]
    pub output: Option<PathBuf>,

    /// Override row count from config
    #[arg(long)]
    pub row_count: Option<usize>,

    /// Override seed from config
    #[arg(long)]
    pub seed: Option<u64>,
}

impl GenerateCommand {
    /// Execute the generate command
    pub async fn execute(&self) -> Result<()> {
        println!("📋 Loading configuration from: {}", self.config.display());

        // Parse YAML configuration
        let mut config = parse_from_file(&self.config)?;

        // Override settings if provided
        if let Some(row_count) = self.row_count {
            config.generation.row_count = row_count;
        }
        if let Some(seed) = self.seed {
            config.generation.seed = Some(seed);
        }

        // Validate configuration
        println!("✅ Validating configuration...");
        validate_config(&config)?;
        println!("✅ Configuration is valid!");

        // Get seed for reproducible generation
        let seed = config.generation.seed;

        // Create generator
        let generator = Arc::new(DefaultDataGenerator::with_seed(seed));

        // Process each schema
        for schema_config in &config.schemas {
            println!("\n📊 Generating schema: {}", schema_config.name);

            // Convert YAML config to DataSchema
            let data_schema = convert_config_to_schema(schema_config)?;
            println!("  - Fields: {}", data_schema.fields.len());

            // Generate data
            println!("  - Generating {} rows...", config.generation.row_count);
            let rows = generator
                .generate_rows(&data_schema, config.generation.row_count)
                .await?;
            println!("  ✅ Generated {} rows", rows.len());

            // Create dataset
            let mut dataset = DataSet::new(schema_config.name.clone(), data_schema);
            for row in rows {
                dataset.add_row(row)?;
            }

            // Determine output path (CLI --output takes priority over config)
            let format_ext = config
                .export
                .as_ref()
                .map(|e| e.format.as_str())
                .unwrap_or("json");
            let output_path = if let Some(output_dir) = &self.output {
                // CLI --output flag overrides config
                let dir = output_dir.to_string_lossy();
                if dir.contains("{schema_name}") {
                    dir.replace("{schema_name}", &schema_config.name)
                } else if output_dir.extension().is_some() {
                    // User provided a file path directly
                    dir.to_string()
                } else {
                    // User provided a directory
                    output_dir
                        .join(format!("{}.{}", schema_config.name, format_ext))
                        .to_string_lossy()
                        .to_string()
                }
            } else if let Some(export) = &config.export {
                export
                    .output
                    .path
                    .replace("{schema_name}", &schema_config.name)
            } else {
                format!("./{}.{}", schema_config.name, format_ext)
            };

            // Export data
            let exporter: Arc<dyn DataExporterPort> = match config
                .export
                .as_ref()
                .map(|e| e.format.as_str())
                .unwrap_or("json")
            {
                "json" => Arc::new(JsonExporter::new(true)),
                "csv" => Arc::new(CsvExporter::new(None, Some(true))),
                "parquet" => Arc::new(ParquetExporter::new()),
                "avro" => Arc::new(AvroExporter::new()),
                other => {
                    println!("  ⚠️  Unsupported format '{}', defaulting to JSON", other);
                    Arc::new(JsonExporter::new(true))
                }
            };

            // Ensure output directory exists
            if let Some(parent) = std::path::Path::new(&output_path).parent() {
                std::fs::create_dir_all(parent).map_err(|e| CoreError::Export {
                    message: format!("Failed to create output directory: {}", e),
                })?;
            }

            println!("  - Exporting to: {}", output_path);
            let export_result = exporter.export_dataset(&dataset, &output_path).await?;
            println!(
                "  ✅ Exported {} rows to {}",
                export_result.row_count, export_result.data_path
            );
            println!("  ✅ JSON Schema saved to {}", export_result.schema_path);
        }

        println!("\n✅ Generation completed successfully!");

        Ok(())
    }
}
