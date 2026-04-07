# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-04-07

### Added
- Multi-schema YAML configuration with validation and environment variable substitution
- 10 generator types: integer, float, boolean, uuid, string (with patterns), temporal, range, distribution, correlation, reference/FK
- 8 statistical distributions: normal, lognormal, exponential, poisson, binomial, uniform, zipf, geometric
- 3 correlation types: linear, categorical, derived
- Export to JSON, CSV, Parquet (snappy/zstd/lz4), Avro
- S3/MinIO storage backend with automatic routing
- Kafka streaming with pluggable partitioning (round-robin, key-based, random)
- WebSocket + REST streaming server with session management and rate limiting
- Cross-schema foreign key resolution with DAG ordering (Kahn's algorithm)
- Plugin architecture with registry, transforms (mask, filter), extensible generators/exporters
- Schema DAG with cycle detection and topological ordering
- JSON Schema generation for all exports
- Deterministic generation via seed control
- CLI with 6 subcommands: generate, validate, schema, init, serve, stream
- Docker Compose stack: MinIO + Kafka + Prometheus + Grafana
- Criterion microbenchmarks for generation and export paths
- Property-based testing with proptest + quickcheck
- CI configuration: fmt, clippy, test, build, MSRV 1.75, cargo-audit, cargo-deny
- Performance benchmarks: ~1.47M rows/s generation, ~2.7M rows/s JSON export

### Known Limitations
- Unique constraint uses post-generation O(n) collision detection
- Cross-schema references not supported in streaming mode
- `regex` and `template` string patterns fallback to charset generation
- Derived expression evaluator supports single operations only
- DataValidatorPort, RepositoryPort, ConfigurationPort not yet implemented
