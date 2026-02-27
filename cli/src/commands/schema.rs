//! Schema command - Generate JSON Schema from YAML configuration

use clap::Parser;
use serde_json;
use std::fs;
use std::path::PathBuf;
use synthetic_data_core::{CoreError, Result};
use synthetic_data_infrastructure::capabilities::schema::json_schema::generate_json_schema;
use synthetic_data_infrastructure::config::yaml::{
    convert_config_to_schema, parse_from_file, validate_config,
};

/// Generate JSON Schema from YAML configuration
#[derive(Parser, Debug)]
pub struct SchemaCommand {
    /// Path to YAML configuration file
    #[arg(short, long)]
    pub config: PathBuf,

    /// Output path for JSON Schema file
    #[arg(short, long)]
    pub output: Option<PathBuf>,

    /// JSON Schema draft version (default: draft-07)
    #[arg(long, default_value = "draft-07")]
    pub draft: String,
}

impl SchemaCommand {
    /// Execute the schema command
    pub fn execute(&self) -> Result<()> {
        println!("Loading configuration: {}", self.config.display());

        // Parse and validate YAML configuration
        let yaml_config = parse_from_file(&self.config)?;
        validate_config(&yaml_config)?;

        for schema_config in &yaml_config.schemas {
            println!("\nSchema: {}", schema_config.name);
            println!("  Fields: {}", schema_config.fields.len());

            // Full conversion from YAML config to DataSchema
            let data_schema = convert_config_to_schema(schema_config)?;

            // Generate JSON Schema
            let json_schema = generate_json_schema(&data_schema, Some(&self.draft))?;

            // Output JSON Schema
            let output_path = self
                .output
                .clone()
                .unwrap_or_else(|| PathBuf::from(format!("{}.json", schema_config.name)));

            let json_string = serde_json::to_string_pretty(&json_schema).map_err(|e| {
                CoreError::Configuration {
                    source: anyhow::anyhow!("Failed to serialize JSON Schema: {}", e),
                }
            })?;

            fs::write(&output_path, json_string).map_err(|e| CoreError::Configuration {
                source: anyhow::anyhow!("Failed to write JSON Schema file: {}", e),
            })?;

            println!("  JSON Schema generated: {}", output_path.display());
        }

        println!("\nJSON Schema generation completed!");

        Ok(())
    }
}
