//! Integer generator
//!
//! Generates integer values with support for ranges and distributions.

use super::distribution::DistributionSampler;
use rand::Rng;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use std::sync::Mutex;
use synthetic_data_core::domain::distributions::Distribution;
use synthetic_data_core::{domain::*, CoreError, Result};

/// Integer generator
pub struct IntegerGenerator {
    rng: Mutex<ChaCha8Rng>,
    distribution_sampler: DistributionSampler,
}

impl IntegerGenerator {
    /// Create a new integer generator
    pub fn new(seed: Option<u64>) -> Self {
        let rng = if let Some(s) = seed {
            ChaCha8Rng::seed_from_u64(s)
        } else {
            ChaCha8Rng::seed_from_u64(rand::random())
        };

        Self {
            rng: Mutex::new(rng),
            distribution_sampler: DistributionSampler::new(seed),
        }
    }

    /// Generate a single integer value
    pub fn generate(&self, field: &FieldDefinition) -> Result<i64> {
        match &field.field_type {
            FieldType::Integer { min, max } => {
                let mut rng = self.rng.lock().unwrap();

                let min_val = min.unwrap_or(0);
                let max_val = max.unwrap_or(1_000_000);

                if min_val > max_val {
                    return Err(CoreError::Generation {
                        message: format!(
                            "Invalid range for field '{}': min ({}) > max ({})",
                            field.name, min_val, max_val
                        ),
                    });
                }

                Ok(rng.random_range(min_val..=max_val))
            }
            _ => Err(CoreError::Generation {
                message: format!("Field '{}' is not an integer type", field.name),
            }),
        }
    }

    /// Generate a single integer value using a statistical distribution
    pub fn generate_with_distribution(
        &self,
        field: &FieldDefinition,
        dist: &Distribution,
    ) -> Result<i64> {
        match &field.field_type {
            FieldType::Integer { min, max } => {
                let min_val = min.unwrap_or(0);
                let max_val = max.unwrap_or(1_000_000);
                self.distribution_sampler.sample_i64(dist, min_val, max_val)
            }
            _ => Err(CoreError::Generation {
                message: format!("Field '{}' is not an integer type", field.name),
            }),
        }
    }

    /// Generate a batch of integer values (synchronous, optimized)
    pub fn generate_batch_sync(&self, field: &FieldDefinition, count: usize) -> Result<Vec<i64>> {
        match &field.field_type {
            FieldType::Integer { min, max } => {
                let min_val = min.unwrap_or(0);
                let max_val = max.unwrap_or(1_000_000);

                if min_val > max_val {
                    return Err(CoreError::Generation {
                        message: format!(
                            "Invalid range for field '{}': min ({}) > max ({})",
                            field.name, min_val, max_val
                        ),
                    });
                }

                let mut rng = self.rng.lock().unwrap();
                let mut values = Vec::with_capacity(count);

                for _ in 0..count {
                    values.push(rng.random_range(min_val..=max_val));
                }

                Ok(values)
            }
            _ => Err(CoreError::Generation {
                message: format!("Field '{}' is not an integer type", field.name),
            }),
        }
    }

    /// Generate a batch of integer values using a statistical distribution
    pub fn generate_batch_with_distribution(
        &self,
        field: &FieldDefinition,
        count: usize,
        dist: &Distribution,
    ) -> Result<Vec<i64>> {
        match &field.field_type {
            FieldType::Integer { min, max } => {
                let min_val = min.unwrap_or(0);
                let max_val = max.unwrap_or(1_000_000);
                self.distribution_sampler
                    .sample_i64_batch(dist, count, min_val, max_val)
            }
            _ => Err(CoreError::Generation {
                message: format!("Field '{}' is not an integer type", field.name),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_integer() {
        let gen = IntegerGenerator::new(Some(42));
        let field = FieldDefinition {
            name: "age".to_string(),
            field_type: FieldType::Integer {
                min: Some(18),
                max: Some(80),
            },
            constraints: vec![],
            required: true,
            default: None,
            description: None,
        };

        let value = gen.generate(&field).unwrap();
        assert!((18..=80).contains(&value));
    }

    #[test]
    fn test_generate_batch() {
        let gen = IntegerGenerator::new(Some(42));
        let field = FieldDefinition {
            name: "id".to_string(),
            field_type: FieldType::Integer {
                min: Some(1),
                max: Some(100),
            },
            constraints: vec![],
            required: true,
            default: None,
            description: None,
        };

        let values = gen.generate_batch_sync(&field, 100).unwrap();
        assert_eq!(values.len(), 100);
        assert!(values.iter().all(|&v| (1..=100).contains(&v)));
    }
}
