//! Data exporters - implementations of DataExporterPort
//!
//! Exporters write generated data to various formats (JSON, Parquet, Avro, CSV, Delta)
//! with mandatory JSON Schema generation.

pub mod avro;
pub mod csv;
pub mod json;
pub mod parquet;
pub mod plugin_adapters;
// pub mod delta;    // Will be implemented next

pub use csv::*;
pub use json::*;
pub use parquet::*;

// Re-export trait for convenience
pub use synthetic_data_core::ports::DataExporterPort;
