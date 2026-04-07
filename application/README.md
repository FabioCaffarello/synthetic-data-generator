# synthetic_data_application

Orchestration layer for the syngen synthetic data generator.

## Overview

This crate provides the `ServiceContainer`, which wires infrastructure adapters to core port traits and exposes high-level use case methods. CLI and API boundaries create a `ServiceContainer` and call its methods rather than assembling infrastructure components directly.

## Key Types

| Type | Description |
|------|-------------|
| `ServiceContainer` | Main entry point: loads config, registers plugins, and runs generate/export/stream pipelines |
| `GenerateResult` | Output of a generation + export run, containing paths and row counts per schema |

## Architecture

`application` depends on `core`, `infrastructure`, and `kafka`. It sits between the domain layer and the delivery layer (CLI, streaming server). The `ServiceContainer` uses `PluginRegistry` from core to look up exporters and transforms, `DefaultDataGenerator` from infrastructure for generation, and `KafkaDeliveryConfig` from kafka for streaming configuration.

The typical flow is:

1. Parse and validate YAML config via infrastructure's config pipeline
2. Build a `SchemaDAG` to determine generation order
3. For each schema in topological order: generate rows, apply transforms, export or stream
4. Return a `GenerateResult` summarizing what was produced

## Usage

```rust
use synthetic_data_application::ServiceContainer;

let container = ServiceContainer::from_config_path("config.yaml")?;

// Generate and export to local files
let results = container.generate_and_export("/tmp/output").await?;

// Or stream to Kafka
let results = container.generate_and_stream(kafka_config).await?;
```
