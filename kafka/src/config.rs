//! Kafka-specific configuration helpers
//!
//! Converts syngen config model to rdkafka producer configuration.
//! Provides `KafkaDeliveryConfig` as the single source of truth for
//! all Kafka producer settings, resolved from YAML config + CLI overrides.

use rdkafka::ClientConfig;
use synthetic_data_core::config::KafkaConfig;

use crate::partitioner::PartitionStrategy;
use crate::producer::KafkaSink;

/// Unified Kafka delivery configuration.
///
/// This is the canonical config type consumed by `KafkaSink`. It is built
/// from the YAML `KafkaConfig` section with optional CLI overrides, so that
/// every Kafka setting has a single resolution path.
#[derive(Debug, Clone)]
pub struct KafkaDeliveryConfig {
    pub bootstrap_servers: String,
    pub topic: String,
    pub partition_strategy: PartitionStrategy,
    pub acks: String,
    pub linger_ms: Option<u64>,
    pub batch_size: Option<usize>,
    pub compression: Option<String>,
    pub security_protocol: Option<String>,
    pub sasl_mechanism: Option<String>,
    pub sasl_username: Option<String>,
    pub sasl_password: Option<String>,
    pub delivery_timeout_ms: u64,
}

impl Default for KafkaDeliveryConfig {
    fn default() -> Self {
        Self {
            bootstrap_servers: "localhost:9092".to_string(),
            topic: "syngen-data".to_string(),
            partition_strategy: PartitionStrategy::RoundRobin,
            acks: "all".to_string(),
            linger_ms: None,
            batch_size: None,
            compression: None,
            security_protocol: None,
            sasl_mechanism: None,
            sasl_username: None,
            sasl_password: None,
            delivery_timeout_ms: 5000,
        }
    }
}

impl KafkaDeliveryConfig {
    /// Build from the YAML `KafkaConfig` section.
    ///
    /// Fields not present in the YAML fall back to sensible defaults.
    pub fn from_yaml_config(yaml: &KafkaConfig) -> Self {
        let partition_strategy = resolve_partition_strategy(
            yaml.partition_strategy.as_deref(),
            yaml.partition_key_field.as_deref(),
        );

        let mut cfg = Self {
            bootstrap_servers: yaml
                .bootstrap_servers
                .clone()
                .unwrap_or_else(|| "localhost:9092".to_string()),
            topic: yaml
                .topic
                .clone()
                .unwrap_or_else(|| "syngen-data".to_string()),
            partition_strategy,
            acks: yaml.acks.clone().unwrap_or_else(|| "all".to_string()),
            linger_ms: yaml.linger_ms,
            batch_size: yaml.batch_size,
            compression: yaml.compression.clone(),
            ..Default::default()
        };

        // Resolve security settings
        if let Some(sec) = &yaml.security {
            cfg.security_protocol = Some(sec.protocol.clone());
            cfg.sasl_mechanism = sec.sasl_mechanism.clone();
            cfg.sasl_username = sec.sasl_username.clone();
            cfg.sasl_password = sec.sasl_password.clone();
        }

        cfg
    }

    /// Build an rdkafka `ClientConfig` from this delivery config.
    fn to_client_config(&self) -> ClientConfig {
        let mut config = build_producer_config(
            &self.bootstrap_servers,
            Some(self.acks.as_str()),
            self.linger_ms,
            self.batch_size,
            self.compression.as_deref(),
            None, // no transactional_id by default
        );

        if let Some(protocol) = &self.security_protocol {
            apply_security(
                &mut config,
                protocol,
                self.sasl_mechanism.as_deref(),
                self.sasl_username.as_deref(),
                self.sasl_password.as_deref(),
            );
        }

        config
    }

    /// Build a fully configured `KafkaSink` from this delivery config.
    pub fn build_sink(&self) -> synthetic_data_core::Result<KafkaSink> {
        let client_config = self.to_client_config();
        let sink = KafkaSink::new(
            client_config,
            self.topic.clone(),
            self.partition_strategy.clone(),
        )?;
        Ok(sink.with_timeout(std::time::Duration::from_millis(self.delivery_timeout_ms)))
    }
}

/// Resolve a `PartitionStrategy` from YAML string values.
pub fn resolve_partition_strategy(
    strategy: Option<&str>,
    key_field: Option<&str>,
) -> PartitionStrategy {
    match strategy {
        Some("key_based") | Some("key-based") => {
            let field = key_field.unwrap_or("id").to_string();
            PartitionStrategy::KeyBased { key_field: field }
        }
        Some("hash") => {
            let fields = key_field
                .map(|f| f.split(',').map(|s| s.trim().to_string()).collect())
                .unwrap_or_default();
            PartitionStrategy::Hash { fields }
        }
        Some("random") => PartitionStrategy::Random,
        _ => PartitionStrategy::RoundRobin,
    }
}

/// Build an rdkafka ClientConfig from syngen Kafka settings
pub fn build_producer_config(
    bootstrap_servers: &str,
    acks: Option<&str>,
    linger_ms: Option<u64>,
    batch_size: Option<usize>,
    compression: Option<&str>,
    transactional_id: Option<&str>,
) -> ClientConfig {
    let mut config = ClientConfig::new();

    config.set("bootstrap.servers", bootstrap_servers);
    config.set("acks", acks.unwrap_or("all"));

    // linger.ms > 0 lets librdkafka accumulate messages into fewer broker
    // requests, which is critical for throughput when sends are enqueued in
    // bulk. Default to 5ms if not explicitly configured.
    config.set("linger.ms", linger_ms.unwrap_or(5).to_string());

    if let Some(batch) = batch_size {
        config.set("batch.size", batch.to_string());
    }

    if let Some(comp) = compression {
        config.set("compression.type", comp);
    }

    if let Some(tx_id) = transactional_id {
        config.set("transactional.id", tx_id);
        config.set("enable.idempotence", "true");
    }

    // Sensible defaults for synthetic data workloads
    config.set("message.timeout.ms", "30000");
    config.set("request.timeout.ms", "30000");

    config
}

/// Security configuration for Kafka connections
pub fn apply_security(
    config: &mut ClientConfig,
    protocol: &str,
    sasl_mechanism: Option<&str>,
    sasl_username: Option<&str>,
    sasl_password: Option<&str>,
) {
    config.set("security.protocol", protocol);

    if let Some(mechanism) = sasl_mechanism {
        config.set("sasl.mechanism", mechanism);
    }
    if let Some(username) = sasl_username {
        config.set("sasl.username", username);
    }
    if let Some(password) = sasl_password {
        config.set("sasl.password", password);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_producer_config_defaults() {
        let config = build_producer_config("localhost:9092", None, None, None, None, None);
        // Verify the config was created (rdkafka ClientConfig doesn't expose getters easily,
        // but creation without panic is the test)
        let _ = config;
    }

    #[test]
    fn test_build_producer_config_with_options() {
        let config = build_producer_config(
            "kafka:29092",
            Some("1"),
            Some(100),
            Some(16384),
            Some("snappy"),
            Some("syngen-tx-1"),
        );
        let _ = config;
    }

    #[test]
    fn test_resolve_partition_strategy_defaults_to_round_robin() {
        let strategy = resolve_partition_strategy(None, None);
        assert!(matches!(strategy, PartitionStrategy::RoundRobin));
    }

    #[test]
    fn test_resolve_partition_strategy_key_based() {
        let strategy = resolve_partition_strategy(Some("key_based"), Some("user_id"));
        match strategy {
            PartitionStrategy::KeyBased { key_field } => assert_eq!(key_field, "user_id"),
            other => panic!("Expected KeyBased, got {:?}", other),
        }
    }

    #[test]
    fn test_resolve_partition_strategy_hash_multi_field() {
        let strategy = resolve_partition_strategy(Some("hash"), Some("region, tenant_id"));
        match strategy {
            PartitionStrategy::Hash { fields } => {
                assert_eq!(fields, vec!["region", "tenant_id"]);
            }
            other => panic!("Expected Hash, got {:?}", other),
        }
    }

    #[test]
    fn test_resolve_partition_strategy_random() {
        let strategy = resolve_partition_strategy(Some("random"), None);
        assert!(matches!(strategy, PartitionStrategy::Random));
    }

    #[test]
    fn test_delivery_config_from_yaml() {
        let yaml = KafkaConfig {
            enabled: Some(true),
            bootstrap_servers: Some("kafka:29092".to_string()),
            topic: Some("my-topic".to_string()),
            schema_registry: None,
            format: Some("json".to_string()),
            partition_strategy: Some("key_based".to_string()),
            partition_key_field: Some("tenant_id".to_string()),
            acks: Some("1".to_string()),
            batch_size: Some(32768),
            linger_ms: Some(50),
            compression: Some("lz4".to_string()),
            transactional_id: None,
            security: None,
            dead_letter_topic: None,
        };

        let cfg = KafkaDeliveryConfig::from_yaml_config(&yaml);
        assert_eq!(cfg.bootstrap_servers, "kafka:29092");
        assert_eq!(cfg.topic, "my-topic");
        assert_eq!(cfg.acks, "1");
        assert_eq!(cfg.compression, Some("lz4".to_string()));
        assert!(matches!(
            cfg.partition_strategy,
            PartitionStrategy::KeyBased { .. }
        ));
    }

    #[test]
    fn test_delivery_config_defaults() {
        let cfg = KafkaDeliveryConfig::default();
        assert_eq!(cfg.bootstrap_servers, "localhost:9092");
        assert_eq!(cfg.topic, "syngen-data");
        assert_eq!(cfg.acks, "all");
        assert_eq!(cfg.delivery_timeout_ms, 5000);
    }
}
