# Example Configurations

Catalog of example configurations for syngen, organized by complexity.

## Getting Started

| Config | Description | Command |
|--------|-------------|---------|
| [basic-users.yaml](getting-started/basic-users.yaml) | Simplest config -- single schema with common field types | `syngen generate -c examples/configs/getting-started/basic-users.yaml -o output/` |
| [e-commerce.yaml](getting-started/e-commerce.yaml) | Multi-schema with foreign key references | `syngen generate -c examples/configs/getting-started/e-commerce.yaml -o output/` |

## Use Cases

| Config | Description | Features | Command |
|--------|-------------|----------|---------|
| [iot-sensor-data.yaml](use-cases/iot-sensor-data.yaml) | IoT telemetry with correlated sensor readings | Normal dist, linear correlation, FK refs, temporal | `syngen generate -c examples/configs/use-cases/iot-sensor-data.yaml -o output/` |
| [financial-transactions.yaml](use-cases/financial-transactions.yaml) | Financial data with realistic amount distributions | Lognormal dist, FK refs, temporal | `syngen generate -c examples/configs/use-cases/financial-transactions.yaml -o output/` |
| [user-activity-logs.yaml](use-cases/user-activity-logs.yaml) | Web analytics event stream | Categorical options, exponential dist, temporal | `syngen generate -c examples/configs/use-cases/user-activity-logs.yaml -o output/` |
| [api-load-testing.yaml](use-cases/api-load-testing.yaml) | HTTP traffic simulation | Weighted categoricals, lognormal latency, correlation | `syngen generate -c examples/configs/use-cases/api-load-testing.yaml -o output/` |

## Advanced

| Config | Description | Features | Command |
|--------|-------------|----------|---------|
| [correlations-showcase.yaml](advanced/correlations-showcase.yaml) | All correlation types demonstrated | Linear, categorical, derived correlations | `syngen generate -c examples/configs/advanced/correlations-showcase.yaml -o output/` |
| [distributions-correlations.yaml](advanced/distributions-correlations.yaml) | Statistical distributions with correlations | 8 distribution types + correlations | `syngen generate -c examples/configs/advanced/distributions-correlations.yaml -o output/` |
| [high-volume-benchmark.yaml](advanced/high-volume-benchmark.yaml) | Performance benchmark config | 1M rows, multiple schemas | `syngen generate -c examples/configs/advanced/high-volume-benchmark.yaml -o output/` |
| [kafka-stream.yaml](advanced/kafka-stream.yaml) | Kafka streaming configuration | Kafka sink, partitioning strategies | Requires Kafka: see Docker setup |

## Performance

See the [performance/](performance/) directory for 1M-row benchmark configs across all export formats and delivery targets.
