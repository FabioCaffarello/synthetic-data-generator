# CLAUDE.md - Project Context for Claude Code

## Architecture

This is a Rust workspace following **Clean Architecture + Domain-Driven Design**:

```
crates/syngen-core/           → Domain layer (entities, value objects, ports/interfaces, application services)
crates/syngen-infrastructure/ → Adapters (generators, exporters, storage, config parsing)
crates/syngen-application/    → Use case orchestration (ServiceContainer wiring infrastructure to core)
crates/syngen-cli/            → Binary: `syngen` CLI with subcommands (generate, validate, schema, init, serve, stream)
crates/syngen-streaming/      → WebSocket server with REST API, session management, rate limiting
crates/syngen-kafka/          → Kafka sink producer with pluggable partitioning strategies
```

Dependency rule: `syngen-cli` → `syngen-application` → `syngen-core` ← `syngen-infrastructure`

## Build & Test Commands

```bash
cargo build --workspace          # Build all crates
cargo test --workspace           # Run all tests (290 pass, 32 ignored for infra-dependent)
cargo fmt --all -- --check       # Check formatting
cargo clippy --workspace --all-targets -- -D warnings  # Lint
cargo build --workspace --release  # Release build
cargo doc --workspace --no-deps  # Generate docs (zero warnings required)
```

Or via Makefile (`make help` for full categorized list):
```bash
make build    # Build
make test     # Test
make lint     # Clippy
make format   # Rustfmt (apply)
make setup    # Install clippy + rustfmt + cargo-audit
```

## Example Configs

```
examples/configs/
  getting-started/    basic-users.yaml, e-commerce.yaml
  use-cases/          iot-sensor-data.yaml, financial-transactions.yaml, user-activity-logs.yaml, api-load-testing.yaml
  advanced/           correlations-showcase.yaml, distributions-correlations.yaml, high-volume-benchmark.yaml, kafka-stream.yaml
  performance/        1M-row benchmark configs for all formats/targets
```

## CI/CD

- `.github/workflows/ci.yml` — fmt, clippy, test, build, msrv (1.75), docs, security
- `.github/workflows/bench.yml` — Criterion benchmarks on PRs
- `.github/workflows/release.yml` — cross-platform release builds on tags
- `.github/dependabot.yml` — weekly Cargo + Actions updates

## Conventions

- **Commits**: Conventional Commits format (`feat:`, `fix:`, `docs:`, `refactor:`, etc.)
- **Formatting**: `rustfmt.toml` — 100 char max width, 4-space indent
- **Linting**: Clippy with `-D warnings` (zero warnings policy)
- **MSRV**: Rust 1.75+
- **Git Hooks**: Lefthook (`lefthook.yml`) — pre-commit runs fmt+clippy, commit-msg enforces conventional commits

## Key Dependencies

- **tokio** — async runtime
- **serde** / **serde_yaml** / **serde_json** — serialization
- **anyhow** / **thiserror** — error handling (anyhow in CLI, thiserror in core)
- **rayon** — data parallelism
- **rdkafka** — Kafka producer (needs cmake + libssl-dev on Linux)
- **object_store** — S3/MinIO storage
- **arrow** / **parquet** / **apache-avro** — columnar and binary export formats
- **axum** — WebSocket + REST server
- **criterion** — benchmarking
- **proptest** / **quickcheck** — property-based testing

## Key Documentation

- `docs/YAML-CONFIG-REFERENCE.md` — authoritative YAML config spec
- `docs/ARCHITECTURE.md` — architecture diagrams and design decisions
- `docs/PERFORMANCE-BASELINE.md` — measured performance baseline
- `docs/CORRELATIONS-SHOWCASE.md` — correlation engine demonstration
- `CONTRIBUTING.md` — development setup, adding generators/exporters, PR process

## Rules

- Keep `output/` in `.gitignore` (generated data)
- `Cargo.lock` is committed (binary project)
- Run `cargo fmt` and `cargo clippy` before committing
- All public types in `crates/syngen-core/` must have `///` doc comments
- `unwrap()` in production code must have `// SAFETY:` comments
