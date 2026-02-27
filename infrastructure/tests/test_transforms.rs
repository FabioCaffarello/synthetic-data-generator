//! Tests for built-in transform plugins: MaskTransform, FilterTransform, pipeline composition.

use std::sync::Arc;
use synthetic_data_core::domain::*;
use synthetic_data_core::plugins::{TransformContext, TransformPipeline, TransformPlugin};

use synthetic_data_infrastructure::capabilities::transforms::{FilterTransform, MaskTransform};

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn make_schema() -> DataSchema {
    let mut schema = DataSchema::new("people".to_string(), "1.0".to_string());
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
    schema.fields.push(FieldDefinition {
        name: "email".to_string(),
        field_type: FieldType::String {
            min_length: None,
            max_length: None,
            pattern: None,
        },
        constraints: vec![],
        required: false,
        default: None,
        description: None,
    });
    schema
}

fn make_row(schema: &DataSchema, name: &str, age: i64, email: &str) -> DataRow {
    let ctx = GenerationContext::from_schema(schema);
    let mut row = DataRow::with_capacity(schema.fields.len());
    row.set_field(
        "name".to_string(),
        DataValue::String(name.to_string()),
        Some(&ctx),
    );
    row.set_field("age".to_string(), DataValue::Integer(age), Some(&ctx));
    row.set_field(
        "email".to_string(),
        DataValue::String(email.to_string()),
        Some(&ctx),
    );
    row
}

// ---------------------------------------------------------------------------
// MaskTransform tests
// ---------------------------------------------------------------------------

#[test]
fn test_mask_all_strings() {
    let schema = make_schema();
    let ctx = TransformContext::new(&schema);
    let row = make_row(&schema, "Alice", 30, "alice@example.com");

    let mask = MaskTransform::new(None); // mask all strings
    let result = mask.transform_row(row, &ctx).unwrap().unwrap();

    let gen_ctx = &ctx.generation_context;
    let name = result.get_field("name", Some(gen_ctx)).unwrap();
    let email = result.get_field("email", Some(gen_ctx)).unwrap();
    let age = result.get_field("age", Some(gen_ctx)).unwrap();

    // Strings should be masked (start with ***)
    if let DataValue::String(s) = name {
        assert!(s.starts_with("***"), "name should be masked: {}", s);
    } else {
        panic!("name should be a string");
    }

    if let DataValue::String(s) = email {
        assert!(s.starts_with("***"), "email should be masked: {}", s);
    } else {
        panic!("email should be a string");
    }

    // Integer should NOT be masked
    assert_eq!(*age, DataValue::Integer(30));
}

#[test]
fn test_mask_specific_fields() {
    let schema = make_schema();
    let ctx = TransformContext::new(&schema);
    let row = make_row(&schema, "Bob", 25, "bob@example.com");

    let mask = MaskTransform::new(Some(vec!["email".to_string()]));
    let result = mask.transform_row(row, &ctx).unwrap().unwrap();

    let gen_ctx = &ctx.generation_context;
    let name = result.get_field("name", Some(gen_ctx)).unwrap();
    let email = result.get_field("email", Some(gen_ctx)).unwrap();

    // name should NOT be masked (not in the fields list)
    assert_eq!(*name, DataValue::String("Bob".to_string()));

    // email should be masked
    if let DataValue::String(s) = email {
        assert!(s.starts_with("***"), "email should be masked: {}", s);
    } else {
        panic!("email should be a string");
    }
}

#[test]
fn test_mask_deterministic() {
    let schema = make_schema();
    let ctx = TransformContext::new(&schema);
    let mask = MaskTransform::new(None);

    let row1 = make_row(&schema, "Alice", 30, "a@b.com");
    let row2 = make_row(&schema, "Alice", 30, "a@b.com");

    let r1 = mask.transform_row(row1, &ctx).unwrap().unwrap();
    let r2 = mask.transform_row(row2, &ctx).unwrap().unwrap();

    let gen_ctx = &ctx.generation_context;
    let name1 = r1.get_field("name", Some(gen_ctx)).unwrap();
    let name2 = r2.get_field("name", Some(gen_ctx)).unwrap();

    // Same input should produce same mask
    assert_eq!(name1, name2);
}

#[test]
fn test_mask_metadata() {
    let mask = MaskTransform::new(None);
    let meta = mask.metadata();
    assert_eq!(meta.name, "mask");
    assert_eq!(
        meta.kind,
        synthetic_data_core::plugins::PluginKind::Transform
    );
}

#[test]
fn test_mask_batch() {
    let schema = make_schema();
    let ctx = TransformContext::new(&schema);
    let rows = vec![
        make_row(&schema, "Alice", 30, "a@b.com"),
        make_row(&schema, "Bob", 25, "b@c.com"),
    ];

    let mask = MaskTransform::new(None);
    let result = mask.transform_batch(rows, &ctx).unwrap();
    assert_eq!(result.len(), 2); // mask never filters
}

// ---------------------------------------------------------------------------
// FilterTransform tests
// ---------------------------------------------------------------------------

#[test]
fn test_filter_equals_string() {
    let schema = make_schema();
    let ctx = TransformContext::new(&schema);

    let filter = FilterTransform::new("name='Alice'".to_string()).unwrap();

    let alice = make_row(&schema, "Alice", 30, "a@b.com");
    let bob = make_row(&schema, "Bob", 25, "b@c.com");

    assert!(filter.transform_row(alice, &ctx).unwrap().is_some());
    assert!(filter.transform_row(bob, &ctx).unwrap().is_none());
}

#[test]
fn test_filter_greater_than_integer() {
    let schema = make_schema();
    let ctx = TransformContext::new(&schema);

    let filter = FilterTransform::new("age>25".to_string()).unwrap();

    let row30 = make_row(&schema, "Alice", 30, "a@b.com");
    let row25 = make_row(&schema, "Bob", 25, "b@c.com");
    let row18 = make_row(&schema, "Charlie", 18, "c@d.com");

    assert!(filter.transform_row(row30, &ctx).unwrap().is_some());
    assert!(filter.transform_row(row25, &ctx).unwrap().is_none());
    assert!(filter.transform_row(row18, &ctx).unwrap().is_none());
}

#[test]
fn test_filter_greater_equal() {
    let schema = make_schema();
    let ctx = TransformContext::new(&schema);

    let filter = FilterTransform::new("age>=25".to_string()).unwrap();

    let row25 = make_row(&schema, "Bob", 25, "b@c.com");
    let row18 = make_row(&schema, "Charlie", 18, "c@d.com");

    assert!(filter.transform_row(row25, &ctx).unwrap().is_some());
    assert!(filter.transform_row(row18, &ctx).unwrap().is_none());
}

#[test]
fn test_filter_not_equals() {
    let schema = make_schema();
    let ctx = TransformContext::new(&schema);

    let filter = FilterTransform::new("name!='Bob'".to_string()).unwrap();

    let alice = make_row(&schema, "Alice", 30, "a@b.com");
    let bob = make_row(&schema, "Bob", 25, "b@c.com");

    assert!(filter.transform_row(alice, &ctx).unwrap().is_some());
    assert!(filter.transform_row(bob, &ctx).unwrap().is_none());
}

#[test]
fn test_filter_missing_field() {
    let schema = make_schema();
    let ctx = TransformContext::new(&schema);

    let filter = FilterTransform::new("nonexistent='value'".to_string()).unwrap();
    let row = make_row(&schema, "Alice", 30, "a@b.com");

    // Missing field → filtered out
    assert!(filter.transform_row(row, &ctx).unwrap().is_none());
}

#[test]
fn test_filter_invalid_condition() {
    let result = FilterTransform::new("no_operator_here".to_string());
    assert!(result.is_err());
}

#[test]
fn test_filter_metadata() {
    let filter = FilterTransform::new("age>0".to_string()).unwrap();
    let meta = filter.metadata();
    assert_eq!(meta.name, "filter");
}

#[test]
fn test_filter_batch() {
    let schema = make_schema();
    let ctx = TransformContext::new(&schema);
    let rows = vec![
        make_row(&schema, "Alice", 30, "a@b.com"),
        make_row(&schema, "Bob", 15, "b@c.com"),
        make_row(&schema, "Charlie", 40, "c@d.com"),
    ];

    let filter = FilterTransform::new("age>=18".to_string()).unwrap();
    let result = filter.transform_batch(rows, &ctx).unwrap();
    assert_eq!(result.len(), 2);
}

// ---------------------------------------------------------------------------
// Pipeline composition tests
// ---------------------------------------------------------------------------

#[test]
fn test_pipeline_filter_then_mask() {
    let schema = make_schema();
    let ctx = TransformContext::new(&schema);
    let rows = vec![
        make_row(&schema, "Alice", 30, "alice@example.com"),
        make_row(&schema, "Bob", 15, "bob@example.com"),
        make_row(&schema, "Charlie", 40, "charlie@example.com"),
    ];

    let mut pipeline = TransformPipeline::new();
    pipeline.add(Arc::new(
        FilterTransform::new("age>=18".to_string()).unwrap(),
    ));
    pipeline.add(Arc::new(MaskTransform::new(Some(
        vec!["email".to_string()],
    ))));

    let result = pipeline.apply_batch(rows, &ctx).unwrap();

    // Only Alice(30) and Charlie(40) should pass the filter
    assert_eq!(result.len(), 2);

    // Emails should be masked
    let gen_ctx = &ctx.generation_context;
    for row in &result {
        if let Some(DataValue::String(s)) = row.get_field("email", Some(gen_ctx)) {
            assert!(s.starts_with("***"), "email should be masked: {}", s);
        }
        // Names should NOT be masked
        if let Some(DataValue::String(s)) = row.get_field("name", Some(gen_ctx)) {
            assert!(!s.starts_with("***"), "name should not be masked: {}", s);
        }
    }
}

#[test]
fn test_pipeline_all_filtered_short_circuits() {
    let schema = make_schema();
    let ctx = TransformContext::new(&schema);
    let rows = vec![
        make_row(&schema, "Alice", 10, "a@b.com"),
        make_row(&schema, "Bob", 15, "b@c.com"),
    ];

    let mut pipeline = TransformPipeline::new();
    pipeline.add(Arc::new(
        FilterTransform::new("age>=100".to_string()).unwrap(),
    ));
    // Mask should be skipped since filter eliminated all rows
    pipeline.add(Arc::new(MaskTransform::new(None)));

    let result = pipeline.apply_batch(rows, &ctx).unwrap();
    assert!(result.is_empty());
}
