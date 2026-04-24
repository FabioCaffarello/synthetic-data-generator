[![CI](https://github.com/fabio-caffarello/syngen/actions/workflows/ci.yml/badge.svg)](https://github.com/fabio-caffarello/syngen/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)
[![MSRV: 1.75](https://img.shields.io/badge/MSRV-1.75-blue.svg)](https://blog.rust-lang.org/2023/12/28/Rust-1.75.0.html)

# syngen

High-performance synthetic data generator -- from YAML config to JSON, Parquet, Kafka, and S3 in one binary.

## Why syngen?

- **Configuration-driven, not code-driven** -- declare schemas in YAML, not Python scripts
- **Statistical distributions and field correlations** -- not just random values
- **Native streaming (Kafka, WebSocket)** -- not just batch files
- **Single binary, no runtime** -- Rust performance without Python overhead

## Architecture

Clean Architecture + Domain-Driven Design, organized as a Cargo workspace with 6 crates.
Full diagrams: [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)

```mermaid
flowchart LR
    YAML["YAML Config"] --> PARSE["Parse &<br/>Validate"]
    PARSE --> SC["ServiceContainer<br/><i>application/</i>"]

    SC --> GEN["Generators<br/><i>distributions, correlations,<br/>FK references</i>"]
    GEN --> XFORM["Transforms<br/><i>filter, mask</i>"]
    XFORM --> EXPORT{"Export"}

    EXPORT -->|JSON / CSV / Parquet / Avro| STOR["Local / S3"]
    EXPORT -->|Kafka| KAFKA["Kafka Topic"]
    EXPORT -->|WebSocket| WS["WS Client"]
```

```
crates/syngen-cli/             Binary: syngen (generate, validate, schema, init, serve, stream)
crates/syngen-application/     Use-case orchestration (ServiceContainer)
crates/syngen-core/            Domain entities, value objects, ports/interfaces (zero infra deps)
crates/syngen-infrastructure/  Generators, exporters, storage adapters, config parsing
crates/syngen-streaming/       WebSocket server with REST API, session management
crates/syngen-kafka/           Kafka sink producer with pluggable partitioning
```

Dependency rule: `cli` -> `application` -> `core` <- `infrastructure`

## Quick Start

### Prerequisites

- Rust 1.75+ with Cargo
- Make (optional, for convenience commands)
- Docker + Docker Compose (optional, for local Kafka/MinIO stack)

### Setup

```bash
git clone <repository-url>
cd syngen

make bootstrap   # Create .env, validate prerequisites
make build       # Build all crates
make test        # Run full test suite (no infra needed)
```

### Generate Data

```bash
# Initialize a config from a template
syngen init --template e-commerce

# Generate data to local files
syngen generate --config examples/configs/getting-started/basic-users.yaml --output /tmp/output

# Override row count and seed
syngen generate --config examples/configs/getting-started/e-commerce.yaml --row-count 5000 --seed 42

# Validate a config without generating
syngen validate --config examples/configs/getting-started/basic-users.yaml --verbose

# Export JSON Schema from config
syngen schema --config examples/configs/getting-started/basic-users.yaml --output schema.json
```

> Browse the full [example configs catalog](examples/configs/README.md) for IoT, financial, e-commerce, API load-testing, and high-volume benchmark scenarios.

### Stream to Kafka

```bash
syngen stream \
  --config examples/configs/advanced/kafka-stream.yaml \
  --bootstrap-servers localhost:9092 \
  --topic my-topic \
  --batch-size 100
```

### Start WebSocket Server

```bash
syngen serve \
  --config examples/configs/getting-started/basic-users.yaml \
  --host 0.0.0.0 --port 8080 \
  --max-sessions 10 --rate-limit 1000
```

## Features

### Generation

- 10 generator types: integer, float, boolean, uuid, string (with patterns), temporal, range, distribution, correlation, reference/FK
- 8 statistical distributions: uniform, normal, log-normal, exponential, Poisson, Zipf, binomial, weighted choice
- 3 correlation types: linear, categorical, derived expressions
- Deterministic generation with seed control
- Schema DAG ordering for multi-schema foreign key resolution

### Export

- JSON (pretty or compact)
- CSV (RFC 4180 compliant)
- Parquet (columnar, with snappy/zstd/lz4 compression)
- Avro (schema-embedded binary format)
- JSON Schema generation from any config

### Delivery

- Local filesystem and S3/MinIO object storage
- Kafka streaming with pluggable partitioning (round-robin, key-based, random)
- WebSocket + REST streaming server with session management and rate limiting

### Quality

- Plugin architecture with registry, transforms, and extensible exporters/generators
- Transform pipeline (filter, mask) between generation and export
- Foreign key validation and cycle detection across schemas
- Conditional constraints and composite uniqueness

## CLI Reference

| Subcommand | Description |
|------------|-------------|
| `generate` | Generate synthetic data from YAML config, export to JSON/CSV/Parquet/Avro |
| `validate` | Validate a YAML config file (with optional `--verbose`) |
| `schema`   | Generate JSON Schema from YAML config |
| `init`     | Scaffold a new YAML config from a template (`e-commerce`, `iot`, `financial`) |
| `serve`    | Start WebSocket + REST streaming server |
| `stream`   | Stream generated data to Kafka |

Run `syngen <subcommand> --help` for full option details.

## Docker (local stack with MinIO + Kafka)

```bash
make bootstrap          # Create .env
make docker-dev         # Start MinIO + Kafka + dev container
make docker-dev-status  # Show container status
make docker-dev-logs    # Tail logs

# Exercise generation and streaming pipelines inside compose
make docker-generate    # syngen generate (basic-users -> output volume)
make docker-stream      # syngen stream  (kafka-stream -> Kafka topic)

make docker-dev-stop    # Stop containers
make docker-clean       # Stop + remove volumes
```

## Export Formats

| Format  | Extension | Notes |
|---------|-----------|-------|
| JSON    | `.json`   | Default, pretty or compact |
| CSV     | `.csv`    | RFC 4180 compliant |
| Parquet | `.parquet`| Columnar, with snappy/zstd/lz4 compression |
| Avro    | `.avro`   | Schema-embedded binary format |

Output destination supports local paths and `s3://bucket/key` URIs (requires S3/MinIO config in YAML).

## Performance

Measured baseline (Apple Silicon, Rust 1.90, release profile):

| Scenario | Throughput |
|----------|------------|
| Row generation (batch=10k, 5 fields) | ~1.47M rows/s |
| JSON export (1k rows) | ~2.69M rows/s |
| CSV export (1k rows) | ~2.70M rows/s |
| Parquet export (1k rows) | ~2.65M rows/s |
| Kafka streaming (per row, post-warmup) | ~0.2 ms/row |

See [Performance Baseline](docs/PERFORMANCE-BASELINE.md) for methodology and full results.

CI detects regressions automatically via Criterion benchmarks on every PR.

## Workspace Structure

```
syngen/
  Cargo.toml                 Workspace manifest
  Makefile                   Dev/CI/Docker targets (make help)
  deny.toml                  cargo-deny license/advisory policy
  lefthook.yml               Git hooks (fmt, clippy, conventional commits)
  crates/
    syngen-core/               Domain layer
      src/domain/                Entities, value objects, schema DAG
      src/plugins/               Plugin registry, transforms
      src/ports.rs               Port traits (GeneratorPort, DataExporterPort, etc.)
      src/config.rs              GenerationConfig, S3Config, export config
    syngen-infrastructure/     Adapters layer
      src/capabilities/
        generators/              int, float, bool, uuid, string, temporal, range, distribution, correlation, reference
        exporters/               json, csv, parquet, avro
        transforms/              mask, filter, pipeline
        metrics/                 Generation metrics
        schema/json_schema/      JSON Schema generation
      src/adapters/storage/      S3, local file, router, StorageBackedExporter
      src/config/yaml/           YAML parser, validator, converter, env substitution
    syngen-application/        Orchestration layer
      src/service_container.rs   ServiceContainer (config -> generate -> export)
    syngen-cli/                Binary crate (syngen)
      src/commands/              generate, validate, schema, init, serve, stream
      tests/smoke_tests.rs       CLI smoke tests (assert_cmd)
      tests/fixtures/            Test fixture configs
    syngen-streaming/          WebSocket + REST server
    syngen-kafka/              Kafka producer, envelope, partitioning
  deploy/
    docker/                    Dockerfile, Dockerfile.dev, docker-compose.yaml
    envs/                      .env.example
  examples/configs/            Official config catalog (see examples/configs/README.md)
  docs/
    YAML-CONFIG-REFERENCE.md   Authoritative YAML configuration reference
    PERFORMANCE-BASELINE.md    Measured performance baseline
```

## Testing

| Class | Count | Infra | Runs by default? |
|-------|-------|-------|------------------|
| Unit + integration | 274 | None | Yes |
| Binary smoke | 7 | None | Yes |
| Doc tests | 9 | None | Yes |
| Kafka integration | 15 | Kafka broker | No (`#[ignore]`) |
| S3/MinIO integration | 17 | MinIO | No (`#[ignore]`) |

```bash
make test               # Unit + integration + smoke + doc-tests (no infra)
make test-smoke         # CLI smoke tests only
make test-infra         # Kafka + S3 tests (needs running services)
make test-all           # Everything
```

`cargo test --workspace` never requires external infrastructure.

## Development

```bash
make help        # Show all available targets
make setup       # Install clippy + rustfmt + cargo-audit
make format      # Apply rustfmt
make lint        # Clippy with -D warnings
make fmt-check   # Format check (CI-equivalent, no auto-fix)
```

### Workflow

1. `make format` -> `make lint` -> `make test` -> `make build` -> commit
2. Lefthook enforces fmt + clippy on pre-commit, conventional commits on commit-msg
3. CI runs fmt, clippy, test, build, MSRV (1.75), cargo-audit, cargo-deny on every PR

## Roadmap

- NUMA-aware allocation and SIMD specialization for large-scale generation
- WebSocket streaming benchmarks and P99 latency tracking
- Improved unique constraint performance at high cardinality (>1500 rows for email patterns)
- Cross-schema reference support in `syngen stream` (streaming row cache)
- Additional export formats and delivery targets

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for development setup, architecture guide, and PR process.

## License

This project is licensed under the [MIT License](LICENSE).
