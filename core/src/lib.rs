//! # Synthetic Data Core
//!
//! Domain layer containing business logic, entities, and application services.
//! This crate implements Clean Architecture + Domain-Driven Design patterns.

pub mod application;
pub mod config;
pub mod domain;
pub mod plugins;
pub mod ports;

pub use domain::*;
pub use ports::*;

// Re-export commonly used external types
pub use chrono;
pub use uuid;

/// Core error type for the synthetic data generator.
///
/// Every library crate in this workspace uses `CoreError` as its error type.
/// Only binary targets (CLI) should use `anyhow::Error` for ad-hoc context.
#[derive(thiserror::Error, Debug, serde::Serialize)]
pub enum CoreError {
    #[error("Validation error: {message}")]
    Validation { message: String },

    #[error("Configuration error: {message}")]
    Configuration { message: String },

    #[error("Generation error: {message}")]
    Generation { message: String },

    #[error("Schema error: {message}")]
    Schema { message: String },

    #[error("Field error: {message}")]
    Field { message: String },

    #[error("Type conversion error: {message}")]
    TypeConversion { message: String },

    #[error("Streaming error: {message}")]
    Streaming { message: String },

    #[error("Kafka error: {message}")]
    Kafka { message: String },

    #[error("Export error: {message}")]
    Export { message: String },

    #[error("IO error: {message}")]
    Io { message: String },

    #[error("Plugin error: {message}")]
    Plugin { message: String },
}

pub type Result<T> = std::result::Result<T, CoreError>;

// Re-export for convenience
pub use chrono::{DateTime, Utc};
pub use uuid::Uuid;
