//! KafkaSink - Kafka producer implementing StreamingSinkPort
//!
//! Publishes generated data rows to Kafka topics using rdkafka's FutureProducer.
//! Supports configurable partitioning, compression, and delivery guarantees.

use async_trait::async_trait;
use dashmap::DashMap;
use rdkafka::producer::{FutureProducer, FutureRecord, Producer};
use rdkafka::ClientConfig;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use synthetic_data_core::{domain::*, ports::*, CoreError, Result};
use uuid::Uuid;

use crate::partitioner::PartitionStrategy;

/// Session state tracked by KafkaSink
struct KafkaSession {
    topic: String,
    #[allow(dead_code)]
    schema: DataSchema,
    partition_strategy: PartitionStrategy,
    started_at: chrono::DateTime<chrono::Utc>,
    rows_sent: AtomicU64,
    rows_dropped: AtomicU64,
    send_counter: AtomicU64,
}

/// Kafka streaming sink implementing StreamingSinkPort
pub struct KafkaSink {
    producer: FutureProducer,
    default_topic: String,
    partition_strategy: PartitionStrategy,
    sessions: DashMap<Uuid, Arc<KafkaSession>>,
    delivery_timeout: Duration,
}

impl KafkaSink {
    /// Create a new KafkaSink from an rdkafka ClientConfig
    pub fn new(
        config: ClientConfig,
        default_topic: String,
        partition_strategy: PartitionStrategy,
    ) -> Result<Self> {
        let producer: FutureProducer = config.create().map_err(|e| CoreError::Export {
            message: format!("Failed to create Kafka producer: {}", e),
        })?;

        Ok(Self {
            producer,
            default_topic,
            partition_strategy,
            sessions: DashMap::new(),
            delivery_timeout: Duration::from_secs(5),
        })
    }

    /// Create from bootstrap servers with defaults
    pub fn from_bootstrap(bootstrap_servers: &str, topic: &str) -> Result<Self> {
        let config =
            crate::config::build_producer_config(bootstrap_servers, None, None, None, None, None);

        Self::new(config, topic.to_string(), PartitionStrategy::default())
    }

    /// Set delivery timeout
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.delivery_timeout = timeout;
        self
    }

    /// Serialize a DataRow to JSON bytes for Kafka
    fn serialize_row(row: &DataRow, ctx: &GenerationContext) -> Result<Vec<u8>> {
        let field_names = &ctx.field_names;
        let fields: std::collections::HashMap<&String, &DataValue> =
            row.fields.to_vec(Some(field_names)).into_iter().collect();

        serde_json::to_vec(&fields).map_err(|e| CoreError::Export {
            message: format!("Failed to serialize row to JSON: {}", e),
        })
    }
}

#[async_trait]
impl StreamingSinkPort for KafkaSink {
    async fn start_session(&self, config: StreamConfig) -> Result<StreamSession> {
        let session_id = Uuid::new_v4();
        let now = chrono::Utc::now();

        let session = Arc::new(KafkaSession {
            topic: self.default_topic.clone(),
            schema: config.schema.clone(),
            partition_strategy: self.partition_strategy.clone(),
            started_at: now,
            rows_sent: AtomicU64::new(0),
            rows_dropped: AtomicU64::new(0),
            send_counter: AtomicU64::new(0),
        });

        self.sessions.insert(session_id, session);

        Ok(StreamSession {
            id: session_id,
            started_at: now,
            config,
        })
    }

    async fn send_batch(
        &self,
        session_id: Uuid,
        rows: Vec<DataRow>,
        schema: &DataSchema,
    ) -> Result<StreamSendResult> {
        let session = self
            .sessions
            .get(&session_id)
            .ok_or_else(|| CoreError::Export {
                message: format!("Session {} not found", session_id),
            })?;

        let ctx = GenerationContext::from_schema(schema);
        let start = std::time::Instant::now();
        let mut sent = 0usize;
        let mut dropped = 0usize;

        for row in &rows {
            let payload = match Self::serialize_row(row, &ctx) {
                Ok(p) => p,
                Err(_) => {
                    dropped += 1;
                    continue;
                }
            };

            let counter = session.send_counter.fetch_add(1, Ordering::Relaxed);
            let key = session.partition_strategy.compute_key(row, &ctx, counter);

            let mut record = FutureRecord::to(&session.topic).payload(&payload);

            // rdkafka's FutureRecord needs a reference to the key
            let key_string;
            if let Some(ref k) = key {
                key_string = k.clone();
                record = record.key(&key_string);
            }

            match self.producer.send(record, self.delivery_timeout).await {
                Ok(_) => {
                    sent += 1;
                }
                Err((err, _)) => {
                    tracing::warn!("Failed to send row to Kafka: {}", err);
                    dropped += 1;
                }
            }
        }

        session.rows_sent.fetch_add(sent as u64, Ordering::Relaxed);
        session
            .rows_dropped
            .fetch_add(dropped as u64, Ordering::Relaxed);

        let latency_ms = start.elapsed().as_millis() as u64;

        Ok(StreamSendResult {
            rows_sent: sent,
            rows_dropped: dropped,
            latency_ms,
        })
    }

    async fn end_session(&self, session_id: Uuid) -> Result<StreamSessionSummary> {
        let (_, session) = self
            .sessions
            .remove(&session_id)
            .ok_or_else(|| CoreError::Export {
                message: format!("Session {} not found", session_id),
            })?;

        // Flush any pending messages
        self.producer
            .flush(self.delivery_timeout)
            .map_err(|e| CoreError::Export {
                message: format!("Failed to flush Kafka producer: {}", e),
            })?;

        let total_rows = session.rows_sent.load(Ordering::Relaxed) as usize;
        let duration_ms = (chrono::Utc::now() - session.started_at).num_milliseconds() as u64;

        Ok(StreamSessionSummary {
            session_id,
            total_rows,
            duration_ms,
        })
    }

    async fn health_check(&self) -> Result<bool> {
        // Simple health check: the producer was created successfully
        // A more thorough check would involve metadata requests
        Ok(true)
    }
}
