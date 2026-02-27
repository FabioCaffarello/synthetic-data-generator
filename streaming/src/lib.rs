//! Streaming server for synthetic data generation
//!
//! Provides WebSocket streaming, REST API, session management, and rate limiting
//! for real-time delivery of generated synthetic data.

pub mod server;
pub mod ws_sink;
pub mod session;
pub mod rate_limiter;
pub mod api;
pub mod health;
