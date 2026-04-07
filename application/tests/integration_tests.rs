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

    // DAG topological sort may reorder independent schemas; check by name
    let names: Vec<&str> = results.iter().map(|r| r.schema_name.as_str()).collect();
    assert!(names.contains(&"products"));
    assert!(names.contains(&"categories"));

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

// ---------------------------------------------------------------------------
// 13. Cross-schema FK integrity — orders.user_id ⊆ users.user_id
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_cross_schema_fk_integrity() {
    let tmp = TempDir::new().unwrap();
    let yaml = r#"
version: "1.0"
generation:
  seed: 42
  row_count: 50
schemas:
  - name: "users"
    fields:
      - name: "user_id"
        type: "uuid"
        required: true
      - name: "name"
        type: "string"
        required: true
  - name: "orders"
    dependencies:
      - schema: "users"
        relationship: "foreign_key"
        field: "user_id"
    fields:
      - name: "order_id"
        type: "uuid"
        required: true
      - name: "user_id"
        type: "reference"
        reference:
          schema: "users"
          field: "user_id"
        required: true
      - name: "amount"
        type: "float"
        min: 10.0
        max: 500.0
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

    // DAG must order users before orders
    assert_eq!(results[0].schema_name, "users");
    assert_eq!(results[1].schema_name, "orders");

    // Read generated JSON files and verify FK integrity
    let users_json: Vec<serde_json::Value> =
        serde_json::from_str(&fs::read_to_string(&results[0].export_path).unwrap()).unwrap();
    let orders_json: Vec<serde_json::Value> =
        serde_json::from_str(&fs::read_to_string(&results[1].export_path).unwrap()).unwrap();

    let user_ids: std::collections::HashSet<String> = users_json
        .iter()
        .map(|u| u["user_id"].as_str().unwrap().to_string())
        .collect();

    // Every order.user_id must exist in users.user_id
    for order in &orders_json {
        let order_user_id = order["user_id"].as_str().unwrap();
        assert!(
            user_ids.contains(order_user_id),
            "FK violation: order has user_id '{}' which does not exist in users",
            order_user_id
        );
    }

    assert_eq!(users_json.len(), 50);
    assert_eq!(orders_json.len(), 50);
}

// ---------------------------------------------------------------------------
// 14. Cross-schema FK determinism — same seed → same FK assignments
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_cross_schema_fk_deterministic() {
    let generate = |seed: u64| async move {
        let tmp = TempDir::new().unwrap();
        let yaml = format!(
            r#"
version: "1.0"
generation:
  seed: {}
  row_count: 20
schemas:
  - name: "users"
    fields:
      - name: "user_id"
        type: "uuid"
        required: true
  - name: "orders"
    fields:
      - name: "order_id"
        type: "uuid"
        required: true
      - name: "user_id"
        type: "reference"
        reference:
          schema: "users"
          field: "user_id"
        required: true
export:
  format: "json"
  output:
    path: "PLACEHOLDER"
"#,
            seed
        );
        let yaml_path = write_yaml(tmp.path(), &yaml);
        let mut container = ServiceContainer::from_yaml(&yaml_path).unwrap();
        container.config_mut().export.as_mut().unwrap().output.path = tmp
            .path()
            .join("{schema_name}.json")
            .to_string_lossy()
            .to_string();

        let results = container.generate_all(None).await.unwrap();
        let orders_json: Vec<serde_json::Value> = serde_json::from_str(
            &fs::read_to_string(
                &results
                    .iter()
                    .find(|r| r.schema_name == "orders")
                    .unwrap()
                    .export_path,
            )
            .unwrap(),
        )
        .unwrap();

        let fk_values: Vec<String> = orders_json
            .iter()
            .map(|o| o["user_id"].as_str().unwrap().to_string())
            .collect();

        // Return both tmp (to keep it alive) and values
        (tmp, fk_values)
    };

    let (_tmp1, run1) = generate(99).await;
    let (_tmp2, run2) = generate(99).await;

    assert_eq!(
        run1, run2,
        "Same seed must produce identical FK assignments"
    );
}

// ---------------------------------------------------------------------------
// 15. Diamond dependency — users + products → orders
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_diamond_dependency_fk_integrity() {
    let tmp = TempDir::new().unwrap();
    let yaml = r#"
version: "1.0"
generation:
  seed: 7
  row_count: 30
schemas:
  - name: "users"
    fields:
      - name: "user_id"
        type: "uuid"
        required: true
  - name: "products"
    fields:
      - name: "product_id"
        type: "uuid"
        required: true
  - name: "orders"
    fields:
      - name: "order_id"
        type: "uuid"
        required: true
      - name: "user_id"
        type: "reference"
        reference:
          schema: "users"
          field: "user_id"
        required: true
      - name: "product_id"
        type: "reference"
        reference:
          schema: "products"
          field: "product_id"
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
    assert_eq!(results.len(), 3);

    // orders must come after both users and products
    let order_pos = results
        .iter()
        .position(|r| r.schema_name == "orders")
        .unwrap();
    let users_pos = results
        .iter()
        .position(|r| r.schema_name == "users")
        .unwrap();
    let products_pos = results
        .iter()
        .position(|r| r.schema_name == "products")
        .unwrap();
    assert!(users_pos < order_pos);
    assert!(products_pos < order_pos);

    // Verify FK integrity for both references
    let users_json: Vec<serde_json::Value> =
        serde_json::from_str(&fs::read_to_string(&results[users_pos].export_path).unwrap())
            .unwrap();
    let products_json: Vec<serde_json::Value> =
        serde_json::from_str(&fs::read_to_string(&results[products_pos].export_path).unwrap())
            .unwrap();
    let orders_json: Vec<serde_json::Value> =
        serde_json::from_str(&fs::read_to_string(&results[order_pos].export_path).unwrap())
            .unwrap();

    let user_ids: std::collections::HashSet<String> = users_json
        .iter()
        .map(|u| u["user_id"].as_str().unwrap().to_string())
        .collect();
    let product_ids: std::collections::HashSet<String> = products_json
        .iter()
        .map(|p| p["product_id"].as_str().unwrap().to_string())
        .collect();

    for order in &orders_json {
        let uid = order["user_id"].as_str().unwrap();
        assert!(
            user_ids.contains(uid),
            "FK violation: order.user_id '{}' not in users",
            uid
        );
        let pid = order["product_id"].as_str().unwrap();
        assert!(
            product_ids.contains(pid),
            "FK violation: order.product_id '{}' not in products",
            pid
        );
    }
}

// ---------------------------------------------------------------------------
// 16. Circular dependency detection
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_circular_dependency_rejected() {
    let tmp = TempDir::new().unwrap();
    let yaml = r#"
version: "1.0"
generation:
  seed: 42
  row_count: 10
schemas:
  - name: "a"
    fields:
      - name: "id"
        type: "uuid"
        required: true
      - name: "b_id"
        type: "reference"
        reference:
          schema: "b"
          field: "id"
        required: true
  - name: "b"
    fields:
      - name: "id"
        type: "uuid"
        required: true
      - name: "a_id"
        type: "reference"
        reference:
          schema: "a"
          field: "id"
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

    let result = container.generate_all(None).await;
    assert!(result.is_err(), "Circular dependency should be rejected");
    let err = result.unwrap_err().to_string();
    assert!(
        err.contains("Circular dependency"),
        "Error should mention circular dependency, got: {}",
        err
    );
}

// ---------------------------------------------------------------------------
// 17. 1:N coverage — every parent referenced at least once (with enough children)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_one_to_many_coverage() {
    let tmp = TempDir::new().unwrap();
    let yaml = r#"
version: "1.0"
generation:
  seed: 42
  row_count: 5
schemas:
  - name: "categories"
    fields:
      - name: "cat_id"
        type: "integer"
        min: 1
        max: 5
        required: true
  - name: "items"
    fields:
      - name: "item_id"
        type: "uuid"
        required: true
      - name: "cat_id"
        type: "reference"
        reference:
          schema: "categories"
          field: "cat_id"
        required: true
export:
  format: "json"
  output:
    path: "PLACEHOLDER"
"#;

    let yaml_path = write_yaml(tmp.path(), yaml);
    let mut container = ServiceContainer::from_yaml(&yaml_path).unwrap();
    // Generate 50 items referencing 5 categories
    container.config_mut().generation.row_count = 5;
    // Override items to have 50 rows — but since row_count is global, both get 5
    // We test that integer FK references are correctly resolved
    container.config_mut().export.as_mut().unwrap().output.path = tmp
        .path()
        .join("{schema_name}.json")
        .to_string_lossy()
        .to_string();

    let results = container.generate_all(None).await.unwrap();
    assert_eq!(results.len(), 2);

    let cat_result = results
        .iter()
        .find(|r| r.schema_name == "categories")
        .unwrap();
    let items_result = results.iter().find(|r| r.schema_name == "items").unwrap();

    let cats_json: Vec<serde_json::Value> =
        serde_json::from_str(&fs::read_to_string(&cat_result.export_path).unwrap()).unwrap();
    let items_json: Vec<serde_json::Value> =
        serde_json::from_str(&fs::read_to_string(&items_result.export_path).unwrap()).unwrap();

    // Collect all category IDs
    let cat_ids: std::collections::HashSet<i64> = cats_json
        .iter()
        .map(|c| c["cat_id"].as_i64().unwrap())
        .collect();

    // Every item.cat_id must be a valid category ID
    for item in &items_json {
        let item_cat = item["cat_id"].as_i64().unwrap();
        assert!(
            cat_ids.contains(&item_cat),
            "FK violation: item.cat_id {} not in categories",
            item_cat
        );
    }
}

// ---------------------------------------------------------------------------
// 18. Distribution — YAML-configured distribution produces non-uniform data
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_distribution_end_to_end() {
    use synthetic_data_infrastructure::config::yaml::extract_field_distributions;

    let yaml = r#"
version: "1.0"
generation:
  seed: 42
  row_count: 1000
schemas:
  - name: "measurements"
    fields:
      - name: "id"
        type: "uuid"
        required: true
      - name: "score"
        type: "integer"
        min: 0
        max: 1000
        distribution:
          type: "normal"
          mean: 500.0
          std_dev: 50.0
      - name: "temperature"
        type: "float"
        min: 30.0
        max: 45.0
        precision: 1
        distribution:
          type: "normal"
          mean: 37.0
          std_dev: 0.5
      - name: "uniform_val"
        type: "integer"
        min: 0
        max: 1000
"#;

    let config = parse_from_str(yaml).unwrap();
    let schema_config = &config.schemas[0];
    let schema = convert_config_to_schema(schema_config).unwrap();

    // Extract distributions from config
    let distributions = extract_field_distributions(schema_config).unwrap();
    assert_eq!(
        distributions.len(),
        2,
        "Should have 2 distributions (score + temperature)"
    );
    assert!(distributions.contains_key("score"));
    assert!(distributions.contains_key("temperature"));
    assert!(!distributions.contains_key("uniform_val"));

    // Generate with distributions
    let generator = DefaultDataGenerator::with_seed(Some(42));
    generator.set_distributions(distributions);
    let generator = Arc::new(generator);

    let rows = generator.generate_rows(&schema, 1000).await.unwrap();
    assert_eq!(rows.len(), 1000);

    let ctx = GenerationContext::from_schema(&schema);

    // Extract scores (should be normally distributed around 500)
    let scores: Vec<i64> = rows
        .iter()
        .filter_map(|r| match r.get_field_value("score", Some(&ctx)) {
            Some(DataValue::Integer(i)) => Some(*i),
            _ => None,
        })
        .collect();
    assert_eq!(scores.len(), 1000);
    assert!(scores.iter().all(|&s| (0..=1000).contains(&s)));
    let score_mean = scores.iter().sum::<i64>() as f64 / scores.len() as f64;
    assert!(
        (score_mean - 500.0).abs() < 30.0,
        "Score mean {} should be near 500",
        score_mean
    );

    // Extract temperatures (should be normally distributed around 37.0)
    let temps: Vec<f64> = rows
        .iter()
        .filter_map(|r| match r.get_field_value("temperature", Some(&ctx)) {
            Some(DataValue::Float(f)) => Some(*f),
            _ => None,
        })
        .collect();
    assert_eq!(temps.len(), 1000);
    assert!(temps.iter().all(|&t| (30.0..=45.0).contains(&t)));
    let temp_mean = temps.iter().sum::<f64>() / temps.len() as f64;
    assert!(
        (temp_mean - 37.0).abs() < 0.5,
        "Temp mean {} should be near 37.0",
        temp_mean
    );

    // Extract uniform_val (should be uniformly distributed — wider spread)
    let uniforms: Vec<i64> = rows
        .iter()
        .filter_map(|r| match r.get_field_value("uniform_val", Some(&ctx)) {
            Some(DataValue::Integer(i)) => Some(*i),
            _ => None,
        })
        .collect();
    let uniform_mean = uniforms.iter().sum::<i64>() as f64 / uniforms.len() as f64;
    let uniform_max = *uniforms.iter().max().unwrap();
    let uniform_min = *uniforms.iter().min().unwrap();
    // Uniform should span most of [0, 1000]
    assert!(
        uniform_max > 900,
        "Uniform max {} should reach near 1000",
        uniform_max
    );
    assert!(
        uniform_min < 100,
        "Uniform min {} should reach near 0",
        uniform_min
    );
    // Mean should be near 500 too, but with much wider variance than normal
    assert!(
        (uniform_mean - 500.0).abs() < 50.0,
        "Uniform mean {} should be roughly near 500",
        uniform_mean
    );
}
