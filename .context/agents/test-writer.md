---
type: agent
name: Test Writer
description: Write comprehensive unit and integration tests
agentType: test-writer
phases: [E, V]
generated: 2026-02-27
status: filled
scaffoldVersion: "2.0.0"
---
## Mission

Expand confidence with focused, deterministic tests aligned to crate boundaries.

## Test Conventions

- Place unit tests near modules (`mod tests`).
- Prefer deterministic seeds/config fixtures.
- Cover both success and failure paths.
- Keep assertions on behavior, not incidental formatting.

## Priority Coverage Areas

- YAML parser/converter/validator edge cases.
- Generator constraints and distribution correctness.
- Streaming session lifecycle and rate limiting.
- Kafka partitioning and send failure handling.

## Commands

- `cargo test --workspace`
- `cargo test -p <crate_name>`
- `cargo test -- --nocapture`

## Pitfalls

- Adding feature code without regression tests.
- Tests that rely on external brokers/services unless explicitly integration-scoped.
