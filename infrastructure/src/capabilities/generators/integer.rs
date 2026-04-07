//! Integer generator
//!
//! Generates integer values with support for ranges and distributions.

use super::distribution::DistributionSampler;
use super::range::effective_i64_range;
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

                let (min_val, max_val) =
                    effective_i64_range(*min, *max, &field.constraints, &field.name)?;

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
                let (min_val, max_val) =
                    effective_i64_range(*min, *max, &field.constraints, &field.name)?;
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
                let (min_val, max_val) =
                    effective_i64_range(*min, *max, &field.constraints, &field.name)?;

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
                let (min_val, max_val) =
                    effective_i64_range(*min, *max, &field.constraints, &field.name)?;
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

    /// P0 regression: constraint Range must narrow the generation range.
    /// FieldType says 0..1_000_000, constraint says 18..80 → all values in 18..=80.
    #[test]
    fn test_constraint_range_enforced_on_generate() {
        let gen = IntegerGenerator::new(Some(42));
        let field = FieldDefinition {
            name: "age".to_string(),
            field_type: FieldType::Integer {
                min: None, // defaults to 0
                max: None, // defaults to 1_000_000
            },
            constraints: vec![FieldConstraint::Range {
                min: Some(18.0),
                max: Some(80.0),
            }],
            required: true,
            default: None,
            description: None,
        };

        for _ in 0..500 {
            let value = gen.generate(&field).unwrap();
            assert!(
                (18..=80).contains(&value),
                "Generated {} which is outside constraint range 18..=80",
                value
            );
        }
    }

    /// P0 regression: constraint Range must narrow the batch generation range.
    #[test]
    fn test_constraint_range_enforced_on_batch() {
        let gen = IntegerGenerator::new(Some(42));
        let field = FieldDefinition {
            name: "score".to_string(),
            field_type: FieldType::Integer {
                min: Some(0),
                max: Some(1000),
            },
            constraints: vec![FieldConstraint::Range {
                min: Some(100.0),
                max: Some(200.0),
            }],
            required: true,
            default: None,
            description: None,
        };

        let values = gen.generate_batch_sync(&field, 1000).unwrap();
        assert!(values.iter().all(|&v| (100..=200).contains(&v)));
    }

    /// Constraint with only min specified narrows only the lower bound.
    #[test]
    fn test_constraint_range_min_only() {
        let gen = IntegerGenerator::new(Some(42));
        let field = FieldDefinition {
            name: "val".to_string(),
            field_type: FieldType::Integer {
                min: Some(0),
                max: Some(100),
            },
            constraints: vec![FieldConstraint::Range {
                min: Some(50.0),
                max: None,
            }],
            required: true,
            default: None,
            description: None,
        };

        for _ in 0..200 {
            let value = gen.generate(&field).unwrap();
            assert!(
                (50..=100).contains(&value),
                "Generated {} which is below constraint min 50",
                value
            );
        }
    }
}
