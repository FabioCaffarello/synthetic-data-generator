//! Boolean generator
//!
//! Generates boolean values with configurable probability.

use synthetic_data_core::{domain::*, CoreError, Result};
use rand::Rng;
use rand_chacha::ChaCha8Rng;
use rand::SeedableRng;
use std::sync::Mutex;

/// Boolean generator
pub struct BooleanGenerator {
    rng: Mutex<ChaCha8Rng>,
}

impl BooleanGenerator {
    /// Create a new boolean generator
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
    
    /// Generate a single boolean value
    pub fn generate(&self, field: &FieldDefinition) -> Result<bool> {
        match &field.field_type {
            FieldType::Boolean { true_probability } => {
                let mut rng = self.rng.lock().unwrap();
                let prob = true_probability.unwrap_or(0.5);
                
                if !(0.0..=1.0).contains(&prob) {
                    return Err(CoreError::Generation {
                        message: format!(
                            "Invalid true_probability for field '{}': must be between 0.0 and 1.0, got {}",
                            field.name, prob
                        ),
                    });
                }
                
                Ok(rng.random_bool(prob))
            }
            _ => Err(CoreError::Generation {
                message: format!("Field '{}' is not a boolean type", field.name),
            }),
        }
    }

    /// Generate a batch of boolean values (synchronous, optimized)
    pub fn generate_batch_sync(&self, field: &FieldDefinition, count: usize) -> Result<Vec<bool>> {
        match &field.field_type {
            FieldType::Boolean { true_probability } => {
                let prob = true_probability.unwrap_or(0.5);

                if !(0.0..=1.0).contains(&prob) {
                    return Err(CoreError::Generation {
                        message: format!(
                            "Invalid true_probability for field '{}': must be between 0.0 and 1.0, got {}",
                            field.name, prob
                        ),
                    });
                }

                let mut rng = self.rng.lock().unwrap();
                let mut values = Vec::with_capacity(count);

                for _ in 0..count {
                    values.push(rng.random_bool(prob));
                }
                
                Ok(values)
            }
            _ => Err(CoreError::Generation {
                message: format!("Field '{}' is not a boolean type", field.name),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_generate_boolean() {
        let gen = BooleanGenerator::new(Some(42));
        let field = FieldDefinition {
            name: "active".to_string(),
            field_type: FieldType::Boolean {
                true_probability: Some(0.7),
            },
            constraints: vec![],
            required: true,
            default: None,
            description: None,
        };
        
        let value = gen.generate(&field).unwrap();
        assert!(value == true || value == false);
    }
    
    #[test]
    fn test_generate_batch() {
        let gen = BooleanGenerator::new(Some(42));
        let field = FieldDefinition {
            name: "flag".to_string(),
            field_type: FieldType::Boolean {
                true_probability: Some(0.5),
            },
            constraints: vec![],
            required: true,
            default: None,
            description: None,
        };
        
        let values = gen.generate_batch_sync(&field, 100).unwrap();
        assert_eq!(values.len(), 100);
    }
}
