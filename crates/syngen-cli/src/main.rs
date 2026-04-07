use anyhow::Result;
use clap::{Parser, Subcommand};
use tracing::Level;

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
    }

    Ok(())
}
