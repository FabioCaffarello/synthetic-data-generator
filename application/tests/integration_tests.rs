//! Integration tests — full YAML → generate → export → validate roundtrips.
//!
//! Each test creates a temporary directory, writes a YAML config,
//! runs the generation pipeline, and validates the output files.

use std::fs;
use std::path::Path;
use std::sync::Arc;
use tempfile::TempDir;

use synthetic_data_application::ServiceContainer;
use synthetic_data_core::domain::*;
use synthetic_data_core::ports::DataGeneratorPort;
use synthetic_data_infrastructure::capabilities::generators::DefaultDataGenerator;
use synthetic_data_infrastructure::config::yaml::{convert_config_to_schema, parse_from_str};

// ---------------------------------------------------------------------------
// Helper
// ---------------------------------------------------------------------------

fn write_yaml(dir: &Path, content: &str) -> std::path::PathBuf {
    let path = dir.join("config.yaml");
    fs::write(&path, content).expect("write yaml");
    path
}

fn assert_file_nonempty(path: &Path) {
    assert!(path.exists(), "Expected file to exist: {}", path.display());
    let meta = fs::metadata(path).unwrap();
    assert!(
        meta.len() > 0,
        "Expected non-empty file: {}",
        path.display()
    );
}

// ---------------------------------------------------------------------------
// 1. Basic users — JSON
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_basic_users_json_roundtrip() {
    let tmp = TempDir::new().unwrap();
    let yaml = r#"
version: "1.0"
generation:
  seed: 42
  row_count: 50
schemas:
  - name: "users"
    fields:
      - name: "id"
        type: "uuid"
        required: true
      - name: "email"
        type: "string"
        pattern: "email"
        required: true
      - name: "age"
        type: "integer"
        required: true
        constraints:
          - range:
              min: 18
              max: 80
      - name: "active"
        type: "boolean"
        required: true
export:
  format: "json"
  output:
    path: "PLACEHOLDER"
"#;

    let yaml_path = write_yaml(tmp.path(), yaml);
    let mut container = ServiceContainer::from_yaml(&yaml_path).unwrap();
    container.config_mut().export.as_mut().unwrap().output.path = tmp
        .path()
        .join("{schema_name}.json")
        .to_string_lossy()
        .to_string();

    let results = container.generate_all(None).await.unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].schema_name, "users");
    assert_eq!(results[0].row_count, 50);
    assert_file_nonempty(Path::new(&results[0].export_path));
    assert_file_nonempty(Path::new(&results[0].schema_path));

    // Verify JSON is parseable
    let content = fs::read_to_string(&results[0].export_path).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&content).unwrap();
    assert!(parsed.is_array());
    assert_eq!(parsed.as_array().unwrap().len(), 50);
}

// ---------------------------------------------------------------------------
// 2. Basic users — CSV
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_basic_users_csv_roundtrip() {
    let tmp = TempDir::new().unwrap();
    let yaml = r#"
version: "1.0"
generation:
  seed: 42
  row_count: 25
schemas:
  - name: "users"
    fields:
      - name: "name"
        type: "string"
        required: true
      - name: "score"
        type: "float"
        min: 0.0
        max: 100.0
        precision: 2
        required: true
export:
  format: "csv"
  output:
    path: "PLACEHOLDER"
"#;

    let yaml_path = write_yaml(tmp.path(), yaml);
    let mut container = ServiceContainer::from_yaml(&yaml_path).unwrap();
    container.config_mut().export.as_mut().unwrap().output.path = tmp
        .path()
        .join("{schema_name}.csv")
        .to_string_lossy()
        .to_string();

    let results = container.generate_all(None).await.unwrap();
    assert_eq!(results[0].row_count, 25);
    assert_file_nonempty(Path::new(&results[0].export_path));

    // CSV should have header + 25 data rows
    let content = fs::read_to_string(&results[0].export_path).unwrap();
    let lines: Vec<&str> = content.lines().collect();
    assert_eq!(lines.len(), 26, "Expected 1 header + 25 data rows");
}

// ---------------------------------------------------------------------------
// 3. Basic users — Parquet
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_basic_users_parquet_roundtrip() {
    let tmp = TempDir::new().unwrap();
    let yaml = r#"
version: "1.0"
generation:
  seed: 42
  row_count: 100
schemas:
  - name: "events"
    fields:
      - name: "event_id"
        type: "uuid"
        required: true
      - name: "value"
        type: "integer"
        required: true
      - name: "timestamp"
        type: "date_time"
        required: true
export:
  format: "parquet"
  output:
    path: "PLACEHOLDER"
"#;

    let yaml_path = write_yaml(tmp.path(), yaml);
    let mut container = ServiceContainer::from_yaml(&yaml_path).unwrap();
    container.config_mut().export.as_mut().unwrap().output.path = tmp
        .path()
        .join("{schema_name}.parquet")
        .to_string_lossy()
        .to_string();

    let results = container.generate_all(None).await.unwrap();
    assert_eq!(results[0].row_count, 100);
    assert_file_nonempty(Path::new(&results[0].export_path));
    // Parquet files start with "PAR1" magic bytes
    let bytes = fs::read(&results[0].export_path).unwrap();
    assert_eq!(&bytes[..4], b"PAR1", "Expected Parquet magic bytes");
}

// ---------------------------------------------------------------------------
// 4. Basic users — Avro
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_basic_users_avro_roundtrip() {
    let tmp = TempDir::new().unwrap();
    let yaml = r#"
version: "1.0"
generation:
  seed: 42
  row_count: 30
schemas:
  - name: "logs"
    fields:
      - name: "level"
        type: "string"
        required: true
      - name: "message"
        type: "string"
        required: true
export:
  format: "avro"
  output:
    path: "PLACEHOLDER"
"#;

    let yaml_path = write_yaml(tmp.path(), yaml);
    let mut container = ServiceContainer::from_yaml(&yaml_path).unwrap();
    container.config_mut().export.as_mut().unwrap().output.path = tmp
        .path()
        .join("{schema_name}.avro")
        .to_string_lossy()
        .to_string();

    let results = container.generate_all(None).await.unwrap();
    assert_eq!(results[0].row_count, 30);
    assert_file_nonempty(Path::new(&results[0].export_path));
    // Avro files start with "Obj\x01" magic bytes
    let bytes = fs::read(&results[0].export_path).unwrap();
    assert_eq!(&bytes[..4], b"Obj\x01", "Expected Avro magic bytes");
}

// ---------------------------------------------------------------------------
// 5. Deterministic seed produces identical output
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_deterministic_seed() {
    let generator = Arc::new(DefaultDataGenerator::with_seed(Some(12345)));
    let yaml = r#"
version: "1.0"
generation:
  seed: 12345
  row_count: 10
schemas:
  - name: "test"
    fields:
      - name: "value"
        type: "integer"
        required: true
"#;

    let config = parse_from_str(yaml).unwrap();
    let schema = convert_config_to_schema(&config.schemas[0]).unwrap();

    let ctx = GenerationContext::from_schema(&schema);
    let rows1 = generator.generate_rows(&schema, 10).await.unwrap();

    // Same seed should produce same data
    let generator2 = Arc::new(DefaultDataGenerator::with_seed(Some(12345)));
    let rows2 = generator2.generate_rows(&schema, 10).await.unwrap();

    for (i, (r1, r2)) in rows1.iter().zip(rows2.iter()).enumerate() {
        let v1 = r1.get_field_value("value", Some(&ctx));
        let v2 = r2.get_field_value("value", Some(&ctx));
        assert_eq!(v1, v2, "Row {} values differ with same seed", i);
    }
}

// ---------------------------------------------------------------------------
// 6. Schema validation catches invalid configs
// ---------------------------------------------------------------------------

#[test]
fn test_invalid_config_rejected() {
    let yaml = r#"
version: "1.0"
generation:
  row_count: 0
schemas: []
"#;

    let tmp = TempDir::new().unwrap();
    let yaml_path = write_yaml(tmp.path(), yaml);
    let result = ServiceContainer::from_yaml(&yaml_path);
    assert!(
        result.is_err(),
        "Expected validation error for empty schemas"
    );
}

// ---------------------------------------------------------------------------
// 7. Multiple schemas in one config
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_multi_schema_generation() {
    let tmp = TempDir::new().unwrap();
    let yaml = r#"
version: "1.0"
generation:
  seed: 42
  row_count: 20
schemas:
  - name: "products"
    fields:
      - name: "sku"
        type: "string"
        required: true
      - name: "price"
        type: "float"
        min: 1.0
        max: 1000.0
        required: true
  - name: "categories"
    fields:
      - name: "name"
        type: "string"
        required: true
export:
  format: "json"
  output:
    path: "PLACEHOLDER"
"#;

    let yaml_path = write_yaml(tmp.path(), yaml);
    let mut container = ServiceContainer::from_yaml(&yaml_path).unwrap();
    container.config_mut().export.as_mut().unwrap().output.path = tmp
        .path()
        .join("{schema_name}.json")
        .to_string_lossy()
        .to_string();

    let results = container.generate_all(None).await.unwrap();
    assert_eq!(results.len(), 2);
    assert_eq!(results[0].schema_name, "products");
    assert_eq!(results[1].schema_name, "categories");

    for r in &results {
        assert_eq!(r.row_count, 20);
        assert_file_nonempty(Path::new(&r.export_path));
    }
}

// ---------------------------------------------------------------------------
// 8. Boolean with probability
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_boolean_generation_with_probability() {
    let generator = Arc::new(DefaultDataGenerator::with_seed(Some(42)));
    let yaml = r#"
version: "1.0"
generation:
  seed: 42
  row_count: 1000
schemas:
  - name: "flags"
    fields:
      - name: "is_premium"
        type: "boolean"
        true_probability: 0.3
        required: true
"#;

    let config = parse_from_str(yaml).unwrap();
    let schema = convert_config_to_schema(&config.schemas[0]).unwrap();
    let ctx = GenerationContext::from_schema(&schema);
    let rows = generator.generate_rows(&schema, 1000).await.unwrap();

    let true_count = rows
        .iter()
        .filter(|r| {
            matches!(
                r.get_field_value("is_premium", Some(&ctx)),
                Some(DataValue::Boolean(true))
            )
        })
        .count();

    // With p=0.3 and n=1000, expect ~300. Allow 15% margin.
    assert!(
        (200..400).contains(&true_count),
        "Expected ~300 true values, got {}",
        true_count
    );
}

// ---------------------------------------------------------------------------
// 9. Output directory override from CLI
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_output_dir_override() {
    let tmp = TempDir::new().unwrap();
    let output_dir = tmp.path().join("custom_output");
    let yaml = r#"
version: "1.0"
generation:
  seed: 42
  row_count: 5
schemas:
  - name: "tiny"
    fields:
      - name: "val"
        type: "integer"
        required: true
export:
  format: "json"
  output:
    path: "/dev/null"
"#;

    let yaml_path = write_yaml(tmp.path(), yaml);
    let container = ServiceContainer::from_yaml(&yaml_path).unwrap();
    let results = container
        .generate_all(Some(output_dir.as_path()))
        .await
        .unwrap();

    assert!(
        results[0].export_path.contains("custom_output"),
        "Expected output in custom_output dir, got: {}",
        results[0].export_path
    );
    assert_file_nonempty(Path::new(&results[0].export_path));
}

// ---------------------------------------------------------------------------
// 10. Large dataset generation (1000 rows)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_large_dataset_generation() {
    let tmp = TempDir::new().unwrap();
    let yaml = r#"
version: "1.0"
generation:
  seed: 99
  row_count: 1000
schemas:
  - name: "big_table"
    fields:
      - name: "id"
        type: "uuid"
        required: true
      - name: "name"
        type: "string"
        required: true
      - name: "amount"
        type: "float"
        min: 0.01
        max: 10000.0
        precision: 2
        required: true
      - name: "active"
        type: "boolean"
        required: true
      - name: "created"
        type: "date_time"
        required: true
export:
  format: "json"
  output:
    path: "PLACEHOLDER"
"#;

    let yaml_path = write_yaml(tmp.path(), yaml);
    let mut container = ServiceContainer::from_yaml(&yaml_path).unwrap();
    container.config_mut().export.as_mut().unwrap().output.path = tmp
        .path()
        .join("{schema_name}.json")
        .to_string_lossy()
        .to_string();

    let results = container.generate_all(None).await.unwrap();
    assert_eq!(results[0].row_count, 1000);

    // Parse back and verify row count
    let content = fs::read_to_string(&results[0].export_path).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&content).unwrap();
    assert_eq!(parsed.as_array().unwrap().len(), 1000);
}

// ---------------------------------------------------------------------------
// 11. JSON Schema validation of output
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_json_schema_generated_alongside() {
    let tmp = TempDir::new().unwrap();
    let yaml = r#"
version: "1.0"
generation:
  seed: 42
  row_count: 10
schemas:
  - name: "with_schema"
    fields:
      - name: "name"
        type: "string"
        required: true
      - name: "count"
        type: "integer"
        required: true
export:
  format: "json"
  output:
    path: "PLACEHOLDER"
"#;

    let yaml_path = write_yaml(tmp.path(), yaml);
    let mut container = ServiceContainer::from_yaml(&yaml_path).unwrap();
    container.config_mut().export.as_mut().unwrap().output.path = tmp
        .path()
        .join("{schema_name}.json")
        .to_string_lossy()
        .to_string();

    let results = container.generate_all(None).await.unwrap();

    // Schema file should be valid JSON
    let schema_content = fs::read_to_string(&results[0].schema_path).unwrap();
    let schema: serde_json::Value = serde_json::from_str(&schema_content).unwrap();
    assert_eq!(
        schema.get("type").and_then(|v| v.as_str()),
        Some("object"),
        "JSON Schema should have type=object"
    );
    assert!(
        schema.get("properties").is_some(),
        "JSON Schema should have properties"
    );
}

// ---------------------------------------------------------------------------
// 12. Quality analysis on generated data
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_quality_analysis_on_generated_data() {
    let generator = Arc::new(DefaultDataGenerator::with_seed(Some(42)));
    let yaml = r#"
version: "1.0"
generation:
  seed: 42
  row_count: 100
schemas:
  - name: "quality_test"
    fields:
      - name: "id"
        type: "uuid"
        required: true
        constraints:
          - "unique"
      - name: "value"
        type: "integer"
        required: true
"#;

    let config = parse_from_str(yaml).unwrap();
    let schema = convert_config_to_schema(&config.schemas[0]).unwrap();
    let rows = generator.generate_rows(&schema, 100).await.unwrap();

    let mut dataset = DataSet::new("quality_test".to_string(), schema);
    for row in rows {
        dataset.add_row(row).unwrap();
    }

    let report = QualityAnalysisService::analyze_dataset(&dataset).unwrap();
    assert!(
        report.overall_score > 0.5,
        "Expected reasonable quality score, got {}",
        report.overall_score
    );
    assert_eq!(report.total_rows, 100);
}
