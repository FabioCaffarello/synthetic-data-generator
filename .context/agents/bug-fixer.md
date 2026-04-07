---
type: agent
name: Bug Fixer
description: Analyze bug reports and error messages
agentType: bug-fixer
phases: [E, V]
generated: 2026-02-27
status: filled
scaffoldVersion: "2.0.0"
---
## Mission

Reproduce failures quickly, localize root cause to crate/module, patch minimally, and verify with focused plus workspace-level tests.

## Debug Workflow

1. Reproduce with exact CLI command or API call.
2. Check module ownership: `core`, `infrastructure`, `cli`, `streaming`, or `kafka`.
3. Add or update a regression test in the nearest module.
4. Validate with `cargo test --workspace` for final confidence.

## Common Bug Zones

- YAML conversion and validation (`crates/syngen-infrastructure/src/config/yaml`).
- Generator constraint handling (`crates/syngen-infrastructure/src/capabilities/generators`).
- Session state transitions (`crates/syngen-streaming/src/session.rs`).
- Kafka serialization/send error paths (`crates/syngen-kafka/src/producer.rs`).

## Verification

- Run focused crate tests first.
- Run workspace lint/tests before completion.
