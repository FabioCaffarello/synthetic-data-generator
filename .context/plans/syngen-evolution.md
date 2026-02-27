---
status: active
progress: 100
generated: 2026-02-27
agents:
  - type: "architect-specialist"
    role: "Design system architecture, plugin system, trait abstractions"
  - type: "feature-developer"
    role: "Implement new features: generators, exporters, privacy, ML pipelines"
  - type: "backend-specialist"
    role: "REST/gRPC API, distributed generation, cloud integrations"
  - type: "performance-optimizer"
    role: "Benchmark, profile, optimize hot paths and memory usage"
  - type: "security-auditor"
    role: "PII detection, differential privacy, compliance validation"
  - type: "test-writer"
    role: "Property-based testing, integration tests, fuzzing, benchmarks"
  - type: "refactoring-specialist"
    role: "Application layer buildout, trait consolidation, error handling"
  - type: "devops-specialist"
    role: "CI/CD hardening, Docker, Helm, release automation"
  - type: "documentation-writer"
    role: "User guides, API docs, architecture decision records"
  - type: "code-reviewer"
    role: "PR reviews, architectural consistency, API surface review"
  - type: "database-specialist"
    role: "Schema inference from databases, catalog integration"
docs:
  - "project-overview.md"
  - "architecture.md"
  - "development-workflow.md"
  - "testing-strategy.md"
  - "glossary.md"
  - "data-flow.md"
  - "security.md"
  - "tooling.md"
phases:
  - id: "phase-1"
    name: "Foundation Hardening & Application Layer"
    prevc: "P"
    agent: "refactoring-specialist"
  - id: "phase-2"
    name: "Plugin Architecture & Extensibility"
    prevc: "P"
    agent: "architect-specialist"
  - id: "phase-3"
    name: "Advanced Generation & ML Integration"
    prevc: "E"
    agent: "feature-developer"
  - id: "phase-4"
    name: "Privacy, Compliance & Data Governance"
    prevc: "E"
    agent: "security-auditor"
  - id: "phase-5"
    name: "Ecosystem, Observability & Scale"
    prevc: "E"
    agent: "backend-specialist"
  - id: "phase-6"
    name: "Validation, Benchmarks & Release"
    prevc: "V"
    agent: "test-writer"
lastUpdated: "2026-02-27T17:03:50.075Z"
---

# Syngen Evolution Plan — From Baseline to Enterprise-Grade Platform

> Transform syngen from a production-ready synthetic data generator into a comprehensive, extensible, enterprise-grade synthetic data platform with ML-driven generation, privacy-first design, plugin architecture, full observability, and deep ecosystem integration.

## Task Snapshot

- **Primary goal:** Evolve syngen into a best-in-class synthetic data platform that supports advanced generation strategies (ML/statistical), privacy-preserving techniques (differential privacy, PII masking), a plugin architecture for extensibility, deep ecosystem integration (Delta Lake, Iceberg, dbt, cloud providers), and production-grade observability — while maintaining the current Clean Architecture + DDD foundations.
- **Success signal:** syngen can generate 10M+ rows with statistical fidelity to source distributions, pass privacy audits (k-anonymity, l-diversity), export to 8+ formats including lakehouse tables, stream to Kafka/WebSocket with backpressure, and be extended via plugins without modifying core code.
- **Key references:**
  - [Documentation Index](../docs/README.md)
  - [Agent Handbook](../agents/README.md)
  - [Plans Index](./README.md)

## Codebase Context

### Current State (Baseline Assessment)

**Architecture:** Clean Architecture + DDD with 6 crates (core, infrastructure, application, cli, streaming, kafka). Strict port/adapter separation via async traits (`DataGeneratorPort`, `DataExporterPort`, `StreamingSinkPort`, `RepositoryPort`).

**What Works (Production-Ready):**
- 10 data types with full generation (String, Integer, Float, Boolean, DateTime, Uuid, Json, Array, Object, Reference)
- 11 type-specific generators with distribution support (Normal, LogNormal, Exponential, Poisson, Zipf, Binomial)
- Temporal patterns (BusinessHours, Seasonal, Trend, Burst, WeekdayWeighted)
- Correlation engine (Linear, Categorical, Derived) and reference resolution
- 4 exporters (JSON, CSV, Parquet, Avro) — all with JSON Schema generation
- YAML-driven configuration with env var substitution
- WebSocket streaming server (Axum) with sessions, rate limiting, CORS
- Kafka sink with partitioning strategies (RoundRobin, KeyBased, Hash, Random)
- Schema validation with circular reference detection
- Quality analysis service with constraint compliance scoring
- Optimized DataRow (Vec for small schemas, HashMap for large, Arc sharing)
- Rayon parallel generation, memory-bounded streaming

**What's Missing or Incomplete:**
- Application layer is ~40% — placeholder services, not fully integrated
- No Delta Lake, ORC, or Iceberg exporters
- No cross-dataset foreign key validation
- No conditional constraint evaluation
- Schema CLI command partially implemented
- Memory tracking in streaming metrics not wired
- `supported_formats()` hardcoded to `["json", "csv"]`
- Default strategy conversion TODO in YAML converter
- No integration tests (only unit tests, ~77 in core)
- No benchmarks wired into CI
- No plugin/extension system
- No privacy features (PII detection, masking, differential privacy)
- No ML-based generation (GANs, VAEs, copulas)
- No schema inference from existing data sources
- No OpenTelemetry/observability integration
- No Docker/Helm packaging
- No Web UI or TUI

### Key Architectural Strengths to Preserve
1. **Port-based design** — all I/O via async traits enables testing and extensibility
2. **YAML-driven configuration** — no code changes for new schemas
3. **Optimization-first DataRow** — proven Vec/HashMap hybrid pattern
4. **JSON Schema as first-class citizen** — every export includes schema
5. **Zero unsafe code** — entire codebase is safe Rust

### Key Files & Entry Points

| Component | Key Files | Lines |
|-----------|-----------|-------|
| Domain Entities | `core/src/domain/entities.rs` | ~1364 |
| Value Objects | `core/src/domain/value_objects.rs` | ~935 |
| Domain Services | `core/src/domain/services.rs` | ~798 |
| Ports/Interfaces | `core/src/ports.rs` | ~630 |
| Configuration | `core/src/config.rs` | ~737 |
| App Services | `core/src/application.rs` | ~693 |
| Data Generator | `infrastructure/src/generators/data_generator.rs` | ~400+ |
| String Generator | `infrastructure/src/generators/string/generator.rs` | ~500+ |
| CLI Main | `cli/src/main.rs` | entry point |
| Streaming Server | `streaming/src/server.rs` | Axum setup |
| Kafka Producer | `kafka/src/producer.rs` | ~200+ |

## Agent Lineup

| Agent | Role in this plan | Playbook | First responsibility focus |
| --- | --- | --- | --- |
| Architect Specialist | Design plugin trait system, new crate boundaries, ML integration architecture | [Architect](../agents/architect-specialist.md) | Plugin architecture RFC & trait design |
| Feature Developer | Implement generators, exporters, privacy features, ML pipelines | [Feature Dev](../agents/feature-developer.md) | Delta Lake exporter & schema inference |
| Backend Specialist | REST/gRPC API expansion, distributed generation, cloud storage adapters | [Backend](../agents/backend-specialist.md) | API v2 design & cloud storage sinks |
| Performance Optimizer | Benchmark hot paths, profile memory, optimize batch sizes, SIMD exploration | [Perf Opt](../agents/performance-optimizer.md) | Criterion benchmarks for generators |
| Security Auditor | PII detection rules, differential privacy implementation, compliance validation | [Security](../agents/security-auditor.md) | PII taxonomy & masking strategy design |
| Test Writer | Property-based tests, integration test harness, fuzzing, benchmark suite | [Test Writer](../agents/test-writer.md) | Integration test framework & proptest expansion |
| Refactoring Specialist | Application layer buildout, error type consolidation, trait cleanup | [Refactor](../agents/refactoring-specialist.md) | Application layer service wiring |
| DevOps Specialist | Docker multi-stage builds, Helm charts, CI benchmark gates, release automation | [DevOps](../agents/devops-specialist.md) | Dockerfile & CI pipeline hardening |
| Documentation Writer | User guide, CLI reference, plugin development guide, ADRs | [Docs](../agents/documentation-writer.md) | CLI reference & YAML config guide |
| Code Reviewer | Architectural consistency, API surface stability, breaking change detection | [Reviewer](../agents/code-reviewer.md) | Review all trait changes for backward compat |
| Database Specialist | Schema inference from Postgres/MySQL, catalog integration, migration support | [DB](../agents/database-specialist.md) | Schema inference engine design |

## Documentation Touchpoints

| Guide | File | Primary Inputs |
| --- | --- | --- |
| Project Overview | [project-overview.md](../docs/project-overview.md) | Roadmap, README, this evolution plan |
| Architecture Notes | [architecture.md](../docs/architecture.md) | Plugin ADR, crate boundaries, trait hierarchy |
| Development Workflow | [development-workflow.md](../docs/development-workflow.md) | Branch strategy, CI gates, review process |
| Testing Strategy | [testing-strategy.md](../docs/testing-strategy.md) | Proptest, integration, fuzzing, benchmark configs |
| Glossary & Domain Concepts | [glossary.md](../docs/glossary.md) | PII taxonomy, privacy terms, ML terminology |
| Data Flow & Integrations | [data-flow.md](../docs/data-flow.md) | Delta Lake, Iceberg, cloud storage, Kafka flow |
| Security & Compliance Notes | [security.md](../docs/security.md) | PII detection, DP budgets, k-anonymity, audit log |
| Tooling & Productivity Guide | [tooling.md](../docs/tooling.md) | New CLI commands, Docker, Helm, CI scripts |

## Risk Assessment

### Identified Risks

| Risk | Probability | Impact | Mitigation Strategy | Owner |
| --- | --- | --- | --- | --- |
| Plugin system adds trait complexity, breaking existing generators | Medium | High | Design plugin traits as supersets of existing ports; migration guide | `architect-specialist` |
| ML dependencies (PyTorch/ONNX) bloat binary size | High | Medium | Feature-gate ML behind `ml` cargo feature; separate `syngen-ml` crate | `feature-developer` |
| rdkafka C dependency causes cross-compilation issues | Medium | Medium | Provide `--no-default-features` build without kafka; Docker as primary distribution | `devops-specialist` |
| Differential privacy degrades data utility | Medium | High | Configurable epsilon/delta budgets; quality metrics before/after comparison | `security-auditor` |
| Breaking changes in port traits disrupt CLI/streaming/kafka crates | Medium | High | Semantic versioning on core crate; deprecation warnings before removal | `code-reviewer` |
| Performance regression during refactoring | Low | High | CI benchmark gates with criterion; regression = failed build | `performance-optimizer` |
| YAML config schema becomes too complex | Medium | Medium | JSON Schema for YAML validation; `syngen validate` as guardrail; config migration tool | `feature-developer` |

### Dependencies
- **Internal:** core crate stability (all crates depend on it); infrastructure generators (CLI depends on them)
- **External:** `rdkafka` (librdkafka C lib), `arrow`/`parquet` (Apache ecosystem), `delta-rs` (Delta Lake), `ort` (ONNX Runtime for ML)
- **Technical:** Rust 1.75+ (MSRV); `cmake` for rdkafka build; potential Python interop for ML training pipelines

### Assumptions
- Current port traits (`DataGeneratorPort`, `DataExporterPort`, `StreamingSinkPort`) can be extended without breaking changes via default method implementations
- Delta Lake and Iceberg crate ecosystem (`delta-rs`, `iceberg-rust`) is stable enough for production use
- ML features can be behind cargo feature gates without polluting the core generation pipeline
- YAML configuration format remains the primary user interface (no migration to TOML/JSON)

---

## Working Phases

---

### Phase 1 — Foundation Hardening & Application Layer

> **Primary Agent:** `refactoring-specialist` - [Playbook](../agents/refactoring-specialist.md)

**Objective:** Complete all TODOs, wire the application layer as proper orchestration, establish integration test infrastructure, add CI benchmark gates, and ensure the baseline is rock-solid before adding new features.

**Tasks**

| # | Task | Agent | Status | Deliverable |
|---|------|-------|--------|-------------|
| 1.1 | Wire application layer services — connect `SchemaService`, `GenerationService`, `ExportService`, `QualityService` to infrastructure adapters via dependency injection | `refactoring-specialist` | pending | `application/src/lib.rs` with working DI container |
| 1.2 | Fix all TODOs: default strategy conversion (`converter.rs:48`), `supported_formats()` hardcoded list, memory tracking in streaming metrics, schema command full conversion | `refactoring-specialist` | pending | Zero TODOs in codebase |
| 1.3 | Implement cross-dataset foreign key validation in `QualityAnalysisService` | `feature-developer` | pending | `find_constraint_violations()` handles cross-dataset refs |
| 1.4 | Implement conditional constraint evaluation in schema validation | `feature-developer` | pending | `SchemaConstraint::Conditional` fully evaluated |
| 1.5 | Consolidate error types — create typed errors with `thiserror` enums per crate, replacing ad-hoc `anyhow` usage in library code | `refactoring-specialist` | pending | Typed errors in core/infrastructure, anyhow only in CLI |
| 1.6 | Build integration test harness — YAML config -> generate -> export -> validate roundtrip tests | `test-writer` | pending | `tests/integration/` with 10+ end-to-end tests |
| 1.7 | Expand property-based tests with proptest — arbitrary schemas, row counts, field types | `test-writer` | pending | Proptest strategies for all domain types |
| 1.8 | Add criterion benchmarks for hot paths: `generate_row()`, `generate_rows()`, `export_dataset()` per format, `DataRow::set_field()`, `DataRow::get_field()` | `performance-optimizer` | pending | `benches/` with 15+ benchmarks, baseline recorded |
| 1.9 | CI benchmark gates — criterion output compared to baseline, regression = warning | `devops-specialist` | pending | `.github/workflows/bench.yml` |
| 1.10 | Audit and document public API surface of each crate using `cargo doc` | `documentation-writer` | pending | Doc comments on all public items |

**Commit Checkpoint**
- `git commit -m "refactor: complete foundation hardening — application layer, error types, test infrastructure"`

**Exit Criteria:**
- `cargo test --workspace` passes with 200+ tests
- Zero TODOs in `*.rs` files
- Application layer correctly orchestrates generate -> validate -> export workflow
- Criterion benchmarks establish baseline numbers

---

### Phase 2 — Plugin Architecture & Extensibility

> **Primary Agent:** `architect-specialist` - [Playbook](../agents/architect-specialist.md)

**Objective:** Design and implement a plugin system that allows external crates (or dynamic libraries) to register new generators, exporters, and sinks without modifying syngen core. This is the keystone for all subsequent phases.

**Tasks**

| # | Task | Agent | Status | Deliverable |
|---|------|-------|--------|-------------|
| 2.1 | RFC: Plugin architecture design document — trait-based registration, inventory pattern vs dynamic loading, feature gates | `architect-specialist` | pending | `.context/plans/adr-plugin-architecture.md` |
| 2.2 | Define `GeneratorPlugin` trait extending `DataGeneratorPort` with metadata (name, version, supported types, config schema) | `architect-specialist` | pending | `core/src/plugins/generator.rs` |
| 2.3 | Define `ExporterPlugin` trait extending `DataExporterPort` with metadata (name, format, file extensions, compression support) | `architect-specialist` | pending | `core/src/plugins/exporter.rs` |
| 2.4 | Define `SinkPlugin` trait extending `StreamingSinkPort` with metadata (name, protocol, config schema) | `architect-specialist` | pending | `core/src/plugins/sink.rs` |
| 2.5 | Implement `PluginRegistry` — type-safe registry using `inventory` crate for compile-time registration + optional `libloading` for runtime `.so/.dylib` loading | `feature-developer` | pending | `core/src/plugins/registry.rs` |
| 2.6 | Define `TransformPlugin` trait — row-level transformations (masking, enrichment, filtering) that compose in a pipeline | `architect-specialist` | pending | `core/src/plugins/transform.rs` |
| 2.7 | Refactor existing generators/exporters to implement plugin traits (backward-compatible wrapper) | `refactoring-specialist` | pending | All generators/exporters register as built-in plugins |
| 2.8 | YAML config extension: `plugins:` section for loading external plugins with config | `feature-developer` | pending | Config parser handles plugin declarations |
| 2.9 | Plugin development guide with example external plugin crate | `documentation-writer` | pending | `docs/plugin-development.md` + `examples/plugins/` |
| 2.10 | Test plugin isolation — verify plugins cannot corrupt core state, panic handling | `test-writer` | pending | `tests/plugins/` with fault injection tests |

**Commit Checkpoint**
- `git commit -m "feat: plugin architecture — trait system, registry, transform pipeline"`

**Exit Criteria:**
- External crate can implement `GeneratorPlugin` and be loaded at compile-time
- Existing generators pass all tests when wrapped as plugins
- YAML config can declare and configure plugins
- ADR documents trade-offs (compile-time vs runtime loading)

---

### Phase 3 — Advanced Generation & ML Integration

> **Primary Agent:** `feature-developer` - [Playbook](../agents/feature-developer.md)

**Objective:** Add sophisticated generation strategies that produce statistically faithful synthetic data: schema inference from real data, copula-based multi-column correlation, GAN/VAE-based generation via ONNX, and domain-specific generators (financial, healthcare, geospatial).

**Tasks**

| # | Task | Agent | Status | Deliverable |
|---|------|-------|--------|-------------|
| 3.1 | **Schema Inference Engine** — analyze CSV/JSON/Parquet files to infer `DataSchema` with field types, distributions, constraints, cardinality | `database-specialist` | pending | `infrastructure/src/inference/` module |
| 3.2 | **Statistical Profile** — compute per-column statistics from source data: mean, stddev, percentiles, histogram, null rate, cardinality, top-k values | `feature-developer` | pending | `core/src/domain/statistics.rs` |
| 3.3 | **Copula-Based Correlation** — implement Gaussian copula for multi-column joint distribution preservation (beyond current linear correlation) | `feature-developer` | pending | `infrastructure/src/generators/copula.rs` |
| 3.4 | **Marginal Distribution Fitting** — auto-fit best distribution (KS test) from source data statistics | `feature-developer` | pending | `infrastructure/src/generators/distribution_fitting.rs` |
| 3.5 | **ONNX Runtime Integration** — load pre-trained GAN/VAE models via `ort` crate for neural synthetic data generation (feature-gated: `ml`) | `feature-developer` | pending | New `syngen-ml` crate with ONNX inference |
| 3.6 | **Domain: Financial Data** — realistic transactions, IBAN, SWIFT, stock prices with market patterns, credit card numbers (Luhn-valid) | `feature-developer` | pending | `infrastructure/src/generators/domains/financial.rs` |
| 3.7 | **Domain: Healthcare Data** — HL7 FHIR resources, ICD-10 codes, patient demographics with realistic age/gender distributions | `feature-developer` | pending | `infrastructure/src/generators/domains/healthcare.rs` |
| 3.8 | **Domain: Geospatial Data** — lat/lng within bounding boxes, GeoJSON, addresses with geocoding lookup tables | `feature-developer` | pending | `infrastructure/src/generators/domains/geospatial.rs` |
| 3.9 | **Domain: Time Series** — ARIMA-like generation, seasonality, trend, noise, missing data patterns | `feature-developer` | pending | `infrastructure/src/generators/domains/timeseries.rs` |
| 3.10 | **Conditional Generation** — generate field B values conditioned on field A (full conditional distribution, beyond current correlation) | `feature-developer` | pending | `infrastructure/src/generators/conditional.rs` |
| 3.11 | **YAML extensions** — `infer_from:` directive to point at source data file, `domain:` for domain-specific generators, `model:` for ML model path | `feature-developer` | pending | Extended YAML config schema |
| 3.12 | **Statistical Fidelity Report** — compare generated vs source distributions using KL divergence, KS test, correlation matrix diff | `test-writer` | pending | `syngen report` CLI command |

**Commit Checkpoint**
- `git commit -m "feat: advanced generation — schema inference, copulas, domain generators, ML integration"`

**Exit Criteria:**
- `syngen generate --infer-from source.csv -n 10000 -o output.parquet` produces statistically similar data
- KS test p-value > 0.05 for each numeric column vs source
- Correlation matrix RMSE < 0.1 vs source
- Domain generators produce valid IBAN, ICD-10, GeoJSON
- ML feature gate compiles without ONNX when disabled

---

### Phase 4 — Privacy, Compliance & Data Governance

> **Primary Agent:** `security-auditor` - [Playbook](../agents/security-auditor.md)

**Objective:** Implement privacy-preserving synthetic data generation with PII detection, data masking, differential privacy guarantees, and compliance validation for GDPR, HIPAA, and CCPA.

**Tasks**

| # | Task | Agent | Status | Deliverable |
|---|------|-------|--------|-------------|
| 4.1 | **PII Taxonomy** — define PII categories (direct identifiers, quasi-identifiers, sensitive attributes) as domain types | `security-auditor` | pending | `core/src/domain/privacy.rs` with PII enums |
| 4.2 | **PII Detection Engine** — regex + heuristic detection of PII in field names and sample values (email, SSN, phone, name, address, IP, CC number) | `security-auditor` | pending | `infrastructure/src/privacy/pii_detector.rs` |
| 4.3 | **Masking Transform Plugin** — configurable masking strategies: redact, hash (SHA-256/HMAC), tokenize, generalize, suppress, pseudonymize | `feature-developer` | pending | `infrastructure/src/privacy/masking.rs` implementing `TransformPlugin` |
| 4.4 | **Differential Privacy** — implement DP noise injection for numeric fields with configurable epsilon/delta budgets; privacy budget accounting | `security-auditor` | pending | `infrastructure/src/privacy/differential_privacy.rs` |
| 4.5 | **k-Anonymity Validation** — verify generated datasets satisfy k-anonymity for quasi-identifier groups | `security-auditor` | pending | `core/src/domain/services.rs` — `KAnonymityValidator` |
| 4.6 | **l-Diversity Validation** — verify sensitive attribute diversity within equivalence classes | `security-auditor` | pending | `core/src/domain/services.rs` — `LDiversityValidator` |
| 4.7 | **t-Closeness Validation** — verify distribution distance of sensitive attributes in equivalence classes | `security-auditor` | pending | `core/src/domain/services.rs` — `TClosenessValidator` |
| 4.8 | **Privacy Report** — generate compliance report: PII detected, masking applied, DP budget spent, k/l/t metrics | `feature-developer` | pending | `syngen privacy-report` CLI command |
| 4.9 | **YAML privacy config** — `privacy:` section with pii_scan, masking rules, dp_epsilon, dp_delta, k_anonymity_k, l_diversity_l | `feature-developer` | pending | Extended YAML config schema |
| 4.10 | **Audit Log** — immutable log of all generation operations with privacy metadata for compliance trail | `security-auditor` | pending | `infrastructure/src/privacy/audit_log.rs` |
| 4.11 | **Data Governance Metadata** — attach lineage, classification, retention policy to generated datasets | `feature-developer` | pending | `core/src/domain/governance.rs` |

**Commit Checkpoint**
- `git commit -m "feat: privacy & compliance — PII detection, masking, differential privacy, k-anonymity"`

**Exit Criteria:**
- PII detection identifies 95%+ of common PII patterns in field names and values
- Differential privacy produces mathematically correct noise injection with budget tracking
- k-anonymity validator correctly identifies violations
- Privacy report generates human-readable compliance documentation
- No raw PII leaks through any export path when privacy is enabled

---

### Phase 5 — Ecosystem, Observability & Scale

> **Primary Agent:** `backend-specialist` - [Playbook](../agents/backend-specialist.md)

**Objective:** Deep ecosystem integration (Delta Lake, Iceberg, cloud storage, dbt), production-grade observability (OpenTelemetry, Prometheus, structured logging), and horizontal scaling for 100M+ row generation.

**Tasks**

| # | Task | Agent | Status | Deliverable |
|---|------|-------|--------|-------------|
| 5.1 | **Delta Lake Exporter** — write to Delta Lake tables using `delta-rs` crate with partitioning, schema evolution, time travel metadata | `feature-developer` | pending | `infrastructure/src/exporters/delta.rs` |
| 5.2 | **Apache Iceberg Exporter** — write to Iceberg tables using `iceberg-rust` with partition spec, snapshot management | `feature-developer` | pending | `infrastructure/src/exporters/iceberg.rs` |
| 5.3 | **Cloud Storage Sinks** — S3 (`aws-sdk-s3`), GCS (`cloud-storage`), Azure Blob (`azure_storage_blobs`) as export destinations | `backend-specialist` | pending | `infrastructure/src/storage/` module |
| 5.4 | **dbt Integration** — generate dbt seeds, sources, and schema.yml from syngen schemas for testing pipeline integration | `backend-specialist` | pending | `syngen dbt-export` CLI command |
| 5.5 | **Database Sink** — write generated data directly to PostgreSQL/MySQL via `sqlx` | `database-specialist` | pending | `infrastructure/src/sinks/database.rs` |
| 5.6 | **gRPC API** — `tonic`-based gRPC service for programmatic generation (complement to REST) | `backend-specialist` | pending | New `syngen-grpc` crate with proto definitions |
| 5.7 | **OpenTelemetry Integration** — traces for generation pipeline (parse -> validate -> generate -> export), metrics for throughput/latency/errors | `devops-specialist` | pending | `infrastructure/src/observability/otel.rs` |
| 5.8 | **Structured Logging** — replace ad-hoc `tracing` with structured events: generation_started, batch_completed, export_finished, error_occurred | `devops-specialist` | pending | Consistent tracing spans across all crates |
| 5.9 | **Prometheus Metrics** — wire `PrometheusMetrics` (already stubbed) to actual generation/export/streaming counters via `/metrics` endpoint | `devops-specialist` | pending | Grafana dashboard JSON in `docs/grafana/` |
| 5.10 | **Distributed Generation** — partition schemas across worker processes via message passing (crossbeam channels or tokio mpsc), merge results | `performance-optimizer` | pending | `infrastructure/src/distributed/` module |
| 5.11 | **Memory-Mapped I/O** — use `memmap2` for large file exports to reduce memory pressure | `performance-optimizer` | pending | Exporter optimization for files > 1GB |
| 5.12 | **Docker Multi-Stage Build** — optimized Dockerfile with builder stage (Rust compilation) and runtime stage (alpine/distroless) | `devops-specialist` | pending | `Dockerfile` + `docker-compose.yml` |
| 5.13 | **Helm Chart** — Kubernetes deployment with ConfigMap for YAML config, HPA for streaming server, PVC for output | `devops-specialist` | pending | `helm/syngen/` chart |
| 5.14 | **Release Automation** — `cargo-dist` or `release-please` for automated binary releases (Linux/macOS/Windows) + Docker Hub push | `devops-specialist` | pending | `.github/workflows/release.yml` |

**Commit Checkpoint**
- `git commit -m "feat: ecosystem & scale — Delta Lake, Iceberg, cloud storage, OpenTelemetry, distributed generation"`

**Exit Criteria:**
- Delta Lake and Iceberg exports produce valid tables readable by Spark/Trino
- S3 upload works with `syngen generate -o s3://bucket/path/`
- OpenTelemetry traces visible in Jaeger/Tempo
- Prometheus metrics scraped and visualized in Grafana
- 10M row generation completes within 60s on 8-core machine
- Docker image size < 50MB (distroless)
- `helm install syngen ./helm/syngen` deploys to K8s successfully

---

### Phase 6 — Validation, Benchmarks & Release

> **Primary Agent:** `test-writer` - [Playbook](../agents/test-writer.md)

**Objective:** Comprehensive validation of all new features, performance benchmarking at scale, documentation completion, and v1.0 release preparation.

**Tasks**

| # | Task | Agent | Status | Deliverable |
|---|------|-------|--------|-------------|
| 6.1 | **End-to-End Test Suite** — full pipeline tests: YAML -> generate -> export -> validate -> import back -> compare | `test-writer` | pending | `tests/e2e/` with 30+ scenarios |
| 6.2 | **Statistical Fidelity Tests** — automated KS/KL/correlation tests comparing generated vs expected distributions | `test-writer` | pending | `tests/statistical/` with distribution tests |
| 6.3 | **Privacy Compliance Tests** — verify PII detection, masking, DP guarantees, k-anonymity on generated outputs | `test-writer` | pending | `tests/privacy/` with compliance scenarios |
| 6.4 | **Plugin Compatibility Tests** — verify external plugins load, execute, and handle errors gracefully | `test-writer` | pending | `tests/plugins/` with mock plugins |
| 6.5 | **Performance Benchmark Suite** — criterion benchmarks at 1K, 10K, 100K, 1M, 10M rows across all export formats | `performance-optimizer` | pending | `benches/scale/` with scaling analysis |
| 6.6 | **Fuzzing** — `cargo-fuzz` targets for YAML parser, schema validation, data generation | `test-writer` | pending | `fuzz/` targets for security-critical paths |
| 6.7 | **Load Testing** — streaming server and Kafka sink under sustained load (1000 req/s) | `performance-optimizer` | pending | Load test results in `docs/benchmarks/` |
| 6.8 | **User Guide** — comprehensive guide: installation, quick start, YAML reference, CLI reference, plugin development, privacy configuration | `documentation-writer` | pending | `docs/user-guide/` |
| 6.9 | **Architecture Decision Records** — ADRs for: plugin system, ML integration, privacy model, distribution strategy | `documentation-writer` | pending | `docs/adr/` with 5+ ADRs |
| 6.10 | **CHANGELOG & Migration Guide** — document all breaking changes, new features, upgrade path from baseline | `documentation-writer` | pending | `CHANGELOG.md` + `docs/migration-v1.md` |
| 6.11 | **CI Pipeline Finalization** — all tests, benchmarks, security audit, doc generation in CI | `devops-specialist` | pending | Green CI on main branch |
| 6.12 | **v1.0.0 Release** — tag, build binaries, publish Docker image, update README with badges | `devops-specialist` | pending | GitHub Release v1.0.0 |

**Commit Checkpoint**
- `git commit -m "chore: v1.0.0 release preparation — tests, benchmarks, documentation"`

**Exit Criteria:**
- 500+ tests passing (unit + integration + e2e + property-based)
- All criterion benchmarks have recorded baselines with CI regression gates
- Fuzz targets run for 1M+ iterations without crashes
- User guide covers all features with examples
- Docker image published and runnable
- `syngen --version` outputs `1.0.0`

---

## Rollback Plan

### Rollback Triggers
- Critical bugs affecting existing generation pipeline (regression)
- Performance degradation > 20% on baseline benchmarks
- Privacy features produce data that fails external audit
- Plugin system introduces unsoundness or undefined behavior
- Breaking changes in core traits that cascade to all crates

### Rollback Procedures

#### Phase 1-2 Rollback
- **Action:** `git revert` to pre-phase commit; all changes are additive
- **Data Impact:** None — no production data affected
- **Estimated Time:** < 30 minutes

#### Phase 3-4 Rollback (ML & Privacy)
- **Action:** Disable feature gates (`--no-default-features`); revert to baseline generators
- **Data Impact:** Generated data reverts to baseline quality (no ML/privacy)
- **Estimated Time:** 1-2 hours (feature gate toggle + CI rebuild)

#### Phase 5 Rollback (Ecosystem)
- **Action:** Remove new exporter/sink registrations from plugin registry; core pipeline unaffected
- **Data Impact:** Lose new export formats; existing JSON/CSV/Parquet/Avro unaffected
- **Estimated Time:** 1-2 hours

### Post-Rollback Actions
1. Create incident issue with reproduction steps
2. Add regression test for the failure case
3. Root cause analysis before retry
4. Update this plan with lessons learned

## Execution History

> Last updated: 2026-02-27T17:03:50.075Z | Progress: 100%

### phase-1 [DONE]
- Started: 2026-02-27T17:03:50.075Z
- Completed: 2026-02-27T17:03:50.075Z

- [x] Step 1: Step 1 *(2026-02-27T17:03:50.075Z)*
  - Output: application/src/service_container.rs, application/src/exporter_factory.rs
  - Notes: ServiceContainer with DI, ExporterFactory, generate_all() use case


## Evidence & Follow-up

### Artifacts to Collect
- Criterion benchmark baselines and regression reports (per phase)
- Privacy compliance reports from Phase 4 validation
- Statistical fidelity reports (KS test, correlation matrices)
- CI pipeline green status screenshots
- Docker image size and startup time measurements
- Load test results (throughput, p99 latency, error rate)

### Success Metrics

| Metric | Target | Measurement |
|--------|--------|-------------|
| Test count | 500+ | `cargo test --workspace 2>&1 \| grep "test result"` |
| Test coverage | > 70% | `cargo-tarpaulin` |
| Generation throughput | > 200K rows/s (8 cores) | Criterion benchmark |
| Export throughput (Parquet) | > 500K rows/s | Criterion benchmark |
| Memory usage (1M rows) | < 2GB peak | `/proc/self/status` tracking |
| Docker image size | < 50MB | `docker images` |
| PII detection recall | > 95% | Privacy test suite |
| Statistical fidelity (KS) | p > 0.05 per column | Statistical test suite |
| Startup time | < 100ms | Criterion benchmark |
| Supported export formats | 8+ | Plugin registry count |
| YAML config backward compat | 100% | Migration test suite |

### Follow-up Actions (Post v1.0)

| Action | Owner | Milestone |
|--------|-------|-----------|
| Explore WASM compilation for browser-based generation | `architect-specialist` | v1.1 |
| Python bindings via PyO3 for data science workflows | `feature-developer` | v1.1 |
| Web UI dashboard (React/Svelte) for visual schema design | `frontend-specialist` | v1.2 |
| TUI with `ratatui` for interactive generation | `feature-developer` | v1.1 |
| Marketplace for community plugins | `backend-specialist` | v2.0 |
| CDC (Change Data Capture) sink for Debezium integration | `backend-specialist` | v1.2 |

---

## Implementation Priority Matrix

```
                    High Impact
                        |
    Phase 4 (Privacy)   |   Phase 3 (ML/Advanced Gen)
    Phase 1 (Foundation)|   Phase 5 (Ecosystem)
                        |
  Low Effort -----------+----------- High Effort
                        |
    Phase 6 (Release)   |   Phase 2 (Plugin Arch)
                        |
                    Low Impact
```

**Recommended execution order:** 1 -> 2 -> 3 & 4 (parallel) -> 5 -> 6

Phase 1 is the prerequisite for everything. Phase 2 (plugins) unlocks Phases 3-5 to be built as plugins rather than hardcoded adapters. Phases 3 and 4 can proceed in parallel as they touch different areas of the codebase. Phase 5 builds on the plugin foundation. Phase 6 validates everything.
