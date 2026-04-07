//! CLI commands module

pub mod generate;
pub mod init;
pub mod schema;
pub mod serve;
pub mod stream;
pub mod validate;

pub use generate::*;
pub use init::*;
pub use schema::*;
pub use serve::*;
pub use stream::*;
pub use validate::*;

use synthetic_data_infrastructure::capabilities::metrics::PrometheusMetrics;

/// Push metrics to Prometheus Pushgateway if `PUSHGATEWAY_URL` is set.
///
/// This enables one-shot perf runs (generate, stream) to publish their final
/// metrics to the observability stack. The Pushgateway acts as a bridge:
/// the CLI pushes once at exit, and Prometheus scrapes the Pushgateway.
///
/// URL path encodes labels: `/metrics/job/syngen_perf/command/{command}/scenario/{scenario}`
///
/// Does nothing if `PUSHGATEWAY_URL` is not set. Logs a warning on failure
/// but never fails the run — observability is best-effort.
pub fn push_metrics_to_gateway(metrics: &PrometheusMetrics, command: &str, scenario: &str) {
    let base_url = match std::env::var("PUSHGATEWAY_URL") {
        Ok(url) if !url.is_empty() => url,
        _ => return,
    };

    let url = format!(
        "{}/metrics/job/syngen_perf/command/{}/scenario/{}",
        base_url.trim_end_matches('/'),
        command,
        scenario,
    );

    let body = metrics.render_with_timestamp(true);

    tracing::info!(url = %url, "Pushing metrics to Pushgateway");

    match ureq::put(&url)
        .content_type("text/plain; version=0.0.4; charset=utf-8")
        .send(body.as_bytes())
    {
        Ok(_) => tracing::info!("Metrics pushed to Pushgateway successfully"),
        Err(e) => tracing::warn!(error = %e, "Failed to push metrics to Pushgateway (non-fatal)"),
    }
}
