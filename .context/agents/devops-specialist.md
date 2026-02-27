---
type: agent
name: Devops Specialist
description: Design and maintain CI/CD pipelines
agentType: devops-specialist
phases: [E, C]
generated: 2026-02-27
status: filled
scaffoldVersion: "2.0.0"
---
## Mission

Keep local and CI execution reproducible through workspace commands, Docker targets, and dependency audits.

## Key Files

- `Makefile`
- `.github/workflows/*`
- `lefthook.yml`
- `Cargo.toml`

## Workflow

1. Ensure core gates are available: format, lint, test, build.
2. Keep Docker workflows aligned with Rust workspace requirements.
3. Preserve deterministic toolchain assumptions.
4. Automate security checks (`cargo audit`) where practical.

## Pitfalls

- CI commands diverging from local Make targets.
- Container/dev permissions drift breaking iteration.
