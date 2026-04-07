# Performance Baseline

Captured: 2026-03-27 | Platform: macOS Darwin 24.6.0 (Apple Silicon) | Rust: 1.90 | Profile: release

This document records the official performance baseline for the synthetic-data-generator.
It exists so that future changes can be evaluated against measured reality, not aspirational targets.

## How to reproduce

```bash
# Criterion microbenchmarks (generation + export hot paths)
make bench

# CLI pipeline benchmarks (end-to-end generate + export)
make bench-quick
```

## Criterion Microbenchmarks

### Generation

| Benchmark | ns/iter | +/- | Derived |
|-----------|---------|-----|---------|
| `generate_row/5_fields` | 1,658 | 24 | ~603k rows/s |
| `generate_row/10_fields` | 2,606 | 40 | ~384k rows/s |
| `generate_rows_batch/5_fields/100` | 166,510 | 2,995 | ~600k rows/s |
| `generate_rows_batch/5_fields/1000` | 1,002,436 | 39,536 | ~998k rows/s |
| `generate_rows_batch/5_fields/10000` | 6,795,565 | 97,303 | ~1.47M rows/s |
| `datarow/set_field` (5 fields) | 954 | 3 | |
| `datarow/get_field` (5 lookups) | 140 | 0 | |
| `datavalue_clone/string` | 14 | 0 | |
| `datavalue_clone/integer` | 3 | 0 | |
| `datavalue_clone/float` | 3 | 0 | |

Key observation: batch generation amortizes per-row overhead — throughput improves
from ~600k rows/s (batch=100) to ~1.47M rows/s (batch=10000).

### Export

| Benchmark | ns/iter | +/- | Derived throughput |
|-----------|---------|-----|--------------------|
| `export_json/rows/100` | 87,524 | 8,015 | ~1.14M rows/s |
| `export_json/rows/1000` | 371,834 | 104,295 | ~2.69M rows/s |
| `export_csv/rows/100` | 87,371 | 4,560 | ~1.14M rows/s |
| `export_csv/rows/1000` | 370,449 | 54,652 | ~2.70M rows/s |
| `export_parquet/rows/100` | 105,591 | 4,797 | ~947k rows/s |
| `export_parquet/rows/1000` | 377,118 | 7,304 | ~2.65M rows/s |
| `export_avro/rows/100` | 401,957 | 5,121 | ~249k rows/s |
| `export_avro/rows/1000` | 2,935,442 | 35,118 | ~341k rows/s |

Key observation: JSON/CSV/Parquet are comparable (~2.7M rows/s at 1k).
Avro is ~8x slower, dominated by schema encoding overhead.

## CLI Pipeline (end-to-end)

### Generate + Export

| Scenario | Rows | Schemas | ms/row | Notes |
|----------|------|---------|--------|-------|
| basic-users (JSON) | 100 | 1 | 0.010 | Stable across 3 runs |
| e-commerce (JSON) | 1000 x 3 | 3 (users, products, orders w/ FK) | 0.010 | Includes FK resolution |
| basic-users (JSON) | 1500 | 1 | 0.023 | Export speed: 268 MB/s |

### Stream to Kafka (small-scale, host-local, acks=all)

| Scenario | Rows/schema | Schemas | ms/row avg | Notes |
|----------|-------------|---------|------------|-------|
| kafka-stream | 500 | 2 | 0.22-0.49 | First run includes producer warmup |
| kafka-stream | 1000 | 2 | 0.19-0.25 | Stable after warmup |

Small-scale Kafka streaming with `acks=all` and `batch_size=100` is slower per-row than local
generation due to serialization, envelope wrapping, and broker acknowledgment round-trips.

## Docker Compose: Kafka 1M Throughput Baseline

Captured: 2026-03-28 | Platform: Docker (linux/amd64) on macOS Apple Silicon | acks=0

Official Kafka throughput baseline using the canonical 7-field schema at 1M scale.
Run via `make docker-stream-perf-1m` (requires `make docker-dev` or Kafka running in compose).

| Metric | Value |
|--------|-------|
| Rows | 1,000,000 |
| Batches | 10 (batch_size=100000) |
| Duration | 3.059s |
| Throughput | ~327k rows/s |
| Dropped | 0 |
| acks | `0` (fire-and-forget) |
| Topic | `syngen-data` (CLI override) / `syngen-perf-events` (config default) |
| Partitions | 1 |
| Verification | Kafka offset delta = exactly 1,000,000 |

### What this measures

Maximum producer output rate: generation + JSON serialization + envelope wrapping + Kafka
produce call, with `acks=0` (broker does not acknowledge). This is the **upper bound** of the
Kafka delivery path — real-world throughput with `acks=1` or `acks=all` will be lower.

### What this does NOT measure

- **Durable delivery**: `acks=0` means the broker may silently drop messages under pressure
- **Consumer throughput**: no consumer group validates receipt
- **Multi-partition scaling**: single partition, no parallelism on the Kafka side
- **Backpressure**: 1M rows is a burst, not sustained load
- **Observability**: one-shot containers are not scraped by Prometheus (see below)

### Observability gap

Perf runs (`generate`, `stream`) execute as ephemeral Docker containers that exit after
completion. Prometheus only scrapes the long-running `synthetic-data-server` (mode `serve`).
Therefore, Kafka throughput numbers from perf runs are **not visible in Grafana dashboards**.
Validation relies on: CLI output logs, Kafka offset verification, and broker-side tools.

## CI Regression Detection

The `bench.yml` workflow runs criterion benchmarks on every PR and compares
against the main branch baseline:

- **>10% regression**: flagged with red indicator in PR comment
- **5-10% regression**: flagged with yellow indicator
- **<5% change**: green, within noise

This is automated — no manual intervention required.

## What this baseline does NOT cover

- **Parallelism**: `generation.parallelism` controls row assembly threads; benchmarks use the default (rayon global pool, num_cpus threads)
- **Memory usage**: no RSS/peak-memory tracking; only throughput is measured
- **P99 latency**: criterion reports mean+stddev, not percentile distributions
- **S3/MinIO export**: no benchmark for remote storage upload (latency is network-dominated)
- **WebSocket streaming**: no benchmark for `syngen serve` throughput
- **Unique constraint cost**: generation with unique constraints has O(n) collision checking
  that becomes visible at >1500 rows for email patterns
- **Kafka durable delivery at 1M scale**: the Kafka 1M baseline uses `acks=0`; no `acks=1`/`acks=all` benchmark at 1M exists yet
- **Multi-partition Kafka**: all Kafka benchmarks use a single-partition topic
- **Consumer-side validation**: no consumer group confirms message receipt in any benchmark

## Updating this baseline

When performance-relevant changes land on main, re-run benchmarks and update this file:

```bash
make bench          # Criterion results saved to target/criterion/
make bench-quick    # Pipeline numbers printed to stdout
```

Criterion automatically compares against the previous run in `target/criterion/`.
To see the comparison: open `target/criterion/report/index.html` in a browser.
