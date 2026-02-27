//! Validate command - Validate YAML configuration

use synthetic_data_core::{config::GenerationConfig, Result};
use synthetic_data_infrastructure::config::yaml::{parse_from_file, validate_config};
use std::path::PathBuf;
use clap::Parser;

/// Validate YAML configuration file
#[derive(Parser, Debug)]
pub struct ValidateCommand {
    /// Path to YAML configuration file
    #[arg(short, long)]
    pub config: PathBuf,
    
    /// Show detailed validation information
    #[arg(short, long)]
    pub verbose: bool,
}

impl ValidateCommand {
    /// Execute the validate command
    pub fn execute(&self) -> Result<()> {
        println!("📋 Validating configuration: {}", self.config.display());
        
        // Parse YAML configuration
        let config = parse_from_file(&self.config)?;
        
        if self.verbose {
            println!("\n📊 Configuration Summary:");
            println!("  - Version: {}", config.version);
            if let Some(metadata) = &config.metadata {
                if let Some(name) = &metadata.name {
                    println!("  - Name: {}", name);
                }
                if let Some(description) = &metadata.description {
                    println!("  - Description: {}", description);
                }
            }
            println!("  - Row count: {}", config.generation.row_count);
            println!("  - Schemas: {}", config.schemas.len());
        }
        
        // Validate configuration
        println!("\n✅ Validating configuration...");
        validate_config(&config)?;
        
        println!("✅ Configuration is valid!");
        
        if self.verbose {
            println!("\n📋 Schema Details:");
            for schema in &config.schemas {
                println!("  • {}:", schema.name);
                println!("    - Fields: {}", schema.fields.len());
                if let Some(version) = &schema.version {
                    println!("    - Version: {}", version);
                }
                if let Some(deps) = &schema.dependencies {
                    println!("    - Dependencies: {}", deps.len());
                }
            }
        }
        
        Ok(())
    }
}
