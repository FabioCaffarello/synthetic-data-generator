//! WebSocket sink implementation of StreamingSinkPort
//!
//! Delivers generated rows to connected WebSocket clients via fan-out.
//! Uses bounded channels per connection for backpressure control.

use async_trait::async_trait;
use dashmap::DashMap;
use std::sync::Arc;
use synthetic_data_core::domain::*;
use synthetic_data_core::ports::*;
use synthetic_data_core::Result;
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::rate_limiter::RateLimiter;
use crate::session::SessionManager;

/// Message sent to WebSocket consumers
#[derive(Debug, Clone, serde::Serialize)]
pub struct WsMessage {
    pub session_id: Uuid,
    pub batch_index: u64,
    pub rows: Vec<serde_json::Value>,
    pub schema_name: String,
}

/// A connected WebSocket consumer
struct WsConnection {
    sender: mpsc::Sender<String>,
}

/// WebSocket streaming sink
pub struct WebSocketSink {
    connections: Arc<DashMap<Uuid, WsConnection>>,
    session_manager: Arc<SessionManager>,
    rate_limiter: Option<Arc<RateLimiter>>,
    batch_counter: std::sync::atomic::AtomicU64,
}

impl WebSocketSink {
    /// Create a new WebSocket sink
    pub fn new(
        session_manager: Arc<SessionManager>,
        rate_limiter: Option<Arc<RateLimiter>>,
    ) -> Self {
        Self {
            connections: Arc::new(DashMap::new()),
            session_manager,
            rate_limiter,
            batch_counter: std::sync::atomic::AtomicU64::new(0),
        }
    }

    /// Register a new WebSocket connection
    pub fn add_connection(&self, id: Uuid, sender: mpsc::Sender<String>) {
        self.connections.insert(id, WsConnection { sender });
    }

    /// Remove a WebSocket connection
    pub fn remove_connection(&self, id: &Uuid) {
        self.connections.remove(id);
    }

    /// Get the number of connected clients
    pub fn connection_count(&self) -> usize {
        self.connections.len()
    }

    /// Fan-out a message to all connected clients
    async fn fan_out(&self, message: &str) -> (usize, usize) {
        let mut sent = 0;
        let mut failed = 0;
        let mut disconnected = Vec::new();

        for entry in self.connections.iter() {
            match entry.value().sender.try_send(message.to_string()) {
                Ok(()) => sent += 1,
                Err(mpsc::error::TrySendError::Full(_)) => {
                    // Channel full - backpressure
                    failed += 1;
                }
                Err(mpsc::error::TrySendError::Closed(_)) => {
                    disconnected.push(*entry.key());
                    failed += 1;
                }
            }
        }

        // Clean up disconnected clients
        for id in disconnected {
            self.connections.remove(&id);
        }

        (sent, failed)
    }
}

#[async_trait]
impl StreamingSinkPort for WebSocketSink {
    async fn start_session(&self, config: StreamConfig) -> Result<StreamSession> {
        let schema_name = config.schema.name.clone();
        let session_id = self
            .session_manager
            .start_session(schema_name)
            .map_err(|e| synthetic_data_core::CoreError::Streaming { message: e })?;

        Ok(StreamSession {
            id: session_id,
            started_at: chrono::Utc::now(),
            config,
        })
    }

    async fn send_batch(
        &self,
        session_id: Uuid,
        rows: Vec<DataRow>,
        schema: &DataSchema,
    ) -> Result<StreamSendResult> {
        let start = std::time::Instant::now();

        // Apply rate limiting if configured
        let rows_to_send = if let Some(limiter) = &self.rate_limiter {
            let allowed = limiter.acquire(rows.len()).await;
            &rows[..allowed]
        } else {
            &rows[..]
        };

        let batch_index = self
            .batch_counter
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);

        // Serialize rows to JSON
        let ctx = GenerationContext::from_schema(schema);
        let json_rows: Vec<serde_json::Value> = rows_to_send
            .iter()
            .map(|row| {
                let mut map = serde_json::Map::new();
                for field in &schema.fields {
                    if let Some(value) = row.get_field(&field.name, Some(&ctx)) {
                        map.insert(field.name.clone(), data_value_to_json(value));
                    }
                }
                serde_json::Value::Object(map)
            })
            .collect();

        let message = WsMessage {
            session_id,
            batch_index,
            rows: json_rows,
            schema_name: schema.name.clone(),
        };

        let serialized = serde_json::to_string(&message).map_err(|e| {
            synthetic_data_core::CoreError::Streaming {
                message: format!("Failed to serialize batch: {}", e),
            }
        })?;

        let (sent_to, failed) = self.fan_out(&serialized).await;
        let rows_sent = if sent_to > 0 { rows_to_send.len() } else { 0 };
        let rows_dropped = rows.len() - rows_to_send.len();

        self.session_manager
            .record_send(session_id, rows_sent, rows_dropped);

        Ok(StreamSendResult {
            rows_sent,
            rows_dropped: rows_dropped + if failed > 0 { rows_to_send.len() } else { 0 },
            latency_ms: start.elapsed().as_millis() as u64,
        })
    }

    async fn end_session(&self, session_id: Uuid) -> Result<StreamSessionSummary> {
        self.session_manager.drain_session(session_id);

        let info = self
            .session_manager
            .close_session(session_id)
            .ok_or_else(|| synthetic_data_core::CoreError::Streaming {
                message: format!("Session {} not found", session_id),
            })?;

        let duration_ms = (chrono::Utc::now() - info.started_at).num_milliseconds() as u64;

        Ok(StreamSessionSummary {
            session_id,
            total_rows: info.rows_sent,
            duration_ms,
        })
    }

    async fn health_check(&self) -> Result<bool> {
        Ok(true)
    }
}

/// Convert a DataValue to serde_json::Value for serialization
fn data_value_to_json(value: &DataValue) -> serde_json::Value {
    match value {
        DataValue::String(s) => serde_json::Value::String(s.clone()),
        DataValue::Integer(i) => serde_json::Value::Number(serde_json::Number::from(*i)),
        DataValue::Float(f) => serde_json::Number::from_f64(*f)
            .map(serde_json::Value::Number)
            .unwrap_or(serde_json::Value::Null),
        DataValue::Boolean(b) => serde_json::Value::Bool(*b),
        DataValue::Null => serde_json::Value::Null,
        DataValue::DateTime(dt) => serde_json::Value::String(dt.to_rfc3339()),
        DataValue::Uuid(u) => serde_json::Value::String(u.to_string()),
        DataValue::Json(v) => v.clone(),
        DataValue::Array(arr) => {
            serde_json::Value::Array(arr.iter().map(data_value_to_json).collect())
        }
        DataValue::Object(map) => {
            let json_map: serde_json::Map<String, serde_json::Value> = map
                .iter()
                .map(|(k, v)| (k.clone(), data_value_to_json(v)))
                .collect();
            serde_json::Value::Object(json_map)
        }
    }
}
