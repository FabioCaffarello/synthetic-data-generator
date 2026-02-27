//! Criterion benchmarks for data generation hot paths.

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion};
use std::hint::black_box;
use std::sync::Arc;
use synthetic_data_core::domain::entities::{DataRow, DataSchema, GenerationContext};
use synthetic_data_core::domain::value_objects::{DataValue, FieldType};
use synthetic_data_core::ports::DataGeneratorPort;
use synthetic_data_infrastructure::capabilities::generators::DefaultDataGenerator;

fn build_schema(field_count: usize) -> DataSchema {
    let mut schema = DataSchema::new("bench".to_string(), "1.0".to_string());
    for i in 0..field_count {
        let field_type = match i % 5 {
            0 => FieldType::String {
                min_length: Some(5),
                max_length: Some(20),
                pattern: None,
            },
            1 => FieldType::Integer {
                min: Some(0),
                max: Some(1_000_000),
            },
            2 => FieldType::Float {
                min: Some(0.0),
                max: Some(1000.0),
                precision: Some(2),
            },
            3 => FieldType::Boolean {
                true_probability: Some(0.5),
            },
            _ => FieldType::Uuid {
                version: synthetic_data_core::domain::value_objects::UuidVersion::Random,
            },
        };
        schema
            .add_field(synthetic_data_core::domain::entities::FieldDefinition {
                name: format!("field_{}", i),
                field_type,
                constraints: vec![],
                required: true,
                default: None,
                description: None,
            })
            .unwrap();
    }
    schema
}

fn bench_generate_row(c: &mut Criterion) {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let generator = Arc::new(DefaultDataGenerator::with_seed(Some(42)));
    let schema = build_schema(5);

    c.bench_function("generate_row/5_fields", |b| {
        b.iter(|| {
            rt.block_on(async {
                let rows = generator
                    .generate_rows(black_box(&schema), 1)
                    .await
                    .unwrap();
                black_box(rows);
            });
        });
    });

    let schema_10 = build_schema(10);
    c.bench_function("generate_row/10_fields", |b| {
        b.iter(|| {
            rt.block_on(async {
                let rows = generator
                    .generate_rows(black_box(&schema_10), 1)
                    .await
                    .unwrap();
                black_box(rows);
            });
        });
    });
}

fn bench_generate_rows_batch(c: &mut Criterion) {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let generator = Arc::new(DefaultDataGenerator::with_seed(Some(42)));
    let schema = build_schema(5);

    let mut group = c.benchmark_group("generate_rows_batch");
    for &count in &[100, 1_000, 10_000] {
        group.bench_with_input(BenchmarkId::new("5_fields", count), &count, |b, &n| {
            b.iter(|| {
                rt.block_on(async {
                    let rows = generator
                        .generate_rows(black_box(&schema), n)
                        .await
                        .unwrap();
                    black_box(rows);
                });
            });
        });
    }
    group.finish();
}

fn bench_datarow_set_get(c: &mut Criterion) {
    let schema = build_schema(5);
    let ctx = GenerationContext::from_schema(&schema);

    c.bench_function("datarow/set_field", |b| {
        b.iter(|| {
            let mut row = DataRow::with_capacity(5);
            for i in 0..5 {
                row.set_field(
                    format!("field_{}", i),
                    DataValue::Integer(i as i64),
                    Some(&ctx),
                );
            }
            black_box(row);
        });
    });

    // Pre-populate a row for get benchmarks
    let mut row = DataRow::with_capacity(5);
    for i in 0..5 {
        row.set_field(
            format!("field_{}", i),
            DataValue::Integer(i as i64),
            Some(&ctx),
        );
    }

    c.bench_function("datarow/get_field", |b| {
        b.iter(|| {
            for i in 0..5 {
                black_box(row.get_field(&format!("field_{}", i), Some(&ctx)));
            }
        });
    });
}

fn bench_datavalue_clone(c: &mut Criterion) {
    let string_val = DataValue::String("hello_world_benchmark_test".to_string());
    let int_val = DataValue::Integer(42);
    let float_val = DataValue::Float(42.5);

    c.bench_function("datavalue_clone/string", |b| {
        b.iter(|| black_box(string_val.clone()));
    });
    c.bench_function("datavalue_clone/integer", |b| {
        b.iter(|| black_box(int_val.clone()));
    });
    c.bench_function("datavalue_clone/float", |b| {
        b.iter(|| black_box(float_val.clone()));
    });
}

criterion_group!(
    benches,
    bench_generate_row,
    bench_generate_rows_batch,
    bench_datarow_set_get,
    bench_datavalue_clone,
);
criterion_main!(benches);
