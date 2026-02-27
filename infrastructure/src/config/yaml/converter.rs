//! YAML configuration to DataSchema converter
//!
//! Converts YAML GenerationConfig to domain DataSchema structures,
//! including distribution, correlation, and temporal pattern configurations.

use serde_json;
use synthetic_data_core::domain::distributions::{
    CorrelationType, Distribution, FieldCorrelation, TemporalPattern,
};
use synthetic_data_core::domain::value_objects::{
    DefaultStrategy, FieldConstraint, FieldType, JsonSchema as DomainJsonSchema, StringPattern,
    UuidVersion,
};
use synthetic_data_core::{config::*, domain::*, CoreError, Result};

/// Convert YAML GenerationConfig to domain DataSchema
pub fn convert_config_to_schema(yaml_config: &SchemaConfig) -> Result<DataSchema> {
    let version = yaml_config
        .version
        .clone()
        .unwrap_or_else(|| "1.0".to_string());
    let mut schema = DataSchema::new(yaml_config.name.clone(), version);

    // Convert fields
    for field_config in &yaml_config.fields {
        let field_type = convert_field_type(&field_config.field_type)?;

        // Convert constraints
        let mut constraints = Vec::new();
        if let Some(config_constraints) = &field_config.constraints {
            for constraint_config in config_constraints {
                if let Some(constraint) = convert_field_constraint(constraint_config, field_config)?
                {
                    constraints.push(constraint);
                }
            }
        }

        // Handle required constraint
        if field_config.required.unwrap_or(false) {
            constraints.push(FieldConstraint::NotNull);
        }

        let default = field_config
            .default
            .as_ref()
            .map(convert_default_strategy)
            .transpose()?;

        let field_def = FieldDefinition {
            name: field_config.name.clone(),
            field_type,
            constraints,
            required: field_config.required.unwrap_or(false),
            default,
            description: field_config.description.clone(),
        };

        schema.add_field(field_def)?;
    }

    Ok(schema)
}

/// Convert FieldTypeConfig to FieldType
fn convert_field_type(field_type_config: &FieldTypeConfig) -> Result<FieldType> {
    match field_type_config {
        FieldTypeConfig::String {
            min_length,
            max_length,
            pattern,
        } => {
            let pattern = if let Some(p) = pattern {
                convert_string_pattern(p)?
            } else {
                None
            };

            Ok(FieldType::String {
                min_length: *min_length,
                max_length: *max_length,
                pattern,
            })
        }
        FieldTypeConfig::Integer {
            min,
            max,
            distribution: _,
        } => Ok(FieldType::Integer {
            min: *min,
            max: *max,
        }),
        FieldTypeConfig::Float {
            min,
            max,
            precision,
            distribution: _,
        } => Ok(FieldType::Float {
            min: *min,
            max: *max,
            precision: *precision,
        }),
        FieldTypeConfig::Boolean { true_probability } => Ok(FieldType::Boolean {
            true_probability: *true_probability,
        }),
        FieldTypeConfig::DateTime { range, format } => {
            let start = range
                .as_ref()
                .and_then(|r| r.start.as_ref())
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                .map(|dt| dt.with_timezone(&chrono::Utc));
            let end = range
                .as_ref()
                .and_then(|r| r.end.as_ref())
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                .map(|dt| dt.with_timezone(&chrono::Utc));

            Ok(FieldType::DateTime {
                start,
                end,
                format: format.clone(),
            })
        }
        FieldTypeConfig::Uuid { version } => {
            let uuid_version = match version.as_deref().unwrap_or("random") {
                "time_based" | "time-based" => UuidVersion::TimeBased,
                _ => UuidVersion::Random,
            };
            Ok(FieldType::Uuid {
                version: uuid_version,
            })
        }
        FieldTypeConfig::Reference { reference } => {
            // Reference fields will be resolved during generation
            Ok(FieldType::Reference {
                field_name: reference.field.clone(),
                transform: None,
            })
        }
        FieldTypeConfig::Array {
            element_type,
            min_length,
            max_length,
        } => {
            let inner_type = convert_field_type(element_type)?;
            Ok(FieldType::Array {
                element_type: Box::new(inner_type),
                min_length: *min_length,
                max_length: *max_length,
            })
        }
        FieldTypeConfig::Object { fields } => {
            let mut object_fields = Vec::new();
            for obj_field in fields {
                let field_type = convert_field_type(&obj_field.field_type)?;
                object_fields.push(synthetic_data_core::domain::value_objects::ObjectField {
                    name: obj_field.name.clone(),
                    field_type,
                    required: obj_field.required.unwrap_or(false),
                });
            }
            Ok(FieldType::Object {
                fields: object_fields,
            })
        }
        FieldTypeConfig::Json { schema } => Ok(FieldType::Json {
            schema: schema
                .as_ref()
                .map(|s| DomainJsonSchema { schema: s.clone() }),
        }),
    }
}

/// Convert StringPatternConfig to StringPattern
fn convert_string_pattern(pattern_config: &StringPatternConfig) -> Result<Option<StringPattern>> {
    match pattern_config {
        StringPatternConfig::Simple(s) => match s.as_str() {
            "email" => Ok(Some(StringPattern::Email)),
            "username" => Ok(Some(StringPattern::Username)),
            _ => Ok(Some(StringPattern::Custom(s.clone()))),
        },
        StringPatternConfig::Regex { regex } => Ok(Some(StringPattern::Regex(regex.clone()))),
        StringPatternConfig::Template { template } => {
            Ok(Some(StringPattern::Template(template.clone())))
        }
        StringPatternConfig::Enum { values } => Ok(Some(StringPattern::Enum(values.clone()))),
    }
}

/// Convert FieldConstraintConfig to FieldConstraint
fn convert_field_constraint(
    constraint_config: &FieldConstraintConfig,
    _field: &FieldConfig,
) -> Result<Option<FieldConstraint>> {
    match constraint_config {
        FieldConstraintConfig::Simple(s) => match s.as_str() {
            "unique" => Ok(Some(FieldConstraint::Unique)),
            "not_null" | "not-null" => Ok(Some(FieldConstraint::NotNull)),
            _ => Ok(None),
        },
        FieldConstraintConfig::Length { min, max } => Ok(Some(FieldConstraint::Length {
            min: *min,
            max: *max,
        })),
        FieldConstraintConfig::Range { min, max } => Ok(Some(FieldConstraint::Range {
            min: *min,
            max: *max,
        })),
        FieldConstraintConfig::Pattern { pattern } => {
            Ok(Some(FieldConstraint::Pattern(pattern.clone())))
        }
        FieldConstraintConfig::Enum { values } => {
            // Convert JSON values to DataValue
            let data_values: Result<Vec<DataValue>> =
                values.iter().map(json_value_to_data_value).collect();
            Ok(Some(FieldConstraint::Enum(data_values?)))
        }
    }
}

/// Convert serde_json::Value to DataValue
fn json_value_to_data_value(value: &serde_json::Value) -> Result<DataValue> {
    match value {
        serde_json::Value::String(s) => Ok(DataValue::String(s.clone())),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Ok(DataValue::Integer(i))
            } else if let Some(f) = n.as_f64() {
                Ok(DataValue::Float(f))
            } else {
                Err(CoreError::TypeConversion {
                    message: format!("Cannot convert JSON number to DataValue: {}", n),
                })
            }
        }
        serde_json::Value::Bool(b) => Ok(DataValue::Boolean(*b)),
        serde_json::Value::Null => Ok(DataValue::Null),
        serde_json::Value::Array(arr) => {
            let values: Result<Vec<DataValue>> = arr.iter().map(json_value_to_data_value).collect();
            Ok(DataValue::Array(values?))
        }
        serde_json::Value::Object(obj) => {
            let mut map = std::collections::HashMap::new();
            for (k, v) in obj {
                map.insert(k.clone(), json_value_to_data_value(v)?);
            }
            Ok(DataValue::Object(map))
        }
    }
}

/// Convert DistributionConfig to domain Distribution
pub fn convert_distribution(dist_config: &DistributionConfig) -> Result<Distribution> {
    match dist_config.dist_type.as_str() {
        "uniform" => Ok(Distribution::Uniform),
        "normal" | "gaussian" => {
            let mean = dist_config.mean.ok_or_else(|| CoreError::Configuration {
                source: anyhow::anyhow!("Normal distribution requires 'mean' parameter"),
            })?;
            let std_dev = dist_config
                .std_dev
                .ok_or_else(|| CoreError::Configuration {
                    source: anyhow::anyhow!("Normal distribution requires 'std_dev' parameter"),
                })?;
            Ok(Distribution::Normal { mean, std_dev })
        }
        "lognormal" | "log_normal" => {
            let mean = dist_config.mean.ok_or_else(|| CoreError::Configuration {
                source: anyhow::anyhow!("LogNormal distribution requires 'mean' parameter"),
            })?;
            let std_dev = dist_config
                .std_dev
                .ok_or_else(|| CoreError::Configuration {
                    source: anyhow::anyhow!("LogNormal distribution requires 'std_dev' parameter"),
                })?;
            Ok(Distribution::LogNormal { mean, std_dev })
        }
        "exponential" => {
            let lambda = dist_config.lambda.ok_or_else(|| CoreError::Configuration {
                source: anyhow::anyhow!("Exponential distribution requires 'lambda' parameter"),
            })?;
            Ok(Distribution::Exponential { lambda })
        }
        "poisson" => {
            let lambda = dist_config.lambda.ok_or_else(|| CoreError::Configuration {
                source: anyhow::anyhow!("Poisson distribution requires 'lambda' parameter"),
            })?;
            Ok(Distribution::Poisson { lambda })
        }
        "binomial" => {
            let n = dist_config.n.ok_or_else(|| CoreError::Configuration {
                source: anyhow::anyhow!("Binomial distribution requires 'n' parameter"),
            })? as u64;
            let p = dist_config.p.ok_or_else(|| CoreError::Configuration {
                source: anyhow::anyhow!("Binomial distribution requires 'p' parameter"),
            })?;
            Ok(Distribution::Binomial { n, p })
        }
        "zipf" => {
            let n = dist_config.n.ok_or_else(|| CoreError::Configuration {
                source: anyhow::anyhow!("Zipf distribution requires 'n' parameter"),
            })? as u64;
            let exponent = dist_config.p.unwrap_or(1.0);
            Ok(Distribution::Zipf { n, exponent })
        }
        other => Err(CoreError::Configuration {
            source: anyhow::anyhow!("Unknown distribution type: '{}'", other),
        }),
    }
}

/// Convert CorrelationConfig to domain FieldCorrelation
pub fn convert_correlation(corr_config: &CorrelationConfig) -> Result<FieldCorrelation> {
    let correlation_type = match corr_config.correlation_type.as_str() {
        "linear" => {
            let params = corr_config
                .params
                .as_ref()
                .unwrap_or(&serde_json::Value::Null);
            let coefficient = params
                .get("coefficient")
                .and_then(|v| v.as_f64())
                .unwrap_or(1.0);
            let noise = params.get("noise").and_then(|v| v.as_f64()).unwrap_or(0.0);
            CorrelationType::Linear { coefficient, noise }
        }
        "categorical" => {
            let params = corr_config
                .params
                .as_ref()
                .ok_or_else(|| CoreError::Configuration {
                    source: anyhow::anyhow!(
                        "Categorical correlation requires 'params' with 'mapping'"
                    ),
                })?;
            let mapping_value = params
                .get("mapping")
                .ok_or_else(|| CoreError::Configuration {
                    source: anyhow::anyhow!("Categorical correlation requires 'mapping' in params"),
                })?;

            let mut mapping = std::collections::HashMap::new();
            if let Some(obj) = mapping_value.as_object() {
                for (key, val) in obj {
                    let data_key = DataValue::String(key.clone());
                    let mut weighted_values = Vec::new();

                    if let Some(val_obj) = val.as_object() {
                        let mean = val_obj.get("mean").and_then(|v| v.as_f64()).unwrap_or(0.0);
                        let std_dev = val_obj
                            .get("std_dev")
                            .and_then(|v| v.as_f64())
                            .unwrap_or(1.0);
                        weighted_values.push((DataValue::Float(mean), 1.0));
                        weighted_values.push((DataValue::Float(std_dev), 0.0));
                    } else if let Some(arr) = val.as_array() {
                        for item in arr {
                            if let Some(item_obj) = item.as_object() {
                                let value = item_obj
                                    .get("value")
                                    .map(json_value_to_data_value)
                                    .transpose()?
                                    .unwrap_or(DataValue::Null);
                                let weight = item_obj
                                    .get("weight")
                                    .and_then(|v| v.as_f64())
                                    .unwrap_or(1.0);
                                weighted_values.push((value, weight));
                            }
                        }
                    }

                    mapping.insert(data_key, weighted_values);
                }
            }

            CorrelationType::Categorical { mapping }
        }
        "derived" => {
            let params = corr_config
                .params
                .as_ref()
                .unwrap_or(&serde_json::Value::Null);
            let expression = params
                .get("expression")
                .and_then(|v| v.as_str())
                .unwrap_or("source")
                .to_string();
            CorrelationType::Derived { expression }
        }
        other => {
            return Err(CoreError::Configuration {
                source: anyhow::anyhow!("Unknown correlation type: '{}'", other),
            });
        }
    };

    Ok(FieldCorrelation {
        source_field: corr_config.source.clone(),
        target_field: corr_config.target.clone(),
        correlation_type,
    })
}

/// Convert TemporalConfig to domain TemporalPattern
pub fn convert_temporal(temporal_config: &TemporalConfig) -> Result<TemporalPattern> {
    match temporal_config.pattern.as_str() {
        "uniform" => Ok(TemporalPattern::Uniform),
        "business_hours" => {
            let timezone = temporal_config
                .timezone
                .clone()
                .unwrap_or_else(|| "UTC".to_string());
            Ok(TemporalPattern::BusinessHours { timezone })
        }
        "seasonal" => {
            let period_days = temporal_config.period_days.unwrap_or(365);
            let amplitude = temporal_config.amplitude.unwrap_or(0.5);
            Ok(TemporalPattern::Seasonal {
                period_days,
                amplitude,
            })
        }
        "trend" => {
            let slope = temporal_config.slope.unwrap_or(1.0);
            let noise = temporal_config.noise.unwrap_or(0.0);
            Ok(TemporalPattern::Trend { slope, noise })
        }
        "burst" => {
            let probability = temporal_config.probability.unwrap_or(0.1);
            let burst_size_range = temporal_config.burst_size_range.unwrap_or((5, 20));
            Ok(TemporalPattern::Burst {
                probability,
                burst_size_range,
            })
        }
        "weekday_weighted" => {
            let weights_vec = temporal_config
                .weekday_weights
                .clone()
                .unwrap_or_else(|| vec![1.0; 7]);
            let mut weights = [1.0_f64; 7];
            for (i, &w) in weights_vec.iter().enumerate().take(7) {
                weights[i] = w;
            }
            Ok(TemporalPattern::WeekdayWeighted { weights })
        }
        other => Err(CoreError::Configuration {
            source: anyhow::anyhow!("Unknown temporal pattern: '{}'", other),
        }),
    }
}

/// Convert all correlations from a SchemaConfig
pub fn convert_correlations(schema_config: &SchemaConfig) -> Result<Vec<FieldCorrelation>> {
    match &schema_config.correlations {
        Some(configs) => configs.iter().map(convert_correlation).collect(),
        None => Ok(Vec::new()),
    }
}

/// Extract distribution config for a specific field if present
pub fn get_field_distribution(field_config: &FieldConfig) -> Result<Option<Distribution>> {
    match &field_config.field_type {
        FieldTypeConfig::Integer { distribution, .. }
        | FieldTypeConfig::Float { distribution, .. } => match distribution {
            Some(dist_config) => Ok(Some(convert_distribution(dist_config)?)),
            None => Ok(None),
        },
        _ => Ok(None),
    }
}

/// Convert DefaultStrategyConfig to domain DefaultStrategy
fn convert_default_strategy(config: &DefaultStrategyConfig) -> Result<DefaultStrategy> {
    match config {
        DefaultStrategyConfig::Static(value) => {
            let data_value = json_value_to_data_value(value)?;
            Ok(DefaultStrategy::Static(data_value))
        }
        DefaultStrategyConfig::Strategy(name) => match name.as_str() {
            "generate" => Ok(DefaultStrategy::Generate),
            "current_timestamp" | "now" => Ok(DefaultStrategy::CurrentTimestamp),
            other => Err(CoreError::Configuration {
                source: anyhow::anyhow!("Unknown default strategy: '{}'", other),
            }),
        },
        DefaultStrategyConfig::Counter { start, step } => Ok(DefaultStrategy::Counter {
            start: *start,
            step: *step,
        }),
        DefaultStrategyConfig::FieldReference { field } => {
            Ok(DefaultStrategy::FieldReference(field.clone()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_convert_string_field() {
        let field_config = FieldConfig {
            name: "email".to_string(),
            field_type: FieldTypeConfig::String {
                min_length: Some(5),
                max_length: Some(100),
                pattern: Some(StringPatternConfig::Simple("email".to_string())),
            },
            required: Some(true),
            constraints: None,
            default: None,
            description: Some("Email address".to_string()),
        };

        let field_type = convert_field_type(&field_config.field_type).unwrap();
        match field_type {
            FieldType::String { pattern, .. } => {
                assert!(matches!(pattern, Some(StringPattern::Email)));
            }
            _ => panic!("Expected String type"),
        }
    }

    #[test]
    fn test_convert_normal_distribution() {
        let dist_config = DistributionConfig {
            dist_type: "normal".to_string(),
            mean: Some(100.0),
            std_dev: Some(15.0),
            min: None,
            max: None,
            lambda: None,
            n: None,
            p: None,
        };

        let dist = convert_distribution(&dist_config).unwrap();
        match dist {
            Distribution::Normal { mean, std_dev } => {
                assert_eq!(mean, 100.0);
                assert_eq!(std_dev, 15.0);
            }
            _ => panic!("Expected Normal distribution"),
        }
    }

    #[test]
    fn test_convert_exponential_distribution() {
        let dist_config = DistributionConfig {
            dist_type: "exponential".to_string(),
            mean: None,
            std_dev: None,
            min: None,
            max: None,
            lambda: Some(2.0),
            n: None,
            p: None,
        };

        let dist = convert_distribution(&dist_config).unwrap();
        assert!(matches!(dist, Distribution::Exponential { lambda } if lambda == 2.0));
    }

    #[test]
    fn test_convert_binomial_distribution() {
        let dist_config = DistributionConfig {
            dist_type: "binomial".to_string(),
            mean: None,
            std_dev: None,
            min: None,
            max: None,
            lambda: None,
            n: Some(10),
            p: Some(0.5),
        };

        let dist = convert_distribution(&dist_config).unwrap();
        match dist {
            Distribution::Binomial { n, p } => {
                assert_eq!(n, 10);
                assert_eq!(p, 0.5);
            }
            _ => panic!("Expected Binomial distribution"),
        }
    }

    #[test]
    fn test_convert_linear_correlation() {
        let corr_config = CorrelationConfig {
            source: "height".to_string(),
            target: "weight".to_string(),
            correlation_type: "linear".to_string(),
            params: Some(serde_json::json!({
                "coefficient": 0.8,
                "noise": 0.1
            })),
        };

        let corr = convert_correlation(&corr_config).unwrap();
        assert_eq!(corr.source_field, "height");
        assert_eq!(corr.target_field, "weight");
        match corr.correlation_type {
            CorrelationType::Linear { coefficient, noise } => {
                assert_eq!(coefficient, 0.8);
                assert_eq!(noise, 0.1);
            }
            _ => panic!("Expected Linear correlation"),
        }
    }

    #[test]
    fn test_convert_temporal_business_hours() {
        let temporal_config = TemporalConfig {
            pattern: "business_hours".to_string(),
            timezone: Some("America/Sao_Paulo".to_string()),
            period_days: None,
            amplitude: None,
            slope: None,
            noise: None,
            probability: None,
            burst_size_range: None,
            weekday_weights: None,
        };

        let pattern = convert_temporal(&temporal_config).unwrap();
        match pattern {
            TemporalPattern::BusinessHours { timezone } => {
                assert_eq!(timezone, "America/Sao_Paulo");
            }
            _ => panic!("Expected BusinessHours pattern"),
        }
    }

    #[test]
    fn test_get_field_distribution() {
        let field_config = FieldConfig {
            name: "amount".to_string(),
            field_type: FieldTypeConfig::Float {
                min: Some(0.01),
                max: Some(10000.0),
                precision: Some(2),
                distribution: Some(DistributionConfig {
                    dist_type: "lognormal".to_string(),
                    mean: Some(4.0),
                    std_dev: Some(1.5),
                    min: None,
                    max: None,
                    lambda: None,
                    n: None,
                    p: None,
                }),
            },
            required: Some(true),
            constraints: None,
            default: None,
            description: None,
        };

        let dist = get_field_distribution(&field_config).unwrap();
        assert!(dist.is_some());
        match dist.unwrap() {
            Distribution::LogNormal { mean, std_dev } => {
                assert_eq!(mean, 4.0);
                assert_eq!(std_dev, 1.5);
            }
            _ => panic!("Expected LogNormal distribution"),
        }
    }
}
