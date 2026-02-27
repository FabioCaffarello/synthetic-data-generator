# CLAUDE.md - Project Context for Claude Code

## Architecture

This is a Rust workspace following **Clean Architecture + Domain-Driven Design**:

```
core/           → Domain layer (entities, value objects, ports/interfaces, application services)
infrastructure/ → Adapters (generators, exporters, config parsing, memory management)
application/    → Use case orchestration (placeholder - to be built out)
cli/            → Binary: `syngen` CLI with subcommands (generate, validate, schema, serve, stream)
streaming/      → WebSocket server with REST API, session management, rate limiting
kafka/          → Kafka sink producer with pluggable partitioning strategies
```

## Build & Test Commands

```bash
cargo build --workspace          # Build all crates
cargo test --workspace           # Run all tests
cargo fmt --all -- --check       # Check formatting
cargo clippy --workspace --all-targets -- -D warnings  # Lint
cargo build --workspace --release  # Release build
```

Or via Makefile:
```bash
make build    # Build
make test     # Test
make lint     # Clippy
make format   # Rustfmt (apply)
make setup    # Install clippy + rustfmt + cargo-audit
```

## Conventions

- **Commits**: Conventional Commits format (`feat:`, `fix:`, `docs:`, `refactor:`, etc.)
- **Formatting**: `rustfmt.toml` — 100 char max width, 4-space indent
- **Linting**: Clippy with `-D warnings` (zero warnings policy)
- **MSRV**: Rust 1.75+
- **Git Hooks**: Lefthook (`lefthook.yml`) — pre-commit runs fmt+clippy, commit-msg enforces conventional commits

## Key Dependencies

- **tokio** — async runtime
- **serde** / **serde_yaml** / **serde_json** — serialization
- **anyhow** / **thiserror** — error handling
- **rayon** — data parallelism
- **criterion** — benchmarking
- **proptest** / **quickcheck** — property-based testing

## Rules

- Never delete frontmatters from `.context/` files
- Keep `output/` in `.gitignore` (generated data)
- `Cargo.lock` is committed (binary project)
- Run `cargo fmt` and `cargo clippy` before committing
