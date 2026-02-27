//! # Synthetic Data Application
//!
//! Application layer providing use case orchestration and service wiring.
//! Acts as the bridge between CLI/API boundaries and the domain + infrastructure layers.
//!
//! ## Design
//!
//! - `ServiceContainer` wires infrastructure adapters to domain ports via `PluginRegistry`
//! - Use case functions orchestrate multi-step workflows
//! - CLI and API crates depend on this layer instead of wiring directly

#[allow(deprecated)]
pub mod exporter_factory;
mod service_container;

#[allow(deprecated)]
pub use exporter_factory::*;
pub use service_container::*;

pub use synthetic_data_core::{CoreError, Result};
