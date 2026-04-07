//! Kafka integration for synthetic data generator
//!
//! Provides `KafkaSink` implementing `StreamingSinkPort` from core,
//! enabling generated data to be published to Kafka topics with a
//! canonical message envelope.
//!
//! # Architecture
//!
//! - `envelope.rs` - Canonical message envelope (RunMetadata + MessageEnvelope)
//! - `producer.rs` - KafkaSink: main Kafka producer implementing StreamingSinkPort
//! - `partitioner.rs` - Partitioning strategies (round-robin, key-based, hash)
//! - `config.rs` - KafkaDeliveryConfig, rdkafka configuration helpers

pub mod config;
pub mod envelope;
pub mod partitioner;
pub mod producer;

pub use config::KafkaDeliveryConfig;
pub use envelope::{MessageEnvelope, RunMetadata};
pub use partitioner::PartitionStrategy;
pub use producer::KafkaSink;
