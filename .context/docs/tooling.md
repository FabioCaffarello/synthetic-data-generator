---
type: doc
name: tooling
description: Developer tooling, automation scripts, and recommended local setup
category: tooling
generated: 2026-02-27
status: filled
scaffoldVersion: "2.0.0"
---
## Tooling

## Core Toolchain

- Rust `1.75+`
- Cargo workspace commands
- Makefile wrappers for common tasks

## Common Commands

- `make setup` - install rust components and `cargo-audit`
- `make build` - build all crates
- `make test` - run full test suite
- `make lint` - strict clippy checks
- `make format` - rustfmt on workspace

## Docker Tooling

The Makefile includes docker targets for dev/prod builds, CI-style runs, benchmark runs, and local container shells. Use these targets for environment parity when needed.

## Hooks and Standards

- `lefthook.yml` defines git hook workflow.
- Conventional Commits expected for PRs.
- CI/security workflow files exist under `.github/workflows`.

## Useful Files

- `Cargo.toml` (workspace members and shared dependencies)
- `Makefile` (dev, ci, docker entry points)
- `CONTRIBUTING.md` (process and review expectations)
- `TESTING.md` (execution examples and troubleshooting)
