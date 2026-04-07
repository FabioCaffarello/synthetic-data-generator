//! Plugin traits extending core port interfaces with metadata.

use crate::domain::*;
use crate::plugins::metadata::PluginMetadata;
use crate::ports::{DataExporterPort, DataGeneratorPort, StreamingSinkPort};
use crate::Result;
use async_trait::async_trait;

/// Generator plugin — extends `DataGeneratorPort` with metadata.
#[async_trait]
pub trait GeneratorPlugin: DataGeneratorPort {
    /// Plugin metadata.
    fn metadata(&self) -> &PluginMetadata;
}

/// Exporter plugin — extends `DataExporterPort` with metadata and format info.
#[async_trait]
pub trait ExporterPlugin: DataExporterPort {
    /// Plugin metadata.
    fn metadata(&self) -> &PluginMetadata;

    /// The export format name (e.g. "json", "csv").
    fn format_name(&self) -> &str;

    /// File extension for the export format (e.g. "json", "csv").
    fn file_extension(&self) -> &str;
}

/// Sink plugin — extends `StreamingSinkPort` with metadata.
#[async_trait]
pub trait SinkPlugin: StreamingSinkPort {
    /// Plugin metadata.
    fn metadata(&self) -> &PluginMetadata;

    /// The sink name (e.g. "websocket", "kafka").
    fn sink_name(&self) -> &str;
}

/// Transform plugin — standalone plugin for row/batch transformation.
///
/// Transforms are applied between generation and export. They receive rows
/// and can modify, filter, or augment them.
///
/// Configuration is passed at construction time to avoid `&mut` + `Arc` tension.
pub trait TransformPlugin: Send + Sync {
    /// Plugin metadata.
    fn metadata(&self) -> &PluginMetadata;

    /// Transform a single row. Return `None` to filter the row out.
    fn transform_row(&self, row: DataRow, ctx: &TransformContext) -> Result<Option<DataRow>>;

    /// Transform a batch of rows. Default implementation calls `transform_row` per row,
    /// short-circuiting if all rows are filtered out.
    fn transform_batch(&self, rows: Vec<DataRow>, ctx: &TransformContext) -> Result<Vec<DataRow>> {
        let mut result = Vec::with_capacity(rows.len());
        for row in rows {
            if let Some(transformed) = self.transform_row(row, ctx)? {
                result.push(transformed);
            }
        }
        Ok(result)
    }
}

/// Context passed to transform plugins during transformation.
#[derive(Debug, Clone)]
pub struct TransformContext {
    /// The schema of the data being transformed.
    pub schema: DataSchema,
    /// Generation context for field access on DataRow.
    pub generation_context: GenerationContext,
}

impl TransformContext {
    pub fn new(schema: &DataSchema) -> Self {
        Self {
            schema: schema.clone(),
            generation_context: GenerationContext::from_schema(schema),
        }
    }
}
