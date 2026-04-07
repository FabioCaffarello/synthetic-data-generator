---
type: doc
name: development-workflow
description: Day-to-day engineering processes, branching, and contribution guidelines
category: workflow
generated: 2026-02-27
status: filled
scaffoldVersion: "2.0.0"
---
## Development Workflow

## Branching and Commits

1. Create a feature branch from `main`.
2. Keep changes scoped by crate or feature.
3. Use Conventional Commits (`feat(scope): ...`, `fix(scope): ...`).

## Local Development Loop

1. `make build`
2. `make format`
3. `make lint`
4. `make test`
5. Optionally run scenario commands with `syngen` and example configs.

## PR Expectations

- Explain behavior changes (CLI output, APIs, generated artifacts).
- Include sample commands for reproduction.
- Keep architecture boundaries clear (ports in `core`, adapters in infra crates).

## Typical Task Flows

### Add a generator capability

1. Extend domain config/type support in `core`.
2. Implement adapter in `crates/syngen-infrastructure/src/capabilities/generators`.
3. Update YAML converter/validator.
4. Add tests near the changed module.

### Add or adjust CLI behavior

1. Update command args and execution in `crates/syngen-cli/src/commands`.
2. Keep user-facing output deterministic for docs/tests.
3. Validate end-to-end with example config files.

### Update streaming/kafka behavior

1. Modify `crates/syngen-streaming/` or `crates/syngen-kafka/` adapters.
2. Preserve `StreamingSinkPort` contract from `core`.
3. Add failure-path tests where possible.

## Definition of Done

- Build passes across workspace.
- Test suite passes in affected crates.
- Formatting/lint clean.
- Documentation updated when behavior changes.
