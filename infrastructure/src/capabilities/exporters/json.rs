//! JSON exporter
//!
//! Exports datasets to JSON format with mandatory JSON Schema generation.

use synthetic_data_core::{domain::*, ports::{DataExporterPort, ExportResult}, CoreError, Result};
use crate::capabilities::schema::json_schema::generate_json_schema;
use async_trait::async_trait;
use std::fs;
use std::path::Path;
use serde_json::{json, Value as JsonValue};

/// JSON exporter implementation
pub struct JsonExporter {
    /// Whether to pretty-print JSON
    pretty: bool,
}

impl JsonExporter {
    /// Create a new JSON exporter
    pub fn new(pretty: bool) -> Self {
        Self { pretty }
    }
}

#[async_trait]
impl DataExporterPort for JsonExporter {
    async fn export_dataset(
        &self,
        dataset: &DataSet,
        output_path: &str,
    ) -> Result<ExportResult> {
        // Generate schema path from output path
        let schema_path = format!("{}.schema.json", output_path.trim_end_matches(".json"));
        self.export_with_schema(dataset, output_path, Some(&schema_path)).await
    }
    
    async fn export_with_schema(
        &self,
        dataset: &DataSet,
        output_path: &str,
        schema_path: Option<&str>,
    ) -> Result<ExportResult> {
        // Generate JSON Schema first (MANDATORY)
        let json_schema = generate_json_schema(&dataset.schema, Some("draft-07"))?;
        
        // Convert dataset to JSON
        let ctx = GenerationContext::from_schema(&dataset.schema);
        
        // Convert rows to JSON array (simple format - just the data)
        let mut rows_json = Vec::with_capacity(dataset.rows.len());
        for row in &dataset.rows {
            let mut row_obj = serde_json::Map::new();
            
            // Add field values only (no metadata in data file)
            let fields_map = row.fields.to_vec(Some(&ctx.field_names));
            for (field_name, value) in fields_map {
                row_obj.insert(field_name.clone(), data_value_to_json(value));
            }
            
            rows_json.push(serde_json::Value::Object(row_obj));
        }
        
        let json_value = serde_json::Value::Array(rows_json);
        
        // Write JSON file
        let json_string = if self.pretty {
            serde_json::to_string_pretty(&json_value)
        } else {
            serde_json::to_string(&json_value)
        }.map_err(|e| CoreError::Configuration {
            source: anyhow::anyhow!("Failed to serialize JSON: {}", e),
        })?;
        
        fs::write(output_path, json_string.as_bytes())
            .map_err(|e| CoreError::Configuration {
                source: anyhow::anyhow!("Failed to write JSON file: {}", e),
            })?;
        
        let file_size = fs::metadata(output_path)
            .map(|m| m.len())
            .unwrap_or(0);
        
        // Write JSON Schema file (MANDATORY)
        let default_schema_path = format!("{}.schema.json", output_path);
        let final_schema_path = schema_path.unwrap_or(&default_schema_path);
        let schema_string = serde_json::to_string_pretty(&json_schema)
            .map_err(|e| CoreError::Configuration {
                source: anyhow::anyhow!("Failed to serialize JSON Schema: {}", e),
            })?;
        
        fs::write(final_schema_path, schema_string.as_bytes())
            .map_err(|e| CoreError::Configuration {
                source: anyhow::anyhow!("Failed to write JSON Schema file: {}", e),
            })?;
        
        Ok(ExportResult {
            data_path: output_path.to_string(),
            schema_path: final_schema_path.to_string(),
            row_count: dataset.rows.len(),
            file_size_bytes: file_size,
        })
    }
}

/// Convert DataValue to JSON value
fn data_value_to_json(value: &DataValue) -> serde_json::Value {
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
            json!(arr.iter().map(data_value_to_json).collect::<Vec<_>>())
        }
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
    
    #[tokio::test]
    async fn test_export_json() -> synthetic_data_core::Result<()> {
        let exporter = JsonExporter::new(true);
        let mut schema = DataSchema::new("test".to_string(), "1.0".to_string());
        schema.add_field(FieldDefinition {
            name: "id".to_string(),
            field_type: FieldType::Integer { min: None, max: None },
            constraints: vec![],
            required: true,
            default: None,
            description: None,
        })?;

        let mut dataset = DataSet::new("test".to_string(), schema);
        let ctx = GenerationContext::from_schema(&dataset.schema);

        let mut row = DataRow::new();
        row.set_field("id".to_string(), DataValue::Integer(1), Some(&ctx));
        dataset.add_row(row)?;

        let result = exporter.export_dataset(&dataset, "/tmp/test.json").await?;
        assert_eq!(result.row_count, 1);

        // Cleanup
        let _ = fs::remove_file(&result.data_path);
        let _ = fs::remove_file(&result.schema_path);
        Ok(())
    }
}
