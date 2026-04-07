//! Serve command - starts the streaming WebSocket + REST API server
//!
//! Loads YAML config via `ServiceContainer::from_yaml()`, resolves streaming
//! server settings from `integration.streaming`, applies CLI overrides, and
//! starts the server. Follows the same canonical config path as Generate/Stream.

use anyhow::Result;
use clap::Args;
use std::path::PathBuf;
use tracing::info;

use synthetic_data_application::ServiceContainer;

/// Start the streaming server (WebSocket + REST API)
#[derive(Args)]
pub struct ServeCommand {
    /// Configuration file path (YAML)
    #[arg(short, long)]
    pub config: PathBuf,

    /// Server host address (overrides YAML integration.streaming.server.host)
    #[arg(long)]
    pub host: Option<String>,

    /// Server port (overrides YAML integration.streaming.server.port)
    #[arg(short, long)]
    pub port: Option<u16>,

    /// Maximum concurrent sessions (overrides YAML integration.streaming.max_sessions)
    #[arg(long)]
    pub max_sessions: Option<usize>,

    /// Rate limit in rows per second (overrides YAML integration.streaming.rate_limit.rows_per_second, 0 = unlimited)
    #[arg(long)]
    pub rate_limit: Option<usize>,
}

impl ServeCommand {
    pub async fn execute(&self) -> Result<()> {
        println!("Loading configuration from: {}", self.config.display());

        // Canonical path: load config, validate, build registry + transforms
        let container = ServiceContainer::from_yaml(&self.config)
            .map_err(|e| anyhow::anyhow!("Failed to load config: {}", e))?;

        println!("Configuration is valid!");

        // Resolve server config: YAML first, CLI overrides on top
        let server_config = self.resolve_server_config(container.config());

        info!(
            host = %server_config.host,
            port = %server_config.port,
            max_sessions = %server_config.max_sessions,
            "Starting syngen streaming server"
        );

        synthetic_data_streaming::server::create_server(server_config)
            .await
            .map_err(|e| anyhow::anyhow!("Server error: {}", e))?;

        Ok(())
    }

    /// Build `streaming::server::ServerConfig` from YAML `integration.streaming`, with CLI overrides.
    fn resolve_server_config(
        &self,
        config: &synthetic_data_core::config::GenerationConfig,
    ) -> synthetic_data_streaming::server::ServerConfig {
        let streaming = config
            .integration
            .as_ref()
            .and_then(|i| i.streaming.as_ref());

        let yaml_server = streaming.and_then(|s| s.server.as_ref());

        // Base values from YAML, falling back to sensible defaults
        let host = yaml_server
            .and_then(|s| s.host.clone())
            .unwrap_or_else(|| "0.0.0.0".to_string());
        let port = yaml_server.and_then(|s| s.port).unwrap_or(8080);
        let max_sessions = streaming.and_then(|s| s.max_sessions).unwrap_or(100);
        let rate_limit = streaming
            .and_then(|s| s.rate_limit.as_ref())
            .map(|r| r.rows_per_second);
        let cors_origins = yaml_server.and_then(|s| s.cors_origins.clone());

        // Apply CLI overrides
        let host = self.host.clone().unwrap_or(host);
        let port = self.port.unwrap_or(port);
        let max_sessions = self.max_sessions.unwrap_or(max_sessions);
        let rate_limit = match self.rate_limit {
            Some(0) => None,
            Some(rl) => Some(rl),
            None => rate_limit,
        };

        synthetic_data_streaming::server::ServerConfig {
            host,
            port,
            max_sessions,
            rate_limit,
            cors_origins,
        }
    }
}
