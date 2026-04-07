# synthetic_data_kafka

Kafka integration for the syngen synthetic data generator.

## Overview

This crate provides `KafkaSink`, which implements the `StreamingSinkPort` trait from core. It publishes generated data rows to Kafka topics using rdkafka's `FutureProducer`. Each message is wrapped in a canonical `MessageEnvelope` so consumers get full run context (run ID, schema name, batch/row sequence numbers) without out-of-band knowledge.

## Key Types

| Type | Description |
|------|-------------|
| `KafkaSink` | Main Kafka producer implementing `StreamingSinkPort`; manages sessions, partitioning, and delivery |
| `MessageEnvelope` | Canonical wrapper around each row: includes run metadata, schema name, timestamps, and sequence numbers |
| `RunMetadata` | Metadata identifying a generation run (run ID, config hash, started-at timestamp) |
| `PartitionStrategy` | Partitioning strategy for topic writes: `RoundRobin`, `KeyBased(field)`, or `Random` |
| `KafkaDeliveryConfig` | Configuration for bootstrap servers, topic, batch size, timeouts, and partitioning |

## Architecture

`kafka` depends only on `core`. It implements `StreamingSinkPort` and is wired into the application layer via `ServiceContainer`. The CLI's `stream` subcommand constructs a `KafkaDeliveryConfig` and passes it to the service container for streaming generation.

## Build Requirements

This crate links against `librdkafka` via the `rdkafka` crate. On Linux, you may need `cmake` and `libssl-dev` installed for the build to succeed. On macOS, `brew install cmake openssl` is typically sufficient.

## Usage

```bash
syngen stream \
  --config examples/configs/advanced/kafka-stream.yaml \
  --bootstrap-servers localhost:9092 \
  --topic my-topic \
  --batch-size 100
```
