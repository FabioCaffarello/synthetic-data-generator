//! Reference resolver for cross-field and cross-schema references
//!
//! Resolves FieldType::Reference by looking up values from previously generated data.

use rand::Rng;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use std::collections::HashMap;
use std::sync::Mutex;
use synthetic_data_core::domain::value_objects::{DataValue, MathOperation, ValueTransform};
use synthetic_data_core::{CoreError, Result};

/// Resolves reference fields by looking up values in generated data
pub struct ReferenceResolver {
    rng: Mutex<ChaCha8Rng>,
    /// Cached generated values per schema per field for cross-schema references
    dataset_cache: Mutex<HashMap<String, Vec<DataValue>>>,
}

impl ReferenceResolver {
    /// Create a new reference resolver
    pub fn new(seed: Option<u64>) -> Self {
        let rng = if let Some(s) = seed {
            ChaCha8Rng::seed_from_u64(s)
        } else {
            ChaCha8Rng::seed_from_u64(rand::random())
        };

        Self {
            rng: Mutex::new(rng),
            dataset_cache: Mutex::new(HashMap::new()),
        }
    }

    /// Register generated values for a field (for cross-schema references)
    pub fn register_field_values(
        &self,
        schema_name: &str,
        field_name: &str,
        values: Vec<DataValue>,
    ) {
        let key = format!("{}.{}", schema_name, field_name);
        let mut cache = self.dataset_cache.lock().unwrap();
        cache.insert(key, values);
    }

    /// Resolve a reference to another field within the same row
    pub fn resolve_same_row(
        &self,
        field_name: &str,
        transform: Option<&ValueTransform>,
        row_values: &HashMap<String, DataValue>,
    ) -> Result<DataValue> {
        let source_value = row_values
            .get(field_name)
            .ok_or_else(|| CoreError::Generation {
                message: format!("Referenced field '{}' not found in current row", field_name),
            })?;

        if let Some(transform) = transform {
            self.apply_transform(source_value, transform)
        } else {
            Ok(source_value.clone())
        }
    }

    /// Resolve a cross-schema reference by picking a random value from cached data
    pub fn resolve_cross_schema(&self, schema_name: &str, field_name: &str) -> Result<DataValue> {
        let key = format!("{}.{}", schema_name, field_name);
        let cache = self.dataset_cache.lock().unwrap();

        let values = cache.get(&key).ok_or_else(|| CoreError::Generation {
            message: format!(
                "No cached data for {}.{} - generate referenced schema first",
                schema_name, field_name
            ),
        })?;

        if values.is_empty() {
            return Err(CoreError::Generation {
                message: format!(
                    "Referenced field {}.{} has no values",
                    schema_name, field_name
                ),
            });
        }

        let mut rng = self.rng.lock().unwrap();
        let idx = rng.random_range(0..values.len());
        Ok(values[idx].clone())
    }

    /// Apply a value transformation
    fn apply_transform(&self, value: &DataValue, transform: &ValueTransform) -> Result<DataValue> {
        match transform {
            ValueTransform::ToUppercase => {
                if let DataValue::String(s) = value {
                    Ok(DataValue::String(s.to_uppercase()))
                } else {
                    Ok(value.clone())
                }
            }
            ValueTransform::ToLowercase => {
                if let DataValue::String(s) = value {
                    Ok(DataValue::String(s.to_lowercase()))
                } else {
                    Ok(value.clone())
                }
            }
            ValueTransform::AddPrefix(prefix) => Ok(DataValue::String(format!(
                "{}{}",
                prefix,
                value.to_string_value()
            ))),
            ValueTransform::AddSuffix(suffix) => Ok(DataValue::String(format!(
                "{}{}",
                value.to_string_value(),
                suffix
            ))),
            ValueTransform::Math(op) => {
                let num = match value {
                    DataValue::Integer(i) => *i as f64,
                    DataValue::Float(f) => *f,
                    _ => {
                        return Err(CoreError::Generation {
                            message: "Math transform requires numeric value".to_string(),
                        })
                    }
                };

                let result = match op {
                    MathOperation::Add(n) => num + n,
                    MathOperation::Subtract(n) => num - n,
                    MathOperation::Multiply(n) => num * n,
                    MathOperation::Divide(n) => {
                        if *n == 0.0 {
                            return Err(CoreError::Generation {
                                message: "Division by zero".to_string(),
                            });
                        }
                        num / n
                    }
                };

                Ok(DataValue::Float(result))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_same_row() {
        let resolver = ReferenceResolver::new(Some(42));
        let mut row = HashMap::new();
        row.insert("name".to_string(), DataValue::String("John".to_string()));

        let result = resolver.resolve_same_row("name", None, &row).unwrap();
        assert_eq!(result, DataValue::String("John".to_string()));
    }

    #[test]
    fn test_resolve_with_transform() {
        let resolver = ReferenceResolver::new(Some(42));
        let mut row = HashMap::new();
        row.insert("name".to_string(), DataValue::String("John".to_string()));

        let result = resolver
            .resolve_same_row("name", Some(&ValueTransform::ToUppercase), &row)
            .unwrap();
        assert_eq!(result, DataValue::String("JOHN".to_string()));
    }

    #[test]
    fn test_cross_schema_reference() {
        let resolver = ReferenceResolver::new(Some(42));
        resolver.register_field_values(
            "users",
            "id",
            vec![
                DataValue::Integer(1),
                DataValue::Integer(2),
                DataValue::Integer(3),
            ],
        );

        let result = resolver.resolve_cross_schema("users", "id").unwrap();
        match result {
            DataValue::Integer(v) => assert!((1..=3).contains(&v)),
            _ => panic!("Expected Integer"),
        }
    }

    #[test]
    fn test_math_transform() {
        let resolver = ReferenceResolver::new(Some(42));
        let mut row = HashMap::new();
        row.insert("price".to_string(), DataValue::Float(100.0));

        let result = resolver
            .resolve_same_row(
                "price",
                Some(&ValueTransform::Math(MathOperation::Multiply(1.1))),
                &row,
            )
            .unwrap();

        match result {
            DataValue::Float(v) => assert!((v - 110.0).abs() < 1e-10),
            _ => panic!("Expected Float"),
        }
    }
}
