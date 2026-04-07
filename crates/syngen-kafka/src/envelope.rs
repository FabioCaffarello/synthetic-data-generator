//! Canonical message envelope for Kafka delivery.
//!
//! Every message produced by syngen wraps the generated row data inside a
//! self-describing envelope so consumers can identify the run, schema, and
//! ordering without out-of-band knowledge.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Per-run metadata attached to every message in a streaming session.
///
/// Created once when a session starts and cloned into each envelope.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunMetadata {
    /// Unique identifier for this generation run / session.
    pub run_id: Uuid,
    /// Name of the schema being generated (e.g. "users", "orders").
    pub schema_name: String,
    /// Schema version string from the YAML config.
    pub schema_version: String,
    /// syngen version that produced the data.
    pub syngen_version: String,
}

impl RunMetadata {
    pub fn new(run_id: Uuid, schema_name: String, schema_version: String) -> Self {
        Self {
            run_id,
            schema_name,
            schema_version,
            syngen_version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }
}

/// Canonical Kafka message envelope.
///
/// ```json
/// {
///   "meta": { "run_id": "...", "schema_name": "users", ... },
///   "batch_seq": 3,
///   "row_seq": 42,
///   "produced_at": "2026-03-26T12:00:00Z",
///   "data": { "id": 123, "name": "John" }
/// }
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageEnvelope {
    /// Run-level metadata (shared across all messages in a session).
    pub meta: RunMetadata,
    /// Monotonically increasing batch sequence number within the session.
    pub batch_seq: u64,
    /// Row sequence number within the batch (0-indexed).
    pub row_seq: u64,
    /// ISO-8601 timestamp when the message was produced.
    pub produced_at: String,
    /// The actual generated row data.
    pub data: serde_json::Value,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_envelope_serialization_roundtrip() {
        let meta = RunMetadata::new(Uuid::nil(), "users".to_string(), "1.0".to_string());
        let envelope = MessageEnvelope {
            meta,
            batch_seq: 1,
            row_seq: 0,
            produced_at: "2026-03-26T12:00:00Z".to_string(),
            data: serde_json::json!({"id": 42, "name": "test"}),
        };

        let json = serde_json::to_string(&envelope).unwrap();
        let parsed: MessageEnvelope = serde_json::from_str(&json).unwrap();

        assert_eq!(parsed.meta.run_id, Uuid::nil());
        assert_eq!(parsed.meta.schema_name, "users");
        assert_eq!(parsed.batch_seq, 1);
        assert_eq!(parsed.row_seq, 0);
        assert_eq!(parsed.data["id"], 42);
    }

    #[test]
    fn test_run_metadata_includes_syngen_version() {
        let meta = RunMetadata::new(Uuid::new_v4(), "orders".to_string(), "2.0".to_string());
        assert!(!meta.syngen_version.is_empty());
    }
}
