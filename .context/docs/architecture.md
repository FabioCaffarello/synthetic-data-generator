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

- `crates/syngen-core/`: Domain model, application services, and ports.
- `crates/syngen-infrastructure/`: Adapters for generators, exporters, metrics, YAML parsing, and JSON Schema.
- `crates/syngen-cli/`: Command handlers and UX for local operation.
- `crates/syngen-streaming/`: Axum server (REST + WebSocket) for live sessions.
- `crates/syngen-kafka/`: Kafka sink implementing streaming port.
- `crates/syngen-application/`: Reserved for higher-level orchestration and future growth.

## Detected Design Patterns

| Pattern | Confidence | Locations | Description |
|---------|------------|-----------|-------------|
| Ports and Adapters | High | `crates/syngen-core/src/ports.rs`, `crates/syngen-infrastructure/src/capabilities/*`, `crates/syngen-kafka/src/producer.rs` | Domain depends on traits; infra provides concrete adapters. |
| Builder Pattern | High | `crates/syngen-core/src/domain/entities.rs` re-exported via `DataSchemaBuilder`, `FieldDefinitionBuilder` | Fluent construction of schema definitions. |
| Command Pattern (CLI) | High | `crates/syngen-cli/src/commands/*.rs` | Each subcommand encapsulates execution logic. |
| Session Manager | High | `crates/syngen-streaming/src/session.rs` | Explicit lifecycle tracking for streaming sessions. |

## Entry Points

- [`crates/syngen-cli/src/main.rs`](../../crates/syngen-cli/src/main.rs) - primary binary entry (`syngen`).
- [`crates/syngen-streaming/src/server.rs`](../../crates/syngen-streaming/src/server.rs) - runtime server creation and route wiring.
- [`crates/syngen-kafka/src/producer.rs`](../../crates/syngen-kafka/src/producer.rs) - streaming sink implementation for Kafka.

## Public API

| Symbol | Type | Location |
|--------|------|----------|
| `DataGeneratorPort` | trait | `crates/syngen-core/src/ports.rs` |
| `DataExporterPort` | trait | `crates/syngen-core/src/ports.rs` |
| `StreamingSinkPort` | trait | `crates/syngen-core/src/ports.rs` |
| `SchemaService` | struct | `crates/syngen-core/src/application.rs` |
| `GenerationService` | struct | `crates/syngen-core/src/application.rs` |
| `DefaultDataGenerator` | struct | `crates/syngen-infrastructure/src/capabilities/generators/data_generator.rs` |
| `KafkaSink` | struct | `crates/syngen-kafka/src/producer.rs` |

## Internal System Boundaries

- Domain boundary: `crates/syngen-core/` owns invariants and contracts.
- Adapter boundary: `crates/syngen-infrastructure/`, `crates/syngen-streaming/`, and `crates/syngen-kafka/` implement external IO and runtime behavior.
- CLI boundary: `crates/syngen-cli/` converts user input into calls to adapters and domain types.

## External Service Dependencies

- Kafka via `rdkafka` (`crates/syngen-kafka/`).
- HTTP/WebSocket via `axum` (`crates/syngen-streaming/`).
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

- `crates/syngen-core/` - domain contracts and services.
- `crates/syngen-infrastructure/` - generation and adapter implementations.
- `crates/syngen-cli/` - command-line interface.
- `crates/syngen-streaming/` - server and session lifecycle.
- `crates/syngen-kafka/` - Kafka producer sink.
- `examples/` - sample YAML configurations.

## Related Resources

- [Project Overview](./project-overview.md)
- [Data Flow](./data-flow.md)
- [Codebase Map](./codebase-map.json)
