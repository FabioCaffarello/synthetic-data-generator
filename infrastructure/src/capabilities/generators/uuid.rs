//! UUID generator
//!
//! Generates UUID values (v4 random by default, v1 time-based optional).

use rand::Rng;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use std::sync::Mutex;
use synthetic_data_core::domain::value_objects::UuidVersion;
use synthetic_data_core::{domain::*, CoreError, Result};
use uuid::Uuid;

/// UUID generator
pub struct UuidGenerator {
    rng: Mutex<ChaCha8Rng>,
}

impl UuidGenerator {
    /// Create a new UUID generator
    pub fn new(seed: Option<u64>) -> Self {
        let rng = if let Some(s) = seed {
            ChaCha8Rng::seed_from_u64(s)
        } else {
            ChaCha8Rng::seed_from_u64(rand::random())
        };

        Self {
            rng: Mutex::new(rng),
        }
    }

    /// Generate a single UUID value
    pub fn generate(&self, field: &FieldDefinition) -> Result<Uuid> {
        match &field.field_type {
            FieldType::Uuid { version } => {
                match version {
                    UuidVersion::Random => {
                        // Generate v4 (random) UUID
                        let mut rng = self.rng.lock().unwrap();
                        Ok(Uuid::from_bytes(rng.random()))
                    }
                    UuidVersion::TimeBased => {
                        // Generate v1 (time-based) UUID
                        // Note: v1 requires MAC address, we'll use a random node ID
                        let mut rng = self.rng.lock().unwrap();
                        let node_id: [u8; 6] = rng.random();
                        // For v1, we need to create a timestamp manually
                        // Using current time as base
                        // SAFETY: SystemTime::now() is always >= UNIX_EPOCH.
                        let now = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap();
                        let timestamp = uuid::Timestamp::from_unix(
                            uuid::NoContext,
                            now.as_secs(),
                            now.subsec_nanos(),
                        );
                        Ok(Uuid::new_v1(timestamp, &node_id))
                    }
                }
            }
            _ => Err(CoreError::Generation {
                message: format!("Field '{}' is not a UUID type", field.name),
            }),
        }
    }

    /// Generate a batch of UUID values (synchronous, optimized)
    pub fn generate_batch_sync(&self, field: &FieldDefinition, count: usize) -> Result<Vec<Uuid>> {
        match &field.field_type {
            FieldType::Uuid { version } => {
                let mut rng = self.rng.lock().unwrap();
                let mut values = Vec::with_capacity(count);

                match version {
                    UuidVersion::Random => {
                        for _ in 0..count {
                            values.push(Uuid::from_bytes(rng.random()));
                        }
                    }
                    UuidVersion::TimeBased => {
                        let node_id: [u8; 6] = rng.random();
                        // SAFETY: SystemTime::now() is always >= UNIX_EPOCH.
                        let now = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap();
                        for _ in 0..count {
                            let timestamp = uuid::Timestamp::from_unix(
                                uuid::NoContext,
                                now.as_secs(),
                                now.subsec_nanos(),
                            );
                            values.push(Uuid::new_v1(timestamp, &node_id));
                        }
                    }
                }

                Ok(values)
            }
            _ => Err(CoreError::Generation {
                message: format!("Field '{}' is not a UUID type", field.name),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_uuid() {
        let gen = UuidGenerator::new(Some(42));
        let field = FieldDefinition {
            name: "id".to_string(),
            field_type: FieldType::Uuid {
                version: UuidVersion::Random,
            },
            constraints: vec![],
            required: true,
            default: None,
            description: None,
        };

        let value = gen.generate(&field).unwrap();
        assert!(!value.as_bytes().iter().all(|&b| b == 0)); // Not all zeros
    }

    #[test]
    fn test_generate_batch() {
        let gen = UuidGenerator::new(Some(42));
        let field = FieldDefinition {
            name: "id".to_string(),
            field_type: FieldType::Uuid {
                version: UuidVersion::Random,
            },
            constraints: vec![],
            required: true,
            default: None,
            description: None,
        };

        let values = gen.generate_batch_sync(&field, 100).unwrap();
        assert_eq!(values.len(), 100);

        // Check uniqueness (with seed, they should be deterministic but unique)
        let unique_count: std::collections::HashSet<_> = values.iter().collect();
        assert_eq!(unique_count.len(), 100); // All should be unique
    }
}
