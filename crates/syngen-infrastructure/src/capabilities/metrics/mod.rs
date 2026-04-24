//! Metrics and observability implementations
//!
//! Provides Prometheus metrics and OpenTelemetry tracing for the syngen system.

pub mod prometheus;

pub use self::prometheus::{get_memory_usage_bytes, PrometheusMetrics};
