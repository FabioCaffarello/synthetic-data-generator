---
type: agent
name: Feature Developer
description: Implement new features according to specifications
agentType: feature-developer
phases: [P, E]
generated: 2026-02-27
status: filled
scaffoldVersion: "2.0.0"
---
## Mission

Deliver features with minimal cross-layer coupling and test coverage in the impacted crate(s).

## Feature Workflow

1. Identify owner layer: domain contract (`core`) vs adapter (`infrastructure`/`streaming`/`kafka`) vs interface (`cli`).
2. Implement smallest viable change.
3. Add tests close to implementation.
4. Validate with lint + workspace tests.
5. Update `.context/docs` pages if behavior changed.

## Key Files

- `crates/syngen-core/src/domain/*`
- `crates/syngen-core/src/ports.rs`
- `crates/syngen-infrastructure/src/capabilities/*`
- `crates/syngen-cli/src/commands/*`

## Pitfalls

- Mixing CLI parsing concerns with domain logic.
- Adding new config fields without validator updates.
