//! Criterion benchmarks for export hot paths.

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion};
use std::hint::black_box;
use std::sync::Arc;
use synthetic_data_core::domain::entities::{DataSchema, DataSet};
use synthetic_data_core::domain::value_objects::{FieldType, UuidVersion};
use synthetic_data_core::ports::DataGeneratorPort;
use synthetic_data_infrastructure::capabilities::exporters::{
    avro::AvroExporter, parquet::ParquetExporter, CsvExporter, DataExporterPort, JsonExporter,
};
use synthetic_data_infrastructure::capabilities::generators::DefaultDataGenerator;
use tempfile::TempDir;

fn build_dataset(row_count: usize) -> DataSet {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let generator = Arc::new(DefaultDataGenerator::with_seed(Some(42)));

    let mut schema = DataSchema::new("bench_export".to_string(), "1.0".to_string());
    schema
        .add_field(synthetic_data_core::domain::entities::FieldDefinition {
            name: "id".to_string(),
            field_type: FieldType::Uuid {
                version: UuidVersion::Random,
            },
            constraints: vec![],
            required: true,
            default: None,
            description: None,
        })
        .unwrap();
    schema
        .add_field(synthetic_data_core::domain::entities::FieldDefinition {
            name: "name".to_string(),
            field_type: FieldType::String {
                min_length: Some(5),
                max_length: Some(30),
                pattern: None,
            },
            constraints: vec![],
            required: true,
            default: None,
            description: None,
        })
        .unwrap();
    schema
        .add_field(synthetic_data_core::domain::entities::FieldDefinition {
            name: "amount".to_string(),
            field_type: FieldType::Float {
                min: Some(0.01),
                max: Some(10000.0),
                precision: Some(2),
            },
            constraints: vec![],
            required: true,
            default: None,
            description: None,
        })
        .unwrap();
    schema
        .add_field(synthetic_data_core::domain::entities::FieldDefinition {
            name: "active".to_string(),
            field_type: FieldType::Boolean {
                true_probability: Some(0.7),
            },
            constraints: vec![],
            required: true,
            default: None,
            description: None,
        })
        .unwrap();

    let rows = rt
        .block_on(generator.generate_rows(&schema, row_count))
        .unwrap();
    let mut dataset = DataSet::new("bench_export".to_string(), schema);
    for row in rows {
        dataset.add_row(row).unwrap();
    }
    dataset
}

fn bench_export_json(c: &mut Criterion) {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let tmp = TempDir::new().unwrap();
    let exporter = JsonExporter::new(false); // no pretty print for perf

    let mut group = c.benchmark_group("export_json");
    for &count in &[100, 1_000] {
        let dataset = build_dataset(count);
        let path = tmp
            .path()
            .join(format!("bench_{}.json", count))
            .to_string_lossy()
            .to_string();

        group.bench_with_input(BenchmarkId::new("rows", count), &count, |b, _| {
            b.iter(|| {
                rt.block_on(async {
                    let result = exporter
                        .export_dataset(black_box(&dataset), &path)
                        .await
                        .unwrap();
                    black_box(result);
                });
            });
        });
    }
    group.finish();
}

fn bench_export_csv(c: &mut Criterion) {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let tmp = TempDir::new().unwrap();
    let exporter = CsvExporter::new(None, Some(true));

    let mut group = c.benchmark_group("export_csv");
    for &count in &[100, 1_000] {
        let dataset = build_dataset(count);
        let path = tmp
            .path()
            .join(format!("bench_{}.csv", count))
            .to_string_lossy()
            .to_string();

        group.bench_with_input(BenchmarkId::new("rows", count), &count, |b, _| {
            b.iter(|| {
                rt.block_on(async {
                    let result = exporter
                        .export_dataset(black_box(&dataset), &path)
                        .await
                        .unwrap();
                    black_box(result);
                });
            });
        });
    }
    group.finish();
}

fn bench_export_parquet(c: &mut Criterion) {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let tmp = TempDir::new().unwrap();
    let exporter = ParquetExporter::new();

    let mut group = c.benchmark_group("export_parquet");
    for &count in &[100, 1_000] {
        let dataset = build_dataset(count);
        let path = tmp
            .path()
            .join(format!("bench_{}.parquet", count))
            .to_string_lossy()
            .to_string();

        group.bench_with_input(BenchmarkId::new("rows", count), &count, |b, _| {
            b.iter(|| {
                rt.block_on(async {
                    let result = exporter
                        .export_dataset(black_box(&dataset), &path)
                        .await
                        .unwrap();
                    black_box(result);
                });
            });
        });
    }
    group.finish();
}

fn bench_export_avro(c: &mut Criterion) {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let tmp = TempDir::new().unwrap();
    let exporter = AvroExporter::new();

    let mut group = c.benchmark_group("export_avro");
    for &count in &[100, 1_000] {
        let dataset = build_dataset(count);
        let path = tmp
            .path()
            .join(format!("bench_{}.avro", count))
            .to_string_lossy()
            .to_string();

        group.bench_with_input(BenchmarkId::new("rows", count), &count, |b, _| {
            b.iter(|| {
                rt.block_on(async {
                    let result = exporter
                        .export_dataset(black_box(&dataset), &path)
                        .await
                        .unwrap();
                    black_box(result);
                });
            });
        });
    }
    group.finish();
}

criterion_group!(
    benches,
    bench_export_json,
    bench_export_csv,
    bench_export_parquet,
    bench_export_avro,
);
criterion_main!(benches);
