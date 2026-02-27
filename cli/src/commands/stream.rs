//! Stream command - generate data and send to a streaming sink (Kafka)

use anyhow::Result;
use clap::Args;
use futures::StreamExt;
use std::sync::Arc;
use tracing::info;

use synthetic_data_core::ports::*;
use synthetic_data_infrastructure::capabilities::generators::DefaultDataGenerator;
use synthetic_data_infrastructure::config::yaml::{
    convert_config_to_schema, parse_from_file, validate_config,
};

/// Generate data and stream to an external sink
#[derive(Args)]
pub struct StreamCommand {
    /// Configuration file path (YAML)
    #[arg(short, long)]
    pub config: std::path::PathBuf,

    /// Streaming sink type
    #[arg(long, default_value = "kafka")]
    pub sink: String,

    /// Kafka bootstrap servers
    #[arg(long, default_value = "localhost:9092")]
    pub bootstrap_servers: String,

    /// Kafka topic
    #[arg(short, long, default_value = "syngen-data")]
    pub topic: String,

    /// Override row count from config
    #[arg(long)]
    pub row_count: Option<usize>,

    /// Batch size for streaming
    #[arg(short, long, default_value_t = 100)]
    pub batch_size: usize,
}

impl StreamCommand {
    pub async fn execute(&self) -> Result<()> {
        info!("Starting syngen stream to {} sink", self.sink);

        match self.sink.as_str() {
            "kafka" => self.stream_to_kafka().await,
            other => {
                anyhow::bail!("Unsupported sink: {}. Supported: kafka", other);
            }
        }
    }

    async fn stream_to_kafka(&self) -> Result<()> {
        info!(
            "Connecting to Kafka at {} topic={}",
            self.bootstrap_servers, self.topic
        );

        // Load and validate config
        let config = parse_from_file(&self.config)?;
        validate_config(&config)?;

        let row_count = self.row_count.unwrap_or(config.generation.row_count);
        let seed = config.generation.seed;

        // Build schema from first schema config
        let schema_config = config
            .schemas
            .first()
            .ok_or_else(|| anyhow::anyhow!("No schemas defined in config"))?;
        let schema = convert_config_to_schema(schema_config)?;

        // Create generator
        let generator = Arc::new(DefaultDataGenerator::with_seed(seed));

        // Create Kafka sink
        let kafka_sink =
            synthetic_data_kafka::KafkaSink::from_bootstrap(&self.bootstrap_servers, &self.topic)
                .map_err(|e| anyhow::anyhow!("Failed to create Kafka sink: {}", e))?;

        // Start session
        let stream_config = StreamConfig {
            schema: schema.clone(),
            rate_limit: None,
            batch_size: self.batch_size,
            format: StreamFormat::Json,
            backpressure: BackpressureStrategy::Block,
        };

        let session = kafka_sink
            .start_session(stream_config)
            .await
            .map_err(|e| anyhow::anyhow!("Failed to start Kafka session: {}", e))?;
        info!("Kafka session started: {}", session.id);

        // Generate and stream
        let mut row_stream = generator
            .generate_rows_stream(&schema, row_count, self.batch_size)
            .await
            .map_err(|e| anyhow::anyhow!("Failed to create row stream: {}", e))?;

        let mut total_sent = 0usize;
        let mut total_dropped = 0usize;

        while let Some(batch_result) = row_stream.next().await {
            let batch =
                batch_result.map_err(|e| anyhow::anyhow!("Failed to generate batch: {}", e))?;
            let batch_len = batch.len();

            let result = kafka_sink
                .send_batch(session.id, batch, &schema)
                .await
                .map_err(|e| anyhow::anyhow!("Failed to send batch: {}", e))?;
            total_sent += result.rows_sent;
            total_dropped += result.rows_dropped;

            info!(
                "Sent batch: {} rows ({} dropped) in {}ms",
                batch_len, result.rows_dropped, result.latency_ms
            );
        }

        // End session
        let summary = kafka_sink
            .end_session(session.id)
            .await
            .map_err(|e| anyhow::anyhow!("Failed to end Kafka session: {}", e))?;

        println!(
            "Stream complete: {} rows sent, {} dropped, {}ms total",
            total_sent, total_dropped, summary.duration_ms
        );

        Ok(())
    }
}
