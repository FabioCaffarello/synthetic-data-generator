//! YAML configuration validator
//!
//! Provides comprehensive validation of YAML configuration files with clear error messages.

use std::collections::HashSet;
use synthetic_data_core::{config::GenerationConfig, CoreError, Result};

/// Validate a configuration with detailed error messages
pub fn validate_config(config: &GenerationConfig) -> Result<()> {
    let mut errors = Vec::new();

    // Validate version
    if config.version.is_empty() {
        errors.push("Configuration version cannot be empty".to_string());
    }

    // Validate generation settings
    if config.generation.row_count == 0 {
        errors.push("Generation row_count must be greater than 0".to_string());
    }

    if let Some(batch_size) = config.generation.batch_size {
        if batch_size == 0 {
            errors.push("Generation batch_size must be greater than 0".to_string());
        }
    }

    if let Some(parallelism) = &config.generation.parallelism {
        if parallelism.enabled {
            if let Some(threads) = parallelism.threads {
                if threads == 0 {
                    errors.push("Parallelism threads must be greater than 0".to_string());
                }
            }
        }
    }

    // Validate schemas
    if config.schemas.is_empty() {
        errors.push("At least one schema must be defined".to_string());
    }

    // Check for duplicate schema names
    let mut schema_names = HashSet::new();
    for schema in &config.schemas {
        if !schema_names.insert(&schema.name) {
            errors.push(format!("Duplicate schema name: '{}'", schema.name));
        }
    }

    // Validate each schema
    for schema in &config.schemas {
        if let Err(e) = validate_schema(schema, &schema_names) {
            errors.push(format!("Schema '{}': {}", schema.name, e));
        }
    }

    // Validate dependencies
    if let Err(e) = validate_dependencies(config) {
        errors.push(e.to_string());
    }

    // Validate export configuration
    if let Some(export) = &config.export {
        if let Err(e) = validate_export(export) {
            errors.push(format!("Export configuration: {}", e));
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(CoreError::Validation {
            message: format!(
                "Configuration validation failed:\n  - {}",
                errors.join("\n  - ")
            ),
        })
    }
}

/// Validate a single schema
fn validate_schema(
    schema: &synthetic_data_core::config::SchemaConfig,
    all_schema_names: &HashSet<&String>,
) -> Result<()> {
    if schema.name.is_empty() {
        return Err(CoreError::Validation {
            message: "Schema name cannot be empty".to_string(),
        });
    }

    if schema.fields.is_empty() {
        return Err(CoreError::Validation {
            message: "Schema must have at least one field".to_string(),
        });
    }

    // Check for duplicate field names
    let mut field_names = HashSet::new();
    for field in &schema.fields {
        if !field_names.insert(&field.name) {
            return Err(CoreError::Validation {
                message: format!("Duplicate field name: '{}'", field.name),
            });
        }
    }

    // Validate dependencies
    if let Some(deps) = &schema.dependencies {
        for dep in deps {
            if !all_schema_names.contains(&dep.schema) {
                return Err(CoreError::Validation {
                    message: format!(
                        "Dependency references non-existent schema: '{}'",
                        dep.schema
                    ),
                });
            }
        }
    }

    // Validate fields
    for field in &schema.fields {
        if let Err(e) = validate_field(field) {
            return Err(CoreError::Validation {
                message: format!("Field '{}': {}", field.name, e),
            });
        }
    }

    Ok(())
}

/// Validate a field configuration
fn validate_field(field: &synthetic_data_core::config::FieldConfig) -> Result<()> {
    if field.name.is_empty() {
        return Err(CoreError::Validation {
            message: "Field name cannot be empty".to_string(),
        });
    }

    // Validate field type specific constraints
    match &field.field_type {
        synthetic_data_core::config::FieldTypeConfig::Integer { min, max, .. } => {
            if let (Some(min_val), Some(max_val)) = (min, max) {
                if min_val > max_val {
                    return Err(CoreError::Validation {
                        message: format!(
                            "Field '{}': min ({}) must be <= max ({})",
                            field.name, min_val, max_val
                        ),
                    });
                }
            }
        }
        synthetic_data_core::config::FieldTypeConfig::Float { min, max, .. } => {
            if let (Some(min_val), Some(max_val)) = (min, max) {
                if min_val > max_val {
                    return Err(CoreError::Validation {
                        message: format!(
                            "Field '{}': min ({}) must be <= max ({})",
                            field.name, min_val, max_val
                        ),
                    });
                }
            }
        }
        synthetic_data_core::config::FieldTypeConfig::String {
            min_length,
            max_length,
            ..
        } => {
            if let (Some(min_len), Some(max_len)) = (min_length, max_length) {
                if min_len > max_len {
                    return Err(CoreError::Validation {
                        message: format!(
                            "Field '{}': min_length ({}) must be <= max_length ({})",
                            field.name, min_len, max_len
                        ),
                    });
                }
            }
        }
        synthetic_data_core::config::FieldTypeConfig::Boolean {
            true_probability: Some(prob),
        } => {
            if !(0.0..=1.0).contains(prob) {
                return Err(CoreError::Validation {
                    message: format!(
                        "Field '{}': true_probability must be between 0.0 and 1.0",
                        field.name
                    ),
                });
            }
        }
        synthetic_data_core::config::FieldTypeConfig::Boolean {
            true_probability: None,
        } => {}
        synthetic_data_core::config::FieldTypeConfig::Array {
            min_length,
            max_length,
            ..
        } => {
            if let (Some(min_len), Some(max_len)) = (min_length, max_length) {
                if min_len > max_len {
                    return Err(CoreError::Validation {
                        message: format!(
                            "Field '{}': min_length ({}) must be <= max_length ({})",
                            field.name, min_len, max_len
                        ),
                    });
                }
            }
        }
        _ => {}
    }

    Ok(())
}

/// Validate dependencies between schemas
fn validate_dependencies(config: &GenerationConfig) -> Result<String> {
    let schema_names: HashSet<&String> = config.schemas.iter().map(|s| &s.name).collect();

    for schema in &config.schemas {
        if let Some(deps) = &schema.dependencies {
            for dep in deps {
                if !schema_names.contains(&dep.schema) {
                    return Err(CoreError::Validation {
                        message: format!(
                            "Schema '{}' depends on non-existent schema '{}'",
                            schema.name, dep.schema
                        ),
                    });
                }
            }
        }
    }

    Ok(String::new())
}

/// Validate export configuration
fn validate_export(export: &synthetic_data_core::config::ExportConfig) -> Result<()> {
    let valid_formats = ["json", "parquet", "avro", "csv", "delta"];
    if !valid_formats.contains(&export.format.as_str()) {
        return Err(CoreError::Validation {
            message: format!(
                "Invalid export format '{}'. Must be one of: {}",
                export.format,
                valid_formats.join(", ")
            ),
        });
    }

    if export.output.path.is_empty() {
        return Err(CoreError::Validation {
            message: "Export output path cannot be empty".to_string(),
        });
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_config_success() {
        let config = GenerationConfig {
            version: "1.0".to_string(),
            metadata: None,
            generation: synthetic_data_core::config::GenerationSettings {
                row_count: 1000,
                ..Default::default()
            },
            schemas: vec![synthetic_data_core::config::SchemaConfig {
                name: "test".to_string(),
                version: None,
                fields: vec![synthetic_data_core::config::FieldConfig {
                    name: "id".to_string(),
                    field_type: synthetic_data_core::config::FieldTypeConfig::Uuid {
                        version: None,
                    },
                    required: None,
                    constraints: None,
                    default: None,
                    description: None,
                }],
                dependencies: None,
                constraints: None,
                correlations: None,
                temporal: None,
                quality_profile: None,
            }],
            export: None,
            validation: None,
            integration: None,
            plugins: None,
        };

        assert!(validate_config(&config).is_ok());
    }

    #[test]
    fn test_validate_config_empty_schemas() {
        let config = GenerationConfig {
            version: "1.0".to_string(),
            metadata: None,
            generation: synthetic_data_core::config::GenerationSettings {
                row_count: 1000,
                ..Default::default()
            },
            schemas: vec![],
            export: None,
            validation: None,
            integration: None,
            plugins: None,
        };

        assert!(validate_config(&config).is_err());
    }
}
