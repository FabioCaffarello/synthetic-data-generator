//! REST API endpoints for the streaming server
//!
//! Provides endpoints for session management, generation control,
//! configuration validation, and system status.

use axum::{
    extract::State,
    extract::Path,
    http::StatusCode,
    response::Json,
    routing::{get, post, delete},
    Router,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use uuid::Uuid;

use crate::health::{HealthStatus, SystemStatus};
use crate::session::SessionManager;

use synthetic_data_infrastructure::capabilities::metrics::PrometheusMetrics;

/// Shared application state
#[derive(Clone)]
pub struct AppState {
    pub session_manager: Arc<SessionManager>,
    pub start_time: std::time::Instant,
    pub total_rows: Arc<std::sync::atomic::AtomicU64>,
    pub metrics: Arc<PrometheusMetrics>,
}

/// Request to start a generation session
#[derive(Debug, Deserialize)]
pub struct StartSessionRequest {
    pub schema_name: String,
    pub row_count: Option<usize>,
    pub batch_size: Option<usize>,
    pub rate_limit: Option<usize>,
}

/// Response for session creation
#[derive(Debug, Serialize)]
pub struct SessionResponse {
    pub session_id: Uuid,
    pub status: String,
}

/// Response for listing sessions
#[derive(Debug, Serialize)]
pub struct SessionListResponse {
    pub sessions: Vec<crate::session::SessionInfo>,
    pub total: usize,
}

/// Create the REST API router
pub fn create_api_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health_check))
        .route("/api/v1/status", get(system_status))
        .route("/api/v1/sessions", get(list_sessions))
        .route("/api/v1/sessions", post(create_session))
        .route("/api/v1/sessions/{id}", delete(delete_session))
        .route("/api/v1/validate", post(validate_config))
        .route("/api/v1/metrics", get(prometheus_metrics))
        .with_state(state)
}

/// Health check endpoint
async fn health_check(State(state): State<AppState>) -> Json<HealthStatus> {
    Json(HealthStatus {
        status: "ok".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        uptime_seconds: state.start_time.elapsed().as_secs(),
        active_sessions: state.session_manager.active_count(),
    })
}

/// System status endpoint
async fn system_status(State(state): State<AppState>) -> Json<SystemStatus> {
    Json(SystemStatus {
        status: "ok".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        uptime_seconds: state.start_time.elapsed().as_secs(),
        active_sessions: state.session_manager.active_count(),
        total_rows_generated: state.total_rows.load(std::sync::atomic::Ordering::Relaxed),
        memory_usage_bytes: 0, // TODO: implement actual memory tracking
    })
}

/// List active sessions
async fn list_sessions(State(state): State<AppState>) -> Json<SessionListResponse> {
    let sessions = state.session_manager.list_sessions();
    let total = sessions.len();
    Json(SessionListResponse { sessions, total })
}

/// Create a new streaming session
async fn create_session(
    State(state): State<AppState>,
    Json(request): Json<StartSessionRequest>,
) -> Result<(StatusCode, Json<SessionResponse>), (StatusCode, String)> {
    match state.session_manager.start_session(request.schema_name) {
        Ok(session_id) => Ok((
            StatusCode::CREATED,
            Json(SessionResponse {
                session_id,
                status: "active".to_string(),
            }),
        )),
        Err(e) => Err((StatusCode::TOO_MANY_REQUESTS, e)),
    }
}

/// Delete (stop) a session
async fn delete_session(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<SessionResponse>, (StatusCode, String)> {
    match state.session_manager.close_session(id) {
        Some(_) => Ok(Json(SessionResponse {
            session_id: id,
            status: "closed".to_string(),
        })),
        None => Err((
            StatusCode::NOT_FOUND,
            format!("Session {} not found", id),
        )),
    }
}

/// Prometheus metrics endpoint
async fn prometheus_metrics(State(state): State<AppState>) -> String {
    state.metrics.set_active_sessions(state.session_manager.active_count());
    state.metrics.render()
}

/// Validate a YAML configuration
async fn validate_config(
    body: String,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    match serde_yaml::from_str::<synthetic_data_core::config::GenerationConfig>(&body) {
        Ok(config) => match config.validate() {
            Ok(()) => Ok(Json(serde_json::json!({
                "valid": true,
                "schemas": config.schemas.len(),
            }))),
            Err(e) => Ok(Json(serde_json::json!({
                "valid": false,
                "error": e.to_string(),
            }))),
        },
        Err(e) => Err((
            StatusCode::BAD_REQUEST,
            format!("Invalid YAML: {}", e),
        )),
    }
}
