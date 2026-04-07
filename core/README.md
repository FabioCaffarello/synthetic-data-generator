# synthetic_data_core

Domain layer for the syngen synthetic data generator.

## Overview

This crate contains the core business logic, domain entities, value objects, port traits, and plugin infrastructure for synthetic data generation. It has zero infrastructure dependencies and defines the interfaces that all adapter crates implement. Every other crate in the workspace depends on `core`.

## Key Types

| Type | Description |
|------|-------------|
| `DataSet` | A named collection of generated rows with schema and metadata |
| `DataRow` | A single row of generated field values, optimized for small and large schemas |
| `DataSchema` | Schema definition with fields, constraints, and generation parameters |
| `DataValue` | Tagged union of all supported value types (String, Integer, Float, Boolean, DateTime, Uuid, Json, Array, Object, Null) |
| `FieldDefinition` | Specification for a single field: type, constraints, nullability, default |
| `FieldType` | How a field should be generated (String, Integer, Float, Boolean, DateTime, Uuid, Json, Array, Object, Reference) |
| `Distribution` | Statistical distribution for value generation (Uniform, Normal, LogNormal, Exponential, Poisson, Zipf, Binomial, WeightedChoice) |
| `CorrelationType` | Correlation between fields (Linear, Categorical, CategoricalDistribution, Derived) |
| `FieldCorrelation` | Links a source field to a target field via a correlation type |
| `SchemaDAG` | Directed acyclic graph of schema dependencies for topological ordering |
| `PluginRegistry` | Registry for exporter, generator, sink, and transform plugins |
| `TransformPipeline` | Ordered chain of transforms applied between generation and export |
| `CoreError` | Unified error type used across all library crates |

## Port Traits

| Trait | Purpose |
|-------|---------|
| `DataGeneratorPort` | Generate values, rows, and streaming row batches |
| `DataExporterPort` | Export datasets to files with JSON Schema |
| `StreamingSinkPort` | Session-based streaming to Kafka or WebSocket |
| `ObjectStoragePort` | Read/write to local filesystem or S3 |
| `MetricsPort` | Record generation and export metrics |
| `RepositoryPort` | Persist schemas and datasets (not yet implemented) |
| `ConfigurationPort` | Load and validate configuration (not yet implemented) |

## Architecture

`core` sits at the center of the dependency graph. It depends only on standard library types, `serde`, `chrono`, `uuid`, `async-trait`, `futures`, and `thiserror`. All infrastructure concerns (file I/O, network, serialization formats) are defined as trait interfaces in `ports.rs` and implemented by the `infrastructure`, `kafka`, and `streaming` crates.

## Usage

```rust
use synthetic_data_core::*;

// Build a schema
let mut schema = DataSchema::new("users".to_string(), "1.0".to_string());
schema.fields.push(FieldDefinition {
    name: "id".to_string(),
    field_type: FieldType::Integer { min: Some(1), max: Some(10000) },
    constraints: vec![FieldConstraint::Unique],
    required: true,
    default: None,
    description: Some("User ID".to_string()),
});

// Validate it
SchemaValidationService::validate_schema(&schema).unwrap();
```
