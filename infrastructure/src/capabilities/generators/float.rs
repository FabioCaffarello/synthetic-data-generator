//! Float generator
//!
//! Generates floating-point values with support for ranges, precision, and distributions.

use super::distribution::DistributionSampler;
use rand::Rng;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use std::sync::Mutex;
use synthetic_data_core::domain::distributions::Distribution;
use synthetic_data_core::{domain::*, CoreError, Result};

/// Float generator
pub struct FloatGenerator {
    rng: Mutex<ChaCha8Rng>,
    distribution_sampler: DistributionSampler,
}

impl FloatGenerator {
    /// Create a new float generator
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

    /// Generate a single float value
    pub fn generate(&self, field: &FieldDefinition) -> Result<f64> {
        match &field.field_type {
            FieldType::Float {
                min,
                max,
                precision,
            } => {
                let mut rng = self.rng.lock().unwrap();

                let min_val = min.unwrap_or(0.0);
                let max_val = max.unwrap_or(1_000_000.0);

                if min_val > max_val {
                    return Err(CoreError::Generation {
                        message: format!(
                            "Invalid range for field '{}': min ({}) > max ({})",
                            field.name, min_val, max_val
                        ),
                    });
                }

                let value = rng.random_range(min_val..=max_val);

                // Apply precision if specified
                if let Some(prec) = precision {
                    let multiplier = 10_f64.powi(*prec as i32);
                    let rounded = (value * multiplier).round() / multiplier;
                    Ok(rounded)
                } else {
                    Ok(value)
                }
            }
            _ => Err(CoreError::Generation {
                message: format!("Field '{}' is not a float type", field.name),
            }),
        }
    }

    /// Generate a single float value using a statistical distribution
    pub fn generate_with_distribution(
        &self,
        field: &FieldDefinition,
        dist: &Distribution,
    ) -> Result<f64> {
        match &field.field_type {
            FieldType::Float {
                min,
                max,
                precision,
            } => {
                let min_val = min.unwrap_or(0.0);
                let max_val = max.unwrap_or(1_000_000.0);
                let value = self.distribution_sampler.sample_f64(dist)?;
                let clamped = value.clamp(min_val, max_val);
                if let Some(prec) = precision {
                    let multiplier = 10_f64.powi(*prec as i32);
                    Ok((clamped * multiplier).round() / multiplier)
                } else {
                    Ok(clamped)
                }
            }
            _ => Err(CoreError::Generation {
                message: format!("Field '{}' is not a float type", field.name),
            }),
        }
    }

    /// Generate a batch of float values (synchronous, optimized)
    pub fn generate_batch_sync(&self, field: &FieldDefinition, count: usize) -> Result<Vec<f64>> {
        match &field.field_type {
            FieldType::Float {
                min,
                max,
                precision,
            } => {
                let min_val = min.unwrap_or(0.0);
                let max_val = max.unwrap_or(1_000_000.0);

                if min_val > max_val {
                    return Err(CoreError::Generation {
                        message: format!(
                            "Invalid range for field '{}': min ({}) > max ({})",
                            field.name, min_val, max_val
                        ),
                    });
                }

                let multiplier = precision.map(|p| 10_f64.powi(p as i32));

                let mut rng = self.rng.lock().unwrap();
                let mut values = Vec::with_capacity(count);

                for _ in 0..count {
                    let value = rng.random_range(min_val..=max_val);
                    let rounded = if let Some(mult) = multiplier {
                        (value * mult).round() / mult
                    } else {
                        value
                    };
                    values.push(rounded);
                }

                Ok(values)
            }
            _ => Err(CoreError::Generation {
                message: format!("Field '{}' is not a float type", field.name),
            }),
        }
    }

    /// Generate a batch of float values using a statistical distribution
    pub fn generate_batch_with_distribution(
        &self,
        field: &FieldDefinition,
        count: usize,
        dist: &Distribution,
    ) -> Result<Vec<f64>> {
        match &field.field_type {
            FieldType::Float {
                min,
                max,
                precision,
            } => {
                let min_val = min.unwrap_or(0.0);
                let max_val = max.unwrap_or(1_000_000.0);
                let multiplier = precision.map(|p| 10_f64.powi(p as i32));

                let raw_values = self.distribution_sampler.sample_f64_batch(dist, count)?;
                let values = raw_values
                    .into_iter()
                    .map(|v| {
                        let clamped = v.clamp(min_val, max_val);
                        if let Some(mult) = multiplier {
                            (clamped * mult).round() / mult
                        } else {
                            clamped
                        }
                    })
                    .collect();
                Ok(values)
            }
            _ => Err(CoreError::Generation {
                message: format!("Field '{}' is not a float type", field.name),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_float() {
        let gen = FloatGenerator::new(Some(42));
        let field = FieldDefinition {
            name: "price".to_string(),
            field_type: FieldType::Float {
                min: Some(0.0),
                max: Some(1000.0),
                precision: Some(2),
            },
            constraints: vec![],
            required: true,
            default: None,
            description: None,
        };

        let value = gen.generate(&field).unwrap();
        assert!((0.0..=1000.0).contains(&value));
        // Check precision (2 decimal places)
        let rounded = (value * 100.0).round() / 100.0;
        assert_eq!(value, rounded);
    }
}
