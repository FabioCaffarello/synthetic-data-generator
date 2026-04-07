//! Health check endpoints
//!
//! Provides health and readiness checks for the streaming server.

use serde::Serialize;

/// Health status response
#[derive(Debug, Clone, Serialize)]
pub struct HealthStatus {
    pub status: String,
    pub version: String,
    pub uptime_seconds: u64,
    pub active_sessions: usize,
}

/// System status response
#[derive(Debug, Clone, Serialize)]
pub struct SystemStatus {
    pub status: String,
    pub version: String,
    pub uptime_seconds: u64,
    pub active_sessions: usize,
    pub total_rows_generated: u64,
    pub memory_usage_bytes: u64,
}
