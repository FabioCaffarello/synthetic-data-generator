---
type: doc
name: glossary
description: Domain terminology and shared vocabulary used across the project
category: glossary
generated: 2026-02-27
status: filled
scaffoldVersion: "2.0.0"
---
## Glossary

- `DataSchema`: Domain structure describing dataset fields and constraints.
- `FieldDefinition`: Single field specification inside a schema.
- `FieldType`: Type metadata for generation (string, integer, uuid, temporal, etc.).
- `DataRow`: One generated record instance.
- `DataSet`: Collection of generated rows for a schema.
- `GenerationContext`: Helper context derived from schema during generation/serialization.
- `Port`: Trait in `core` defining a boundary contract.
- `Adapter`: Concrete implementation of a port in infra crates.
- `Streaming Session`: Lifecycle-scoped stream identified by UUID.
- `Backpressure`: Strategy for handling slower sinks/consumers.
- `ExportResult`: Metadata returned after dataset export (paths, counts, bytes).
- `Schema Conversion`: Translation from YAML config models to domain schema.
