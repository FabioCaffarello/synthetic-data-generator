//! Capabilities - what the system can do
//!
//! This module contains implementations of system capabilities:
//! - Generators: Create synthetic data
//! - Validators: Validate data quality
//! - Exporters: Export data in various formats
//! - Schema: JSON Schema generation and validation

pub mod exporters;
pub mod generators;
pub mod metrics;
pub mod schema;
pub mod transforms;
