//! Kafka integration tests — requires a running Kafka broker on localhost:9092.
//!
//! Run with: cargo test -p synthetic_data_kafka --test integration_kafka
//!
//! All tests are `#[ignore]`-gated so `cargo test --workspace` passes cleanly
//! without a broker.  To run:
//!
//! ```sh
//! KAFKA_TEST_BROKER=localhost:9092 cargo test -p synthetic_data_kafka --test integration_kafka -- --ignored
//! ```

use rdkafka::consumer::{BaseConsumer, Consumer};
use rdkafka::message::Message;
use rdkafka::ClientConfig;
use std::time::Duration;
use synthetic_data_core::domain::*;
use synthetic_data_core::ports::*;
use synthetic_data_kafka::{KafkaDeliveryConfig, KafkaSink, MessageEnvelope, PartitionStrategy};

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn broker() -> String {
    std::env::var("KAFKA_TEST_BROKER").unwrap_or_else(|_| "localhost:9092".to_string())
}

/// Create a unique topic name per test run to avoid cross-contamination.
fn unique_topic(prefix: &str) -> String {
    format!("{}_{}", prefix, uuid::Uuid::new_v4().as_simple())
}

/// Build a minimal DataSchema + rows for testing.
fn make_test_schema() -> DataSchema {
    let mut schema = DataSchema::new("test_users".to_string(), "1.0".to_string());
    schema.fields.push(FieldDefinition {
        name: "id".to_string(),
        field_type: FieldType::Integer {
            min: None,
            max: None,
        },
        constraints: vec![],
        required: true,
        default: None,
        description: None,
    });
    schema.fields.push(FieldDefinition {
        name: "name".to_string(),
        field_type: FieldType::String {
            min_length: None,
            max_length: None,
            pattern: None,
        },
        constraints: vec![],
        required: true,
        default: None,
        description: None,
    });
    schema
}

fn make_rows(schema: &DataSchema, count: usize) -> Vec<DataRow> {
    let ctx = GenerationContext::from_schema(schema);
    (0..count)
        .map(|i| {
            let mut row = DataRow::with_capacity(2);
            row.set_field("id".to_string(), DataValue::Integer(i as i64), Some(&ctx));
            row.set_field(
                "name".to_string(),
                DataValue::String(format!("user_{}", i)),
                Some(&ctx),
            );
            row
        })
        .collect()
}

/// Build a consumer that reads from topic from the beginning.
fn build_consumer(topic: &str) -> BaseConsumer {
    let consumer: BaseConsumer = ClientConfig::new()
        .set("bootstrap.servers", broker())
        .set("group.id", format!("test_{}", uuid::Uuid::new_v4()))
        .set("auto.offset.reset", "earliest")
        .set("enable.auto.commit", "false")
        .create()
        .expect("Failed to create test consumer");

    consumer
        .subscribe(&[topic])
        .expect("Failed to subscribe to topic");

    consumer
}

/// Consume up to `expected` messages with a deadline.
fn consume_messages(consumer: &BaseConsumer, expected: usize, timeout: Duration) -> Vec<Vec<u8>> {
    let deadline = std::time::Instant::now() + timeout;
    let mut messages = Vec::with_capacity(expected);

    while messages.len() < expected && std::time::Instant::now() < deadline {
        match consumer.poll(Duration::from_millis(200)) {
            Some(Ok(msg)) => {
                if let Some(payload) = msg.payload() {
                    messages.push(payload.to_vec());
                }
            }
            Some(Err(e)) => panic!("Consumer error: {}", e),
            None => {}
        }
    }

    messages
}

/// Build a KafkaSink with short timeout for tests.
fn build_sink(topic: &str, strategy: PartitionStrategy) -> KafkaSink {
    let config = synthetic_data_kafka::config::build_producer_config(
        &broker(),
        Some("all"),
        None,
        None,
        None,
        None,
    );
    KafkaSink::new(config, topic.to_string(), strategy)
        .expect("Failed to create KafkaSink")
        .with_timeout(Duration::from_secs(10))
}

fn build_stream_config(schema: &DataSchema) -> StreamConfig {
    StreamConfig {
        schema: schema.clone(),
        rate_limit: None,
        batch_size: 10,
        format: StreamFormat::Json,
        backpressure: BackpressureStrategy::Block,
    }
}

// ---------------------------------------------------------------------------
// Test: Broker connectivity
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires Kafka broker — run with --ignored"]
async fn test_01_broker_connectivity() {
    let topic = unique_topic("connectivity");
    let sink = build_sink(&topic, PartitionStrategy::RoundRobin);
    let healthy = sink.health_check().await.expect("health_check failed");
    assert!(healthy, "KafkaSink should report healthy");
}

// ---------------------------------------------------------------------------
// Test: Happy path — single batch delivery + consumer verification
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires Kafka broker — run with --ignored"]
async fn test_02_happy_path_single_batch() {
    let topic = unique_topic("happy_single");
    let schema = make_test_schema();
    let rows = make_rows(&schema, 5);
    let sink = build_sink(&topic, PartitionStrategy::RoundRobin);

    // Start session
    let session = sink
        .start_session(build_stream_config(&schema))
        .await
        .expect("start_session failed");

    // Send batch
    let result = sink
        .send_batch(session.id, rows, &schema)
        .await
        .expect("send_batch failed");

    assert_eq!(result.rows_sent, 5, "All 5 rows should be sent");
    assert_eq!(result.rows_dropped, 0, "No rows should be dropped");
    assert!(result.latency_ms < 30_000, "Latency should be reasonable");

    // End session
    let summary = sink
        .end_session(session.id)
        .await
        .expect("end_session failed");

    assert_eq!(summary.total_rows, 5);

    // Verify messages arrived on the topic
    let consumer = build_consumer(&topic);
    let messages = consume_messages(&consumer, 5, Duration::from_secs(15));
    assert_eq!(messages.len(), 5, "Consumer should read 5 messages");

    // Verify envelope structure
    let envelope: MessageEnvelope =
        serde_json::from_slice(&messages[0]).expect("Failed to parse envelope");
    assert_eq!(envelope.meta.schema_name, "test_users");
    assert_eq!(envelope.meta.schema_version, "1.0");
    assert_eq!(envelope.batch_seq, 0);
    assert!(!envelope.produced_at.is_empty());
    assert!(envelope.data.is_object());
}

// ---------------------------------------------------------------------------
// Test: Multi-batch delivery
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires Kafka broker — run with --ignored"]
async fn test_03_multi_batch_delivery() {
    let topic = unique_topic("multi_batch");
    let schema = make_test_schema();
    let sink = build_sink(&topic, PartitionStrategy::RoundRobin);

    let session = sink
        .start_session(build_stream_config(&schema))
        .await
        .unwrap();

    // Send 3 batches of 10
    for batch_idx in 0..3 {
        let rows = make_rows(&schema, 10);
        let result = sink.send_batch(session.id, rows, &schema).await.unwrap();
        assert_eq!(
            result.rows_sent, 10,
            "Batch {} should send 10 rows",
            batch_idx
        );
    }

    let summary = sink.end_session(session.id).await.unwrap();
    assert_eq!(summary.total_rows, 30);

    // Verify all 30 messages
    let consumer = build_consumer(&topic);
    let messages = consume_messages(&consumer, 30, Duration::from_secs(20));
    assert_eq!(messages.len(), 30);

    // Verify batch_seq monotonicity
    let envelopes: Vec<MessageEnvelope> = messages
        .iter()
        .map(|m| serde_json::from_slice(m).unwrap())
        .collect();

    // batch_seq should be 0, 0, ..., 1, 1, ..., 2, 2, ...
    let batch_seqs: Vec<u64> = envelopes.iter().map(|e| e.batch_seq).collect();
    assert_eq!(batch_seqs[0], 0);
    assert_eq!(batch_seqs[10], 1);
    assert_eq!(batch_seqs[20], 2);

    // row_seq should reset per batch
    assert_eq!(envelopes[0].row_seq, 0);
    assert_eq!(envelopes[9].row_seq, 9);
    assert_eq!(envelopes[10].row_seq, 0);
}

// ---------------------------------------------------------------------------
// Test: Envelope field integrity
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires Kafka broker — run with --ignored"]
async fn test_04_envelope_field_integrity() {
    let topic = unique_topic("envelope");
    let schema = make_test_schema();
    let rows = make_rows(&schema, 3);
    let sink = build_sink(&topic, PartitionStrategy::RoundRobin);

    let session = sink
        .start_session(build_stream_config(&schema))
        .await
        .unwrap();
    sink.send_batch(session.id, rows, &schema).await.unwrap();
    sink.end_session(session.id).await.unwrap();

    let consumer = build_consumer(&topic);
    let messages = consume_messages(&consumer, 3, Duration::from_secs(15));

    for raw in messages.iter() {
        let env: MessageEnvelope = serde_json::from_slice(raw).unwrap();

        // meta fields
        assert!(!env.meta.run_id.is_nil());
        assert_eq!(env.meta.schema_name, "test_users");
        assert!(!env.meta.syngen_version.is_empty());

        // row data — NOTE: DataValue serializes with enum variant tags
        // e.g., {"Integer": 0} instead of plain 0. This is the current behavior.
        let data = env.data.as_object().expect("data should be object");
        assert!(data.contains_key("id"), "data should contain 'id' field");
        assert!(
            data.contains_key("name"),
            "data should contain 'name' field"
        );

        // Verify the tagged values can be deserialized
        let id_val = &data["id"];
        assert!(
            id_val.is_object() || id_val.is_number(),
            "id should be tagged Integer or plain number, got: {}",
            id_val
        );
        let name_val = &data["name"];
        assert!(
            name_val.is_object() || name_val.is_string(),
            "name should be tagged String or plain string, got: {}",
            name_val
        );

        // produced_at should be a valid ISO-8601 timestamp
        chrono::DateTime::parse_from_rfc3339(&env.produced_at)
            .expect("produced_at should be valid RFC3339");
    }
}

// ---------------------------------------------------------------------------
// Test: KeyBased partition strategy
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires Kafka broker — run with --ignored"]
async fn test_05_key_based_partitioning() {
    let topic = unique_topic("keybased");
    let schema = make_test_schema();
    let rows = make_rows(&schema, 5);

    let sink = build_sink(
        &topic,
        PartitionStrategy::KeyBased {
            key_field: "name".to_string(),
        },
    );

    let session = sink
        .start_session(build_stream_config(&schema))
        .await
        .unwrap();
    let result = sink.send_batch(session.id, rows, &schema).await.unwrap();
    sink.end_session(session.id).await.unwrap();

    assert_eq!(result.rows_sent, 5);
    assert_eq!(result.rows_dropped, 0);

    // Verify messages are present (key routing is internal to Kafka)
    let consumer = build_consumer(&topic);
    let messages = consume_messages(&consumer, 5, Duration::from_secs(15));
    assert_eq!(messages.len(), 5);
}

// ---------------------------------------------------------------------------
// Test: Random partition strategy
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires Kafka broker — run with --ignored"]
async fn test_06_random_partitioning() {
    let topic = unique_topic("random");
    let schema = make_test_schema();
    let rows = make_rows(&schema, 5);
    let sink = build_sink(&topic, PartitionStrategy::Random);

    let session = sink
        .start_session(build_stream_config(&schema))
        .await
        .unwrap();
    let result = sink.send_batch(session.id, rows, &schema).await.unwrap();
    sink.end_session(session.id).await.unwrap();

    assert_eq!(result.rows_sent, 5);

    let consumer = build_consumer(&topic);
    let messages = consume_messages(&consumer, 5, Duration::from_secs(15));
    assert_eq!(messages.len(), 5);
}

// ---------------------------------------------------------------------------
// Test: Session not found error
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires Kafka broker — run with --ignored"]
async fn test_07_session_not_found() {
    let topic = unique_topic("no_session");
    let schema = make_test_schema();
    let rows = make_rows(&schema, 1);
    let sink = build_sink(&topic, PartitionStrategy::RoundRobin);

    let bogus_id = uuid::Uuid::new_v4();

    // send_batch with unknown session should error
    let result = sink.send_batch(bogus_id, rows, &schema).await;
    assert!(result.is_err());
    let err_msg = format!("{}", result.unwrap_err());
    assert!(
        err_msg.contains("not found"),
        "Error should mention session not found: {}",
        err_msg
    );

    // end_session with unknown session should error
    let result = sink.end_session(bogus_id).await;
    assert!(result.is_err());
}

// ---------------------------------------------------------------------------
// Test: Empty batch
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires Kafka broker — run with --ignored"]
async fn test_08_empty_batch() {
    let topic = unique_topic("empty_batch");
    let schema = make_test_schema();
    let sink = build_sink(&topic, PartitionStrategy::RoundRobin);

    let session = sink
        .start_session(build_stream_config(&schema))
        .await
        .unwrap();

    let result = sink.send_batch(session.id, vec![], &schema).await.unwrap();

    assert_eq!(result.rows_sent, 0);
    assert_eq!(result.rows_dropped, 0);

    let summary = sink.end_session(session.id).await.unwrap();
    assert_eq!(summary.total_rows, 0);
}

// ---------------------------------------------------------------------------
// Test: Large batch (1000 rows)
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires Kafka broker — run with --ignored"]
async fn test_09_large_batch() {
    let topic = unique_topic("large_batch");
    let schema = make_test_schema();
    let rows = make_rows(&schema, 1000);
    let sink = build_sink(&topic, PartitionStrategy::RoundRobin);

    let session = sink
        .start_session(build_stream_config(&schema))
        .await
        .unwrap();

    let result = sink.send_batch(session.id, rows, &schema).await.unwrap();
    assert_eq!(result.rows_sent, 1000);
    assert_eq!(result.rows_dropped, 0);

    let summary = sink.end_session(session.id).await.unwrap();
    assert_eq!(summary.total_rows, 1000);

    // Verify consumer receives all
    let consumer = build_consumer(&topic);
    let messages = consume_messages(&consumer, 1000, Duration::from_secs(30));
    assert_eq!(messages.len(), 1000);
}

// ---------------------------------------------------------------------------
// Test: KafkaDeliveryConfig → build_sink round trip
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires Kafka broker — run with --ignored"]
async fn test_10_delivery_config_build_sink() {
    let topic = unique_topic("config_build");
    let config = KafkaDeliveryConfig {
        bootstrap_servers: broker(),
        topic: topic.clone(),
        partition_strategy: PartitionStrategy::RoundRobin,
        acks: "all".to_string(),
        linger_ms: Some(10),
        batch_size: Some(16384),
        compression: Some("snappy".to_string()),
        security_protocol: None,
        sasl_mechanism: None,
        sasl_username: None,
        sasl_password: None,
        delivery_timeout_ms: 10000,
    };

    let sink = config.build_sink().expect("build_sink should succeed");
    let schema = make_test_schema();
    let rows = make_rows(&schema, 3);

    let session = sink
        .start_session(build_stream_config(&schema))
        .await
        .unwrap();
    let result = sink.send_batch(session.id, rows, &schema).await.unwrap();
    sink.end_session(session.id).await.unwrap();

    assert_eq!(result.rows_sent, 3);
    assert_eq!(result.rows_dropped, 0);

    let consumer = build_consumer(&topic);
    let messages = consume_messages(&consumer, 3, Duration::from_secs(15));
    assert_eq!(messages.len(), 3);
}

// ---------------------------------------------------------------------------
// Test: Broker unreachable — producer creation succeeds but sends fail
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires Kafka broker — run with --ignored"]
async fn test_11_broker_unreachable_send_fails() {
    let config = synthetic_data_kafka::config::build_producer_config(
        "localhost:19999", // non-existent broker
        Some("all"),
        None,
        None,
        None,
        None,
    );

    let sink = KafkaSink::new(
        config,
        "unreachable_topic".to_string(),
        PartitionStrategy::RoundRobin,
    );

    // Producer creation should succeed (rdkafka is lazy)
    assert!(
        sink.is_ok(),
        "Producer creation should succeed even with bad broker"
    );

    let sink = sink.unwrap().with_timeout(Duration::from_secs(3));
    let schema = make_test_schema();
    let rows = make_rows(&schema, 2);

    let session = sink
        .start_session(build_stream_config(&schema))
        .await
        .unwrap();

    // Sending should either fail or report rows as dropped
    let result = sink.send_batch(session.id, rows, &schema).await;

    match result {
        Ok(send_result) => {
            // Rows should be dropped due to delivery timeout
            assert_eq!(
                send_result.rows_dropped, 2,
                "Both rows should be dropped when broker is unreachable"
            );
            assert_eq!(send_result.rows_sent, 0);
        }
        Err(e) => {
            // Also acceptable — delivery error
            let msg = format!("{}", e);
            eprintln!("Expected error on unreachable broker: {}", msg);
        }
    }
}

// ---------------------------------------------------------------------------
// Test: Multiple concurrent sessions
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires Kafka broker — run with --ignored"]
async fn test_12_concurrent_sessions() {
    let topic = unique_topic("concurrent");
    let schema = make_test_schema();
    let sink = build_sink(&topic, PartitionStrategy::RoundRobin);

    // Start two sessions
    let session_a = sink
        .start_session(build_stream_config(&schema))
        .await
        .unwrap();
    let session_b = sink
        .start_session(build_stream_config(&schema))
        .await
        .unwrap();

    assert_ne!(session_a.id, session_b.id);

    // Send to both
    let rows_a = make_rows(&schema, 5);
    let rows_b = make_rows(&schema, 3);

    let result_a = sink
        .send_batch(session_a.id, rows_a, &schema)
        .await
        .unwrap();
    let result_b = sink
        .send_batch(session_b.id, rows_b, &schema)
        .await
        .unwrap();

    assert_eq!(result_a.rows_sent, 5);
    assert_eq!(result_b.rows_sent, 3);

    // End both
    let summary_a = sink.end_session(session_a.id).await.unwrap();
    let summary_b = sink.end_session(session_b.id).await.unwrap();

    assert_eq!(summary_a.total_rows, 5);
    assert_eq!(summary_b.total_rows, 3);

    // Total 8 messages on topic
    let consumer = build_consumer(&topic);
    let messages = consume_messages(&consumer, 8, Duration::from_secs(15));
    assert_eq!(messages.len(), 8);
}

// ---------------------------------------------------------------------------
// Test: Double end_session should error
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires Kafka broker — run with --ignored"]
async fn test_13_double_end_session() {
    let topic = unique_topic("double_end");
    let schema = make_test_schema();
    let sink = build_sink(&topic, PartitionStrategy::RoundRobin);

    let session = sink
        .start_session(build_stream_config(&schema))
        .await
        .unwrap();

    // First end should succeed
    sink.end_session(session.id).await.unwrap();

    // Second end should fail (session already removed)
    let result = sink.end_session(session.id).await;
    assert!(result.is_err());
}

// ---------------------------------------------------------------------------
// Test: Run metadata consistency across batches
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires Kafka broker — run with --ignored"]
async fn test_14_run_metadata_consistency() {
    let topic = unique_topic("metadata");
    let schema = make_test_schema();
    let sink = build_sink(&topic, PartitionStrategy::RoundRobin);

    let session = sink
        .start_session(build_stream_config(&schema))
        .await
        .unwrap();

    // Two batches
    let rows1 = make_rows(&schema, 3);
    let rows2 = make_rows(&schema, 3);
    sink.send_batch(session.id, rows1, &schema).await.unwrap();
    sink.send_batch(session.id, rows2, &schema).await.unwrap();
    sink.end_session(session.id).await.unwrap();

    let consumer = build_consumer(&topic);
    let messages = consume_messages(&consumer, 6, Duration::from_secs(15));
    assert_eq!(messages.len(), 6);

    let envelopes: Vec<MessageEnvelope> = messages
        .iter()
        .map(|m| serde_json::from_slice(m).unwrap())
        .collect();

    // All messages should have the same run_id
    let run_id = envelopes[0].meta.run_id;
    for env in &envelopes {
        assert_eq!(env.meta.run_id, run_id, "run_id should be consistent");
        assert_eq!(env.meta.schema_name, "test_users");
    }
}

// ---------------------------------------------------------------------------
// Test: from_bootstrap convenience constructor
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires Kafka broker — run with --ignored"]
async fn test_15_from_bootstrap() {
    let topic = unique_topic("bootstrap");
    let sink = KafkaSink::from_bootstrap(&broker(), &topic).expect("from_bootstrap should work");
    let schema = make_test_schema();
    let rows = make_rows(&schema, 2);

    let session = sink
        .start_session(build_stream_config(&schema))
        .await
        .unwrap();
    let result = sink.send_batch(session.id, rows, &schema).await.unwrap();
    sink.end_session(session.id).await.unwrap();

    assert_eq!(result.rows_sent, 2);
}
