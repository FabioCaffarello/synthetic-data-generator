---
type: doc
name: architecture
description: System architecture, layers, patterns, and design decisions
category: architecture
generated: 2026-02-27
status: filled
scaffoldVersion: "2.0.0"
---
## Architecture Notes

This repository is a Rust workspace organized as a modular monolith. The `syngen` CLI is the primary entry point and orchestrates generation, validation, schema export, streaming server startup, and Kafka streaming.

## System Architecture Overview

Architecture style: Clean Architecture + DDD-inspired separation.

Top-level flow:
1. CLI parses user intent (`generate`, `validate`, `schema`, `serve`, `stream`).
2. YAML configuration is parsed and validated in infrastructure config adapters.
3. Core domain types (`DataSchema`, `FieldDefinition`, `DataRow`, `DataSet`) drive generation.
4. Infrastructure adapters generate values and export/stream outputs.

## Architectural Layers

- `core/`: Domain model, application services, and ports.
- `infrastructure/`: Adapters for generators, exporters, metrics, YAML parsing, and JSON Schema.
- `cli/`: Command handlers and UX for local operation.
- `streaming/`: Axum server (REST + WebSocket) for live sessions.
- `kafka/`: Kafka sink implementing streaming port.
- `application/`: Reserved for higher-level orchestration and future growth.

## Detected Design Patterns

| Pattern | Confidence | Locations | Description |
|---------|------------|-----------|-------------|
| Ports and Adapters | High | `core/src/ports.rs`, `infrastructure/src/capabilities/*`, `kafka/src/producer.rs` | Domain depends on traits; infra provides concrete adapters. |
| Builder Pattern | High | `core/src/domain/entities.rs` re-exported via `DataSchemaBuilder`, `FieldDefinitionBuilder` | Fluent construction of schema definitions. |
| Command Pattern (CLI) | High | `cli/src/commands/*.rs` | Each subcommand encapsulates execution logic. |
| Session Manager | High | `streaming/src/session.rs` | Explicit lifecycle tracking for streaming sessions. |

## Entry Points

- [`cli/src/main.rs`](../../cli/src/main.rs) - primary binary entry (`syngen`).
- [`streaming/src/server.rs`](../../streaming/src/server.rs) - runtime server creation and route wiring.
- [`kafka/src/producer.rs`](../../kafka/src/producer.rs) - streaming sink implementation for Kafka.

## Public API

| Symbol | Type | Location |
|--------|------|----------|
| `DataGeneratorPort` | trait | `core/src/ports.rs` |
| `DataExporterPort` | trait | `core/src/ports.rs` |
| `StreamingSinkPort` | trait | `core/src/ports.rs` |
| `SchemaService` | struct | `core/src/application.rs` |
| `GenerationService` | struct | `core/src/application.rs` |
| `DefaultDataGenerator` | struct | `infrastructure/src/capabilities/generators/data_generator.rs` |
| `KafkaSink` | struct | `kafka/src/producer.rs` |

## Internal System Boundaries

- Domain boundary: `core/` owns invariants and contracts.
- Adapter boundary: `infrastructure/`, `streaming/`, and `kafka/` implement external IO and runtime behavior.
- CLI boundary: `cli/` converts user input into calls to adapters and domain types.

## External Service Dependencies

- Kafka via `rdkafka` (`kafka/` crate).
- HTTP/WebSocket via `axum` (`streaming/` crate).
- Prometheus metrics exposition via infrastructure metrics capability.

## Key Decisions & Trade-offs

- Favor explicit trait ports over direct infra coupling for testability.
- Keep generation logic in-process for throughput, trading off horizontal isolation.
- Use permissive CORS in streaming server for local integration speed (tighten for production).

## Diagrams

```mermaid
graph TD
    CLI["syngen CLI"] --> CFG["YAML Parser/Validator"]
    CFG --> CORE["Core Domain"]
    CORE --> GEN["DefaultDataGenerator"]
    GEN --> EXP["Exporters (JSON/CSV/Parquet/Avro)"]
    GEN --> STREAM["StreamingSinkPort"]
    STREAM --> WS["WebSocket Sink"]
    STREAM --> KAFKA["Kafka Sink"]
```

## Risks & Constraints

- Runtime safety depends on configuration validation quality.
- Some CLI paths still contain TODO/partial conversion behavior (`schema` command).
- Streaming endpoints currently have no authn/authz.

## Top Directories Snapshot

- `core/` - domain contracts and services.
- `infrastructure/` - generation and adapter implementations.
- `cli/` - command-line interface.
- `streaming/` - server and session lifecycle.
- `kafka/` - Kafka producer sink.
- `examples/` - sample YAML configurations.

## Related Resources

- [Project Overview](./project-overview.md)
- [Data Flow](./data-flow.md)
- [Codebase Map](./codebase-map.json)
