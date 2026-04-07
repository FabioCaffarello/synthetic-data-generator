//! KafkaSink - Kafka producer implementing StreamingSinkPort
//!
//! Publishes generated data rows to Kafka topics using rdkafka's FutureProducer.
//! Each message is wrapped in a canonical [`MessageEnvelope`] so consumers get
//! full run context (run_id, schema, batch/row sequence) without out-of-band knowledge.

use async_trait::async_trait;
use dashmap::DashMap;
use rdkafka::producer::{FutureProducer, FutureRecord, Producer};
use rdkafka::ClientConfig;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use synthetic_data_core::{domain::*, ports::*, CoreError, Result};
use uuid::Uuid;

use crate::envelope::{MessageEnvelope, RunMetadata};
use crate::partitioner::PartitionStrategy;

/// Session state tracked by KafkaSink
struct KafkaSession {
    topic: String,
    run_metadata: RunMetadata,
    partition_strategy: PartitionStrategy,
    started_at: chrono::DateTime<chrono::Utc>,
    rows_sent: AtomicU64,
    rows_dropped: AtomicU64,
    send_counter: AtomicU64,
    batch_counter: AtomicU64,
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
        let producer: FutureProducer = config.create().map_err(|e| CoreError::Kafka {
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

    /// Serialize a DataRow to a JSON `serde_json::Value` (for embedding in the envelope).
    fn row_to_json(row: &DataRow, ctx: &GenerationContext) -> Result<serde_json::Value> {
        let field_names = &ctx.field_names;
        let fields: std::collections::HashMap<&String, &DataValue> =
            row.fields.to_vec(Some(field_names)).into_iter().collect();

        serde_json::to_value(&fields).map_err(|e| CoreError::Kafka {
            message: format!("Failed to serialize row to JSON: {}", e),
        })
    }
}

#[async_trait]
impl StreamingSinkPort for KafkaSink {
    async fn start_session(&self, config: StreamConfig) -> Result<StreamSession> {
        let session_id = Uuid::new_v4();
        let now = chrono::Utc::now();

        let run_metadata = RunMetadata::new(
            session_id,
            config.schema.name.clone(),
            config.schema.version.clone(),
        );

        tracing::info!(
            run_id = %session_id,
            schema = %run_metadata.schema_name,
            topic = %self.default_topic,
            "Kafka session started"
        );

        let session = Arc::new(KafkaSession {
            topic: self.default_topic.clone(),
            run_metadata,
            partition_strategy: self.partition_strategy.clone(),
            started_at: now,
            rows_sent: AtomicU64::new(0),
            rows_dropped: AtomicU64::new(0),
            send_counter: AtomicU64::new(0),
            batch_counter: AtomicU64::new(0),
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
            .ok_or_else(|| CoreError::Kafka {
                message: format!("Session {} not found", session_id),
            })?;

        let ctx = GenerationContext::from_schema(schema);
        let start = std::time::Instant::now();
        let mut serialize_dropped = 0usize;
        let row_count = rows.len();

        let batch_seq = session.batch_counter.fetch_add(1, Ordering::Relaxed);
        let produced_at = chrono::Utc::now().to_rfc3339();

        // Phase 1: Serialize all messages upfront into owned buffers.
        // We collect (row_idx, payload_bytes, optional_key) so the data is
        // stable in memory when we hand references to FutureRecord.
        let phase1_start = std::time::Instant::now();
        let mut prepared: Vec<(usize, Vec<u8>, Option<String>)> = Vec::with_capacity(rows.len());

        for (row_idx, row) in rows.iter().enumerate() {
            let data = match Self::row_to_json(row, &ctx) {
                Ok(v) => v,
                Err(_) => {
                    serialize_dropped += 1;
                    continue;
                }
            };

            let envelope = MessageEnvelope {
                meta: session.run_metadata.clone(),
                batch_seq,
                row_seq: row_idx as u64,
                produced_at: produced_at.clone(),
                data,
            };

            let payload = match serde_json::to_vec(&envelope) {
                Ok(p) => p,
                Err(_) => {
                    serialize_dropped += 1;
                    continue;
                }
            };

            let counter = session.send_counter.fetch_add(1, Ordering::Relaxed);
            let key = session.partition_strategy.compute_key(row, &ctx, counter);

            prepared.push((row_idx, payload, key));
        }
        let phase1_us = phase1_start.elapsed().as_micros();

        // Phase 2: Enqueue all sends into librdkafka's internal buffer and
        // collect the delivery futures. FutureProducer::send_result() enqueues
        // synchronously and returns a DeliveryFuture for tracking ACKs.
        let phase2_start = std::time::Instant::now();
        let topic = &session.topic;

        let mut delivery_futures = Vec::with_capacity(prepared.len());
        let mut enqueue_fail = 0usize;

        for (_row_idx, payload, key) in prepared.iter() {
            let mut record = FutureRecord::to(topic).payload(payload);
            if let Some(ref k) = key {
                record = record.key(k.as_str());
            }
            match self.producer.send_result(record) {
                Ok(delivery_future) => {
                    delivery_futures.push(delivery_future);
                }
                Err((err, _)) => {
                    tracing::warn!(
                        run_id = %session_id,
                        batch_seq,
                        error = %err,
                        "Failed to enqueue row to Kafka"
                    );
                    enqueue_fail += 1;
                }
            }
        }
        let phase2_us = phase2_start.elapsed().as_micros();

        // Phase 3: Spawn a background task to await delivery confirmations
        // WITHOUT blocking the batch pipeline. This eliminates the synchronous
        // ACK wait (~60-375ms per batch with acks=all) that was the dominant
        // throughput bottleneck (>99% of batch time).
        let enqueue_ok = delivery_futures.len();

        // Clone the session Arc so the background task can update counters.
        // `session` is a DashMap Ref, so we clone through .value().
        let session_arc = Arc::clone(session.value());
        let sid = session_id;
        let bs = batch_seq;

        tokio::spawn(async move {
            let results = futures::future::join_all(delivery_futures).await;
            for result in results {
                match result {
                    // DeliveryFuture resolves to Result<OwnedDeliveryResult, Canceled>
                    // then OwnedDeliveryResult is Result<(partition, offset), (KafkaError, OwnedMessage)>
                    Ok(Ok(_)) => {
                        session_arc.rows_sent.fetch_add(1, Ordering::Relaxed);
                    }
                    Ok(Err((err, _))) => {
                        tracing::warn!(
                            run_id = %sid,
                            batch_seq = bs,
                            error = %err,
                            "Async delivery failure"
                        );
                        session_arc.rows_dropped.fetch_add(1, Ordering::Relaxed);
                    }
                    Err(_canceled) => {
                        session_arc.rows_dropped.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
        });

        // Report enqueue counts (not delivery counts) for immediate feedback.
        // Actual delivery counts are updated asynchronously by the background task.
        let sent = enqueue_ok;
        let dropped = serialize_dropped + enqueue_fail;

        let latency_ms = start.elapsed().as_millis() as u64;

        tracing::debug!(
            run_id = %session_id,
            batch_seq,
            row_count,
            sent,
            dropped,
            serialize_us = phase1_us,
            enqueue_us = phase2_us,
            total_ms = latency_ms,
            "Batch enqueued"
        );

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
            .ok_or_else(|| CoreError::Kafka {
                message: format!("Session {} not found", session_id),
            })?;

        // Flush all pending messages. With async enqueue (send_result), many
        // messages may still be in-flight here. rdkafka's flush() can return
        // prematurely on some platforms, so we retry in a loop up to the
        // overall deadline.
        let flush_deadline = std::time::Instant::now() + Duration::from_secs(30);
        loop {
            match self.producer.flush(Duration::from_millis(500)) {
                Ok(()) => break,
                Err(_) if std::time::Instant::now() < flush_deadline => {
                    // Some messages still in-flight, retry
                    continue;
                }
                Err(e) => {
                    return Err(CoreError::Kafka {
                        message: format!("Failed to flush Kafka producer: {}", e),
                    });
                }
            }
        }

        let total_rows = session.rows_sent.load(Ordering::Relaxed) as usize;
        let total_dropped = session.rows_dropped.load(Ordering::Relaxed) as usize;
        let total_batches = session.batch_counter.load(Ordering::Relaxed);
        let duration_ms = (chrono::Utc::now() - session.started_at).num_milliseconds() as u64;

        tracing::info!(
            run_id = %session_id,
            total_rows,
            total_dropped,
            total_batches,
            duration_ms,
            "Kafka session ended"
        );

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
