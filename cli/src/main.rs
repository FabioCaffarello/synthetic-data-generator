use anyhow::Result;
use clap::{Parser, Subcommand};
use std::sync::Arc;
use synthetic_data_core::domain::*;
use synthetic_data_core::DataGeneratorPort;
use synthetic_data_infrastructure::capabilities::generators::*;
use tracing::{info, Level};

mod commands;

/// Synthetic Data Generator CLI
#[derive(Parser)]
#[command(name = "syngen")]
#[command(about = "Synthetic Data Generator - Generate realistic synthetic data", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Generate synthetic data from YAML configuration
    Generate(commands::GenerateCommand),

    /// Validate YAML configuration file
    Validate(commands::ValidateCommand),

    /// Generate JSON Schema from YAML configuration
    Schema(commands::SchemaCommand),

    /// Initialize a new YAML configuration file
    Init(commands::InitCommand),

    /// Start the streaming server (WebSocket + REST API)
    Serve(commands::ServeCommand),

    /// Stream generated data to an external sink (Kafka)
    Stream(commands::StreamCommand),

    /// Demo mode (legacy - for testing)
    #[command(name = "demo")]
    Demo,
}

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize tracing
    tracing_subscriber::fmt().with_max_level(Level::INFO).init();

    let cli = Cli::parse();

    match cli.command {
        Commands::Generate(cmd) => {
            cmd.execute().await?;
        }
        Commands::Validate(cmd) => {
            cmd.execute()?;
        }
        Commands::Schema(cmd) => {
            cmd.execute()?;
        }
        Commands::Init(cmd) => {
            cmd.execute()?;
        }
        Commands::Serve(cmd) => {
            cmd.execute().await?;
        }
        Commands::Stream(cmd) => {
            cmd.execute().await?;
        }
        Commands::Demo => {
            // Legacy demo mode
            run_demo().await?;
        }
    }

    Ok(())
}

/// Legacy demo mode (for backward compatibility)
async fn run_demo() -> Result<()> {
    info!("🚀 Synthetic Data Generator CLI - Demo Mode");

    println!("\n{}", "=".repeat(60));
    println!("🎲 DEMONSTRAÇÃO: String Generator");
    println!("{}", "=".repeat(60));

    // Create schema using builders
    println!("\n📋 1. Criando schema com builders...");

    let schema = DataSchemaBuilder::new("users".to_string(), "1.0".to_string())
        .add_field(
            FieldDefinitionBuilder::new(
                "username".to_string(),
                FieldType::String {
                    min_length: Some(5),
                    max_length: Some(15),
                    pattern: None,
                },
            )
            .required(true)
            .with_description("User login name".to_string())
            .build(),
        )
        .add_field(
            FieldDefinitionBuilder::new(
                "email".to_string(),
                FieldType::String {
                    min_length: None,
                    max_length: None,
                    pattern: Some(StringPattern::Email),
                },
            )
            .required(true)
            .with_description("User email address".to_string())
            .build(),
        )
        .build()?;

    // Validate schema
    println!("\n✅ 2. Validando schema...");
    match SchemaValidationService::validate_schema(&schema) {
        Ok(_) => println!("✅ Schema válido!"),
        Err(e) => {
            println!("❌ Erro na validação: {}", e);
            return Ok(());
        }
    }

    // Generate data
    println!("\n🎲 3. Gerando dados sintéticos...");

    let string_gen = Arc::new(StringGenerator::new(Some(42)));
    let data_gen = DefaultDataGenerator::new(string_gen);

    println!("   Gerando 10 linhas de exemplo:");
    println!("   {}", "-".repeat(56));

    let rows = data_gen.generate_rows(&schema, 10).await?;

    let ctx = GenerationContext::from_schema(&schema);

    for (i, row) in rows.iter().enumerate() {
        println!("\n   Linha {}:", i + 1);
        for field_def in &schema.fields {
            if let Some(value) = row.get_field_value(&field_def.name, Some(&ctx)) {
                let display = match value {
                    DataValue::String(s) => s.clone(),
                    _ => format!("{:?}", value),
                };
                println!("     {}: {}", field_def.name, display);
            }
        }
    }

    println!("\n✅ Demo concluído!");
    println!("\n💡 Dica: Use 'syngen --help' para ver todos os comandos disponíveis");
    println!("   Exemplo: syngen generate --config config.yaml");

    Ok(())
}
