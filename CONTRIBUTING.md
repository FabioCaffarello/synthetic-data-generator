# Contributing

Thank you for your interest in contributing to syngen! This guide covers everything you need to get started.

For a detailed view of the system's internals, see [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Development Setup

### Prerequisites

- **Rust 1.75+** with Cargo
- **Make** (optional, for convenience commands)
- **Lefthook** (for git hooks -- `brew install lefthook` on macOS)
- **cmake** (required by rdkafka for the kafka crate)
- **libssl-dev** (Linux only, required by rdkafka)

On macOS:
```bash
brew install cmake openssl lefthook
```

On Ubuntu/Debian:
```bash
sudo apt-get install cmake libssl-dev
```

### Setup

```bash
# Install dev tools (clippy, rustfmt, cargo-audit)
make setup

# Install git hooks
lefthook install

# Build the project
make build

# Run tests
make test
```

## Architecture Overview

syngen follows Clean Architecture + Domain-Driven Design across six Cargo workspace crates:

| Crate | Layer | Purpose |
|-------|-------|---------|
| `crates/syngen-core/` | Domain | Entities, value objects, port traits, plugin registry (zero infra deps) |
| `crates/syngen-infrastructure/` | Adapters | Generators, exporters, storage, config parsing |
| `crates/syngen-application/` | Orchestration | `ServiceContainer` wiring infrastructure to domain ports |
| `crates/syngen-cli/` | Delivery | `syngen` binary with CLI subcommands |
| `crates/syngen-streaming/` | Delivery | WebSocket + REST server |
| `crates/syngen-kafka/` | Delivery | Kafka sink producer |

**Dependency rule**: outer layers depend inward. `syngen-core` has no infrastructure dependencies. All I/O crosses trait boundaries defined in `crates/syngen-core/src/ports.rs`.

## Workflow

1. Create a feature branch from `main`
2. Make your changes
3. Run checks: `make format && make lint && make test`
4. Commit using [Conventional Commits](https://www.conventionalcommits.org/)
5. Open a Pull Request against `main`
6. CI must pass (fmt, clippy, test, build, MSRV 1.75, audit, deny)

## Commit Messages

Follow the Conventional Commits specification:

```
type(scope): short description

Optional body with more details.
```

**Types:** `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`, `revert`

**Examples:**
```
feat(core): add UUID generator with v4 support
fix(infrastructure): correct string pool memory leak
docs: update architecture diagram in README
refactor(cli): extract command handlers into modules
```

## Adding a New Generator Type

1. **Define the variant** in `crates/syngen-core/src/domain/value_objects.rs` -- add a new variant to the `FieldType` enum if the existing variants do not cover your use case.
2. **Implement the generator** in `crates/syngen-infrastructure/src/capabilities/generators/` -- create a new module (e.g., `my_generator.rs`) with a function or struct that produces `DataValue` instances for the new type.
3. **Register in the generator factory** -- update `DefaultDataGenerator` in `crates/syngen-infrastructure/src/capabilities/generators/data_generator.rs` to dispatch to your new generator when the matching `FieldType` variant is encountered.
4. **Add tests** -- unit tests in the generator module, integration tests in `crates/syngen-infrastructure/tests/` or `crates/syngen-core/` as appropriate.
5. **Update the YAML reference** -- add the new field type to `docs/YAML-CONFIG-REFERENCE.md` with examples and parameter descriptions.

## Adding a New Exporter

1. **Implement `DataExporterPort`** -- create a new module in `crates/syngen-infrastructure/src/capabilities/exporters/` implementing the `DataExporterPort` trait from `crates/syngen-core/src/ports.rs`.
2. **Register in the plugin system** -- add the exporter to `crates/syngen-infrastructure/src/plugins.rs` in the `register_builtin_plugins()` function so it is available via `PluginRegistry`.
3. **Add tests** -- write tests that generate a small dataset and verify the exported output.
4. **Update CLI if needed** -- if the new format requires CLI flags or a new `--format` value, update `crates/syngen-cli/src/commands/generate.rs`.

## Testing

### Test categories

| Class | Infra required | Command |
|-------|---------------|---------|
| Unit + integration + doc | None | `cargo test --workspace` |
| CLI smoke tests | None | `cargo test -p syngen --test smoke_tests` |
| Kafka integration | Kafka broker | `cargo test -p syngen-kafka -- --ignored` |
| S3/MinIO integration | MinIO | `cargo test -p syngen-infrastructure -- --ignored` |

### Useful commands

```bash
# All tests (no infra needed)
make test

# Specific crate
cargo test -p syngen-core

# Specific test with output
cargo test -p syngen-core test_name -- --nocapture

# CLI smoke tests only
make test-smoke

# Infrastructure tests (needs Kafka + MinIO running)
make test-infra
```

### Expectations

- **Domain logic** (`crates/syngen-core/`): unit tests for all public functions, property-based tests (proptest) for value objects and constraints.
- **Adapters** (`crates/syngen-infrastructure/`): integration tests verifying correct output for each generator and exporter.
- **CLI** (`crates/syngen-cli/`): smoke tests using `assert_cmd` to verify the binary runs and produces expected output.
- `cargo test --workspace` must always pass without external infrastructure.

## Code Style

- **Formatter**: `rustfmt` configured via `rustfmt.toml` (100 character max width, 4-space indent)
- **Linter**: `cargo clippy --workspace --all-targets -- -D warnings` (zero warnings policy)
- **Naming**: Rust standard naming conventions -- `snake_case` for functions/variables, `PascalCase` for types/traits, `SCREAMING_SNAKE_CASE` for constants
- **Error handling**: Use `CoreError` and `Result<T>` from `core` in library crates. Only the CLI binary uses `anyhow::Error`.
- **Documentation**: Public types and traits should have `///` doc comments. One-line summary at minimum.

Run `make format` to auto-fix formatting and `make lint` to check for warnings before committing.

## Issue Labels

| Label | Description |
|-------|-------------|
| `good-first-issue` | Suitable for new contributors |
| `help-wanted` | Open for community contributions |
| `bug` | Something is broken |
| `enhancement` | New feature or improvement |
| `documentation` | Documentation improvements |

## Troubleshooting

### Clean rebuild
```bash
make clean && make build
```

### Check a specific crate
```bash
cargo check -p syngen-core
```

### rdkafka build failure
The `kafka` crate depends on `rdkafka`, which requires `cmake` to build `librdkafka` from source. Install it with:
- macOS: `brew install cmake`
- Ubuntu: `sudo apt-get install cmake libssl-dev`

### Verify CI equivalence locally
```bash
make fmt-check && make lint && make test && make build
```

### Run specific test with output
```bash
cargo test -p syngen-core test_name -- --nocapture
```
