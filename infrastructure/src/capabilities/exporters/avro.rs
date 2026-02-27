//! Avro exporter
//!
//! Exports DataSet to Apache Avro format with self-describing schema
//! embedded in the file header.

use apache_avro::{
    types::{Record, Value as AvroValue},
    Schema as AvroSchema, Writer as AvroWriter,
};
use async_trait::async_trait;
use synthetic_data_core::{domain::*, ports::*, CoreError, Result};

/// Avro exporter with embedded schema
pub struct AvroExporter {
    codec: apache_avro::Codec,
}

impl Default for AvroExporter {
    fn default() -> Self {
        Self::new()
    }
}

impl AvroExporter {
    /// Create a new Avro exporter with default settings (deflate compression)
    pub fn new() -> Self {
        Self {
            codec: apache_avro::Codec::Deflate,
        }
    }

    /// Create with a specific codec
    pub fn with_codec(codec_name: &str) -> Self {
        let codec = match codec_name.to_lowercase().as_str() {
            "null" | "none" => apache_avro::Codec::Null,
            "deflate" | "gzip" => apache_avro::Codec::Deflate,
            _ => apache_avro::Codec::Deflate,
        };

        Self { codec }
    }

    /// Convert a DataSchema to Avro Schema JSON string
    fn to_avro_schema_json(&self, schema: &DataSchema) -> String {
        let fields: Vec<serde_json::Value> = schema
            .fields
            .iter()
            .map(|field| {
                let avro_type = self.field_type_to_avro(&field.field_type, field.required);
                serde_json::json!({
                    "name": field.name,
                    "type": avro_type,
                })
            })
            .collect();

        serde_json::json!({
            "type": "record",
            "name": schema.name,
            "namespace": "io.motiflow.syngen",
            "fields": fields,
        })
        .to_string()
    }

    /// Convert FieldType to Avro type representation
    fn field_type_to_avro(&self, field_type: &FieldType, required: bool) -> serde_json::Value {
        let base_type = match field_type {
            FieldType::String { .. } => serde_json::json!("string"),
            FieldType::Integer { .. } => serde_json::json!("long"),
            FieldType::Float { .. } => serde_json::json!("double"),
            FieldType::Boolean { .. } => serde_json::json!("boolean"),
            FieldType::DateTime { .. } => serde_json::json!({
                "type": "long",
                "logicalType": "timestamp-millis"
            }),
            FieldType::Uuid { .. } => serde_json::json!({
                "type": "string",
                "logicalType": "uuid"
            }),
            FieldType::Json { .. } | FieldType::Array { .. } | FieldType::Object { .. } => {
                serde_json::json!("string") // Store as JSON string
            }
            FieldType::Reference { .. } => serde_json::json!("string"),
        };

        if required {
            base_type
        } else {
            serde_json::json!(["null", base_type])
        }
    }

    /// Convert a DataValue to an AvroValue
    fn data_value_to_avro(&self, value: &DataValue, _field_type: &FieldType) -> AvroValue {
        match value {
            DataValue::String(s) => AvroValue::String(s.clone()),
            DataValue::Integer(i) => AvroValue::Long(*i),
            DataValue::Float(f) => AvroValue::Double(*f),
            DataValue::Boolean(b) => AvroValue::Boolean(*b),
            DataValue::DateTime(dt) => AvroValue::Long(dt.timestamp_millis()),
            DataValue::Uuid(u) => AvroValue::String(u.to_string()),
            DataValue::Null => AvroValue::Null,
            DataValue::Json(v) => AvroValue::String(serde_json::to_string(v).unwrap_or_default()),
            DataValue::Array(arr) => {
                let json_str = serde_json::to_string(arr).unwrap_or_default();
                AvroValue::String(json_str)
            }
            DataValue::Object(obj) => {
                let json_str = serde_json::to_string(obj).unwrap_or_default();
                AvroValue::String(json_str)
            }
        }
    }
}

#[async_trait]
impl DataExporterPort for AvroExporter {
    async fn export_dataset(&self, dataset: &DataSet, output_path: &str) -> Result<ExportResult> {
        self.export_with_schema(dataset, output_path, None).await
    }

    async fn export_with_schema(
        &self,
        dataset: &DataSet,
        output_path: &str,
        schema_path: Option<&str>,
    ) -> Result<ExportResult> {
        let avro_schema_json = self.to_avro_schema_json(&dataset.schema);
        let avro_schema =
            AvroSchema::parse_str(&avro_schema_json).map_err(|e| CoreError::Export {
                message: format!("Failed to parse Avro schema: {}", e),
            })?;

        let avro_path = if output_path.ends_with(".avro") {
            output_path.to_string()
        } else {
            format!("{}.avro", output_path)
        };

        let file = std::fs::File::create(&avro_path).map_err(|e| CoreError::Io {
            message: format!("Failed to create Avro file: {}", e),
        })?;

        let mut writer = AvroWriter::with_codec(&avro_schema, file, self.codec);

        let ctx = GenerationContext::from_schema(&dataset.schema);

        for row in &dataset.rows {
            let mut record = Record::new(&avro_schema).ok_or_else(|| CoreError::Export {
                message: "Failed to create Avro record".to_string(),
            })?;

            for field_def in &dataset.schema.fields {
                if let Some(value) = row.get_field(&field_def.name, Some(&ctx)) {
                    let avro_value = self.data_value_to_avro(value, &field_def.field_type);
                    if field_def.required {
                        record.put(&field_def.name, avro_value);
                    } else {
                        record.put(&field_def.name, AvroValue::Union(0, Box::new(avro_value)));
                    }
                } else if !field_def.required {
                    record.put(&field_def.name, AvroValue::Null);
                }
            }

            writer.append(record).map_err(|e| CoreError::Export {
                message: format!("Failed to write Avro record: {}", e),
            })?;
        }

        writer.flush().map_err(|e| CoreError::Export {
            message: format!("Failed to flush Avro writer: {}", e),
        })?;

        let file_size = std::fs::metadata(&avro_path).map(|m| m.len()).unwrap_or(0);

        // Write JSON Schema
        let default_schema_path = format!("{}.schema.json", output_path);
        let schema_output = schema_path.unwrap_or(&default_schema_path);
        let json_schema_gen = super::super::schema::json_schema::generator::generate_json_schema(
            &dataset.schema,
            None,
        )?;
        let schema_json =
            serde_json::to_string_pretty(&json_schema_gen).map_err(|e| CoreError::Export {
                message: format!("Failed to serialize JSON Schema: {}", e),
            })?;
        std::fs::write(schema_output, &schema_json).map_err(|e| CoreError::Io {
            message: format!("Failed to write JSON Schema: {}", e),
        })?;

        Ok(ExportResult {
            data_path: avro_path,
            schema_path: schema_output.to_string(),
            row_count: dataset.rows.len(),
            file_size_bytes: file_size,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use synthetic_data_core::domain::builders::{DataSchemaBuilder, FieldDefinitionBuilder};

    #[tokio::test]
    async fn test_avro_export() -> Result<()> {
        let exporter = AvroExporter::new();

        let schema = DataSchemaBuilder::new("test_avro".to_string(), "1.0".to_string())
            .add_field(
                FieldDefinitionBuilder::new(
                    "id".to_string(),
                    FieldType::Integer {
                        min: Some(1),
                        max: Some(100),
                    },
                )
                .required(true)
                .build(),
            )
            .add_field(
                FieldDefinitionBuilder::new(
                    "name".to_string(),
                    FieldType::String {
                        min_length: Some(3),
                        max_length: Some(20),
                        pattern: None,
                    },
                )
                .required(true)
                .build(),
            )
            .add_field(
                FieldDefinitionBuilder::new(
                    "score".to_string(),
                    FieldType::Float {
                        min: Some(0.0),
                        max: Some(100.0),
                        precision: None,
                    },
                )
                .required(true)
                .build(),
            )
            .build()
            .unwrap();

        let ctx = GenerationContext::from_schema(&schema);
        let mut dataset = DataSet::new("test_avro".to_string(), schema);

        for i in 0..10 {
            let mut row = DataRow::new();
            row.set_field("id".to_string(), DataValue::Integer(i), Some(&ctx));
            row.set_field(
                "name".to_string(),
                DataValue::String(format!("user_{}", i)),
                Some(&ctx),
            );
            row.set_field(
                "score".to_string(),
                DataValue::Float(i as f64 * 10.0),
                Some(&ctx),
            );
            dataset.add_row(row).unwrap();
        }

        let result = exporter
            .export_dataset(&dataset, "/tmp/test_syngen_avro")
            .await?;
        assert_eq!(result.row_count, 10);
        assert!(result.file_size_bytes > 0);

        // Cleanup
        let _ = std::fs::remove_file(&result.data_path);
        let _ = std::fs::remove_file(&result.schema_path);
        Ok(())
    }
}
