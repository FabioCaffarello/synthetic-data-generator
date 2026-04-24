# Missing Panels

Panels requested by the article spec that do not exist in the current Grafana dashboards.

---

## 1. Export Throughput per Format (05-export-throughput.png)

**What the article needs**: Export rate per format (JSON/CSV/Parquet/Avro) as a comparative bar chart.

**Which dashboard**: syngen-perf-runs

**Why it's missing**: The current dashboards track total throughput (`syngen_rows_per_second`) but don't break down by export format. The `syngen_export_speed_mbps` metric on the overview dashboard is a single scalar, not per-format.

**Suggested PromQL**: Requires adding a `format` label to the pushed metrics. Once available:
```promql
syngen_export_speed_mbps{job="syngen_perf"}
```
With labels: `format="json"`, `format="csv"`, `format="parquet"`, `format="avro"`

**Alternative**: Run all 4 local format benchmarks (`make perf-local-1m`) and push each with a distinct `scenario` label. Then use the existing `syngen_rows_per_second{job="syngen_perf"}` query filtered by scenario names containing the format.

---

## 2. Memory Footprint / RSS (06-memory-footprint.png)

**What the article needs**: RSS memory staying flat during a 1M row run, proving bounded allocation.

**Which dashboard**: syngen-overview or syngen-perf-runs

**Why it's missing**: syngen does not currently expose a `process_resident_memory_bytes` or equivalent metric. The memory introspection in `syngen-streaming/src/api.rs` (mach_task_info on macOS) is used for the `/metrics` endpoint but only in the long-running `serve` mode, and the metric is not registered as a Prometheus gauge.

**Suggested PromQL** (once the metric is exposed):
```promql
process_resident_memory_bytes{job="synthetic-data-server"}
```

**Implementation needed**:
1. Register `syngen_memory_rss_bytes` as a Prometheus gauge in the metrics module
2. Update it periodically (e.g., every 1s) in the serve mode
3. For perf runs, push final RSS to Pushgateway as `syngen_peak_rss_bytes`

---

## 3. P50/P95/P99 Latency Histogram (04-latency-histogram.png)

**What the article needs**: P50/P95/P99 latency for generation batches as a histogram.

**Which dashboard**: syngen-perf-runs

**Why it's missing**: The current metrics track only average latency (`syngen_generation_avg_ms`). Percentile tracking requires a histogram or summary metric type, which is not implemented.

**Suggested PromQL** (once histogram is available):
```promql
histogram_quantile(0.50, rate(syngen_generation_duration_seconds_bucket[5m]))
histogram_quantile(0.95, rate(syngen_generation_duration_seconds_bucket[5m]))
histogram_quantile(0.99, rate(syngen_generation_duration_seconds_bucket[5m]))
```

**Implementation needed**:
1. Add a Prometheus histogram (`syngen_generation_duration_seconds`) in the metrics module
2. Observe each batch generation duration
3. For perf runs, push histogram summary to Pushgateway

---

## 4. Consumer Lag (03-kafka-consumer-lag.png)

**What the article needs**: Kafka consumer lag staying flat/near-zero while producer runs.

**Which dashboard**: syngen-perf-runs

**Why it's missing**: syngen is a producer-only tool. Consumer lag requires a consumer group to be active, which is outside syngen's scope. The metric would come from Kafka itself or a monitoring tool like Burrow.

**Not actionable for syngen** -- would require a separate consumer application and JMX/Kafka exporter in the Docker Compose stack.

---

## Summary

| Requested | Status | Effort |
|-----------|--------|--------|
| Export throughput per format | Missing label; workaround via scenario names | Low (run 4 perf variants) |
| Memory footprint (RSS) | No metric exposed | Medium (add gauge + periodic update) |
| P50/P95/P99 latency | No histogram metric | Medium (add histogram type) |
| Consumer lag | Out of scope (producer-only tool) | N/A |
