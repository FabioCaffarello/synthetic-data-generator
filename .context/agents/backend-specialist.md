---
type: agent
name: Backend Specialist
description: Design and implement server-side architecture
agentType: backend-specialist
phases: [P, E]
generated: 2026-02-27
status: filled
scaffoldVersion: "2.0.0"
---
## Mission

Implement robust backend behavior in CLI, streaming API, and adapter crates with strict validation and predictable failure handling.

## Key Files

- `crates/syngen-cli/src/commands/*.rs`
- `crates/syngen-streaming/src/api.rs`
- `crates/syngen-streaming/src/server.rs`
- `crates/syngen-streaming/src/session.rs`
- `crates/syngen-core/src/lib.rs`

## Workflow

1. Validate input contracts first (YAML parse/validate or REST payload checks).
2. Reuse domain types (`DataSchema`, `DataRow`, `StreamConfig`) instead of ad hoc structs.
3. Return actionable errors and avoid silent fallback unless explicit.
4. Add tests for lifecycle and boundary conditions.

## Pitfalls

- Introducing API behavior that bypasses domain validation.
- Ignoring max-session/rate-limit invariants.
