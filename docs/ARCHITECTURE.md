# Architecture

Current-state architecture of the synthetic-data-generator as implemented in the codebase.
This document reflects what the runtime **does today**, not aspirational designs.

---

## Component Boundaries

Six Cargo workspace crates organized in Clean Architecture layers:

```mermaid
graph TB
    subgraph CLI ["syngen-cli/ — Binary: syngen"]
        generate["generate"]
        validate["validate"]
        schema["schema"]
        init["init"]
        serve["serve"]
        stream["stream"]
    end

    subgraph APP ["syngen-application/ — Orchestration"]
        SC["ServiceContainer"]
        TP["TransformPipeline"]
    end

    subgraph CORE ["syngen-core/ — Domain (zero infra deps)"]
        direction TB
        DS["DataSchema / DataRow / DataSet"]
        VO["Value Objects / FieldTypes"]
        DAG["SchemaDAG"]
        PR["PluginRegistry"]
        PORTS["Ports (traits)"]
    end

    subgraph INFRA ["syngen-infrastructure/ — Adapters"]
        direction TB
        subgraph CONFIG ["Config Pipeline"]
            PARSER["YAML Parser"]
            VALID["Validator"]
            CONV["Converter"]
        end
        subgraph GEN ["Generators"]
            DDG["DefaultDataGenerator"]
            CORR["CorrelationEngine"]
            DIST["DistributionSampler"]
            REF["ReferenceResolver"]
        end
        subgraph EXP ["Exporters"]
            JSON_E["JSON"]
            CSV_E["CSV"]
            PARQ["Parquet"]
            AVRO_E["Avro"]
        end
        subgraph STOR ["Storage"]
            ROUTER["StorageRouter"]
            LOCAL["LocalFileStorage"]
            S3["S3ObjectStorage"]
        end
    end

    subgraph KAFKA ["syngen-kafka/ — Kafka Sink"]
        KS["KafkaSink"]
        ENV["MessageEnvelope"]
    end

    subgraph STREAM ["syngen-streaming/ — WebSocket Server"]
        SRV["Axum Server"]
        SESS["SessionManager"]
        RL["RateLimiter"]
    end

    CLI -->|depends on| APP
    CLI -->|depends on| CORE
    APP -->|depends on| INFRA
    APP -->|depends on| CORE
    APP -->|depends on| KAFKA
    INFRA -->|depends on| CORE
    KAFKA -->|depends on| CORE
    STREAM -->|depends on| CORE

    generate --> SC
    stream --> SC
    serve --> SRV
    validate --> CONFIG
    schema --> CONFIG
```

### Dependency Rule

```
syngen-cli ──> syngen-application ──> syngen-core <── syngen-infrastructure
                                  └──> syngen-kafka ──> syngen-core
               syngen-streaming ─────────────────────> syngen-core
```

`syngen-core` has **zero infrastructure dependencies**. All I/O crosses trait boundaries defined in `crates/syngen-core/src/ports.rs`.

---

## Data Flow: Generate Pipeline

The primary path — `syngen generate -c config.yaml`:

```mermaid
flowchart LR
    YAML["config.yaml"] --> PARSE["Parser<br/><i>parse_from_file()</i>"]
    PARSE --> VALID["Validator<br/><i>validate_config()</i>"]
    VALID --> CONV["Converter<br/><i>convert_config_to_schema()</i>"]
    CONV --> DOMAIN["DataSchema<br/>+ distributions<br/>+ correlations"]

    DOMAIN --> DAGORD["SchemaDAG<br/><i>topological sort</i>"]

    DAGORD --> |"per schema<br/>in DAG order"| GENLOOP

    subgraph GENLOOP ["Generation Loop"]
        direction TB
        SETDIST["set_distributions()"] --> SETCORR["set_correlations()"]
        SETCORR --> GROWS["generate_rows()"]
        GROWS --> XFORM["TransformPipeline<br/><i>filter, mask</i>"]
        XFORM --> DATASET["DataSet"]
    end

    DATASET --> EXPORT["Exporter<br/><i>JSON / CSV / Parquet / Avro</i>"]
    EXPORT --> STOROUT["StorageRouter"]
    STOROUT -->|"file://"| LOCALFS["Local Filesystem"]
    STOROUT -->|"s3://"| S3OUT["S3 / MinIO"]

    GENLOOP --> |"register values<br/>for FK resolution"| REFCACHE["ReferenceResolver<br/><i>parent row cache</i>"]
    REFCACHE --> |"resolve<br/>cross-schema FK"| GENLOOP
```

### Generation Modes

```mermaid
flowchart TD
    CHECK{"has_correlations?"}
    CHECK -->|No| BATCH["Batch/Columnar<br/>generate_values() per field<br/>rayon parallel row assembly"]
    CHECK -->|Yes| ROWBY["Row-by-Row<br/>generate_row_correlated()<br/>two-pass: independent → dependent"]

    ROWBY --> TOPO["Topological Sort<br/>(Kahn's algorithm)"]
    TOPO --> PASS1["Pass 1: independent fields"]
    PASS1 --> PASS2["Pass 2: correlated targets<br/>linear / categorical / derived"]
```

---

## Data Flow: Kafka Streaming

The streaming path — `syngen stream -c config.yaml`:

```mermaid
flowchart LR
    YAML2["config.yaml"] --> SC2["ServiceContainer"]
    SC2 --> DAGORD2["SchemaDAG"]

    DAGORD2 --> |"per schema"| GENSTREAM

    subgraph GENSTREAM ["Stream Generation"]
        direction TB
        GRS["generate_rows_stream()<br/><i>memory-bounded batches</i>"]
        GRS --> XFORM2["TransformPipeline"]
        XFORM2 --> WRAP["MessageEnvelope<br/><i>run_id, schema, timestamp</i>"]
    end

    WRAP --> KSINK["KafkaSink<br/><i>rdkafka FutureProducer</i>"]
    KSINK --> TOPIC["Kafka Topic"]

    KSINK --> PART{"Partition<br/>Strategy"}
    PART -->|default| RR["RoundRobin"]
    PART -->|field| KB["KeyBased(field)"]
    PART -->|hash| HB["HashBased"]
```

---

## Data Flow: WebSocket Server

The server path — `syngen serve -c config.yaml`:

```mermaid
flowchart LR
    CLIENT["WS Client"] -->|connect /ws| SRV2["Axum Server<br/><i>:8080</i>"]
    SRV2 --> SESS2["SessionManager"]
    SESS2 --> RATELIM["RateLimiter<br/><i>token bucket</i>"]
    RATELIM --> WSSINK["WebSocketSink"]
    WSSINK -->|JSON messages| CLIENT

    REST["HTTP Client"] -->|GET /health| SRV2
    REST -->|GET /metrics| SRV2
```

---

## Port Traits (crates/syngen-core/src/ports.rs)

Trait interfaces that define the boundary between domain and infrastructure:

| Port | Methods | Implementations |
|------|---------|----------------|
| `DataGeneratorPort` | `generate_row`, `generate_rows`, `generate_rows_stream` | `DefaultDataGenerator` |
| `DataExporterPort` | `export_dataset`, `export_with_schema` | JSON, CSV, Parquet, Avro exporters |
| `StreamingSinkPort` | `start_session`, `send_batch`, `end_session`, `health_check` | `KafkaSink`, `WebSocketSink` |
| `ObjectStoragePort` | `put`, `get`, `exists`, `delete` | `LocalFileStorage`, `S3ObjectStorage` |
| `MetricsPort` | `record_generation`, `record_export` | `PrometheusMetrics` |

---

## Plugin System

```mermaid
flowchart TD
    REG["PluginRegistry"]
    REG --> EPLUG["ExporterPlugins<br/><i>json, csv, parquet, avro</i>"]
    REG --> GPLUG["GeneratorPlugins<br/><i>default</i>"]
    REG --> SPLUG["SinkPlugins"]
    REG --> TPLUG["TransformPlugins<br/><i>mask, filter</i>"]

    INIT["register_builtin_plugins()"] --> REG

    SC3["ServiceContainer"] -->|"get_exporter(format)"| REG
    SC3 -->|"build transform pipeline"| TPLUG
```

Registration is explicit (no auto-discovery). All built-in plugins wired in `crates/syngen-infrastructure/src/plugins.rs`.

---

## Key Files

| File | Role |
|------|------|
| `crates/syngen-cli/src/main.rs` | CLI entry point, subcommand dispatch |
| `crates/syngen-application/src/service_container.rs` | Orchestration: config → generate → transform → export |
| `crates/syngen-core/src/ports.rs` | All port trait definitions |
| `crates/syngen-core/src/domain/schema_dag.rs` | Schema dependency ordering |
| `crates/syngen-core/src/plugins/registry.rs` | Plugin registry |
| `crates/syngen-infrastructure/src/config/yaml/` | Parser, validator, converter, env substitution |
| `crates/syngen-infrastructure/src/capabilities/generators/data_generator.rs` | Generation engine |
| `crates/syngen-infrastructure/src/capabilities/generators/correlation.rs` | Correlation engine |
| `crates/syngen-infrastructure/src/capabilities/exporters/` | JSON, CSV, Parquet, Avro |
| `crates/syngen-infrastructure/src/adapters/storage/router.rs` | Local vs S3 dispatch |
| `crates/syngen-kafka/src/producer.rs` | Kafka sink |
| `crates/syngen-streaming/src/server.rs` | WebSocket + REST server |
