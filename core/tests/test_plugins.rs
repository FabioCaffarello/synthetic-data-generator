//! Tests for the plugin system: registry, metadata, and transform pipeline.

use std::sync::Arc;
use synthetic_data_core::domain::*;
use synthetic_data_core::plugins::*;
use synthetic_data_core::ports::*;
use synthetic_data_core::Result;

// ---------------------------------------------------------------------------
// Minimal test implementations
// ---------------------------------------------------------------------------

struct DummyExporter {
    meta: PluginMetadata,
}

impl DummyExporter {
    fn new(name: &str) -> Self {
        Self {
            meta: PluginMetadata::new(
                name,
                PluginVersion::new(1, 0, 0),
                PluginKind::Exporter,
                "test exporter",
            ),
        }
    }
}

#[async_trait::async_trait]
impl DataExporterPort for DummyExporter {
    async fn export_dataset(&self, _dataset: &DataSet, _path: &str) -> Result<ExportResult> {
        Ok(ExportResult {
            data_path: "test.json".into(),
            schema_path: "test.schema.json".into(),
            row_count: 0,
            file_size_bytes: 0,
        })
    }

    async fn export_with_schema(
        &self,
        _dataset: &DataSet,
        _path: &str,
        _schema: Option<&str>,
    ) -> Result<ExportResult> {
        self.export_dataset(_dataset, _path).await
    }
}

#[async_trait::async_trait]
impl ExporterPlugin for DummyExporter {
    fn metadata(&self) -> &PluginMetadata {
        &self.meta
    }

    fn format_name(&self) -> &str {
        &self.meta.name
    }

    fn file_extension(&self) -> &str {
        "test"
    }
}

struct NoopTransform {
    meta: PluginMetadata,
}

impl NoopTransform {
    fn new(name: &str) -> Self {
        Self {
            meta: PluginMetadata::new(
                name,
                PluginVersion::new(0, 1, 0),
                PluginKind::Transform,
                "no-op transform",
            ),
        }
    }
}

impl TransformPlugin for NoopTransform {
    fn metadata(&self) -> &PluginMetadata {
        &self.meta
    }

    fn transform_row(&self, row: DataRow, _ctx: &TransformContext) -> Result<Option<DataRow>> {
        Ok(Some(row))
    }
}

struct DropAllTransform {
    meta: PluginMetadata,
}

impl DropAllTransform {
    fn new() -> Self {
        Self {
            meta: PluginMetadata::new(
                "drop_all",
                PluginVersion::new(0, 1, 0),
                PluginKind::Transform,
                "drops all rows",
            ),
        }
    }
}

impl TransformPlugin for DropAllTransform {
    fn metadata(&self) -> &PluginMetadata {
        &self.meta
    }

    fn transform_row(&self, _row: DataRow, _ctx: &TransformContext) -> Result<Option<DataRow>> {
        Ok(None)
    }
}

// ---------------------------------------------------------------------------
// PluginMetadata tests
// ---------------------------------------------------------------------------

#[test]
fn test_plugin_metadata_display() {
    let meta = PluginMetadata::new(
        "json",
        PluginVersion::new(1, 2, 3),
        PluginKind::Exporter,
        "JSON format",
    );
    let display = format!("{}", meta);
    assert!(display.contains("json"));
    assert!(display.contains("1.2.3"));
    assert!(display.contains("exporter"));
}

#[test]
fn test_plugin_version_display() {
    let v = PluginVersion::new(0, 1, 0);
    assert_eq!(format!("{}", v), "0.1.0");
}

#[test]
fn test_plugin_kind_display() {
    assert_eq!(format!("{}", PluginKind::Generator), "generator");
    assert_eq!(format!("{}", PluginKind::Exporter), "exporter");
    assert_eq!(format!("{}", PluginKind::Sink), "sink");
    assert_eq!(format!("{}", PluginKind::Transform), "transform");
}

// ---------------------------------------------------------------------------
// PluginRegistry tests
// ---------------------------------------------------------------------------

#[test]
fn test_registry_register_and_lookup_exporter() {
    let mut registry = PluginRegistry::new();
    let exporter = Arc::new(DummyExporter::new("test_fmt"));
    registry.register_exporter(exporter).unwrap();

    assert!(registry.has_exporter("test_fmt"));
    assert!(registry.get_exporter("test_fmt").is_some());
    assert!(registry.get_exporter_plugin("test_fmt").is_some());
    assert!(registry.get_exporter("unknown").is_none());
}

#[test]
fn test_registry_duplicate_rejection() {
    let mut registry = PluginRegistry::new();
    registry
        .register_exporter(Arc::new(DummyExporter::new("dup")))
        .unwrap();

    let result = registry.register_exporter(Arc::new(DummyExporter::new("dup")));
    assert!(result.is_err());
    let err_msg = format!("{}", result.unwrap_err());
    assert!(err_msg.contains("already registered"));
}

#[test]
fn test_registry_register_transform() {
    let mut registry = PluginRegistry::new();
    registry
        .register_transform(Arc::new(NoopTransform::new("noop")))
        .unwrap();

    assert!(registry.get_transform("noop").is_some());
    assert!(registry.get_transform("missing").is_none());
}

#[test]
fn test_registry_duplicate_transform_rejection() {
    let mut registry = PluginRegistry::new();
    registry
        .register_transform(Arc::new(NoopTransform::new("t1")))
        .unwrap();

    let result = registry.register_transform(Arc::new(NoopTransform::new("t1")));
    assert!(result.is_err());
}

#[test]
fn test_registry_list_all() {
    let mut registry = PluginRegistry::new();
    registry
        .register_exporter(Arc::new(DummyExporter::new("fmt1")))
        .unwrap();
    registry
        .register_exporter(Arc::new(DummyExporter::new("fmt2")))
        .unwrap();
    registry
        .register_transform(Arc::new(NoopTransform::new("tr1")))
        .unwrap();

    let all = registry.list_all();
    assert_eq!(all.len(), 3);

    let names: Vec<&str> = all.iter().map(|m| m.name.as_str()).collect();
    assert!(names.contains(&"fmt1"));
    assert!(names.contains(&"fmt2"));
    assert!(names.contains(&"tr1"));
}

#[test]
fn test_registry_list_names() {
    let mut registry = PluginRegistry::new();
    registry
        .register_exporter(Arc::new(DummyExporter::new("json")))
        .unwrap();
    registry
        .register_exporter(Arc::new(DummyExporter::new("csv")))
        .unwrap();

    let names = registry.list_exporter_names();
    assert_eq!(names.len(), 2);
    assert!(names.contains(&"json"));
    assert!(names.contains(&"csv"));
}

#[test]
fn test_registry_plugin_count() {
    let mut registry = PluginRegistry::new();
    assert_eq!(registry.plugin_count(), 0);

    registry
        .register_exporter(Arc::new(DummyExporter::new("e1")))
        .unwrap();
    registry
        .register_transform(Arc::new(NoopTransform::new("t1")))
        .unwrap();
    assert_eq!(registry.plugin_count(), 2);
    assert_eq!(registry.count_by_kind(PluginKind::Exporter), 1);
    assert_eq!(registry.count_by_kind(PluginKind::Transform), 1);
    assert_eq!(registry.count_by_kind(PluginKind::Generator), 0);
}

#[test]
fn test_registry_default() {
    let registry = PluginRegistry::default();
    assert_eq!(registry.plugin_count(), 0);
}

// ---------------------------------------------------------------------------
// TransformPipeline tests
// ---------------------------------------------------------------------------

fn make_test_schema() -> DataSchema {
    let mut schema = DataSchema::new("test".to_string(), "1.0".to_string());
    schema.fields.push(FieldDefinition {
        name: "name".to_string(),
        field_type: FieldType::String {
            min_length: None,
            max_length: None,
            pattern: None,
        },
        constraints: vec![],
        required: true,
        default: None,
        description: None,
    });
    schema.fields.push(FieldDefinition {
        name: "age".to_string(),
        field_type: FieldType::Integer {
            min: None,
            max: None,
        },
        constraints: vec![],
        required: true,
        default: None,
        description: None,
    });
    schema
}

fn make_test_row(schema: &DataSchema, name: &str, age: i64) -> DataRow {
    let ctx = GenerationContext::from_schema(schema);
    let mut row = DataRow::with_capacity(schema.fields.len());
    row.set_field(
        "name".to_string(),
        DataValue::String(name.to_string()),
        Some(&ctx),
    );
    row.set_field("age".to_string(), DataValue::Integer(age), Some(&ctx));
    row
}

#[test]
fn test_pipeline_empty_is_noop() {
    let schema = make_test_schema();
    let ctx = TransformContext::new(&schema);
    let rows = vec![make_test_row(&schema, "Alice", 30)];

    let pipeline = TransformPipeline::new();
    assert!(pipeline.is_empty());

    let result = pipeline.apply_batch(rows, &ctx).unwrap();
    assert_eq!(result.len(), 1);
}

#[test]
fn test_pipeline_noop_transform() {
    let schema = make_test_schema();
    let ctx = TransformContext::new(&schema);
    let rows = vec![
        make_test_row(&schema, "Alice", 30),
        make_test_row(&schema, "Bob", 25),
    ];

    let mut pipeline = TransformPipeline::new();
    pipeline.add(Arc::new(NoopTransform::new("noop")));
    assert_eq!(pipeline.len(), 1);

    let result = pipeline.apply_batch(rows, &ctx).unwrap();
    assert_eq!(result.len(), 2);
}

#[test]
fn test_pipeline_drop_all_short_circuits() {
    let schema = make_test_schema();
    let ctx = TransformContext::new(&schema);
    let rows = vec![
        make_test_row(&schema, "Alice", 30),
        make_test_row(&schema, "Bob", 25),
    ];

    let mut pipeline = TransformPipeline::new();
    pipeline.add(Arc::new(DropAllTransform::new()));
    // This noop should be skipped due to short-circuit
    pipeline.add(Arc::new(NoopTransform::new("after_drop")));

    let result = pipeline.apply_batch(rows, &ctx).unwrap();
    assert!(result.is_empty());
}

#[test]
fn test_pipeline_empty_input() {
    let schema = make_test_schema();
    let ctx = TransformContext::new(&schema);
    let rows: Vec<DataRow> = vec![];

    let mut pipeline = TransformPipeline::new();
    pipeline.add(Arc::new(NoopTransform::new("noop")));

    let result = pipeline.apply_batch(rows, &ctx).unwrap();
    assert!(result.is_empty());
}

#[test]
fn test_pipeline_debug() {
    let mut pipeline = TransformPipeline::new();
    pipeline.add(Arc::new(NoopTransform::new("first")));
    pipeline.add(Arc::new(NoopTransform::new("second")));

    let debug = format!("{:?}", pipeline);
    assert!(debug.contains("first"));
    assert!(debug.contains("second"));
}
