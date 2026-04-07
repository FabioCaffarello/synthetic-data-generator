# Performance Benchmark Configs

Official benchmark configs for `syngen`. All configs share the **same canonical 7-field schema** with identical seed and parallelism — only the export target varies, ensuring comparability.

## Canonical Schema (shared across all configs)

| Field | Type | Distribution | Purpose |
|-------|------|-------------|---------|
| `event_id` | uuid | — | Primary key (no unique constraint overhead) |
| `user_id` | string(12) | uniform | Fixed-length string generation |
| `event_type` | string/enum | uniform (5 values) | Categorical with low cardinality |
| `timestamp` | date_time | uniform (2024 range) | Temporal field |
| `duration_ms` | integer | exponential(λ=0.002) | Skewed distribution, integer path |
| `amount` | float | lognormal(μ=3.0, σ=1.5) | Heavy-tail distribution, float path |
| `is_mobile` | boolean | p=0.65 | Minimal overhead baseline |

## Official Docker Baseline (4 scenarios)

These are the **primary, comparable benchmarks**. All produce 1M rows with `seed: 42`, `parallelism: true`. Run via `make perf-docker-baseline` (local + S3) or individually.

### Local + S3 Baseline

Batch size: `10000`. Run via `make perf-docker-baseline`.

| Config | Capability Measured | Format | Target | Makefile |
|--------|-------------------|--------|--------|----------|
| `local-json-1m.yaml` | JSON serialization throughput | JSON | container volume | `perf-docker-local-json-1m` |
| `local-parquet-1m.yaml` | Columnar export throughput | Parquet (snappy) | container volume | `perf-docker-local-parquet-1m` |
| `docker-minio-json-1m.yaml` | S3 network overhead (vs local JSON) | JSON | s3://syngen-perf/ | `perf-docker-minio-json-1m` |

**Why these 3:** Local JSON is the reference. Parquet isolates format overhead. MinIO JSON isolates network overhead (same format as local JSON, different target).

### Kafka Throughput Baseline

| Config | Capability Measured | Volume | acks | batch_size | Makefile |
|--------|-------------------|--------|------|------------|----------|
| `docker-kafka-stream-1m.yaml` | Kafka fire-and-forget producer throughput | 1M rows | `0` | `100000` | `perf-docker-kafka-1m` / `docker-stream-perf-1m` |

**What this measures:** Maximum producer throughput to a single-partition Kafka topic with `acks=0` (fire-and-forget). The broker does not acknowledge receipt. This is an **upper-bound throughput baseline**, not a durability or production-readiness benchmark.

**What this does NOT measure:**
- Durable delivery (`acks=1` or `acks=all` would add broker acknowledgment overhead)
- Consumer-side validation (no consumer group reads the data)
- Multi-partition throughput (topic has 1 partition)
- Backpressure behavior under sustained load

**Validated result (2026-03-28):** 1,000,000 rows in 3.059s (~327k rows/s), 10 batches, 0 drops. Confirmed by Kafka offset delta.

## Diagnostic Scenarios

These measure **compound variables** or serve as quick smoke tests. Not promoted to baseline.

| Config | What It Measures | Volume | acks | batch_size | Makefile | Role |
|--------|-----------------|--------|------|------------|----------|------|
| `docker-minio-parquet-1m.yaml` | S3 + columnar (compound) | 1M rows | — | 10000 | `perf-docker-minio-parquet-1m` | Compound diagnostic |
| `docker-kafka-stream-100k.yaml` | Kafka producer smoke test | 100k rows | `1` | `10000` | `perf-docker-kafka-100k` | Quick Kafka smoke (leader-ack) |

### Kafka `acks` Divergence (by design)

The Kafka configs intentionally use different `acks` settings to measure different things:

| Config | acks | Meaning | Use case |
|--------|------|---------|----------|
| `docker-kafka-stream-1m.yaml` | `0` | Fire-and-forget (no broker ack) | Upper-bound throughput baseline |
| `docker-kafka-stream-100k.yaml` | `1` | Leader acknowledges | Quick smoke with basic durability |
| `kafka-stream-1m.yaml` (host) | `all` | All replicas acknowledge | Host-local with full durability |
| `kafka-stream.yaml` (example) | `all` | All replicas acknowledge | Example config for users |

This is **not an inconsistency** — each config targets a different point on the throughput-durability tradeoff. The official baseline (`docker-kafka-stream-1m.yaml`, `acks=0`) measures the generator's maximum output rate. The smoke test (`docker-kafka-stream-100k.yaml`, `acks=1`) validates basic delivery. The host config (`kafka-stream-1m.yaml`, `acks=all`) exercises the full durability path.

## Host-Local Convenience Configs (not Docker baseline)

These run on the host with `cargo run --release` and require no Docker. Useful for format comparison and localhost infra testing.

| Config | Notes |
|--------|-------|
| `local-csv-1m.yaml` | CSV format variant |
| `local-avro-1m.yaml` | Avro format variant (~8x slower, schema encoding overhead) |
| `minio-json-1m.yaml` | Requires MinIO at `localhost:9000` |
| `minio-parquet-1m.yaml` | Requires MinIO at `localhost:9000` |
| `kafka-stream-1m.yaml` | Requires Kafka at `localhost:9092` (`acks=all`, `batch_size=1000`) |

## Quick Start (Docker)

```bash
# 1. Start infrastructure (or use: make docker-dev for full stack)
make perf-docker-infra-up

# 2. Run official local+S3 baseline (3 scenarios, ~3-5 min)
make perf-docker-baseline

# 3. Run Kafka 1M baseline standalone
make docker-stream-perf-1m

# 4. Run everything including diagnostics (baseline + minio-parquet + kafka-100k + kafka-1m)
make perf-docker-all

# 5. Tear down
make perf-docker-infra-down
```

## Comparability Rules

- **Seed**: `42` across all configs (deterministic data)
- **Batch size**: `10000` for local/S3; `100000` for Kafka 1M baseline; `10000` for Kafka 100k smoke
- **Parallelism**: `enabled: true`, rayon default (num_cpus threads)
- **Correlations**: none (pure batch generation — no row-by-row path)
- **Build**: always `--release` (Makefile targets enforce this)
- **Kafka acks**: varies by scenario (see acks divergence table above)

## Observability Limitation

The Docker perf runs (`generate`, `stream`) are **one-shot containers** — they start, produce data, and exit. Prometheus scrapes only the long-running `synthetic-data-server` (mode `serve`), which is a separate process. Therefore, **Kafka throughput metrics from perf runs are NOT visible in Grafana/Prometheus**. Validation must use Kafka broker tools (offset delta, consumer sampling) and CLI output logs.

## Out of Scope

- Correlation-driven generation (row-by-row mode — different codepath)
- Multi-schema FK resolution
- Unique constraint collision overhead
- WebSocket streaming (`syngen serve`)
- Compression comparison (gzip vs zstd vs snappy)
- Memory profiling (RSS/peak)
- Kafka durable-delivery baseline (`acks=1` or `acks=all` at 1M scale)
- Multi-partition Kafka throughput
- Consumer-side end-to-end validation
