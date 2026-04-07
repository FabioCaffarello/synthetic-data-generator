//! Correlation engine for generating correlated field values
//!
//! Implements field-to-field correlations using topological sort for
//! dependency ordering and two-pass generation.

use super::distribution::DistributionSampler;
use std::collections::{HashMap, HashSet, VecDeque};
use synthetic_data_core::domain::distributions::{CorrelationType, FieldCorrelation};
use synthetic_data_core::domain::value_objects::DataValue;
use synthetic_data_core::{CoreError, Result};

/// Engine that applies correlation rules between fields
pub struct CorrelationEngine {
    correlations: Vec<FieldCorrelation>,
    sampler: DistributionSampler,
}

impl CorrelationEngine {
    /// Create a new correlation engine
    pub fn new(correlations: Vec<FieldCorrelation>, seed: Option<u64>) -> Self {
        Self {
            correlations,
            sampler: DistributionSampler::new(seed),
        }
    }

    /// Determine field generation order using topological sort
    /// Returns (independent_fields, dependent_fields_in_order)
    pub fn generation_order(&self, all_fields: &[String]) -> Result<(Vec<String>, Vec<String>)> {
        let target_fields: HashSet<&str> = self
            .correlations
            .iter()
            .map(|c| c.target_field.as_str())
            .collect();

        let mut independent = Vec::new();
        let mut dependent_set = HashSet::new();

        for field in all_fields {
            if target_fields.contains(field.as_str()) {
                dependent_set.insert(field.clone());
            } else {
                independent.push(field.clone());
            }
        }

        // Topological sort of dependent fields
        let dependent = self.topological_sort(&dependent_set)?;

        Ok((independent, dependent))
    }

    /// Topological sort of dependent fields based on correlation dependencies
    fn topological_sort(&self, dependent_fields: &HashSet<String>) -> Result<Vec<String>> {
        // Build adjacency list and in-degree counts
        let mut in_degree: HashMap<&str, usize> = HashMap::new();
        let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();

        for field in dependent_fields {
            in_degree.entry(field.as_str()).or_insert(0);
        }

        for corr in &self.correlations {
            if dependent_fields.contains(&corr.target_field) {
                // Only count in-degree from other dependent fields (not independent sources)
                if dependent_fields.contains(&corr.source_field) {
                    *in_degree.entry(corr.target_field.as_str()).or_insert(0) += 1;
                    adj.entry(corr.source_field.as_str())
                        .or_default()
                        .push(corr.target_field.as_str());
                }
                // If source is independent, the dependency is already satisfied
            }
        }

        // BFS (Kahn's algorithm)
        // Sort zero-in-degree fields by name for deterministic ordering.
        // HashMap iteration is non-deterministic; without sorting, fields at
        // the same topological level would be processed in arbitrary order,
        // producing different RNG draw sequences across runs.
        let mut queue: VecDeque<&str> = VecDeque::new();
        let mut zero_degree: Vec<&str> = in_degree
            .iter()
            .filter(|(_, &d)| d == 0)
            .map(|(&f, _)| f)
            .collect();
        zero_degree.sort();
        for field in zero_degree {
            queue.push_back(field);
        }

        let mut result = Vec::new();
        while let Some(field) = queue.pop_front() {
            if dependent_fields.contains(field) {
                result.push(field.to_string());
            }
            if let Some(neighbors) = adj.get(field) {
                for &neighbor in neighbors {
                    if let Some(degree) = in_degree.get_mut(neighbor) {
                        *degree -= 1;
                        if *degree == 0 {
                            queue.push_back(neighbor);
                        }
                    }
                }
            }
        }

        if result.len() != dependent_fields.len() {
            return Err(CoreError::Generation {
                message: "Circular dependency in field correlations".to_string(),
            });
        }

        Ok(result)
    }

    /// Apply correlation to generate a target field value based on source value
    pub fn apply_correlation(
        &self,
        source_field: &str,
        target_field: &str,
        source_value: &DataValue,
    ) -> Result<Option<DataValue>> {
        let correlation = self
            .correlations
            .iter()
            .find(|c| c.source_field == source_field && c.target_field == target_field);

        let correlation = match correlation {
            Some(c) => c,
            None => return Ok(None),
        };

        match &correlation.correlation_type {
            CorrelationType::Linear { coefficient, noise } => {
                let source_f64 = match source_value {
                    DataValue::Integer(i) => *i as f64,
                    DataValue::Float(f) => *f,
                    _ => {
                        return Err(CoreError::Generation {
                            message: format!(
                                "Linear correlation requires numeric source, got {:?}",
                                source_value.type_name()
                            ),
                        })
                    }
                };
                let noise_val = self.sampler.sample_f64(
                    &synthetic_data_core::domain::distributions::Distribution::Normal {
                        mean: 0.0,
                        std_dev: *noise,
                    },
                )?;
                let result = source_f64 * coefficient + noise_val;
                Ok(Some(DataValue::Float(result)))
            }
            CorrelationType::Categorical { mapping } => {
                if let Some(choices) = mapping.get(source_value) {
                    let value = self.sampler.sample_weighted_value(choices)?;
                    Ok(Some(value))
                } else {
                    // No mapping for this source value, return None
                    Ok(None)
                }
            }
            CorrelationType::CategoricalDistribution { mapping } => {
                if let Some(&(mean, std_dev)) = mapping.get(source_value) {
                    let value = self.sampler.sample_f64(
                        &synthetic_data_core::domain::distributions::Distribution::Normal {
                            mean,
                            std_dev,
                        },
                    )?;
                    Ok(Some(DataValue::Float(value)))
                } else {
                    Ok(None)
                }
            }
            CorrelationType::Derived { expression } => {
                // Simple expression evaluator: supports "source * N + M" patterns
                let source_f64 = match source_value {
                    DataValue::Integer(i) => *i as f64,
                    DataValue::Float(f) => *f,
                    _ => return Ok(None),
                };
                let result = evaluate_simple_expression(expression, source_f64)?;
                Ok(Some(DataValue::Float(result)))
            }
        }
    }

    /// Get all correlations where the given field is a target
    pub fn get_correlations_for_target(&self, target_field: &str) -> Vec<&FieldCorrelation> {
        self.correlations
            .iter()
            .filter(|c| c.target_field == target_field)
            .collect()
    }

    /// Check if a field has correlations (is a target)
    pub fn is_correlated_target(&self, field: &str) -> bool {
        self.correlations.iter().any(|c| c.target_field == field)
    }
}

/// Simple expression evaluator for derived correlations
/// Supports: "source", "source * N", "source + N", "source - N", "source / N"
fn evaluate_simple_expression(expr: &str, source: f64) -> Result<f64> {
    let expr = expr.trim().replace("source", &source.to_string());

    // Try to parse as a simple arithmetic expression
    // This is intentionally simple - complex expressions need a proper parser
    let parts: Vec<&str> = expr.split_whitespace().collect();

    if parts.len() == 1 {
        parts[0].parse::<f64>().map_err(|_| CoreError::Generation {
            message: format!("Cannot evaluate expression: {}", expr),
        })
    } else if parts.len() == 3 {
        let left: f64 = parts[0].parse().map_err(|_| CoreError::Generation {
            message: format!("Cannot parse left operand in: {}", expr),
        })?;
        let right: f64 = parts[2].parse().map_err(|_| CoreError::Generation {
            message: format!("Cannot parse right operand in: {}", expr),
        })?;

        match parts[1] {
            "+" => Ok(left + right),
            "-" => Ok(left - right),
            "*" => Ok(left * right),
            "/" => {
                if right == 0.0 {
                    Err(CoreError::Generation {
                        message: "Division by zero in expression".to_string(),
                    })
                } else {
                    Ok(left / right)
                }
            }
            op => Err(CoreError::Generation {
                message: format!("Unknown operator '{}' in expression", op),
            }),
        }
    } else {
        Err(CoreError::Generation {
            message: format!("Cannot evaluate complex expression: {}", expr),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generation_order() {
        let correlations = vec![FieldCorrelation {
            source_field: "category".to_string(),
            target_field: "amount".to_string(),
            correlation_type: CorrelationType::Linear {
                coefficient: 1.0,
                noise: 0.0,
            },
        }];

        let engine = CorrelationEngine::new(correlations, Some(42));
        let fields = vec![
            "id".to_string(),
            "category".to_string(),
            "amount".to_string(),
        ];
        let (independent, dependent) = engine.generation_order(&fields).unwrap();

        assert!(independent.contains(&"id".to_string()));
        assert!(independent.contains(&"category".to_string()));
        assert_eq!(dependent, vec!["amount".to_string()]);
    }

    #[test]
    fn test_linear_correlation() {
        let correlations = vec![FieldCorrelation {
            source_field: "x".to_string(),
            target_field: "y".to_string(),
            correlation_type: CorrelationType::Linear {
                coefficient: 2.0,
                noise: 0.0,
            },
        }];

        let engine = CorrelationEngine::new(correlations, Some(42));
        let result = engine
            .apply_correlation("x", "y", &DataValue::Float(5.0))
            .unwrap();

        match result {
            Some(DataValue::Float(v)) => assert!((v - 10.0).abs() < 0.01),
            _ => panic!("Expected Float result"),
        }
    }

    #[test]
    fn test_categorical_correlation() {
        let mut mapping = HashMap::new();
        mapping.insert(
            DataValue::String("food".to_string()),
            vec![(DataValue::Float(45.0), 1.0)],
        );

        let correlations = vec![FieldCorrelation {
            source_field: "category".to_string(),
            target_field: "amount".to_string(),
            correlation_type: CorrelationType::Categorical { mapping },
        }];

        let engine = CorrelationEngine::new(correlations, Some(42));
        let result = engine
            .apply_correlation("category", "amount", &DataValue::String("food".to_string()))
            .unwrap();

        match result {
            Some(DataValue::Float(v)) => assert!((v - 45.0).abs() < f64::EPSILON),
            _ => panic!("Expected Float result"),
        }
    }

    #[test]
    fn test_simple_expression() {
        let result = evaluate_simple_expression("source * 2", 5.0).unwrap();
        assert!((result - 10.0).abs() < f64::EPSILON);

        let result = evaluate_simple_expression("source + 3", 5.0).unwrap();
        assert!((result - 8.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_circular_dependency_detection() {
        let correlations = vec![
            FieldCorrelation {
                source_field: "a".to_string(),
                target_field: "b".to_string(),
                correlation_type: CorrelationType::Linear {
                    coefficient: 1.0,
                    noise: 0.0,
                },
            },
            FieldCorrelation {
                source_field: "b".to_string(),
                target_field: "a".to_string(),
                correlation_type: CorrelationType::Linear {
                    coefficient: 1.0,
                    noise: 0.0,
                },
            },
        ];

        let engine = CorrelationEngine::new(correlations, Some(42));
        let fields = vec!["a".to_string(), "b".to_string()];
        let result = engine.generation_order(&fields);
        assert!(result.is_err());
    }

    #[test]
    fn test_categorical_distribution_samples_from_normal() {
        let mut mapping = HashMap::new();
        mapping.insert(DataValue::String("food".to_string()), (100.0, 10.0));

        let correlations = vec![FieldCorrelation {
            source_field: "category".to_string(),
            target_field: "amount".to_string(),
            correlation_type: CorrelationType::CategoricalDistribution { mapping },
        }];

        let engine = CorrelationEngine::new(correlations, Some(42));

        // Sample multiple times and verify spread (not all identical)
        let mut values = Vec::new();
        for _ in 0..50 {
            let result = engine
                .apply_correlation("category", "amount", &DataValue::String("food".to_string()))
                .unwrap();
            if let Some(DataValue::Float(v)) = result {
                values.push(v);
            }
        }

        assert_eq!(values.len(), 50);
        // Values should not all be identical (distribution sampling)
        let first = values[0];
        let has_variation = values.iter().any(|v| (*v - first).abs() > f64::EPSILON);
        assert!(
            has_variation,
            "CategoricalDistribution should produce varied values"
        );

        // Mean should be near 100.0
        let mean: f64 = values.iter().sum::<f64>() / values.len() as f64;
        assert!(
            (mean - 100.0).abs() < 30.0,
            "Mean {mean} should be near 100.0"
        );
    }

    #[test]
    fn test_categorical_distribution_unmapped_returns_none() {
        let mut mapping = HashMap::new();
        mapping.insert(DataValue::String("food".to_string()), (100.0, 10.0));

        let correlations = vec![FieldCorrelation {
            source_field: "category".to_string(),
            target_field: "amount".to_string(),
            correlation_type: CorrelationType::CategoricalDistribution { mapping },
        }];

        let engine = CorrelationEngine::new(correlations, Some(42));
        let result = engine
            .apply_correlation(
                "category",
                "amount",
                &DataValue::String("unknown".to_string()),
            )
            .unwrap();
        assert!(result.is_none());
    }
}
