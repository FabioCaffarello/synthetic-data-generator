//! Axum server combining WebSocket and REST API
//!
//! Entry point for the streaming server. Configures routes, middleware,
//! WebSocket upgrade, and graceful shutdown.

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    response::IntoResponse,
    routing::get,
    Router,
};
use futures::{StreamExt, SinkExt};
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;
use tracing;
use uuid::Uuid;

use crate::api::{self, AppState};
use crate::session::SessionManager;
use crate::ws_sink::WebSocketSink;
use crate::rate_limiter::RateLimiter;

/// Server configuration
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub max_sessions: usize,
    pub rate_limit: Option<usize>,
    pub cors_origins: Option<Vec<String>>,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: "0.0.0.0".to_string(),
            port: 8080,
            max_sessions: 100,
            rate_limit: None,
            cors_origins: None,
        }
    }
}

/// Shared server state
#[derive(Clone)]
pub struct ServerState {
    pub ws_sink: Arc<WebSocketSink>,
    pub session_manager: Arc<SessionManager>,
    pub app_state: AppState,
    pub cancel_token: CancellationToken,
}

/// Create and start the streaming server
pub async fn create_server(config: ServerConfig) -> Result<(), Box<dyn std::error::Error>> {
    let session_manager = Arc::new(SessionManager::new(config.max_sessions));
    let rate_limiter = config.rate_limit.map(|r| Arc::new(RateLimiter::new(r, None)));

    let ws_sink = Arc::new(WebSocketSink::new(
        session_manager.clone(),
        rate_limiter,
    ));

    let metrics = Arc::new(synthetic_data_infrastructure::capabilities::metrics::PrometheusMetrics::new());

    let app_state = AppState {
        session_manager: session_manager.clone(),
        start_time: std::time::Instant::now(),
        total_rows: Arc::new(std::sync::atomic::AtomicU64::new(0)),
        metrics,
    };

    let cancel_token = CancellationToken::new();

    let server_state = ServerState {
        ws_sink,
        session_manager,
        app_state: app_state.clone(),
        cancel_token: cancel_token.clone(),
    };

    // Build the router
    let app = Router::new()
        .route("/ws", get(ws_upgrade_handler))
        .with_state(server_state)
        .merge(api::create_api_router(app_state))
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http());

    let addr = format!("{}:{}", config.host, config.port);
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!("Streaming server listening on {}", addr);

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal(cancel_token))
        .await?;

    Ok(())
}

/// WebSocket upgrade handler
async fn ws_upgrade_handler(
    ws: WebSocketUpgrade,
    State(state): State<ServerState>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_ws_connection(socket, state))
}

/// Handle an individual WebSocket connection
async fn handle_ws_connection(socket: WebSocket, state: ServerState) {
    let connection_id = Uuid::new_v4();
    let (mut ws_sender, mut ws_receiver) = socket.split();

    // Create a channel for this connection
    let (tx, mut rx) = mpsc::channel::<String>(1024);
    state.ws_sink.add_connection(connection_id, tx);

    tracing::info!("WebSocket client connected: {}", connection_id);

    // Forward messages from channel to WebSocket
    let send_task = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            if ws_sender
                .send(Message::Text(msg.into()))
                .await
                .is_err()
            {
                break;
            }
        }
    });

    // Handle incoming messages (ping/pong, close)
    let recv_task = tokio::spawn(async move {
        while let Some(msg) = ws_receiver.next().await {
            match msg {
                Ok(Message::Close(_)) => break,
                Ok(Message::Ping(data)) => {
                    // Pong is handled automatically by axum
                    let _ = data;
                }
                Err(_) => break,
                _ => {}
            }
        }
    });

    // Wait for either task to complete
    tokio::select! {
        _ = send_task => {},
        _ = recv_task => {},
    }

    state.ws_sink.remove_connection(&connection_id);
    tracing::info!("WebSocket client disconnected: {}", connection_id);
}

/// Graceful shutdown signal
async fn shutdown_signal(cancel_token: CancellationToken) {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("Failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("Failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {
            tracing::info!("Received Ctrl+C, shutting down...");
        },
        _ = terminate => {
            tracing::info!("Received SIGTERM, shutting down...");
        },
        _ = cancel_token.cancelled() => {
            tracing::info!("Cancellation token triggered, shutting down...");
        },
    }
}
