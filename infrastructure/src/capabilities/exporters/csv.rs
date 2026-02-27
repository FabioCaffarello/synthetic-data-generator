//! CSV exporter
//!
//! Exports datasets to CSV format with mandatory JSON Schema generation.

use synthetic_data_core::{domain::*, ports::{DataExporterPort, ExportResult}, CoreError, Result};
use crate::capabilities::schema::json_schema::generate_json_schema;
use async_trait::async_trait;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use csv;

/// CSV exporter implementation
pub struct CsvExporter {
    /// CSV delimiter
    delimiter: u8,
    /// Whether to include headers
    include_headers: bool,
}

impl CsvExporter {
    /// Create a new CSV exporter
    pub fn new(delimiter: Option<u8>, include_headers: Option<bool>) -> Self {
        Self {
            delimiter: delimiter.unwrap_or(b','),
            include_headers: include_headers.unwrap_or(true),
        }
    }
}

#[async_trait]
impl DataExporterPort for CsvExporter {
    async fn export_dataset(
        &self,
        dataset: &DataSet,
        output_path: &str,
    ) -> Result<ExportResult> {
        // Generate schema path from output path
        let schema_path = format!("{}.schema.json", output_path.trim_end_matches(".csv"));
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
        
        // Create CSV writer
        let file = File::create(output_path)
            .map_err(|e| CoreError::Configuration {
                source: anyhow::anyhow!("Failed to create CSV file: {}", e),
            })?;
        
        let mut writer = csv::WriterBuilder::new()
            .delimiter(self.delimiter)
            .has_headers(self.include_headers)
            .from_writer(file);
        
        let ctx = GenerationContext::from_schema(&dataset.schema);
        
        // Write headers if needed
        if self.include_headers {
            let headers: Vec<String> = dataset.schema.fields.iter()
                .map(|f| f.name.clone())
                .collect();
            writer.write_record(&headers)
                .map_err(|e| CoreError::Configuration {
                    source: anyhow::anyhow!("Failed to write CSV headers: {}", e),
                })?;
        }
        
        // Write rows
        for row in &dataset.rows {
            let mut record = Vec::new();
            
            // Write fields in schema order
            for field_def in &dataset.schema.fields {
                let value_str = if let Some(value) = row.get_field(&field_def.name, Some(&ctx)) {
                    data_value_to_csv_string(value)
                } else {
                    String::new()
                };
                record.push(value_str);
            }
            
            writer.write_record(&record)
                .map_err(|e| CoreError::Configuration {
                    source: anyhow::anyhow!("Failed to write CSV record: {}", e),
                })?;
        }
        
        writer.flush()
            .map_err(|e| CoreError::Configuration {
                source: anyhow::anyhow!("Failed to flush CSV writer: {}", e),
            })?;
        
        let file_size = std::fs::metadata(output_path)
            .map(|m| m.len())
            .unwrap_or(0);
        
        // Write JSON Schema file (MANDATORY)
        let default_schema_path = format!("{}.schema.json", output_path);
        let final_schema_path = schema_path.unwrap_or(&default_schema_path);
        let schema_string = serde_json::to_string_pretty(&json_schema)
            .map_err(|e| CoreError::Configuration {
                source: anyhow::anyhow!("Failed to serialize JSON Schema: {}", e),
            })?;
        
        std::fs::write(final_schema_path, schema_string.as_bytes())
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

/// Convert DataValue to CSV string
fn data_value_to_csv_string(value: &DataValue) -> String {
    match value {
        DataValue::String(s) => {
            // Escape quotes and wrap in quotes if contains delimiter or newline
            if s.contains(',') || s.contains('\n') || s.contains('"') {
                format!("\"{}\"", s.replace('"', "\"\""))
            } else {
                s.clone()
            }
        }
        DataValue::Integer(i) => i.to_string(),
        DataValue::Float(f) => f.to_string(),
        DataValue::Boolean(b) => b.to_string(),
        DataValue::Null => String::new(),
        DataValue::DateTime(dt) => dt.to_rfc3339(),
        DataValue::Uuid(u) => u.to_string(),
        DataValue::Json(j) => j.to_string(),
        DataValue::Array(_) => String::new(), // Arrays not supported in CSV
        DataValue::Object(_) => String::new(), // Objects not supported in CSV
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[tokio::test]
    async fn test_export_csv() -> synthetic_data_core::Result<()> {
        let exporter = CsvExporter::new(None, Some(true));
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

        let result = exporter.export_dataset(&dataset, "/tmp/test.csv").await?;
        assert_eq!(result.row_count, 1);

        // Cleanup
        let _ = std::fs::remove_file(&result.data_path);
        let _ = std::fs::remove_file(&result.schema_path);
        Ok(())
    }
}
