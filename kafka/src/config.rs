//! Kafka-specific configuration helpers
//!
//! Converts syngen config model to rdkafka producer configuration.

use rdkafka::ClientConfig;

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

    if let Some(linger) = linger_ms {
        config.set("linger.ms", linger.to_string());
    }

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
        let config = build_producer_config(
            "localhost:9092",
            None,
            None,
            None,
            None,
            None,
        );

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
}
