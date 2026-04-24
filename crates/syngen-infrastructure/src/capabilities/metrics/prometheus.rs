//! Prometheus metrics implementation of MetricsPort
//!
//! Tracks generation throughput, export durations, active sessions,
//! and memory usage via Prometheus counters, histograms, and gauges.

use async_trait::async_trait;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use syngen_core::{ports::*, Result};

/// Prometheus-compatible metrics collector implementing MetricsPort
///
/// Uses atomic counters for thread-safe, lock-free metric recording.
/// The `render()` method produces Prometheus text exposition format.
pub struct PrometheusMetrics {
    // Counters
    rows_generated_total: AtomicU64,
    validations_total: AtomicU64,
    validations_success: AtomicU64,
    export_operations_total: AtomicU64,

    // Accumulators for averages
    generation_time_total_ms: AtomicU64,
    export_size_total_bytes: AtomicU64,
    export_time_total_ms: AtomicU64,

    // Gauges
    active_sessions: AtomicUsize,

    // Memory tracking
    peak_rss_bytes: AtomicU64,

    // Histograms (simplified bucket-based)
    generation_durations: Mutex<Vec<f64>>,
    export_durations: Mutex<Vec<f64>>,

    // Kafka-specific counters
    kafka_batches_total: AtomicU64,
    kafka_rows_sent_total: AtomicU64,
    kafka_rows_dropped_total: AtomicU64,
    kafka_errors_total: AtomicU64,
    kafka_flush_calls_total: AtomicU64,

    // Kafka-specific accumulators
    kafka_batch_duration_total_ms: AtomicU64,
    kafka_flush_duration_total_ms: AtomicU64,
}

/// Get current process RSS memory usage in bytes.
///
/// Uses platform-specific APIs: `mach_task_info` on macOS, `/proc/self/statm` on Linux.
/// Returns 0 if memory info is unavailable.
pub fn get_memory_usage_bytes() -> u64 {
    #[cfg(target_os = "macos")]
    {
        use std::mem;
        extern "C" {
            fn mach_task_self() -> u32;
            fn task_info(
                target_task: u32,
                flavor: u32,
                task_info_out: *mut LibcTaskBasicInfo,
                task_info_count: *mut u32,
            ) -> i32;
        }
        #[repr(C)]
        struct LibcTaskBasicInfo {
            virtual_size: u64,
            resident_size: u64,
            resident_size_max: u64,
            user_time: [u32; 2],
            system_time: [u32; 2],
            policy: i32,
            suspend_count: i32,
        }
        // SAFETY: mem::zeroed() is safe for this FFI data structure (all fields are primitive)
        let mut info: LibcTaskBasicInfo = unsafe { mem::zeroed() };
        let mut count = (mem::size_of::<LibcTaskBasicInfo>() / mem::size_of::<u32>()) as u32;
        // SAFETY: FFI call to mach_task_info; mach_task_self() returns current task port
        let kr = unsafe {
            task_info(
                mach_task_self(),
                20, // MACH_TASK_BASIC_INFO
                &mut info as *mut _ as *mut _,
                &mut count,
            )
        };
        if kr == 0 {
            info.resident_size
        } else {
            0
        }
    }
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string("/proc/self/statm")
            .ok()
            .and_then(|s| s.split_whitespace().nth(1)?.parse::<u64>().ok())
            .map(|pages| pages * 4096)
            .unwrap_or(0)
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        0
    }
}

impl PrometheusMetrics {
    pub fn new() -> Self {
        Self {
            rows_generated_total: AtomicU64::new(0),
            validations_total: AtomicU64::new(0),
            validations_success: AtomicU64::new(0),
            export_operations_total: AtomicU64::new(0),
            generation_time_total_ms: AtomicU64::new(0),
            export_size_total_bytes: AtomicU64::new(0),
            export_time_total_ms: AtomicU64::new(0),
            active_sessions: AtomicUsize::new(0),
            peak_rss_bytes: AtomicU64::new(0),
            generation_durations: Mutex::new(Vec::new()),
            export_durations: Mutex::new(Vec::new()),
            kafka_batches_total: AtomicU64::new(0),
            kafka_rows_sent_total: AtomicU64::new(0),
            kafka_rows_dropped_total: AtomicU64::new(0),
            kafka_errors_total: AtomicU64::new(0),
            kafka_flush_calls_total: AtomicU64::new(0),
            kafka_batch_duration_total_ms: AtomicU64::new(0),
            kafka_flush_duration_total_ms: AtomicU64::new(0),
        }
    }

    /// Set the number of active sessions (gauge)
    pub fn set_active_sessions(&self, count: usize) {
        self.active_sessions.store(count, Ordering::Relaxed);
    }

    /// Record a Kafka batch send result
    pub fn record_kafka_batch(&self, rows_sent: u64, rows_dropped: u64, duration_ms: u64) {
        self.kafka_batches_total.fetch_add(1, Ordering::Relaxed);
        self.kafka_rows_sent_total
            .fetch_add(rows_sent, Ordering::Relaxed);
        self.kafka_rows_dropped_total
            .fetch_add(rows_dropped, Ordering::Relaxed);
        self.kafka_batch_duration_total_ms
            .fetch_add(duration_ms, Ordering::Relaxed);
        if rows_dropped > 0 {
            self.kafka_errors_total
                .fetch_add(rows_dropped, Ordering::Relaxed);
        }
    }

    /// Record a Kafka flush operation
    pub fn record_kafka_flush(&self, duration_ms: u64) {
        self.kafka_flush_calls_total.fetch_add(1, Ordering::Relaxed);
        self.kafka_flush_duration_total_ms
            .fetch_add(duration_ms, Ordering::Relaxed);
    }

    /// Record current RSS memory, keeping the peak value
    pub fn record_rss(&self) {
        let current = get_memory_usage_bytes();
        self.peak_rss_bytes.fetch_max(current, Ordering::Relaxed);
    }

    /// Render metrics in Prometheus text exposition format, optionally with a
    /// completion timestamp gauge (used when pushing to Pushgateway).
    pub fn render_with_timestamp(&self, include_timestamp: bool) -> String {
        let mut out = self.render();
        if include_timestamp {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs_f64();
            out.push_str(&format!(
                "\n# HELP syngen_run_completed_timestamp_seconds Unix timestamp when the run completed\n\
                 # TYPE syngen_run_completed_timestamp_seconds gauge\n\
                 syngen_run_completed_timestamp_seconds {now:.3}\n"
            ));
        }
        out
    }

    /// Render metrics in Prometheus text exposition format
    pub fn render(&self) -> String {
        let rows = self.rows_generated_total.load(Ordering::Relaxed);
        let validations = self.validations_total.load(Ordering::Relaxed);
        let validations_ok = self.validations_success.load(Ordering::Relaxed);
        let exports = self.export_operations_total.load(Ordering::Relaxed);
        let gen_time = self.generation_time_total_ms.load(Ordering::Relaxed);
        let export_bytes = self.export_size_total_bytes.load(Ordering::Relaxed);
        let export_time = self.export_time_total_ms.load(Ordering::Relaxed);
        let sessions = self.active_sessions.load(Ordering::Relaxed);
        let peak_rss = self.peak_rss_bytes.load(Ordering::Relaxed);

        // Kafka metrics
        let k_batches = self.kafka_batches_total.load(Ordering::Relaxed);
        let k_rows_sent = self.kafka_rows_sent_total.load(Ordering::Relaxed);
        let k_rows_dropped = self.kafka_rows_dropped_total.load(Ordering::Relaxed);
        let k_errors = self.kafka_errors_total.load(Ordering::Relaxed);
        let k_flush_calls = self.kafka_flush_calls_total.load(Ordering::Relaxed);
        let k_batch_dur = self.kafka_batch_duration_total_ms.load(Ordering::Relaxed);
        let k_flush_dur = self.kafka_flush_duration_total_ms.load(Ordering::Relaxed);

        let avg_gen_time = if rows > 0 {
            gen_time as f64 / rows as f64
        } else {
            0.0
        };

        let rows_per_sec = if gen_time > 0 {
            rows as f64 / (gen_time as f64 / 1000.0)
        } else {
            0.0
        };

        let avg_export_speed = if export_time > 0 {
            (export_bytes as f64 / 1_048_576.0) / (export_time as f64 / 1000.0)
        } else {
            0.0
        };

        let validation_rate = if validations > 0 {
            validations_ok as f64 / validations as f64
        } else {
            1.0
        };

        let avg_batch_ms = if k_batches > 0 {
            k_batch_dur as f64 / k_batches as f64
        } else {
            0.0
        };

        let avg_flush_ms = if k_flush_calls > 0 {
            k_flush_dur as f64 / k_flush_calls as f64
        } else {
            0.0
        };

        format!(
            "# HELP syngen_rows_generated_total Total rows generated\n\
             # TYPE syngen_rows_generated_total counter\n\
             syngen_rows_generated_total {rows}\n\
             \n\
             # HELP syngen_rows_per_second Current generation throughput\n\
             # TYPE syngen_rows_per_second gauge\n\
             syngen_rows_per_second {rows_per_sec:.1}\n\
             \n\
             # HELP syngen_generation_avg_ms Average generation time per row in milliseconds\n\
             # TYPE syngen_generation_avg_ms gauge\n\
             syngen_generation_avg_ms {avg_gen_time:.4}\n\
             \n\
             # HELP syngen_validations_total Total validation operations\n\
             # TYPE syngen_validations_total counter\n\
             syngen_validations_total {validations}\n\
             \n\
             # HELP syngen_validation_success_rate Validation success rate\n\
             # TYPE syngen_validation_success_rate gauge\n\
             syngen_validation_success_rate {validation_rate:.4}\n\
             \n\
             # HELP syngen_export_operations_total Total export operations\n\
             # TYPE syngen_export_operations_total counter\n\
             syngen_export_operations_total {exports}\n\
             \n\
             # HELP syngen_export_speed_mbps Average export speed in MB/s\n\
             # TYPE syngen_export_speed_mbps gauge\n\
             syngen_export_speed_mbps {avg_export_speed:.2}\n\
             \n\
             # HELP syngen_active_sessions Number of active streaming sessions\n\
             # TYPE syngen_active_sessions gauge\n\
             syngen_active_sessions {sessions}\n\
             \n\
             # HELP syngen_kafka_batches_total Total Kafka batches sent\n\
             # TYPE syngen_kafka_batches_total counter\n\
             syngen_kafka_batches_total {k_batches}\n\
             \n\
             # HELP syngen_kafka_rows_sent_total Total rows delivered to Kafka\n\
             # TYPE syngen_kafka_rows_sent_total counter\n\
             syngen_kafka_rows_sent_total {k_rows_sent}\n\
             \n\
             # HELP syngen_kafka_rows_dropped_total Total rows dropped during Kafka delivery\n\
             # TYPE syngen_kafka_rows_dropped_total counter\n\
             syngen_kafka_rows_dropped_total {k_rows_dropped}\n\
             \n\
             # HELP syngen_kafka_errors_total Total Kafka delivery errors\n\
             # TYPE syngen_kafka_errors_total counter\n\
             syngen_kafka_errors_total {k_errors}\n\
             \n\
             # HELP syngen_kafka_flush_calls_total Total Kafka flush operations\n\
             # TYPE syngen_kafka_flush_calls_total counter\n\
             syngen_kafka_flush_calls_total {k_flush_calls}\n\
             \n\
             # HELP syngen_kafka_batch_avg_ms Average Kafka batch send duration in milliseconds\n\
             # TYPE syngen_kafka_batch_avg_ms gauge\n\
             syngen_kafka_batch_avg_ms {avg_batch_ms:.2}\n\
             \n\
             # HELP syngen_kafka_flush_avg_ms Average Kafka flush duration in milliseconds\n\
             # TYPE syngen_kafka_flush_avg_ms gauge\n\
             syngen_kafka_flush_avg_ms {avg_flush_ms:.2}\n\
             \n\
             # HELP syngen_peak_rss_bytes Peak resident set size in bytes\n\
             # TYPE syngen_peak_rss_bytes gauge\n\
             syngen_peak_rss_bytes {peak_rss}\n"
        )
    }
}

impl Default for PrometheusMetrics {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl MetricsPort for PrometheusMetrics {
    async fn record_generation_time(&self, duration_ms: u64, rows_generated: usize) {
        self.rows_generated_total
            .fetch_add(rows_generated as u64, Ordering::Relaxed);
        self.generation_time_total_ms
            .fetch_add(duration_ms, Ordering::Relaxed);

        if let Ok(mut durations) = self.generation_durations.lock() {
            durations.push(duration_ms as f64);
            // Keep only last 10000 entries to bound memory
            if durations.len() > 10_000 {
                durations.drain(..5_000);
            }
        }
    }

    async fn record_validation_result(&self, success: bool, _errors_found: usize) {
        self.validations_total.fetch_add(1, Ordering::Relaxed);
        if success {
            self.validations_success.fetch_add(1, Ordering::Relaxed);
        }
    }

    async fn record_export_operation(&self, _format: &str, size_bytes: usize, duration_ms: u64) {
        self.export_operations_total.fetch_add(1, Ordering::Relaxed);
        self.export_size_total_bytes
            .fetch_add(size_bytes as u64, Ordering::Relaxed);
        self.export_time_total_ms
            .fetch_add(duration_ms, Ordering::Relaxed);

        if let Ok(mut durations) = self.export_durations.lock() {
            durations.push(duration_ms as f64);
            if durations.len() > 10_000 {
                durations.drain(..5_000);
            }
        }
    }

    async fn get_performance_stats(&self) -> Result<PerformanceStats> {
        let rows = self.rows_generated_total.load(Ordering::Relaxed) as usize;
        let gen_time = self.generation_time_total_ms.load(Ordering::Relaxed);
        let validations = self.validations_total.load(Ordering::Relaxed) as usize;
        let validations_ok = self.validations_success.load(Ordering::Relaxed);
        let exports = self.export_operations_total.load(Ordering::Relaxed) as usize;
        let export_bytes = self.export_size_total_bytes.load(Ordering::Relaxed);
        let export_time = self.export_time_total_ms.load(Ordering::Relaxed);

        let avg_gen = if rows > 0 {
            gen_time as f64 / rows as f64
        } else {
            0.0
        };

        let validation_rate = if validations > 0 {
            validations_ok as f64 / validations as f64
        } else {
            1.0
        };

        let avg_export_speed = if export_time > 0 {
            (export_bytes as f64 / 1_048_576.0) / (export_time as f64 / 1000.0)
        } else {
            0.0
        };

        Ok(PerformanceStats {
            avg_generation_time_per_row_ms: avg_gen,
            total_rows_generated: rows,
            total_validations: validations,
            validation_success_rate: validation_rate,
            export_operations: exports,
            avg_export_speed_mbps: avg_export_speed,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_record_generation() {
        let metrics = PrometheusMetrics::new();

        metrics.record_generation_time(100, 1000).await;
        metrics.record_generation_time(200, 2000).await;

        let stats = metrics.get_performance_stats().await.unwrap();
        assert_eq!(stats.total_rows_generated, 3000);
        assert!((stats.avg_generation_time_per_row_ms - 0.1).abs() < 0.001);
    }

    #[tokio::test]
    async fn test_record_validation() {
        let metrics = PrometheusMetrics::new();

        metrics.record_validation_result(true, 0).await;
        metrics.record_validation_result(true, 0).await;
        metrics.record_validation_result(false, 3).await;

        let stats = metrics.get_performance_stats().await.unwrap();
        assert_eq!(stats.total_validations, 3);
        assert!((stats.validation_success_rate - 2.0 / 3.0).abs() < 0.01);
    }

    #[tokio::test]
    async fn test_render_prometheus_format() {
        let metrics = PrometheusMetrics::new();
        metrics.record_generation_time(1000, 10000).await;
        metrics.set_active_sessions(5);

        let output = metrics.render();
        assert!(output.contains("syngen_rows_generated_total 10000"));
        assert!(output.contains("syngen_active_sessions 5"));
        assert!(output.contains("# TYPE syngen_rows_generated_total counter"));
    }

    #[tokio::test]
    async fn test_record_export() {
        let metrics = PrometheusMetrics::new();

        metrics
            .record_export_operation("json", 1_048_576, 1000)
            .await;

        let stats = metrics.get_performance_stats().await.unwrap();
        assert_eq!(stats.export_operations, 1);
        assert!((stats.avg_export_speed_mbps - 1.0).abs() < 0.01);
    }

    #[test]
    fn test_record_kafka_batch() {
        let metrics = PrometheusMetrics::new();

        metrics.record_kafka_batch(100, 2, 50);
        metrics.record_kafka_batch(98, 0, 45);

        let output = metrics.render();
        assert!(output.contains("syngen_kafka_batches_total 2"));
        assert!(output.contains("syngen_kafka_rows_sent_total 198"));
        assert!(output.contains("syngen_kafka_rows_dropped_total 2"));
        assert!(output.contains("syngen_kafka_errors_total 2"));
        // avg batch duration = (50+45)/2 = 47.50
        assert!(output.contains("syngen_kafka_batch_avg_ms 47.50"));
    }

    #[test]
    fn test_record_kafka_flush() {
        let metrics = PrometheusMetrics::new();

        metrics.record_kafka_flush(120);
        metrics.record_kafka_flush(80);

        let output = metrics.render();
        assert!(output.contains("syngen_kafka_flush_calls_total 2"));
        // avg flush duration = (120+80)/2 = 100.00
        assert!(output.contains("syngen_kafka_flush_avg_ms 100.00"));
    }

    #[test]
    fn test_kafka_metrics_render_zero_state() {
        let metrics = PrometheusMetrics::new();
        let output = metrics.render();

        assert!(output.contains("syngen_kafka_batches_total 0"));
        assert!(output.contains("syngen_kafka_rows_sent_total 0"));
        assert!(output.contains("syngen_kafka_rows_dropped_total 0"));
        assert!(output.contains("syngen_kafka_errors_total 0"));
        assert!(output.contains("syngen_kafka_flush_calls_total 0"));
        assert!(output.contains("syngen_kafka_batch_avg_ms 0.00"));
        assert!(output.contains("syngen_kafka_flush_avg_ms 0.00"));
    }
}
