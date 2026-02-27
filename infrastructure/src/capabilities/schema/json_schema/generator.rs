//! JSON Schema generator
//!
//! Generates JSON Schema (Draft 07) from DataSchema definitions.

use synthetic_data_core::{domain::*, Result};
use synthetic_data_core::domain::value_objects::{FieldType, FieldConstraint, StringPattern};
use serde_json::{json, Value as JsonValue};

/// Generate JSON Schema from a DataSchema
pub fn generate_json_schema(schema: &DataSchema, draft_version: Option<&str>) -> Result<JsonValue> {
    let draft = draft_version.unwrap_or("draft-07");
    let schema_id = format!("https://motiflow.io/schemas/{}/{}", schema.name, schema.version);
    
    let mut json_schema = json!({
        "$schema": format!("http://json-schema.org/{}/schema#", draft),
        "$id": schema_id,
        "title": schema.name,
        "description": schema.metadata.get("description").cloned().unwrap_or_default(),
        "type": "object",
        "properties": {},
        "required": [],
        "additionalProperties": false
    });
    
    let mut properties = serde_json::Map::new();
    let mut required = Vec::new();
    
    // Generate schema for each field
    for field in &schema.fields {
        let field_schema = generate_field_schema(field)?;
        properties.insert(field.name.clone(), field_schema);
        
        if field.required {
            required.push(JsonValue::String(field.name.clone()));
        }
    }
    
    json_schema["properties"] = json!(properties);
    if !required.is_empty() {
        json_schema["required"] = json!(required);
    }
    
    Ok(json_schema)
}

/// Generate JSON Schema for a single field
fn generate_field_schema(field: &FieldDefinition) -> Result<JsonValue> {
    let mut schema = match &field.field_type {
        FieldType::String { min_length, max_length, pattern } => {
            let mut s = json!({
                "type": "string"
            });
            
            if let Some(min) = min_length {
                s["minLength"] = json!(*min);
            }
            if let Some(max) = max_length {
                s["maxLength"] = json!(*max);
            }
            
            // Handle pattern
            if let Some(pattern) = pattern {
                match pattern {
                    StringPattern::Regex(regex) => {
                        s["pattern"] = json!(regex);
                    }
                    StringPattern::Email => {
                        s["format"] = json!("email");
                        s["pattern"] = json!(r"^[^@]+@[^@]+\.[^@]+$");
                    }
                    _ => {}
                }
            }
            
            s
        }
        FieldType::Integer { min, max } => {
            let mut s = json!({
                "type": "integer"
            });
            
            if let Some(min_val) = min {
                s["minimum"] = json!(*min_val);
            }
            if let Some(max_val) = max {
                s["maximum"] = json!(*max_val);
            }
            
            s
        }
        FieldType::Float { min, max, precision } => {
            let mut s = json!({
                "type": "number"
            });
            
            if let Some(min_val) = min {
                s["minimum"] = json!(*min_val);
            }
            if let Some(max_val) = max {
                s["maximum"] = json!(*max_val);
            }
            
            s
        }
        FieldType::Boolean { .. } => {
            json!({
                "type": "boolean"
            })
        }
        FieldType::DateTime { .. } => {
            json!({
                "type": "string",
                "format": "date-time"
            })
        }
        FieldType::Uuid { .. } => {
            json!({
                "type": "string",
                "format": "uuid"
            })
        }
        FieldType::Json { schema: json_schema } => {
            if let Some(js) = json_schema {
                js.schema.clone()
            } else {
                json!({})
            }
        }
        FieldType::Array { element_type, min_length, max_length } => {
            let mut s = json!({
                "type": "array",
                "items": generate_field_type_schema(element_type)?
            });
            
            if let Some(min) = min_length {
                s["minItems"] = json!(*min);
            }
            if let Some(max) = max_length {
                s["maxItems"] = json!(*max);
            }
            
            s
        }
        FieldType::Object { fields } => {
            let mut properties = serde_json::Map::new();
            let mut required = Vec::new();
            
            for obj_field in fields {
                let field_schema = generate_field_type_schema(&obj_field.field_type)?;
                properties.insert(obj_field.name.clone(), field_schema);
                
                if obj_field.required {
                    required.push(JsonValue::String(obj_field.name.clone()));
                }
            }
            
            let mut obj_schema = json!({
                "type": "object",
                "properties": properties
            });
            
            if !required.is_empty() {
                obj_schema["required"] = json!(required);
            }
            
            obj_schema
        }
        FieldType::Reference { .. } => {
            // Reference fields are resolved at generation time
            json!({
                "type": "string",
                "description": "Reference to another field"
            })
        }
    };
    
    // Add description if present
    if let Some(desc) = &field.description {
        schema["description"] = json!(desc);
    }
    
    // Add constraints
    for constraint in &field.constraints {
        apply_constraint_to_schema(&mut schema, constraint)?;
    }
    
    Ok(schema)
}

/// Generate JSON Schema for a FieldType
fn generate_field_type_schema(field_type: &FieldType) -> Result<JsonValue> {
    match field_type {
        FieldType::String { .. } => Ok(json!({"type": "string"})),
        FieldType::Integer { .. } => Ok(json!({"type": "integer"})),
        FieldType::Float { .. } => Ok(json!({"type": "number"})),
        FieldType::Boolean { .. } => Ok(json!({"type": "boolean"})),
        FieldType::DateTime { .. } => Ok(json!({"type": "string", "format": "date-time"})),
        FieldType::Uuid { .. } => Ok(json!({"type": "string", "format": "uuid"})),
        FieldType::Json { schema } => {
            if let Some(js) = schema {
                Ok(js.schema.clone())
            } else {
                Ok(json!({}))
            }
        }
        FieldType::Array { element_type, .. } => {
            Ok(json!({
                "type": "array",
                "items": generate_field_type_schema(element_type)?
            }))
        }
        FieldType::Object { fields } => {
            let mut obj_schema = json!({
                "type": "object",
                "properties": {}
            });
            let properties = obj_schema["properties"].as_object_mut().unwrap();
            
            for obj_field in fields {
                properties.insert(
                    obj_field.name.clone(),
                    generate_field_type_schema(&obj_field.field_type)?
                );
            }
            
            Ok(obj_schema)
        }
        FieldType::Reference { .. } => Ok(json!({"type": "string"})),
    }
}

/// Convert FieldType to JSON Schema type string
fn field_type_to_json_type(field_type: &FieldType) -> &'static str {
    match field_type {
        FieldType::String { .. } => "string",
        FieldType::Integer { .. } => "integer",
        FieldType::Float { .. } => "number",
        FieldType::Boolean { .. } => "boolean",
        FieldType::DateTime { .. } => "string",
        FieldType::Uuid { .. } => "string",
        FieldType::Json { .. } => "object",
        FieldType::Array { .. } => "array",
        FieldType::Object { .. } => "object",
        FieldType::Reference { .. } => "string",
    }
}

/// Apply constraint to JSON Schema
fn apply_constraint_to_schema(schema: &mut JsonValue, constraint: &FieldConstraint) -> Result<()> {
    match constraint {
        FieldConstraint::NotNull => {
            // NotNull is handled by required array at object level
        }
        FieldConstraint::Length { min, max } => {
            if let Some(min_len) = min {
                schema["minLength"] = json!(*min_len);
            }
            if let Some(max_len) = max {
                schema["maxLength"] = json!(*max_len);
            }
        }
        FieldConstraint::Range { min, max } => {
            if let Some(min_val) = min {
                schema["minimum"] = json!(*min_val);
            }
            if let Some(max_val) = max {
                schema["maximum"] = json!(*max_val);
            }
        }
        FieldConstraint::Pattern(pattern) => {
            schema["pattern"] = json!(pattern);
        }
        FieldConstraint::Enum(values) => {
            schema["enum"] = json!(values.iter().map(|v| data_value_to_json(v)).collect::<Vec<_>>());
        }
        FieldConstraint::Unique => {
            // Uniqueness is a dataset-level constraint, not a JSON Schema constraint
        }
        FieldConstraint::Custom(_) => {
            // Custom constraints are not expressible in JSON Schema
        }
    }
    
    Ok(())
}

/// Convert DataValue to JSON value
fn data_value_to_json(value: &DataValue) -> JsonValue {
    match value {
        DataValue::String(s) => json!(s),
        DataValue::Integer(i) => json!(*i),
        DataValue::Float(f) => json!(*f),
        DataValue::Boolean(b) => json!(*b),
        DataValue::Null => json!(null),
        DataValue::DateTime(dt) => json!(dt.to_rfc3339()),
        DataValue::Uuid(u) => json!(u.to_string()),
        DataValue::Json(j) => j.clone(),
        DataValue::Array(arr) => json!(arr.iter().map(data_value_to_json).collect::<Vec<_>>()),
        DataValue::Object(obj) => {
            let mut map = serde_json::Map::new();
            for (k, v) in obj {
                map.insert(k.clone(), data_value_to_json(v));
            }
            json!(map)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_generate_simple_schema() {
        let schema = DataSchema::new("users".to_string(), "1.0".to_string());
        let json_schema = generate_json_schema(&schema, None).unwrap();
        
        assert_eq!(json_schema["type"], "object");
        assert_eq!(json_schema["title"], "users");
    }
    
    #[test]
    fn test_generate_field_schema_string() {
        use synthetic_data_core::domain::*;
        
        let field = FieldDefinition {
            name: "email".to_string(),
            field_type: FieldType::String {
                min_length: Some(5),
                max_length: Some(100),
                pattern: Some(StringPattern::Email),
            },
            constraints: vec![],
            required: true,
            default: None,
            description: Some("User email".to_string()),
        };
        
        let schema = generate_field_schema(&field).unwrap();
        assert_eq!(schema["type"], "string");
        assert_eq!(schema["minLength"], 5);
        assert_eq!(schema["maxLength"], 100);
        assert_eq!(schema["format"], "email");
    }
}
