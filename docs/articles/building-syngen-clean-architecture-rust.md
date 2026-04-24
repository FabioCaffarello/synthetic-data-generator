# I got tired of waiting for Python to generate test data. So I built a Rust tool that does 1.47 million rows per second.

*From a 4-minute Faker script to a single binary that streams to Kafka, exports to Parquet/S3, and generates over a million rows per second.*

---

## The Tuesday I stopped trusting Python

It was a Tuesday.

I was loading a Kafka pipeline with synthetic data to validate a new consumer. One million rows, seven fields — nothing unusual. A simple Python script using Faker.

I went to grab coffee. Came back. Still running.

Answered a few emails. Still running.

Almost four minutes later, it finished.

And that's when it hit me: **synthetic data in Python isn't slow by accident — it's a bottleneck we've learned to ignore.**

It's fine until your feedback loop depends on it. Then it becomes the slowest part of your system.

I looked at the alternatives. All of them failed in a different way:

- **Production snapshots?** Compliance nightmare.
- **Hardcoded fixtures?** Useless at scale.
- **SaaS test-data tools?** Expensive, opaque, no Kafka or Parquet.
- **Other Python libraries?** Same ceiling as Faker.

So I did what engineers do when the right tool doesn't exist. I built it.

---

## Meet syngen

`syngen` is a synthetic data generator written in Rust, configured in YAML, shipped as a single binary.

It generates **1.47 million rows per second** and performs **~3.5 billion field accesses per second** on the hot path.

And it doesn't just generate data — it *delivers* it. Kafka, Parquet, S3, WebSocket, JSON, Avro. Same config, same engine.

Here's what that looks like:

```yaml
version: "1.0"
generation:
  row_count: 1000000
  seed: 42

schemas:
  - name: sensors
    fields:
      - name: sensor_id
        type: uuid
      - name: temperature
        type: float
        min: -10.0
        max: 45.0
        distribution:
          type: normal
          mean: 22.0
          std_dev: 8.0
      - name: voltage
        type: float
    correlations:
      - source: temperature
        target: voltage
        correlation_type: linear
        params:
          coefficient: 0.02
          noise: 0.005

export:
  format: parquet
  output:
    path: output/{schema_name}.parquet
```

One command:

```bash
syngen generate -c sensors.yaml -o ./data
```

One million rows of sensor telemetry — temperature following a normal distribution, voltage linearly correlated with temperature — exported as Snappy-compressed Parquet. Under a second for generation. The rest is I/O.

Want Kafka instead?

```bash
syngen stream \
  -c sensors.yaml \
  --bootstrap-servers localhost:9092 \
  --topic sensor-events \
  --batch-size 100000
```

**327k rows per second** delivered to Kafka (measured in Docker Compose, 1M rows, single-partition topic, `acks=0`). Each message wrapped with `run_id`, `schema_name`, `timestamp`, and `sequence_number` for downstream correlation.

Need to serve a WebSocket client in real time?

```bash
syngen serve -c sensors.yaml --port 8080 --rate-limit 1000
```

Axum server, WebSocket streaming, REST endpoints, token-bucket rate limiting. Isolated sessions.

Same binary. No JVM. No Python runtime. No mandatory container.

---

## Why Rust?

"Because it's fast" is the obvious answer. It's also incomplete.

Rust forces you to confront architecture early. You don't get to defer decisions and clean up later — the compiler won't let you. That sounds painful. It's actually a feature.

Because most systems don't collapse due to performance. They collapse because they become unmaintainable.

**Rust doesn't let you get away with bad architecture.**

Three concrete reasons it was the right call for `syngen`:

1. **Zero-cost abstractions.** High-level code (traits, generics, async) compiles down to what equivalent C would look like. No VM, no GC pausing at the wrong moment.
2. **Cargo workspaces = architectural boundaries the compiler enforces.** More on this next.
3. **`Send + Sync` = thread safety verified at compile time.** When I parallelize with `rayon`, I don't pray for no data races. If it compiles, it's safe.

---

## Clean Architecture in Rust (and why it actually works)

Most people associate Clean Architecture with Java or C#. In Rust, it's even stronger — because the compiler enforces it.

If your core crate doesn't depend on Kafka, it *cannot* use Kafka.

Not "should not." **Cannot.**

`syngen` is structured as 6 Cargo crates in a workspace:

```
crates/
├── syngen-core/            Pure domain, zero infrastructure deps
├── syngen-infrastructure/  Adapters: generators, exporters, storage, config
├── syngen-application/     Use-case orchestration
├── syngen-cli/             Binary entry point
├── syngen-streaming/       WebSocket + REST server
└── syngen-kafka/           Kafka sink producer
```

The dependency rule:

```
cli ──▶ application ──▶ core ◀── infrastructure
                    └─▶ kafka ──▶ core
        streaming ──────────────▶ core
```

`syngen-core` depends on nothing beyond its own domain. No `tokio`, no `rdkafka`, no `serde_yaml`. It defines entities (`DataSchema`, `DataRow`, `DataValue`), value objects, and **port traits** — interfaces that infrastructure implements.

I hate architecture that exists to impress the architect. But this model has three consequences that save me time every single day.

**The compiler becomes the architecture guard.** In Java, preventing the domain from importing Kafka means ArchUnit, PR reviews, team discipline, or — more commonly — hope. In Rust, if `syngen-core` doesn't have `rdkafka` in its `Cargo.toml`, the import is physically impossible. End of discussion.

**Traits replace DI frameworks.** Instead of Spring or Guice, I define contracts in `ports.rs`:

```rust
#[async_trait]
pub trait DataGeneratorPort: Send + Sync {
    async fn generate_rows(
        &self,
        schema: &DataSchema,
        count: usize,
    ) -> Result<Vec<DataRow>>;
}

#[async_trait]
pub trait StreamingSinkPort: Send + Sync {
    async fn send_batch(
        &self,
        session_id: &str,
        rows: &[DataRow],
        schema_name: &str,
    ) -> Result<u64>;
}

#[async_trait]
pub trait ObjectStoragePort: Send + Sync {
    async fn put(&self, path: &str, bytes: Vec<u8>) -> Result<()>;
    async fn get(&self, path: &str) -> Result<Vec<u8>>;
}
```

The application layer only knows these traits. In tests, I pass an in-memory implementation. In production, the real one. No reflection, no XML, no runtime surprises.

**Testing becomes trivial.** Want to test generation orchestration without a running Kafka? You don't even need a mock:

```rust
let sink = InMemoryStreamingSink::new();
let service = ServiceContainer::builder()
    .with_streaming_sink(Box::new(sink))
    .build()?;
service.stream(config).await?;
```

No Testcontainers. No Docker spinning up for unit tests. Infrastructure only exists in `main.rs`.

---

## Where the performance actually comes from

Performance didn't come from micro-optimizations. It came from one decision: **choosing the right data structure for the hot path.**

The naive approach:

```rust
HashMap<String, Value>
```

For 1M rows with 10 fields: 10M hash lookups, 10M string comparisons, 10M dynamic allocations for field names alone.

The actual approach:

```rust
pub enum Fields {
    Small(Vec<Option<DataValue>>),          // < 10 fields: direct index access
    Large(HashMap<String, Arc<DataValue>>), // >= 10 fields: hash lookup
}
```

For schemas with fewer than 10 fields — which is most of them — values live in a pre-allocated `Vec`, accessed by index. A shared `GenerationContext` resolves name-to-index once. Rows never clone field name strings.

Measured with Criterion on Apple Silicon:

- `set_field` (5 fields): **954 ns**
- `get_field` (5 lookups): **140 ns**
- Row generation (batch=10k, 5 fields): **1.47M rows/s**

That's ~3.5 billion field accesses per second. Not magic. Just the right trade-off, made before profiling — because I knew the hot path in advance and designed the data structure *for* it.

### Two generation modes

`syngen` picks between them automatically:

- **Columnar batch** (no correlations): generates all values for a field at once, then assembles rows with `rayon` parallelism. Throughput scales linearly from 600k rows/s at `batch_size=100` to 1.47M rows/s at `batch_size=10000`.
- **Row-by-row** (with correlations): generates fields in topological order within each row, so source values are available when dependent fields need them. Cost: ~0.004 ms extra per row. Essentially free.

### Correlations: more than "random value"

Correlations come in three flavors, and they chain.

**Linear:**
```yaml
- source: temperature
  target: voltage
  correlation_type: linear
  params: { coefficient: 0.02, noise: 0.005 }
```
Produces `voltage = 0.02 * temperature + N(0, 0.005)`. Tested with 5000 rows: mean absolute error of 0.0040, right at the expected noise floor.

**Categorical:**
```yaml
- source: category
  target: amount
  correlation_type: categorical
  params:
    mapping:
      deposit:    { mean: 2500.0, std_dev: 1500.0 }
      withdrawal: { mean: 200.0,  std_dev: 150.0  }
      payment:    { mean: 75.0,   std_dev: 50.0   }
```
Samples from different distributions per category. Perfect for financial transactions where deposits and payments have fundamentally different shapes.

**Derived:**
```yaml
- source: voltage
  target: voltage_mv
  correlation_type: derived
  params: { expression: "voltage * 1000" }
```
Exact arithmetic. Zero error.

You can chain them: `temperature → voltage → voltage_mv`. The engine uses Kahn's algorithm for topological sorting and rejects circular dependencies **at config validation time**, not at runtime. I want to know I have a cycle before the first row is generated — not 30k rows in.

---

## syngen is a data delivery platform, not just a generator

Fast generation is half the problem. The other half is delivering the data where it needs to go.

### Kafka, with envelopes and pluggable partitioning

Each message wraps the payload in a `MessageEnvelope`:

```json
{
  "run_id": "01JBQZY...",
  "schema_name": "sensors",
  "timestamp": "2026-04-24T12:34:56.789Z",
  "sequence_number": 142857,
  "payload": { ... }
}
```

Envelopes make downstream work easier — deduplication, lag debugging, event reordering. `run_id` is a ULID (sortable). `sequence_number` is monotonic per schema.

Partitioning is pluggable:
- **RoundRobin** (default)
- **KeyBased(field)** — hash of a specific field like `device_id` to preserve ordering per entity
- **HashBased** — hash of the full payload

`KafkaSink` implements `StreamingSinkPort`. The rest of the system doesn't know Kafka exists.

### WebSocket server

For testing real-time consumers:

```bash
syngen serve -c sensors.yaml --port 8080 --max-sessions 10 --rate-limit 1000
```

Axum, WebSocket at `/ws`, REST at `/health` and `/metrics`, isolated sessions, token-bucket rate limiting. I needed this to validate a dashboard consuming events over WS — easier to spin up `syngen serve` than mock the production server.

### Storage: local or S3, transparently

```yaml
export:
  format: parquet
  storage:
    type: s3
    bucket: my-data-lake
    region: us-east-1
    endpoint: "http://minio:9000"  # optional, for MinIO
```

`StorageRouter` dispatches to `LocalFileStorage` or `S3ObjectStorage` based on config. Both implement `ObjectStoragePort`. Works with real S3, MinIO, R2, Backblaze — anything S3-compatible.

---

## Engineering quality as a feature

Open source projects die for two reasons: the code doesn't solve a real problem, or the engineering discipline is weak enough that nobody trusts it.

`syngen` is opinionated about the second one.

**Zero-warning policy.** `cargo clippy --workspace --all-targets -- -D warnings` enforced in CI and pre-commit. Absurdly strict. Keeps tech debt from piling up.

**Testing pyramid:**

| Layer | Count | What it covers |
|-------|-------|----------------|
| Unit + integration | 274 | Domain, generators, exporters, config |
| Binary smoke tests | 7 | CLI subcommands end-to-end |
| Doc tests | 9 | Examples in docstrings (compiled!) |
| Property-based (proptest) | ~50 | Arbitrary schemas, round-trip serialization |
| Infrastructure | 32 | Kafka and S3 with real services (Docker) |
| Benchmarks (Criterion) | 12 | Generation and export hot paths |

Property-based tests catch what humans don't think to test. `proptest` generates random schemas and verifies invariants — any schema that passes validation must generate rows without panicking, serialization must be lossless round-trip, constraints must always hold.

**Automated performance regression detection.** Every PR gets a Criterion comparison comment:

- **>10%** regression — red, blocks merge
- **5–10%** — yellow, needs justification
- **<5%** — green, within noise

No manual benchmarking. Catches the harmless-looking feature that cuts throughput by 40%.

**Supply chain security.** `cargo-audit` on every PR, `cargo-deny` with explicit license allow-list, Dependabot weekly, MSRV pinned at Rust 1.75. None of it is glamorous. All of it matters.

---

## The future: why the port trait is a promise

Today, `syngen` supports JSON, CSV, Parquet, Avro, Kafka, WebSocket, local FS, and S3. That's already a lot. But the architecture makes one thing clear: **this is just the beginning.**

Every data destination is an implementation of a port trait. Want to add PostgreSQL? Implement `DataExporterPort` (or a new `DatabaseSinkPort`). The rest of the system — config parser, validator, generation engine, CLI — doesn't change a single line.

RabbitMQ? NATS? Same pattern. BigQuery? Snowflake? ClickHouse? MongoDB? Redis Streams? Pulsar? Same pattern. The engine doesn't know, doesn't need to know, shouldn't know.

The roadmap reflects this:

- **Relational sinks** (Postgres, MySQL, SQL Server) via `DatabaseSinkPort`
- **Additional brokers** (RabbitMQ, NATS, Pulsar, Redis Streams)
- **Data warehouses** (BigQuery, Snowflake, Redshift) via bulk load adapters
- **Alternative object stores** (GCS, Azure Blob) via `ObjectStoragePort`
- **NUMA-aware allocation** and SIMD specialization for larger-scale generation
- **P99 latency tracking** for WebSocket streaming
- **Cross-schema references in streaming mode** (parent row cache)

`syngen` is a synthetic data generator today. Architecturally, it's a **declarative platform for data production and delivery**. Format is implementation detail. What matters is the separation between describing data and producing data.

---

## When to use it

Good fit if you:

- Need large volumes of synthetic data (>100k rows) fast
- Want declarative, Git-versionable schema definitions
- Work with multi-format pipelines (Parquet for analytics, Kafka for events, S3 for lakes)
- Need real statistical distributions, not just `random(0, 100)`
- Require determinism for CI (same seed, same output, always)
- Load-test data infrastructure at scale
- Can't use production snapshots due to compliance

Not a good fit if you:

- Need 10 rows of fixture for a unit test (just write it inline)
- Need ultra-realistic textual data with names/addresses/demographics (Faker still wins there)

---

## Getting started

```bash
git clone https://github.com/fabio-caffarello/syngen
cd syngen
make bootstrap   # creates .env, validates prerequisites
make build       # compiles all crates
make test        # runs the full suite (no infra required)
```

Generate your first dataset:

```bash
syngen init --template e-commerce    # scaffolds a YAML
syngen generate -c e-commerce.yaml   # generates data
```

Validate a config before generating:

```bash
syngen validate -c my-config.yaml --verbose
```

Full local stack with Kafka and MinIO:

```bash
make docker-dev         # spins up MinIO + Kafka + dev container
make docker-stream      # runs the Kafka pipeline inside compose
```

Source code: [**github.com/fabio-caffarello/syngen**](https://github.com/fabio-caffarello/syngen). MIT license. PRs and issues welcome.

---

## What this is really about

It's not really about Rust. Or Kafka. Or synthetic data.

It's about three things worth taking home:

**Discipline compounds.** Zero-warning policy, automated benchmarks, property testing — none of it is exciting, all of it is why a project lasts six years instead of six months.

**Declarative configuration is a superpower.** Separating *what* (schema, distribution, correlation) from *how* (generator, exporter, sink) means the tool can evolve without breaking existing configs — and engineers who don't write Rust can still use it.

**Performance is a design decision, not a late optimization.** The `Vec<Option<DataValue>>` choice wasn't made after profiling. It was made because I knew the hot path in advance. Starting with `HashMap` and optimizing later would have cost ten times more.

The question worth asking when you design any system is simple:

**When requirements change tomorrow — how much of my code has to change with them?**

If the answer is "not much," you designed it well. If the answer is "a lot," you still have time to fix that — before tomorrow arrives.

---

*Fabio Caffarello — Software Engineer. Building tools for data-intensive systems.*

*Connect on [LinkedIn](https://www.linkedin.com/in/fabio-caffarello/) · Follow on [GitHub](https://github.com/fabio-caffarello).*

*If this helped you, clap, share it with someone building data pipelines. And tell me in the comments: what's your current bottleneck with test data?*
