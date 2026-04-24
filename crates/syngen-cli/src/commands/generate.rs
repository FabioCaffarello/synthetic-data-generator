//! Generate command - generate data via the canonical application pipeline
//!
//! Loads YAML config, builds `ServiceContainer`, applies CLI overrides, and
//! delegates to `ServiceContainer::generate_all()` for the full
//! generate → transform → export pipeline (with storage routing).

use clap::Parser;
use std::path::PathBuf;
use syngen_application::ServiceContainer;
use syngen_core::Result;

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

        // Build ServiceContainer — loads config, validates, builds registry + transforms
        let mut container = ServiceContainer::from_yaml(&self.config)?;
        println!("✅ Configuration is valid!");

        // Sample initial RSS
        container.metrics().record_rss();

        // Apply CLI overrides
        if let Some(row_count) = self.row_count {
            container.config_mut().generation.row_count = row_count;
        }
        if let Some(seed) = self.seed {
            container.config_mut().generation.seed = Some(seed);
        }

        // Run the canonical generate → transform → export pipeline
        let results = container.generate_all(self.output.as_deref()).await?;

        // Sample peak RSS after generation
        container.metrics().record_rss();

        for r in &results {
            println!("\n📊 Schema: {}", r.schema_name);
            println!("  ✅ Generated and exported {} rows", r.row_count);
            println!("  - Data: {}", r.export_path);
            println!("  - Schema: {}", r.schema_path);
        }

        // Print performance metrics
        if let Ok(stats) = container.performance_stats().await {
            println!("\n⏱  Performance:");
            println!("  - Total rows generated: {}", stats.total_rows_generated);
            println!(
                "  - Avg generation time: {:.4} ms/row",
                stats.avg_generation_time_per_row_ms
            );
            println!("  - Export operations: {}", stats.export_operations);
            if stats.avg_export_speed_mbps > 0.0 {
                println!(
                    "  - Avg export speed: {:.2} MB/s",
                    stats.avg_export_speed_mbps
                );
            }
        }

        println!("\n✅ Generation completed successfully!");

        // Push metrics to Pushgateway (best-effort, requires PUSHGATEWAY_URL env var)
        let scenario = container
            .config()
            .metadata
            .as_ref()
            .and_then(|m| m.name.clone())
            .unwrap_or_else(|| "unknown".to_string());
        super::push_metrics_to_gateway(container.metrics(), "generate", &scenario);

        Ok(())
    }
}
