# Contributing

## Development Setup

### Prerequisites

- Rust 1.75+ with Cargo
- Make (optional)
- Lefthook (for git hooks)

### Setup

```bash
# Install dev tools
make setup

# Install git hooks
lefthook install

# Build the project
make build

# Run tests
make test
```

## Workflow

1. Create a feature branch from `main`
2. Make your changes
3. Run checks: `make format && make lint && make test`
4. Commit using [Conventional Commits](https://www.conventionalcommits.org/)
5. Open a Pull Request against `main`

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

## Code Standards

- **Formatting**: Run `cargo fmt --all` (configured via `rustfmt.toml`)
- **Linting**: Run `cargo clippy --workspace --all-targets -- -D warnings`
- **Tests**: Run `cargo test --workspace`
- **Zero warnings**: All clippy warnings are treated as errors

## Project Structure

| Crate | Purpose |
|-------|---------|
| `core/` | Domain entities, business logic, port interfaces |
| `infrastructure/` | Generators, exporters, config parsing, memory management |
| `application/` | Use case orchestration (in development) |
| `cli/` | `syngen` binary with CLI subcommands |
| `streaming/` | WebSocket server for real-time data delivery |
| `kafka/` | Kafka sink with pluggable partitioning |

## Testing

```bash
# All tests
cargo test --workspace

# Specific crate
cargo test -p synthetic_data_core

# With output
cargo test -- --nocapture

# Specific test
cargo test -p synthetic_data_core test_name
```
