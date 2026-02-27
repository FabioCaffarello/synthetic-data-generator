//! Plugin adapter wrappers for built-in exporters.
//!
//! Each wrapper holds the existing exporter, delegates `DataExporterPort` methods,
//! and adds `ExporterPlugin` metadata.

use async_trait::async_trait;
use synthetic_data_core::domain::DataSet;
use synthetic_data_core::plugins::{ExporterPlugin, PluginKind, PluginMetadata, PluginVersion};
use synthetic_data_core::ports::{DataExporterPort, ExportResult};
use synthetic_data_core::Result;

use super::avro::AvroExporter;
use super::csv::CsvExporter;
use super::json::JsonExporter;
use super::parquet::ParquetExporter;

// ---------------------------------------------------------------------------
// JSON
// ---------------------------------------------------------------------------

pub struct JsonExporterPlugin {
    inner: JsonExporter,
    metadata: PluginMetadata,
}

impl JsonExporterPlugin {
    pub fn new(pretty: bool) -> Self {
        Self {
            inner: JsonExporter::new(pretty),
            metadata: PluginMetadata::new(
                "json",
                PluginVersion::new(0, 1, 0),
                PluginKind::Exporter,
                "JSON exporter with optional pretty-printing",
            ),
        }
    }
}

#[async_trait]
impl DataExporterPort for JsonExporterPlugin {
    async fn export_dataset(&self, dataset: &DataSet, output_path: &str) -> Result<ExportResult> {
        self.inner.export_dataset(dataset, output_path).await
    }

    async fn export_with_schema(
        &self,
        dataset: &DataSet,
        output_path: &str,
        schema_path: Option<&str>,
    ) -> Result<ExportResult> {
        self.inner
            .export_with_schema(dataset, output_path, schema_path)
            .await
    }
}

#[async_trait]
impl ExporterPlugin for JsonExporterPlugin {
    fn metadata(&self) -> &PluginMetadata {
        &self.metadata
    }

    fn format_name(&self) -> &str {
        "json"
    }

    fn file_extension(&self) -> &str {
        "json"
    }
}

// ---------------------------------------------------------------------------
// CSV
// ---------------------------------------------------------------------------

pub struct CsvExporterPlugin {
    inner: CsvExporter,
    metadata: PluginMetadata,
}

impl CsvExporterPlugin {
    pub fn new(delimiter: Option<u8>, include_headers: Option<bool>) -> Self {
        Self {
            inner: CsvExporter::new(delimiter, include_headers),
            metadata: PluginMetadata::new(
                "csv",
                PluginVersion::new(0, 1, 0),
                PluginKind::Exporter,
                "CSV exporter with configurable delimiter",
            ),
        }
    }
}

#[async_trait]
impl DataExporterPort for CsvExporterPlugin {
    async fn export_dataset(&self, dataset: &DataSet, output_path: &str) -> Result<ExportResult> {
        self.inner.export_dataset(dataset, output_path).await
    }

    async fn export_with_schema(
        &self,
        dataset: &DataSet,
        output_path: &str,
        schema_path: Option<&str>,
    ) -> Result<ExportResult> {
        self.inner
            .export_with_schema(dataset, output_path, schema_path)
            .await
    }
}

#[async_trait]
impl ExporterPlugin for CsvExporterPlugin {
    fn metadata(&self) -> &PluginMetadata {
        &self.metadata
    }

    fn format_name(&self) -> &str {
        "csv"
    }

    fn file_extension(&self) -> &str {
        "csv"
    }
}

// ---------------------------------------------------------------------------
// Parquet
// ---------------------------------------------------------------------------

pub struct ParquetExporterPlugin {
    inner: ParquetExporter,
    metadata: PluginMetadata,
}

impl ParquetExporterPlugin {
    pub fn new() -> Self {
        Self {
            inner: ParquetExporter::new(),
            metadata: PluginMetadata::new(
                "parquet",
                PluginVersion::new(0, 1, 0),
                PluginKind::Exporter,
                "Apache Parquet exporter with snappy compression",
            ),
        }
    }
}

impl Default for ParquetExporterPlugin {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl DataExporterPort for ParquetExporterPlugin {
    async fn export_dataset(&self, dataset: &DataSet, output_path: &str) -> Result<ExportResult> {
        self.inner.export_dataset(dataset, output_path).await
    }

    async fn export_with_schema(
        &self,
        dataset: &DataSet,
        output_path: &str,
        schema_path: Option<&str>,
    ) -> Result<ExportResult> {
        self.inner
            .export_with_schema(dataset, output_path, schema_path)
            .await
    }
}

#[async_trait]
impl ExporterPlugin for ParquetExporterPlugin {
    fn metadata(&self) -> &PluginMetadata {
        &self.metadata
    }

    fn format_name(&self) -> &str {
        "parquet"
    }

    fn file_extension(&self) -> &str {
        "parquet"
    }
}

// ---------------------------------------------------------------------------
// Avro
// ---------------------------------------------------------------------------

pub struct AvroExporterPlugin {
    inner: AvroExporter,
    metadata: PluginMetadata,
}

impl AvroExporterPlugin {
    pub fn new() -> Self {
        Self {
            inner: AvroExporter::new(),
            metadata: PluginMetadata::new(
                "avro",
                PluginVersion::new(0, 1, 0),
                PluginKind::Exporter,
                "Apache Avro exporter with deflate compression",
            ),
        }
    }
}

impl Default for AvroExporterPlugin {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl DataExporterPort for AvroExporterPlugin {
    async fn export_dataset(&self, dataset: &DataSet, output_path: &str) -> Result<ExportResult> {
        self.inner.export_dataset(dataset, output_path).await
    }

    async fn export_with_schema(
        &self,
        dataset: &DataSet,
        output_path: &str,
        schema_path: Option<&str>,
    ) -> Result<ExportResult> {
        self.inner
            .export_with_schema(dataset, output_path, schema_path)
            .await
    }
}

#[async_trait]
impl ExporterPlugin for AvroExporterPlugin {
    fn metadata(&self) -> &PluginMetadata {
        &self.metadata
    }

    fn format_name(&self) -> &str {
        "avro"
    }

    fn file_extension(&self) -> &str {
        "avro"
    }
}
