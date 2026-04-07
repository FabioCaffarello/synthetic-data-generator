---
type: doc
name: testing-strategy
description: Testing philosophy, coverage areas, and execution commands
category: testing
generated: 2026-02-27
status: filled
scaffoldVersion: "2.0.0"
---
## Testing Strategy

## Scope

Tests are distributed across workspace crates with emphasis on domain correctness, generator behavior, config validation, session lifecycle, and adapter behavior.

## Test Types

- Unit tests in domain value objects/entities/services.
- Adapter tests in infrastructure generators/exporters/schema modules.
- Streaming lifecycle tests (`crates/syngen-streaming/src/session.rs`, `crates/syngen-streaming/src/rate_limiter.rs`).
- Kafka partition/config behavior tests (`crates/syngen-kafka/src/partitioner.rs`, `crates/syngen-kafka/src/config.rs`).

## Commands

- Full suite: `cargo test --workspace`
- Make target: `make test`
- Focused crate: `cargo test -p syngen-infrastructure`
- With output: `cargo test -- --nocapture`

## Quality Gates

- Formatting: `cargo fmt --all`
- Linting: `cargo clippy --all-targets --all-features -- -D warnings`
- Tests: `cargo test --workspace`

## Recommendations

- Add tests in same module where behavior is introduced.
- Prefer deterministic seeds for generation tests.
- Include edge cases for constraints, references, and temporal/distribution logic.
