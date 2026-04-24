//! Stream command - generate data and deliver to Kafka via application layer
//!
//! Resolves Kafka settings from YAML config, applies CLI overrides, and
//! delegates to `ServiceContainer::stream_to_kafka()` for the canonical pipeline.

use anyhow::Result;
use clap::Args;
use tracing::info;

use syngen_application::{KafkaDeliveryConfig, ServiceContainer};

/// Generate data and stream to an external sink (Kafka)
#[derive(Args)]
pub struct StreamCommand {
    /// Configuration file path (YAML)
    #[arg(short, long)]
    pub config: std::path::PathBuf,

    /// Kafka bootstrap servers (overrides YAML integration.kafka.bootstrap_servers)
    #[arg(long)]
    pub bootstrap_servers: Option<String>,

    /// Kafka topic (overrides YAML integration.kafka.topic)
    #[arg(short, long)]
    pub topic: Option<String>,

    /// Override row count from config
    #[arg(long)]
    pub row_count: Option<usize>,

    /// Batch size for streaming (overrides YAML generation.batch_size)
    #[arg(short, long)]
    pub batch_size: Option<usize>,
}

impl StreamCommand {
    pub async fn execute(&self) -> Result<()> {
        // Build ServiceContainer — loads config, builds registry + transforms
        let container = ServiceContainer::from_yaml(&self.config)
            .map_err(|e| anyhow::anyhow!("Failed to load config: {}", e))?;

        // Resolve Kafka delivery config: YAML first, CLI overrides on top
        let mut delivery_config = self.resolve_delivery_config(container.config());

        // Apply CLI overrides
        if let Some(ref servers) = self.bootstrap_servers {
            delivery_config.bootstrap_servers = servers.clone();
        }
        if let Some(ref topic) = self.topic {
            delivery_config.topic = topic.clone();
        }

        info!(
            bootstrap_servers = %delivery_config.bootstrap_servers,
            topic = %delivery_config.topic,
            partition_strategy = ?delivery_config.partition_strategy,
            acks = %delivery_config.acks,
            "Starting Kafka delivery"
        );

        // Sample initial RSS
        container.metrics().record_rss();

        // Resolve batch size: CLI override > YAML generation.batch_size > default 1000
        let batch_size = self
            .batch_size
            .unwrap_or_else(|| container.config().generation.batch_size.unwrap_or(1000));

        info!(batch_size, "Resolved streaming batch size");

        let results = container
            .stream_to_kafka(&delivery_config, self.row_count, batch_size)
            .await
            .map_err(|e| anyhow::anyhow!("Kafka streaming failed: {}", e))?;

        // Sample peak RSS after streaming
        container.metrics().record_rss();

        for r in &results {
            println!(
                "Schema '{}': {} rows sent, {} dropped, {}ms",
                r.schema_name, r.rows_sent, r.rows_dropped, r.duration_ms
            );
        }

        // Print performance metrics
        if let Ok(stats) = container.performance_stats().await {
            println!(
                "\nPerformance: {} rows total, {:.4} ms/row avg",
                stats.total_rows_generated, stats.avg_generation_time_per_row_ms
            );
        }

        // Push metrics to Pushgateway (best-effort, requires PUSHGATEWAY_URL env var)
        let scenario = container
            .config()
            .metadata
            .as_ref()
            .and_then(|m| m.name.clone())
            .unwrap_or_else(|| "unknown".to_string());
        super::push_metrics_to_gateway(container.metrics(), "stream", &scenario);

        Ok(())
    }

    /// Build `KafkaDeliveryConfig` from YAML config, falling back to defaults.
    fn resolve_delivery_config(
        &self,
        config: &syngen_core::config::GenerationConfig,
    ) -> KafkaDeliveryConfig {
        match config.integration.as_ref().and_then(|i| i.kafka.as_ref()) {
            Some(kafka_yaml) => KafkaDeliveryConfig::from_yaml_config(kafka_yaml),
            None => KafkaDeliveryConfig::default(),
        }
    }
}
