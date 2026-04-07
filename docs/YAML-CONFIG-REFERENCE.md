# YAML Configuration Reference

Authoritative reference for `syngen` YAML configuration files.
Every field documented here is parsed and validated by the runtime.
Fields marked **[RESERVED]** are accepted for forward compatibility but have no effect on behavior.

---

## Top-Level Structure

```yaml
version: "1.0"              # Required. Configuration version.

metadata:                    # Optional. Informational only.
  name: "my-dataset"
  description: "..."
  author: "..."
  tags: ["tag1", "tag2"]

generation:                  # Required. Controls how data is generated.
  ...

schemas:                     # Required. At least one schema.
  - name: "users"
    fields: [...]

export:                      # Optional. Controls output format and destination.
  ...

plugins:                     # Optional. Transform pipeline configuration.
  ...

integration:                 # Optional. Kafka, S3, streaming, observability.
  ...

validation:                  # [RESERVED] Parsed but not enforced.
  ...
```

---

## `generation`

| Field | Type | Required | Default | Status |
|-------|------|----------|---------|--------|
| `row_count` | integer | **yes** | — | Active. Must be > 0. |
| `seed` | integer | no | random | Active. Enables deterministic generation. |
| `batch_size` | integer | no | 1000 | Active. Must be > 0 when set. |
| `parallelism` | object | no | parallel (global pool) | Active. See below. |
| `memory` | object | no | — | **[RESERVED]** |
| `streaming` | boolean | no | — | **[RESERVED]** Init templates only. |
| `rate` | integer | no | — | **[RESERVED]** Init templates only. |

### `generation.parallelism`

Controls row assembly parallelism in the generation pipeline.

| Field | Type | Required | Default | Notes |
|-------|------|----------|---------|-------|
| `enabled` | boolean | **yes** | — | `true` = parallel, `false` = sequential |
| `threads` | integer | no | num_cpus | Custom thread pool size. Must be > 0. |

When `parallelism` is absent, the runtime uses rayon's global pool (num_cpus threads).
When `enabled: false`, row assembly is single-threaded.

```yaml
generation:
  row_count: 10000
  seed: 42
  parallelism:
    enabled: true
    threads: 4
```

---

## `schemas`

Each schema defines a table/entity with typed fields.

| Field | Type | Required | Status |
|-------|------|----------|--------|
| `name` | string | **yes** | Active. Must be unique across schemas. |
| `version` | string | no | Active. Defaults to `"1.0"`. |
| `fields` | list | **yes** | Active. At least one field required. |
| `dependencies` | list | no | Active. Explicit schema ordering. |
| `correlations` | list | no | Active. See [Correlations](#correlations). |
| `constraints` | list | no | **[RESERVED]** Schema-level unique/FK parsed but not enforced. |
| `temporal` | object | no | **[RESERVED]** Parsed but not applied to generation. |
| `quality_profile` | string | no | **[RESERVED]** No effect. |

### Schema Dependencies

Declares explicit ordering. Schemas are generated in topological order (parents first).
Cross-schema `reference` fields also imply dependencies automatically.

```yaml
schemas:
  - name: "orders"
    dependencies:
      - schema: "users"
        relationship: "foreign_key"
        field: "user_id"
    fields: [...]
```

---

## Field Types

Every field requires `name` and `type`. Additional properties depend on the type.

Common optional properties for all fields:

| Property | Type | Default | Notes |
|----------|------|---------|-------|
| `required` | boolean | `false` | Adds `NotNull` constraint. |
| `constraints` | list | `[]` | See [Constraints](#field-constraints). |
| `description` | string | — | Informational only. |
| `default` | value/object | — | See [Default Strategies](#default-strategies). |

### `string`

```yaml
- name: "email"
  type: "string"
  min_length: 5        # Optional. Minimum character length.
  max_length: 100      # Optional. Maximum character length.
  pattern: "email"     # Optional. See String Patterns below.
  required: true
```

#### String Patterns

| Pattern | YAML Syntax | Status | Notes |
|---------|-------------|--------|-------|
| Email | `pattern: "email"` | Active | Generates realistic email addresses. |
| Username | `pattern: "username"` | Active | Generates usernames within length bounds. |
| Enum | `pattern: { values: ["a", "b", "c"] }` | Active | Random choice from list. |
| Regex | `pattern: { regex: "[A-Z]{3}" }` | **Fallback** | Parsed but falls back to charset generation. |
| Template | `pattern: { template: "{first}_{last}" }` | **Fallback** | Parsed but falls back to charset generation. |
| *(none)* | *(omit pattern)* | Active | Random alphanumeric charset. |

**Name detection**: Fields named `username`, `user_name`, or `login` (case-insensitive) automatically use username generation even without an explicit pattern.

The domain also supports `Name(First/Last/Full)`, `Address(Street/City/...)`, and `Phone(US/International/Custom)` patterns at the code level, but these are not yet exposed through the YAML `pattern: "simple_string"` converter. They can be used via the Rust API directly.

### `integer`

```yaml
- name: "age"
  type: "integer"
  min: 18              # Optional. Minimum value (i64).
  max: 80              # Optional. Maximum value (i64).
  distribution:        # Optional. See Distributions.
    type: "poisson"
    lambda: 5.0
```

### `float`

```yaml
- name: "price"
  type: "float"
  min: 0.01            # Optional. Minimum value (f64).
  max: 9999.99         # Optional. Maximum value (f64).
  precision: 2         # Optional. Decimal places.
  distribution:        # Optional. See Distributions.
    type: "lognormal"
    mean: 4.0
    std_dev: 1.5
```

### `boolean`

```yaml
- name: "active"
  type: "boolean"
  true_probability: 0.8   # Optional. 0.0–1.0. Default: 0.5.
```

### `date_time`

```yaml
- name: "created_at"
  type: "date_time"
  range:                      # Optional. RFC 3339 format.
    start: "2024-01-01T00:00:00Z"
    end: "2024-12-31T23:59:59Z"
  format: "%Y-%m-%d %H:%M:%S"  # Optional. Output format string.
```

Default range: `1970-01-01` to `2030-01-01` (when `range` is omitted).

### `uuid`

```yaml
- name: "id"
  type: "uuid"
  version: "random"      # Optional. "random" (default) or "time_based".
```

### `reference`

Cross-schema foreign key. The referenced schema must be declared (or implied) as a dependency.
Parent schemas are generated first; their values are cached for child resolution.

```yaml
- name: "user_id"
  type: "reference"
  reference:
    schema: "users"      # Required. Parent schema name.
    field: "user_id"     # Required. Field to reference.
```

**Limitation**: Cross-schema references work in `syngen generate` but **not** in `syngen stream` (the streaming pipeline does not cache parent rows).

### `array`

```yaml
- name: "tags"
  type: "array"
  element_type:          # Required. Any field type (recursive).
    type: "string"
    min_length: 3
    max_length: 10
  min_length: 1          # Optional. Minimum array length. Default: 1.
  max_length: 5          # Optional. Maximum array length. Default: 5.
```

### `object`

```yaml
- name: "address"
  type: "object"
  fields:                # Required. Nested field definitions.
    - name: "street"
      type: "string"
    - name: "city"
      type: "string"
    - name: "zip"
      type: "string"
      required: true
```

### `json`

Generates a JSON value. Optionally constrained by a JSON Schema.

```yaml
- name: "metadata"
  type: "json"
  schema:                # Optional. JSON Schema object.
    type: "object"
    properties:
      key: { type: "string" }
      count: { type: "integer" }
```

---

## Field Constraints

Constraints are specified per-field in the `constraints` list.

### Simple constraints (string shorthand)

```yaml
constraints:
  - "unique"       # Value must be unique within the dataset (validated post-generation).
  - "not_null"     # Value must not be null. Equivalent to required: true. Also accepts "not-null".
```

**Note**: `unique` is validated when rows are added to the dataset, not enforced during generation. High-cardinality fields (e.g., UUID) are naturally unique. Low-cardinality patterns (e.g., email with small row counts) may experience O(n) collision cost at >1500 rows.

### Structured constraints

```yaml
constraints:
  # Range constraint (numeric fields)
  - range:
      min: 0.0
      max: 100.0

  # Length constraint (string fields)
  - length:
      min: 5
      max: 50

  # Pattern constraint (string fields, regex)
  - pattern: "^[A-Z]{2}\\d{4}$"

  # Enum constraint (any field type)
  - enum:
      values: ["active", "inactive", "pending"]
```

---

## Distributions

Available for `integer` and `float` fields. Specified inline on the field type.

| Type | Required Parameters | Optional |
|------|-------------------|----------|
| `uniform` | *(none)* | — |
| `normal` / `gaussian` | `mean`, `std_dev` | — |
| `lognormal` / `log_normal` | `mean`, `std_dev` | — |
| `exponential` | `lambda` | — |
| `poisson` | `lambda` | — |
| `binomial` | `n`, `p` | — |
| `zipf` | `n` | `p` (exponent, default: 1.0) |

Values are clamped to the field's `min`/`max` bounds.

```yaml
- name: "amount"
  type: "float"
  min: 0.01
  max: 10000.0
  precision: 2
  distribution:
    type: "lognormal"
    mean: 4.0
    std_dev: 1.5
```

---

## Correlations

Declared per-schema. Define statistical relationships between fields.
When correlations are active, row generation uses a two-pass approach: independent fields first, then correlated targets. The engine resolves generation order via topological sort (Kahn's algorithm) and rejects circular dependencies at startup.

| Type | Description | Params |
|------|-------------|--------|
| `linear` | `target = coefficient * source + noise` | `coefficient` (default: 1.0), `noise` (default: 0.0) |
| `categorical` | Maps source values to target distributions or discrete choices | `mapping` (required) — see formats below |
| `derived` | Expression-based derivation | `expression` (default: `"source"`) — see syntax below |

**Behavior notes:**
- **Fallback**: If a correlation cannot be applied (e.g., unmapped source value in categorical), the target field is generated independently using its normal field definition.
- **Chaining**: Multi-hop chains (A→B→C) are supported via topological ordering.
- **Performance**: When correlations are active, columnar batch generation is disabled. Rows are generated one at a time to ensure source values are available for dependent fields.

### Linear correlation

Source must be numeric (`integer` or `float`). Target is always `float`.

```yaml
correlations:
  - source: "temperature"
    target: "voltage"
    correlation_type: "linear"
    params:
      coefficient: 0.02    # Default: 1.0
      noise: 0.005         # Default: 0.0 (std_dev of N(0, noise) added)
```

### Categorical correlation

Two mapping formats are supported. The format is detected automatically from the first entry.

**Distribution-based** — samples from `N(mean, std_dev)` for each source value:

```yaml
correlations:
  - source: "category"
    target: "amount"
    correlation_type: "categorical"
    params:
      mapping:
        food:      { mean: 45.0, std_dev: 20.0 }
        transport: { mean: 25.0, std_dev: 15.0 }
```

**Discrete weighted** — picks from explicit value/weight pairs:

```yaml
correlations:
  - source: "tier"
    target: "label"
    correlation_type: "categorical"
    params:
      mapping:
        gold:
          - { value: "premium", weight: 0.8 }
          - { value: "standard", weight: 0.2 }
        silver:
          - { value: "premium", weight: 0.2 }
          - { value: "standard", weight: 0.8 }
```

### Derived correlation

Source must be numeric. Target is always `float`. Supports simple arithmetic only:

| Expression Format | Example | Result |
|-------------------|---------|--------|
| `"source"` | identity | source value |
| `"source * N"` | `"source * 1000"` | multiply |
| `"source + N"` | `"source + 100"` | add |
| `"source - N"` | `"source - 32"` | subtract |
| `"source / N"` | `"source / 2"` | divide (N≠0) |

Complex expressions (e.g., `"source * 2 + 3"`) are **not supported** — use chained correlations instead.

```yaml
correlations:
  - source: "price"
    target: "price_with_tax"
    correlation_type: "derived"
    params:
      expression: "source * 1.1"
```

---

## Default Strategies

Specify how a field gets its value when not generated normally.

```yaml
# Static value
default: "unknown"

# Named strategy
default: "generate"            # Normal generation (default behavior)
default: "current_timestamp"   # Current UTC timestamp (alias: "now")

# Counter
default:
  start: 1000
  step: 1

# Field reference
default:
  field: "other_field_name"
```

---

## `export`

| Field | Type | Required | Status |
|-------|------|----------|--------|
| `format` | string | **yes** | Active. `"json"`, `"csv"`, `"parquet"`, `"avro"`. |
| `output.path` | string | **yes** | Active. Supports `{schema_name}` template. |
| `output.compression` | string | no | Active. `"gzip"`, `"snappy"`, `"zstd"`, `"none"`. |
| `output.partition_by` | list | no | **[RESERVED]** No exporter supports partitioning. |
| `json_schema.enabled` | boolean | no | Active. Generate `.schema.json` alongside data. |
| `json_schema.output_path` | string | no | Active. Custom schema output path. |
| `json_schema.version` | string | no | Active. JSON Schema draft version. |

```yaml
export:
  format: "json"
  output:
    path: "output/{schema_name}.json"
    compression: "none"
  json_schema:
    enabled: true
    output_path: "output/{schema_name}.schema.json"
    version: "draft-07"
```

Output paths support `s3://bucket/key` URIs when S3 integration is configured.

---

## `plugins`

Transform plugins run between generation and export.

| Built-in Transform | Description |
|-------------------|-------------|
| `mask` | Replaces field values with deterministic hashed versions. |
| `filter` | Filters rows by condition (e.g., `"status='active'"`, `"age>=18"`). |

```yaml
plugins:
  transforms:
    - name: "filter"
      options:
        condition: "age>=18"
    - name: "mask"
      options:
        fields: ["email", "name"]
```

---

## `integration`

### `integration.kafka`

| Field | Type | Required | Status |
|-------|------|----------|--------|
| `enabled` | boolean | no | Active |
| `bootstrap_servers` | string | no | Active. Overridable via CLI `--bootstrap-servers`. |
| `topic` | string | no | Active. Overridable via CLI `--topic`. |
| `partition_strategy` | string | no | Active. `"round_robin"`, `"key_based"`, `"hash"`, `"random"`. |
| `partition_key_field` | string | no | Active. Field name for key-based partitioning. |
| `acks` | string | no | Active. `"all"`, `"1"`, `"0"`. |
| `batch_size` | integer | no | Active. Producer batch size. |
| `linger_ms` | integer | no | Active. Producer linger time (ms). |
| `compression` | string | no | Active. `"gzip"`, `"snappy"`, `"lz4"`, `"zstd"`. |
| `security` | object | no | Active. See below. |
| `schema_registry` | string | no | **[RESERVED]** |
| `format` | string | no | **[RESERVED]** Always uses canonical envelope. |
| `transactional_id` | string | no | **[RESERVED]** |
| `dead_letter_topic` | string | no | **[RESERVED]** |

```yaml
integration:
  kafka:
    enabled: true
    bootstrap_servers: "localhost:9092"
    topic: "syngen-data"
    batch_size: 100
    acks: "all"
    partition_strategy: "round_robin"
    compression: "snappy"
    security:
      protocol: "SASL_SSL"
      sasl_mechanism: "PLAIN"
      sasl_username: "user"
      sasl_password: "pass"
```

### `integration.s3`

Compatible with AWS S3 and MinIO.

| Field | Type | Required | Status |
|-------|------|----------|--------|
| `enabled` | boolean | no | Active |
| `bucket` | string | no | Active |
| `region` | string | no | Active. Default: `"us-east-1"`. |
| `endpoint` | string | no | Active. Required for MinIO. |
| `access_key_id` | string | no | Active. Also via `AWS_ACCESS_KEY_ID` env var. |
| `secret_access_key` | string | no | Active. Also via `AWS_SECRET_ACCESS_KEY` env var. |
| `force_path_style` | boolean | no | Active. Required for MinIO. Default: `false`. |
| `allow_http` | boolean | no | Active. For local MinIO over HTTP. Default: `false`. |

```yaml
integration:
  s3:
    enabled: true
    bucket: "syngen-output"
    endpoint: "http://localhost:9000"
    region: "us-east-1"
    access_key_id: "minioadmin"
    secret_access_key: "minioadmin"
    force_path_style: true
    allow_http: true
```

### `integration.streaming`

WebSocket + REST server configuration for `syngen serve`.

| Field | Type | Required | Status |
|-------|------|----------|--------|
| `enabled` | boolean | **yes** | Active |
| `server.host` | string | no | Active. Default: `"0.0.0.0"`. |
| `server.port` | integer | no | Active. Default: `8080`. |
| `max_sessions` | integer | no | Active. Maximum concurrent WebSocket sessions. |
| `rate_limit.rows_per_second` | integer | no | Active. Token bucket rate limiter. |
| `server.cors_origins` | list | no | **[RESERVED]** CORS is hardcoded permissive. |
| `rate_limit.burst_size` | integer | no | **[RESERVED]** |
| `backpressure` | string | no | **[RESERVED]** Always uses block strategy. |
| `format` | string | no | **[RESERVED]** Always JSON. |
| `batch_size` | integer | no | **[RESERVED]** |

### `integration.observability`

| Field | Type | Required | Status |
|-------|------|----------|--------|
| `metrics.enabled` | boolean | no | Active. Collects generation/export stats (printed to stdout). |
| `metrics.endpoint` | string | no | **[RESERVED]** No HTTP metrics endpoint. |
| `tracing` | object | no | **[RESERVED]** No OpenTelemetry integration. |

---

## `validation`

**[RESERVED]** — The entire `validation` section is parsed for forward compatibility but has no effect. No `DataValidatorPort` implementation exists.

```yaml
# Accepted but produces no runtime behavior:
validation:
  enabled: true
  quality_thresholds:
    min_score: 0.95
    max_null_percentage: 0.05
    min_type_consistency: 0.98
  checks:
    - "uniqueness"
    - type: "distribution"
      options: {}
```

---

## Complete Example

This example exercises multi-schema FK references, distributions, and categorical correlations.
See `examples/configs/` for the full official catalog of runnable configs.

```yaml
version: "1.0"
metadata:
  name: "e-commerce"
  description: "Users and orders with FK references and correlations"
  tags: ["e-commerce", "correlations"]

generation:
  seed: 42
  row_count: 1000
  batch_size: 1000
  parallelism:
    enabled: true

schemas:
  - name: "users"
    fields:
      - name: "user_id"
        type: "uuid"
        required: true
        constraints: ["unique"]

      - name: "email"
        type: "string"
        pattern: "email"
        required: true
        constraints: ["unique"]

      - name: "created_at"
        type: "date_time"
        range:
          start: "2024-01-01T00:00:00Z"
          end: "2024-12-31T23:59:59Z"

  - name: "orders"
    dependencies:
      - schema: "users"
        relationship: "foreign_key"
        field: "user_id"
    fields:
      - name: "order_id"
        type: "uuid"
        required: true

      - name: "user_id"
        type: "reference"
        reference:
          schema: "users"
          field: "user_id"

      - name: "status"
        type: "string"
        pattern:
          values: ["pending", "shipped", "delivered", "cancelled"]

      - name: "amount"
        type: "float"
        min: 1.0
        max: 5000.0
        precision: 2

    correlations:
      - source: "status"
        target: "amount"
        correlation_type: "categorical"
        params:
          mapping:
            pending:   { mean: 50.0,  std_dev: 20.0 }
            shipped:   { mean: 120.0, std_dev: 40.0 }
            delivered: { mean: 200.0, std_dev: 80.0 }
            cancelled: { mean: 30.0,  std_dev: 10.0 }

export:
  format: "json"
  output:
    path: "output/{schema_name}.json"
  json_schema:
    enabled: true
    output_path: "output/{schema_name}.schema.json"
```

Run: `syngen generate -c examples/configs/getting-started/e-commerce.yaml`

---

## Reserved Fields Summary

These fields are accepted by the parser but produce **no runtime behavior**. They exist for forward compatibility and emit `tracing::warn!` at startup.

| Section | Field | Reason |
|---------|-------|--------|
| `generation` | `memory`, `streaming`, `rate` | Not enforced |
| `schemas[]` | `constraints` (schema-level) | Unique/FK parsed, not enforced during generation |
| `schemas[]` | `temporal` | Converter exists but not wired into pipeline |
| `schemas[]` | `quality_profile` | No implementation |
| `export.output` | `partition_by` | No exporter supports partitioning |
| `validation` | *(entire section)* | No DataValidatorPort implementation |
| `integration.kafka` | `schema_registry`, `format`, `transactional_id`, `dead_letter_topic` | Not implemented |
| `integration.streaming` | `backpressure`, `format`, `batch_size`, `server.cors_origins`, `rate_limit.burst_size` | Hardcoded defaults |
| `integration.observability` | `metrics.endpoint`, `tracing.*` | No HTTP endpoint, no OpenTelemetry |
