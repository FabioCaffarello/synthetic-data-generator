//! JSON Schema validator
//!
//! Validates data against JSON Schema using the jsonschema crate.

use synthetic_data_core::{domain::*, CoreError, Result};
use serde_json::{json, Value as JsonValue};
use jsonschema::{JSONSchema, Draft};

/// Validate a DataRow against a JSON Schema
pub fn validate_row_against_schema(
    row: &DataRow,
    schema: &DataSchema,
    json_schema: &JSONSchema,
    ctx: &GenerationContext,
) -> Result<()> {
    // Convert DataRow to JSON value
    let json_value = row_to_json_value(row, schema, ctx)?;
    
    // Validate against JSON Schema
    if let Err(errors) = json_schema.validate(&json_value) {
        let error_messages: Vec<String> = errors
            .map(|e| format!("{}: {}", e.instance_path, e))
            .collect();
        
        return Err(CoreError::Validation {
            message: format!(
                "Row validation failed against JSON Schema:\n  - {}",
                error_messages.join("\n  - ")
            ),
        });
    }
    
    Ok(())
}

/// Validate a DataValue against JSON Schema (for a single field)
pub fn validate_value_against_schema(
    value: &DataValue,
    field_schema: &JSONSchema,
) -> Result<()> {
    let json_value = data_value_to_json_value(value);
    
    if let Err(errors) = field_schema.validate(&json_value) {
        let error_messages: Vec<String> = errors
            .map(|e| format!("{}: {}", e.instance_path, e))
            .collect();
        
        return Err(CoreError::Validation {
            message: format!(
                "Value validation failed:\n  - {}",
                error_messages.join("\n  - ")
            ),
        });
    }
    
    Ok(())
}

/// Convert DataRow to JSON value
fn row_to_json_value(
    row: &DataRow,
    schema: &DataSchema,
    ctx: &GenerationContext,
) -> Result<JsonValue> {
    let mut obj = serde_json::Map::new();
    
    // Add row metadata
    obj.insert("id".to_string(), json!(row.id.to_string()));
    obj.insert("sequence".to_string(), json!(row.sequence));
    obj.insert("generated_at".to_string(), json!(row.generated_at.to_rfc3339()));
    
    // Add field values
    let fields_map = row.fields.to_vec(Some(&ctx.field_names));
    for (field_name, value) in fields_map {
        obj.insert(field_name.clone(), data_value_to_json_value(value));
    }
    
    Ok(JsonValue::Object(obj))
}

/// Convert DataValue to JSON value
fn data_value_to_json_value(value: &DataValue) -> JsonValue {
    match value {
        DataValue::String(s) => json!(s),
        DataValue::Integer(i) => json!(*i),
        DataValue::Float(f) => json!(*f),
        DataValue::Boolean(b) => json!(*b),
        DataValue::Null => json!(null),
        DataValue::DateTime(dt) => json!(dt.to_rfc3339()),
        DataValue::Uuid(u) => json!(u.to_string()),
        DataValue::Json(j) => j.clone(),
        DataValue::Array(arr) => {
            json!(arr.iter().map(data_value_to_json_value).collect::<Vec<_>>())
        }
        DataValue::Object(obj) => {
            let mut map = serde_json::Map::new();
            for (k, v) in obj {
                map.insert(k.clone(), data_value_to_json_value(v));
            }
            json!(map)
        }
    }
}

/// Compile JSON Schema from JSON value
pub fn compile_json_schema(schema_json: &JsonValue) -> Result<JSONSchema> {
    JSONSchema::options()
        .with_draft(Draft::Draft7)
        .compile(schema_json)
        .map_err(|e| CoreError::Schema {
            message: format!("Failed to compile JSON Schema: {}", e),
        })
}

/// Validate JSON value against JSON Schema
pub fn validate_json_against_schema(
    value: &JsonValue,
    schema: &JSONSchema,
) -> Result<()> {
    if let Err(errors) = schema.validate(value) {
        let error_messages: Vec<String> = errors
            .map(|e| format!("{}: {}", e.instance_path, e))
            .collect();
        
        return Err(CoreError::Validation {
            message: format!(
                "JSON validation failed:\n  - {}",
                error_messages.join("\n  - ")
            ),
        });
    }
    
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use synthetic_data_core::domain::*;
    
    #[test]
    fn test_validate_json_against_schema() {
        let schema_json = json!({
            "type": "object",
            "properties": {
                "name": {
                    "type": "string",
                    "minLength": 1
                },
                "age": {
                    "type": "integer",
                    "minimum": 0
                }
            },
            "required": ["name"]
        });
        
        let schema = compile_json_schema(&schema_json).unwrap();
        
        // Valid value
        let valid = json!({
            "name": "John",
            "age": 30
        });
        assert!(validate_json_against_schema(&valid, &schema).is_ok());
        
        // Invalid value (missing required field)
        let invalid = json!({
            "age": 30
        });
        assert!(validate_json_against_schema(&invalid, &schema).is_err());
    }
}
