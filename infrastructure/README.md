# synthetic_data_infrastructure

Adapter layer implementing core port traits for the syngen synthetic data generator.

## Overview

This crate provides concrete implementations of the interfaces defined in `synthetic_data_core`. It contains generators that produce synthetic values, exporters that serialize datasets to various formats, storage backends for local and remote persistence, and a YAML configuration pipeline that parses, validates, and converts user configs into domain objects.

## Key Types

| Type | Description |
|------|-------------|
| `DefaultDataGenerator` | Main generation engine implementing `DataGeneratorPort`; handles batch, correlated, and streaming modes |
| `ReferenceResolver` | Resolves cross-schema foreign key references by caching parent row values |
| `CorrelationEngine` | Applies linear, categorical, and derived correlations between fields |
| `DistributionSampler` | Samples values from statistical distributions (normal, log-normal, exponential, etc.) |
| `StorageRouter` | Dispatches writes to `LocalFileStorage` or `S3ObjectStorage` based on URI scheme |
| `StorageBackedExporter` | Wraps a format exporter with a storage backend for `file://` and `s3://` destinations |
| `PrometheusMetrics` | Implements `MetricsPort` to collect generation and export statistics |

## Generators

Ten generator types in `src/capabilities/generators/`:

integer, float, boolean, uuid, string (with regex, template, enum, name, email, username patterns), temporal (with temporal patterns), range, distribution, correlation, and reference.

## Exporters

Four format exporters in `src/capabilities/exporters/`:

- **JSON** -- pretty or compact, with auto-generated JSON Schema sidecar
- **CSV** -- RFC 4180 compliant
- **Parquet** -- columnar with snappy/zstd/lz4 compression
- **Avro** -- schema-embedded binary format

## Storage

Two storage backends in `src/adapters/storage/`:

- **LocalFileStorage** -- writes to the local filesystem
- **S3ObjectStorage** -- writes to S3-compatible object stores (AWS S3, MinIO)

## Config Pipeline

YAML configuration processing in `src/config/yaml/`:

1. `parse_from_file()` -- parse YAML with environment variable substitution
2. `validate_config()` -- validate structure, field types, references, and constraints
3. `convert_config_to_schema()` -- convert validated config into domain `DataSchema` objects

## Architecture

`infrastructure` depends on `core` and implements its port traits. It has no dependency on `application`, `cli`, `streaming`, or `kafka`. The `application` crate wires these adapters to domain ports via `PluginRegistry`.
