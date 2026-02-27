//! Kafka integration for synthetic data generator
//!
//! Provides `KafkaSink` implementing `StreamingSinkPort` from core,
//! enabling generated data to be published to Kafka topics.
//!
//! # Architecture
//!
//! - `producer.rs` - KafkaSink: main Kafka producer implementing StreamingSinkPort
//! - `partitioner.rs` - Partitioning strategies (round-robin, key-based, hash)
//! - `config.rs` - Kafka-specific configuration helpers

pub mod producer;
pub mod partitioner;
pub mod config;

pub use producer::KafkaSink;
pub use partitioner::PartitionStrategy;
