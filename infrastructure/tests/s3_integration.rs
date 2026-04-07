//! S3/MinIO integration tests — real runtime validation.
//!
//! These tests require a running MinIO instance at localhost:9000.
//! Tests that need MinIO are `#[ignore]`-gated so `cargo test --workspace`
//! passes cleanly without infrastructure.
//!
//! Run MinIO-dependent tests with:
//!   cargo test -p synthetic_data_infrastructure --test s3_integration -- --ignored --nocapture
//!
//! Prerequisites:
//!   - MinIO running at http://localhost:9000 (minioadmin/minioadmin)
//!   - Buckets "syngen" and "test-bucket" created

use std::sync::Arc;
use synthetic_data_core::config::S3Config;
use synthetic_data_core::domain::*;
use synthetic_data_core::ports::{DataExporterPort, ObjectStoragePort};
use synthetic_data_infrastructure::adapters::storage::router::build_router;
use synthetic_data_infrastructure::adapters::storage::{
    LocalFileStorage, S3ObjectStorage, StorageBackedExporter, StorageRouter,
};
use synthetic_data_infrastructure::capabilities::exporters::json::JsonExporter;

// ---------------------------------------------------------------------------
// Helper
// ---------------------------------------------------------------------------

fn minio_config() -> S3Config {
    S3Config {
        enabled: Some(true),
        bucket: Some("syngen".into()),
        region: Some("us-east-1".into()),
        endpoint: Some("http://localhost:9000".into()),
        access_key_id: Some("minioadmin".into()),
        secret_access_key: Some("minioadmin".into()),
        force_path_style: Some(true),
        allow_http: Some(true),
    }
}

fn minio_config_bucket(bucket: &str) -> S3Config {
    S3Config {
        bucket: Some(bucket.into()),
        ..minio_config()
    }
}

fn make_test_dataset(name: &str, row_count: usize) -> DataSet {
    let mut schema = DataSchema::new(name.to_string(), "1.0".to_string());
    schema
        .add_field(FieldDefinition {
            name: "id".to_string(),
            field_type: FieldType::Integer {
                min: None,
                max: None,
            },
            constraints: vec![],
            required: true,
            default: None,
            description: None,
        })
        .unwrap();
    schema
        .add_field(FieldDefinition {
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
        })
        .unwrap();

    let ctx = GenerationContext::from_schema(&schema);
    let mut dataset = DataSet::new(name.to_string(), schema);
    for i in 0..row_count {
        let mut row = DataRow::new();
        row.set_field("id".to_string(), DataValue::Integer(i as i64), Some(&ctx));
        row.set_field(
            "name".to_string(),
            DataValue::String(format!("user_{}", i)),
            Some(&ctx),
        );
        dataset.add_row(row).unwrap();
    }
    dataset
}

/// Check MinIO connectivity before each test.
async fn assert_minio_reachable() {
    let config = minio_config();
    let storage = S3ObjectStorage::from_config(&config)
        .expect("Failed to build S3 client — is MinIO running at localhost:9000?");

    // Try a simple put to confirm connectivity
    let probe_result = storage
        .put("__probe__/connectivity.txt", b"ok".to_vec())
        .await;
    assert!(
        probe_result.is_ok(),
        "MinIO not reachable at localhost:9000: {:?}",
        probe_result.err()
    );
    // Clean up probe
    let _ = storage.delete("__probe__/connectivity.txt").await;
}

// ===========================================================================
// HAPPY PATH TESTS
// ===========================================================================

// ---------------------------------------------------------------------------
// 1. Basic S3 CRUD — put, get, exists, delete
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires MinIO — run with --ignored"]
async fn test_s3_crud_lifecycle() {
    assert_minio_reachable().await;

    let storage = S3ObjectStorage::from_config(&minio_config()).unwrap();
    let key = "integration-test/crud_test.txt";
    let data = b"hello from integration test".to_vec();

    // PUT
    let put_result = storage.put(key, data.clone()).await.unwrap();
    assert_eq!(
        put_result.path,
        "s3://syngen/integration-test/crud_test.txt"
    );
    assert_eq!(put_result.size_bytes, data.len() as u64);

    // EXISTS
    assert!(storage.exists(key).await.unwrap());

    // GET
    let fetched = storage.get(key).await.unwrap();
    assert_eq!(fetched, data);

    // DELETE
    storage.delete(key).await.unwrap();
    assert!(!storage.exists(key).await.unwrap());
}

// ---------------------------------------------------------------------------
// 2. PUT with full s3:// URI (not just bare key)
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires MinIO — run with --ignored"]
async fn test_s3_put_with_full_uri() {
    assert_minio_reachable().await;

    let storage = S3ObjectStorage::from_config(&minio_config()).unwrap();
    let uri = "s3://syngen/integration-test/uri_test.json";
    let data = br#"{"test": true}"#.to_vec();

    let result = storage.put(uri, data.clone()).await.unwrap();
    assert_eq!(result.path, uri);

    let fetched = storage.get(uri).await.unwrap();
    assert_eq!(fetched, data);

    storage.delete(uri).await.unwrap();
}

// ---------------------------------------------------------------------------
// 3. Nested key paths (deep directory structure)
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires MinIO — run with --ignored"]
async fn test_s3_nested_keys() {
    assert_minio_reachable().await;

    let storage = S3ObjectStorage::from_config(&minio_config()).unwrap();
    let key = "integration-test/a/b/c/d/deep_nested.json";

    storage.put(key, b"deep".to_vec()).await.unwrap();
    assert!(storage.exists(key).await.unwrap());

    let fetched = storage.get(key).await.unwrap();
    assert_eq!(fetched, b"deep");

    storage.delete(key).await.unwrap();
}

// ---------------------------------------------------------------------------
// 4. StorageRouter resolves s3:// to S3 backend
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires MinIO — run with --ignored"]
async fn test_router_resolves_s3_and_local() {
    assert_minio_reachable().await;

    let router = build_router(Some(&minio_config())).unwrap();

    // S3 path → S3 backend
    let s3_storage = router.resolve("s3://syngen/test.json").unwrap();
    assert_eq!(s3_storage.scheme(), "s3");

    // Local path → file backend
    let local_storage = router.resolve("/tmp/test.json").unwrap();
    assert_eq!(local_storage.scheme(), "file");

    // Relative path → file backend
    let rel_storage = router.resolve("output/test.json").unwrap();
    assert_eq!(rel_storage.scheme(), "file");
}

// ---------------------------------------------------------------------------
// 5. StorageBackedExporter — full pipeline: generate → export → S3
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires MinIO — run with --ignored"]
async fn test_storage_backed_exporter_s3_upload() {
    assert_minio_reachable().await;

    let s3 = Arc::new(S3ObjectStorage::from_config(&minio_config()).unwrap());
    let json_exporter = Arc::new(JsonExporter::new(true));
    let exporter = StorageBackedExporter::new(json_exporter, s3.clone());

    let dataset = make_test_dataset("s3_export_test", 25);
    let remote_path = "s3://syngen/integration-test/s3_export_test.json";

    let result = exporter
        .export_dataset(&dataset, remote_path)
        .await
        .unwrap();

    // Verify ExportResult
    assert_eq!(result.row_count, 25);
    assert!(
        result.data_path.starts_with("s3://syngen/"),
        "data_path should be s3:// URI, got: {}",
        result.data_path
    );
    assert!(
        result.schema_path.starts_with("s3://syngen/"),
        "schema_path should be s3:// URI, got: {}",
        result.schema_path
    );
    assert!(result.file_size_bytes > 0);

    // Verify data file is readable and valid JSON
    let data_bytes = s3.get(&result.data_path).await.unwrap();
    let parsed: serde_json::Value = serde_json::from_slice(&data_bytes).unwrap();
    assert!(parsed.is_array());
    assert_eq!(parsed.as_array().unwrap().len(), 25);

    // Verify schema file is readable and valid JSON Schema
    let schema_bytes = s3.get(&result.schema_path).await.unwrap();
    let schema: serde_json::Value = serde_json::from_slice(&schema_bytes).unwrap();
    assert_eq!(schema.get("type").and_then(|v| v.as_str()), Some("object"));
    assert!(schema.get("properties").is_some());

    // Cleanup
    s3.delete(&result.data_path).await.unwrap();
    s3.delete(&result.schema_path).await.unwrap();
}

// ---------------------------------------------------------------------------
// 6. StorageBackedExporter with explicit schema path
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires MinIO — run with --ignored"]
async fn test_storage_backed_exporter_explicit_schema_path() {
    assert_minio_reachable().await;

    let s3 = Arc::new(S3ObjectStorage::from_config(&minio_config()).unwrap());
    let json_exporter = Arc::new(JsonExporter::new(true));
    let exporter = StorageBackedExporter::new(json_exporter, s3.clone());

    let dataset = make_test_dataset("schema_path_test", 10);
    let data_path = "s3://syngen/integration-test/data/my_data.json";
    let schema_path = "s3://syngen/integration-test/schemas/my_schema.json";

    let result = exporter
        .export_with_schema(&dataset, data_path, Some(schema_path))
        .await
        .unwrap();

    assert_eq!(result.data_path, data_path);
    assert_eq!(result.schema_path, schema_path);

    // Both files exist
    assert!(s3.exists(data_path).await.unwrap());
    assert!(s3.exists(schema_path).await.unwrap());

    // Cleanup
    s3.delete(data_path).await.unwrap();
    s3.delete(schema_path).await.unwrap();
}

// ---------------------------------------------------------------------------
// 7. Large dataset upload (1000 rows)
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires MinIO — run with --ignored"]
async fn test_s3_large_dataset_upload() {
    assert_minio_reachable().await;

    let s3 = Arc::new(S3ObjectStorage::from_config(&minio_config()).unwrap());
    let json_exporter = Arc::new(JsonExporter::new(true));
    let exporter = StorageBackedExporter::new(json_exporter, s3.clone());

    let dataset = make_test_dataset("large_test", 1000);
    let remote_path = "s3://syngen/integration-test/large_test.json";

    let result = exporter
        .export_dataset(&dataset, remote_path)
        .await
        .unwrap();
    assert_eq!(result.row_count, 1000);
    assert!(result.file_size_bytes > 1000, "Expected >1KB for 1000 rows");

    // Verify roundtrip
    let data = s3.get(&result.data_path).await.unwrap();
    let parsed: Vec<serde_json::Value> = serde_json::from_slice(&data).unwrap();
    assert_eq!(parsed.len(), 1000);

    // Cleanup
    s3.delete(&result.data_path).await.unwrap();
    s3.delete(&result.schema_path).await.unwrap();
}

// ---------------------------------------------------------------------------
// 8. Binary data (non-UTF8) upload/download
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires MinIO — run with --ignored"]
async fn test_s3_binary_data() {
    assert_minio_reachable().await;

    let storage = S3ObjectStorage::from_config(&minio_config()).unwrap();
    let key = "integration-test/binary_test.bin";

    // Create binary data with all byte values
    let data: Vec<u8> = (0..=255).collect();
    storage.put(key, data.clone()).await.unwrap();

    let fetched = storage.get(key).await.unwrap();
    assert_eq!(fetched, data);

    storage.delete(key).await.unwrap();
}

// ===========================================================================
// FAILURE MODE TESTS
// ===========================================================================

// ---------------------------------------------------------------------------
// 9. Non-existent bucket
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires MinIO — run with --ignored"]
async fn test_s3_nonexistent_bucket() {
    assert_minio_reachable().await;

    let config = minio_config_bucket("this-bucket-does-not-exist-xyz-999");
    let storage = S3ObjectStorage::from_config(&config).unwrap();

    let result = storage.put("test.txt", b"should fail".to_vec()).await;

    assert!(result.is_err(), "PUT to nonexistent bucket should fail");
    let err_msg = result.unwrap_err().to_string();
    eprintln!("[EXPECTED ERROR] Nonexistent bucket: {}", err_msg);
    assert!(
        err_msg.contains("S3 PUT") || err_msg.contains("Storage error"),
        "Error should be a storage error, got: {}",
        err_msg
    );
}

// ---------------------------------------------------------------------------
// 10. Invalid credentials
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires MinIO — run with --ignored"]
async fn test_s3_invalid_credentials() {
    // MinIO at localhost:9000 should reject wrong credentials
    let config = S3Config {
        enabled: Some(true),
        bucket: Some("syngen".into()),
        region: Some("us-east-1".into()),
        endpoint: Some("http://localhost:9000".into()),
        access_key_id: Some("WRONG_KEY".into()),
        secret_access_key: Some("WRONG_SECRET".into()),
        force_path_style: Some(true),
        allow_http: Some(true),
    };

    let storage = S3ObjectStorage::from_config(&config).unwrap();
    let result = storage.put("auth-test.txt", b"should fail".to_vec()).await;

    assert!(result.is_err(), "PUT with invalid credentials should fail");
    let err_msg = result.unwrap_err().to_string();
    eprintln!("[EXPECTED ERROR] Invalid credentials: {}", err_msg);
}

// ---------------------------------------------------------------------------
// 11. Invalid/unreachable endpoint
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_s3_unreachable_endpoint() {
    let config = S3Config {
        enabled: Some(true),
        bucket: Some("syngen".into()),
        region: Some("us-east-1".into()),
        endpoint: Some("http://localhost:19999".into()), // Nothing listens here
        access_key_id: Some("minioadmin".into()),
        secret_access_key: Some("minioadmin".into()),
        force_path_style: Some(true),
        allow_http: Some(true),
    };

    let storage = S3ObjectStorage::from_config(&config).unwrap();
    let result = storage
        .put("unreachable.txt", b"should fail".to_vec())
        .await;

    assert!(result.is_err(), "PUT to unreachable endpoint should fail");
    let err_msg = result.unwrap_err().to_string();
    eprintln!("[EXPECTED ERROR] Unreachable endpoint: {}", err_msg);
}

// ---------------------------------------------------------------------------
// 12. GET non-existent key
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires MinIO — run with --ignored"]
async fn test_s3_get_nonexistent_key() {
    assert_minio_reachable().await;

    let storage = S3ObjectStorage::from_config(&minio_config()).unwrap();

    let result = storage.get("this/key/does/not/exist.json").await;
    assert!(result.is_err(), "GET nonexistent key should fail");
    let err_msg = result.unwrap_err().to_string();
    eprintln!("[EXPECTED ERROR] Nonexistent key: {}", err_msg);
}

// ---------------------------------------------------------------------------
// 13. EXISTS returns false for missing keys
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires MinIO — run with --ignored"]
async fn test_s3_exists_returns_false_for_missing() {
    assert_minio_reachable().await;

    let storage = S3ObjectStorage::from_config(&minio_config()).unwrap();
    let exists = storage
        .exists("this/key/absolutely/does/not/exist.json")
        .await
        .unwrap();
    assert!(!exists, "exists() should return false for missing key");
}

// ---------------------------------------------------------------------------
// 14. Router rejects s3:// when S3 not configured
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_router_rejects_s3_without_config() {
    let router = StorageRouter::local_only();
    let result = router.resolve("s3://syngen/test.json");

    assert!(result.is_err());
    let err_msg = format!("{}", result.err().unwrap());
    assert!(
        err_msg.contains("no S3 storage configured"),
        "Error should mention missing S3 config, got: {}",
        err_msg
    );
}

// ---------------------------------------------------------------------------
// 15. Router rejects s3:// when S3 disabled
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_router_rejects_s3_when_disabled() {
    let config = S3Config {
        enabled: Some(false),
        ..minio_config()
    };
    let router = build_router(Some(&config)).unwrap();
    let result = router.resolve("s3://syngen/test.json");

    assert!(result.is_err());
}

// ===========================================================================
// SEMANTIC CORRECTNESS TESTS
// ===========================================================================

// ---------------------------------------------------------------------------
// 16. Overwrite semantics — PUT to existing key overwrites
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires MinIO — run with --ignored"]
async fn test_s3_overwrite_semantics() {
    assert_minio_reachable().await;

    let storage = S3ObjectStorage::from_config(&minio_config()).unwrap();
    let key = "integration-test/overwrite_test.txt";

    storage.put(key, b"version1".to_vec()).await.unwrap();
    let v1 = storage.get(key).await.unwrap();
    assert_eq!(v1, b"version1");

    storage.put(key, b"version2".to_vec()).await.unwrap();
    let v2 = storage.get(key).await.unwrap();
    assert_eq!(v2, b"version2");

    storage.delete(key).await.unwrap();
}

// ---------------------------------------------------------------------------
// 17. Empty data upload
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires MinIO — run with --ignored"]
async fn test_s3_empty_data() {
    assert_minio_reachable().await;

    let storage = S3ObjectStorage::from_config(&minio_config()).unwrap();
    let key = "integration-test/empty.txt";

    let result = storage.put(key, vec![]).await.unwrap();
    assert_eq!(result.size_bytes, 0);

    let fetched = storage.get(key).await.unwrap();
    assert!(fetched.is_empty());

    storage.delete(key).await.unwrap();
}

// ---------------------------------------------------------------------------
// 18. Delete idempotency — deleting non-existent key should not error
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires MinIO — run with --ignored"]
async fn test_s3_delete_idempotent() {
    assert_minio_reachable().await;

    let storage = S3ObjectStorage::from_config(&minio_config()).unwrap();

    // S3 DELETE on missing key is a no-op (S3 spec behavior)
    let result = storage.delete("integration-test/never_existed.txt").await;
    // This should succeed — S3 DELETE is idempotent
    assert!(
        result.is_ok(),
        "DELETE of non-existent key should be idempotent, got: {:?}",
        result.err()
    );
}

// ---------------------------------------------------------------------------
// 19. StorageBackedExporter with local path delegates directly (no S3)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_storage_backed_exporter_local_passthrough() {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("local_test.json");

    let exporter = StorageBackedExporter::new(
        Arc::new(JsonExporter::new(true)),
        Arc::new(LocalFileStorage::new()),
    );

    let dataset = make_test_dataset("local_passthrough", 5);
    let result = exporter
        .export_dataset(&dataset, output.to_str().unwrap())
        .await
        .unwrap();

    assert_eq!(result.row_count, 5);
    assert!(std::path::Path::new(&result.data_path).exists());
    assert!(std::path::Path::new(&result.schema_path).exists());
    // Path should NOT be s3://
    assert!(
        !result.data_path.starts_with("s3://"),
        "Local passthrough should not produce s3:// paths"
    );
}

// ---------------------------------------------------------------------------
// 20. Concurrent uploads to different keys
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires MinIO — run with --ignored"]
async fn test_s3_concurrent_uploads() {
    assert_minio_reachable().await;

    let storage = Arc::new(S3ObjectStorage::from_config(&minio_config()).unwrap());

    let mut handles = vec![];
    for i in 0..5 {
        let s = storage.clone();
        let handle = tokio::spawn(async move {
            let key = format!("integration-test/concurrent_{}.txt", i);
            let data = format!("data_{}", i).into_bytes();
            s.put(&key, data).await.unwrap();
            let fetched = s.get(&key).await.unwrap();
            assert_eq!(fetched, format!("data_{}", i).as_bytes());
            s.delete(&key).await.unwrap();
        });
        handles.push(handle);
    }

    for handle in handles {
        handle.await.unwrap();
    }
}

// ===========================================================================
// END-TO-END PIPELINE TEST
// ===========================================================================

// ---------------------------------------------------------------------------
// 21. Full pipeline: YAML config → ServiceContainer → generate → S3 export
// ---------------------------------------------------------------------------

#[tokio::test]
#[ignore = "requires MinIO — run with --ignored"]
async fn test_full_pipeline_to_s3() {
    assert_minio_reachable().await;

    use synthetic_data_application::ServiceContainer;
    use synthetic_data_infrastructure::config::yaml::parse_from_str;

    let yaml = r#"
version: "1.0"
generation:
  seed: 42
  row_count: 50
schemas:
  - name: "s3_pipeline_test"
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
        min: 18
        max: 80
        required: true
export:
  format: "json"
  output:
    path: "s3://syngen/integration-test/pipeline/{schema_name}.json"
integration:
  s3:
    enabled: true
    bucket: "syngen"
    region: "us-east-1"
    endpoint: "http://localhost:9000"
    access_key_id: "minioadmin"
    secret_access_key: "minioadmin"
    force_path_style: true
    allow_http: true
"#;

    let config = parse_from_str(yaml).unwrap();
    let container = ServiceContainer::from_config(config).unwrap();
    let results = container.generate_all(None).await.unwrap();

    assert_eq!(results.len(), 1);
    assert_eq!(results[0].schema_name, "s3_pipeline_test");
    assert_eq!(results[0].row_count, 50);
    assert!(
        results[0].export_path.starts_with("s3://syngen/"),
        "export_path should be s3://, got: {}",
        results[0].export_path
    );
    assert!(
        results[0].schema_path.starts_with("s3://syngen/"),
        "schema_path should be s3://, got: {}",
        results[0].schema_path
    );
    assert!(results[0].file_size_bytes > 0);

    // Verify data actually in MinIO
    let s3 = S3ObjectStorage::from_config(&minio_config()).unwrap();

    let data_bytes = s3.get(&results[0].export_path).await.unwrap();
    let parsed: Vec<serde_json::Value> = serde_json::from_slice(&data_bytes).unwrap();
    assert_eq!(parsed.len(), 50);

    // Verify each row has expected fields
    for row in &parsed {
        assert!(row.get("id").is_some(), "Missing 'id' field");
        assert!(row.get("email").is_some(), "Missing 'email' field");
        assert!(row.get("age").is_some(), "Missing 'age' field");
    }

    // Verify schema file
    let schema_bytes = s3.get(&results[0].schema_path).await.unwrap();
    let schema: serde_json::Value = serde_json::from_slice(&schema_bytes).unwrap();
    assert_eq!(schema["type"], "object");

    // Cleanup
    s3.delete(&results[0].export_path).await.unwrap();
    s3.delete(&results[0].schema_path).await.unwrap();
}
