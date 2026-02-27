---
type: doc
name: project-overview
description: High-level overview of the project, its purpose, and key components
category: overview
generated: 2026-02-27
status: filled
scaffoldVersion: "2.0.0"
---
## Project Overview

Synthetic Data Generator is a Rust workspace focused on deterministic, high-throughput generation of realistic data from YAML schemas, with support for file export and streaming delivery.

## Goals

- Generate synthetic datasets for testing and integration.
- Validate and transform YAML-driven data specifications.
- Support both batch export and real-time streaming.
- Keep architecture extensible via port/adapter contracts.

## Main Capabilities

- CLI commands: `generate`, `validate`, `schema`, `init`, `serve`, `stream`.
- Export formats: JSON, CSV, Parquet, Avro.
- Streaming server: WebSocket + REST session control.
- Kafka sink for downstream pipelines.
- Metrics endpoint for operational visibility.

## Target Users

- Platform/data engineers needing test fixtures.
- Backend engineers validating integration pipelines.
- QA teams generating controlled datasets.

## Crate Layout

- `core`: domain model, ports, and services.
- `infrastructure`: generators, exporters, metrics, YAML handling.
- `cli`: executable interface for local/CI use.
- `streaming`: Axum server with health, sessions, and metrics routes.
- `kafka`: streaming sink implementation backed by `rdkafka`.
- `application`: additional orchestration layer under development.

## Getting Started

1. `make setup`
2. `make build`
3. `make test`
4. `cargo run -p synthetic_data_cli -- generate --config examples/configs/basic-users.yaml`

## Related Resources

- [Architecture Notes](./architecture.md)
- [Data Flow](./data-flow.md)
- [Testing Strategy](./testing-strategy.md)
- [Tooling](./tooling.md)
