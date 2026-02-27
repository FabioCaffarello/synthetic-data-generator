//! Parquet exporter
//!
//! Exports DataSet to Apache Parquet format using Arrow as the intermediate
//! representation. Supports compression (snappy, gzip, zstd, lz4).

use arrow::array::*;
use arrow::datatypes::{
    DataType as ArrowDataType, Field as ArrowField, Schema as ArrowSchema, TimeUnit,
};
use arrow::record_batch::RecordBatch;
use async_trait::async_trait;
use parquet::arrow::ArrowWriter;
use parquet::basic::Compression;
use parquet::file::properties::WriterProperties;
use std::fs::File;
use std::sync::Arc;
use synthetic_data_core::{domain::*, ports::*, CoreError, Result};

/// Parquet exporter supporting various compression formats
pub struct ParquetExporter {
    compression: Compression,
    row_group_size: usize,
}

impl Default for ParquetExporter {
    fn default() -> Self {
        Self::new()
    }
}

impl ParquetExporter {
    /// Create a new Parquet exporter with default settings (snappy compression)
    pub fn new() -> Self {
        Self {
            compression: Compression::SNAPPY,
            row_group_size: 1024 * 1024, // 1M rows per row group
        }
    }

    /// Create with a specific compression
    pub fn with_compression(compression_name: &str) -> Self {
        let compression = match compression_name.to_lowercase().as_str() {
            "snappy" | "snap" => Compression::SNAPPY,
            "gzip" => Compression::GZIP(Default::default()),
            "zstd" => Compression::ZSTD(Default::default()),
            "lz4" => Compression::LZ4,
            "none" | "uncompressed" => Compression::UNCOMPRESSED,
            _ => Compression::SNAPPY,
        };

        Self {
            compression,
            row_group_size: 1024 * 1024,
        }
    }

    /// Convert a DataSchema to Arrow Schema
    fn to_arrow_schema(&self, schema: &DataSchema) -> ArrowSchema {
        let fields: Vec<ArrowField> = schema
            .fields
            .iter()
            .map(|field| {
                let arrow_type = match &field.field_type {
                    FieldType::String { .. } => ArrowDataType::Utf8,
                    FieldType::Integer { .. } => ArrowDataType::Int64,
                    FieldType::Float { .. } => ArrowDataType::Float64,
                    FieldType::Boolean { .. } => ArrowDataType::Boolean,
                    FieldType::DateTime { .. } => {
                        ArrowDataType::Timestamp(TimeUnit::Millisecond, Some("UTC".into()))
                    }
                    FieldType::Uuid { .. } => ArrowDataType::Utf8,
                    FieldType::Json { .. } => ArrowDataType::Utf8, // Store JSON as string
                    FieldType::Array { .. } => ArrowDataType::Utf8, // Store as JSON string
                    FieldType::Object { .. } => ArrowDataType::Utf8, // Store as JSON string
                    FieldType::Reference { .. } => ArrowDataType::Utf8,
                };
                ArrowField::new(&field.name, arrow_type, !field.required)
            })
            .collect();

        ArrowSchema::new(fields)
    }

    /// Convert DataRows to a RecordBatch
    fn rows_to_record_batch(
        &self,
        rows: &[DataRow],
        schema: &DataSchema,
        arrow_schema: &ArrowSchema,
    ) -> Result<RecordBatch> {
        let ctx = GenerationContext::from_schema(schema);
        let mut columns: Vec<Arc<dyn Array>> = Vec::with_capacity(schema.fields.len());

        for field in schema.fields.iter() {
            let array: Arc<dyn Array> = match &field.field_type {
                FieldType::String { .. } | FieldType::Uuid { .. } | FieldType::Reference { .. } => {
                    let values: Vec<Option<String>> = rows
                        .iter()
                        .map(|row| {
                            row.get_field(&field.name, Some(&ctx)).map(|v| match v {
                                DataValue::String(s) => s.clone(),
                                DataValue::Uuid(u) => u.to_string(),
                                _ => v.to_string_value(),
                            })
                        })
                        .collect();
                    Arc::new(StringArray::from(values))
                }
                FieldType::Integer { .. } => {
                    let values: Vec<Option<i64>> = rows
                        .iter()
                        .map(|row| {
                            row.get_field(&field.name, Some(&ctx))
                                .and_then(|v| match v {
                                    DataValue::Integer(i) => Some(*i),
                                    _ => None,
                                })
                        })
                        .collect();
                    Arc::new(Int64Array::from(values))
                }
                FieldType::Float { .. } => {
                    let values: Vec<Option<f64>> = rows
                        .iter()
                        .map(|row| {
                            row.get_field(&field.name, Some(&ctx))
                                .and_then(|v| match v {
                                    DataValue::Float(f) => Some(*f),
                                    _ => None,
                                })
                        })
                        .collect();
                    Arc::new(Float64Array::from(values))
                }
                FieldType::Boolean { .. } => {
                    let values: Vec<Option<bool>> = rows
                        .iter()
                        .map(|row| {
                            row.get_field(&field.name, Some(&ctx))
                                .and_then(|v| match v {
                                    DataValue::Boolean(b) => Some(*b),
                                    _ => None,
                                })
                        })
                        .collect();
                    Arc::new(BooleanArray::from(values))
                }
                FieldType::DateTime { .. } => {
                    let values: Vec<Option<i64>> = rows
                        .iter()
                        .map(|row| {
                            row.get_field(&field.name, Some(&ctx))
                                .and_then(|v| match v {
                                    DataValue::DateTime(dt) => Some(dt.timestamp_millis()),
                                    _ => None,
                                })
                        })
                        .collect();
                    Arc::new(TimestampMillisecondArray::from(values).with_timezone("UTC"))
                }
                FieldType::Json { .. } | FieldType::Array { .. } | FieldType::Object { .. } => {
                    let values: Vec<Option<String>> = rows
                        .iter()
                        .map(|row| {
                            row.get_field(&field.name, Some(&ctx))
                                .map(|v| serde_json::to_string(&v).unwrap_or_default())
                        })
                        .collect();
                    Arc::new(StringArray::from(values))
                }
            };

            columns.push(array);
        }

        RecordBatch::try_new(Arc::new(arrow_schema.clone()), columns).map_err(|e| {
            CoreError::Export {
                message: format!("Failed to create RecordBatch: {}", e),
            }
        })
    }
}

#[async_trait]
impl DataExporterPort for ParquetExporter {
    async fn export_dataset(&self, dataset: &DataSet, output_path: &str) -> Result<ExportResult> {
        self.export_with_schema(dataset, output_path, None).await
    }

    async fn export_with_schema(
        &self,
        dataset: &DataSet,
        output_path: &str,
        schema_path: Option<&str>,
    ) -> Result<ExportResult> {
        let arrow_schema = self.to_arrow_schema(&dataset.schema);

        let parquet_path = if output_path.ends_with(".parquet") {
            output_path.to_string()
        } else {
            format!("{}.parquet", output_path)
        };

        let file = File::create(&parquet_path).map_err(|e| CoreError::Io {
            message: format!("Failed to create Parquet file: {}", e),
        })?;

        let props = WriterProperties::builder()
            .set_compression(self.compression)
            .set_max_row_group_size(self.row_group_size)
            .build();

        let mut writer = ArrowWriter::try_new(file, Arc::new(arrow_schema.clone()), Some(props))
            .map_err(|e| CoreError::Export {
                message: format!("Failed to create Parquet writer: {}", e),
            })?;

        // Write rows in batches
        let batch_size = self.row_group_size.min(dataset.rows.len());
        for chunk in dataset.rows.chunks(batch_size.max(1)) {
            let record_batch = self.rows_to_record_batch(chunk, &dataset.schema, &arrow_schema)?;
            writer.write(&record_batch).map_err(|e| CoreError::Export {
                message: format!("Failed to write RecordBatch: {}", e),
            })?;
        }

        writer.close().map_err(|e| CoreError::Export {
            message: format!("Failed to close Parquet writer: {}", e),
        })?;

        let file_size = std::fs::metadata(&parquet_path)
            .map(|m| m.len())
            .unwrap_or(0);

        // Write JSON Schema if requested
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
            data_path: parquet_path,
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
    async fn test_parquet_export() -> Result<()> {
        let exporter = ParquetExporter::new();

        let schema = DataSchemaBuilder::new("test".to_string(), "1.0".to_string())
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
                    "active".to_string(),
                    FieldType::Boolean {
                        true_probability: Some(0.7),
                    },
                )
                .required(true)
                .build(),
            )
            .build()
            .unwrap();

        let ctx = GenerationContext::from_schema(&schema);
        let mut dataset = DataSet::new("test".to_string(), schema);

        for i in 0..10 {
            let mut row = DataRow::new();
            row.set_field("id".to_string(), DataValue::Integer(i), Some(&ctx));
            row.set_field(
                "name".to_string(),
                DataValue::String(format!("user_{}", i)),
                Some(&ctx),
            );
            row.set_field(
                "active".to_string(),
                DataValue::Boolean(i % 2 == 0),
                Some(&ctx),
            );
            dataset.add_row(row).unwrap();
        }

        let result = exporter
            .export_dataset(&dataset, "/tmp/test_syngen")
            .await?;
        assert_eq!(result.row_count, 10);
        assert!(result.file_size_bytes > 0);

        // Cleanup
        let _ = std::fs::remove_file(&result.data_path);
        let _ = std::fs::remove_file(&result.schema_path);
        Ok(())
    }
}
