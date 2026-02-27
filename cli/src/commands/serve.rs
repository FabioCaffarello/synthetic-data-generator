//! Serve command - starts the streaming WebSocket + REST API server

use anyhow::Result;
use clap::Args;
use tracing::info;

/// Start the streaming server (WebSocket + REST API)
#[derive(Args)]
pub struct ServeCommand {
    /// Configuration file path (YAML)
    #[arg(short, long, default_value = "config.yaml")]
    pub config: String,

    /// Server host address
    #[arg(long, default_value = "0.0.0.0")]
    pub host: String,

    /// Server port
    #[arg(short, long, default_value_t = 8080)]
    pub port: u16,

    /// Maximum concurrent sessions
    #[arg(long, default_value_t = 100)]
    pub max_sessions: usize,

    /// Rate limit (rows per second, 0 = unlimited)
    #[arg(long, default_value_t = 0)]
    pub rate_limit: usize,
}

impl ServeCommand {
    pub async fn execute(&self) -> Result<()> {
        info!(
            "Starting syngen streaming server on {}:{}",
            self.host, self.port
        );

        let server_config = synthetic_data_streaming::server::ServerConfig {
            host: self.host.clone(),
            port: self.port,
            max_sessions: self.max_sessions,
            rate_limit: if self.rate_limit > 0 {
                Some(self.rate_limit)
            } else {
                None
            },
            cors_origins: None,
        };

        synthetic_data_streaming::server::create_server(server_config)
            .await
            .map_err(|e| anyhow::anyhow!("Server error: {}", e))?;

        Ok(())
    }
}
