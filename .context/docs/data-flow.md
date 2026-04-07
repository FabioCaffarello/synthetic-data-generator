---
type: doc
name: data-flow
description: How data moves through the system and external integrations
category: data-flow
generated: 2026-02-27
status: filled
scaffoldVersion: "2.0.0"
---
## Data Flow & Integrations

The system transforms YAML schema/config definitions into generated `DataRow` batches, then routes output to file exporters, WebSocket clients, or Kafka.

## Module Dependencies

- `cli` -> `core`, `infrastructure`, `streaming`, `kafka`
- `streaming` -> `core`, `infrastructure`
- `kafka` -> `core`
- `infrastructure` -> `core`
- `application` -> `core`

## Service Layer

- `SchemaService` - schema CRUD and validation orchestration.
- `GenerationService` - row generation and persistence orchestration.
- `ExportService` - dataset export and metrics orchestration.
- `QualityService` - validation and quality reporting.

## High-level Flow

```mermaid
flowchart LR
    Y["YAML config"] --> P["parse_from_file + validate_config"]
    P --> S["convert_config_to_schema"]
    S --> G["DefaultDataGenerator.generate_rows / generate_rows_stream"]
    G --> E["Exporters"]
    G --> W["WebSocket sink"]
    G --> K["Kafka sink"]
```

Primary steps:
1. Load config from disk.
2. Validate structure, field constraints, and dependencies.
3. Convert schema configs into domain `DataSchema`.
4. Generate rows (batch or stream).
5. Serialize and publish/export.

## Internal Movement

- Domain objects travel as strongly typed structs across crates.
- Streaming uses session IDs and per-connection channels in `crates/syngen-streaming/src/server.rs`.
- Kafka sink serializes each row as JSON payload bytes.

## External Integrations

- Kafka broker (`bootstrap.servers`) for durable downstream streaming.
- WebSocket consumers connected at `/ws`.
- REST consumers via `/api/v1/*` endpoints for session lifecycle.

## Observability & Failure Modes

- Prometheus-compatible metrics endpoint at `/api/v1/metrics`.
- Errors surfaced through `CoreError` or `anyhow` wrappers.
- Batch send failures in Kafka are counted as dropped rows and logged with warning level.

## Related Resources

- [Architecture](./architecture.md)
