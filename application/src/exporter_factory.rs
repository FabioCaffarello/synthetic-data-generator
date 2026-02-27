//! Exporter factory — creates the appropriate exporter for a given format string.

use std::sync::Arc;
use synthetic_data_infrastructure::capabilities::exporters::{
    avro::AvroExporter, parquet::ParquetExporter, CsvExporter, DataExporterPort, JsonExporter,
};

/// Create an exporter for the given format name.
///
/// Supported formats: `json`, `csv`, `parquet`, `avro`.
/// Returns `None` for unknown formats.
pub fn create_exporter(format: &str) -> Option<Arc<dyn DataExporterPort>> {
    match format {
        "json" => Some(Arc::new(JsonExporter::new(true))),
        "csv" => Some(Arc::new(CsvExporter::new(None, Some(true)))),
        "parquet" => Some(Arc::new(ParquetExporter::new())),
        "avro" => Some(Arc::new(AvroExporter::new())),
        _ => None,
    }
}

/// List all supported export format names.
pub fn supported_formats() -> &'static [&'static str] {
    &["json", "csv", "parquet", "avro"]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_known_formats() {
        for fmt in supported_formats() {
            assert!(
                create_exporter(fmt).is_some(),
                "Expected exporter for format '{}'",
                fmt
            );
        }
    }

    #[test]
    fn test_create_unknown_format_returns_none() {
        assert!(create_exporter("xml").is_none());
        assert!(create_exporter("delta").is_none());
    }
}
