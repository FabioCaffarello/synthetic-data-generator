//! Distribution models for intelligent data generation
//!
//! Provides statistical distributions, temporal patterns, and field correlations
//! for config-driven synthetic data generation.

use super::value_objects::DataValue;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Statistical distribution for value generation
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub enum Distribution {
    /// Uniform distribution (default)
    #[default]
    Uniform,
    /// Normal (Gaussian) distribution
    Normal { mean: f64, std_dev: f64 },
    /// Log-normal distribution
    LogNormal { mean: f64, std_dev: f64 },
    /// Exponential distribution
    Exponential { lambda: f64 },
    /// Poisson distribution
    Poisson { lambda: f64 },
    /// Zipf distribution
    Zipf { n: u64, exponent: f64 },
    /// Binomial distribution
    Binomial { n: u64, p: f64 },
    /// Weighted choice from a set of values
    WeightedChoice { weights: Vec<(DataValue, f64)> },
}

/// Temporal pattern for DateTime generation
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub enum TemporalPattern {
    /// Uniform random within range
    #[default]
    Uniform,
    /// Business hours only (9-17, Mon-Fri)
    BusinessHours { timezone: String },
    /// Seasonal pattern with period and amplitude
    Seasonal { period_days: u32, amplitude: f64 },
    /// Linear trend with noise
    Trend { slope: f64, noise: f64 },
    /// Burst pattern - occasional high-frequency events
    Burst {
        probability: f64,
        burst_size_range: (usize, usize),
    },
    /// Different weights per day of week (Mon=0 through Sun=6)
    WeekdayWeighted { weights: [f64; 7] },
}

/// Correlation between two fields
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldCorrelation {
    /// Source field name (must be generated first)
    pub source_field: String,
    /// Target field name (generated based on source)
    pub target_field: String,
    /// Type of correlation
    pub correlation_type: CorrelationType,
}

/// Types of correlations between fields
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CorrelationType {
    /// Linear correlation: target = coefficient * source + noise
    Linear { coefficient: f64, noise: f64 },
    /// Categorical mapping: source value -> weighted target values (discrete)
    Categorical {
        mapping: HashMap<DataValue, Vec<(DataValue, f64)>>,
    },
    /// Categorical distribution: source value -> N(mean, std_dev) sampling
    CategoricalDistribution {
        mapping: HashMap<DataValue, (f64, f64)>,
    },
    /// Derived expression (simple math expressions)
    Derived { expression: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_distribution_default() {
        let dist = Distribution::default();
        assert!(matches!(dist, Distribution::Uniform));
    }

    #[test]
    fn test_temporal_pattern_default() {
        let pattern = TemporalPattern::default();
        assert!(matches!(pattern, TemporalPattern::Uniform));
    }

    #[test]
    fn test_distribution_serialization() {
        let dist = Distribution::Normal {
            mean: 50.0,
            std_dev: 10.0,
        };
        let json = serde_json::to_string(&dist).unwrap();
        let deserialized: Distribution = serde_json::from_str(&json).unwrap();
        match deserialized {
            Distribution::Normal { mean, std_dev } => {
                assert!((mean - 50.0).abs() < f64::EPSILON);
                assert!((std_dev - 10.0).abs() < f64::EPSILON);
            }
            _ => panic!("Expected Normal distribution"),
        }
    }

    #[test]
    fn test_field_correlation_creation() {
        let corr = FieldCorrelation {
            source_field: "category".to_string(),
            target_field: "amount".to_string(),
            correlation_type: CorrelationType::Linear {
                coefficient: 0.8,
                noise: 0.1,
            },
        };
        assert_eq!(corr.source_field, "category");
        assert_eq!(corr.target_field, "amount");
    }

    #[test]
    fn test_categorical_correlation() {
        let mut mapping = HashMap::new();
        mapping.insert(
            DataValue::String("food".to_string()),
            vec![
                (DataValue::Float(45.0), 0.7),
                (DataValue::Float(100.0), 0.3),
            ],
        );

        let corr_type = CorrelationType::Categorical { mapping };
        match &corr_type {
            CorrelationType::Categorical { mapping } => {
                assert!(mapping.contains_key(&DataValue::String("food".to_string())));
            }
            _ => panic!("Expected Categorical"),
        }
    }
}
