//! Integration tests: register plugins, generate data, apply transforms, export.

use synthetic_data_core::config::*;
use synthetic_data_core::plugins::{PluginKind, PluginRegistry};
use synthetic_data_infrastructure::plugins::register_builtin_plugins;

// ---------------------------------------------------------------------------
// Built-in registration tests
// ---------------------------------------------------------------------------

#[test]
fn test_register_builtin_plugins() {
    let mut registry = PluginRegistry::new();
    register_builtin_plugins(&mut registry, Some(42)).unwrap();

    // 4 exporters
    assert!(registry.has_exporter("json"));
    assert!(registry.has_exporter("csv"));
    assert!(registry.has_exporter("parquet"));
    assert!(registry.has_exporter("avro"));
    assert_eq!(registry.count_by_kind(PluginKind::Exporter), 4);

    // 1 generator
    assert!(registry.has_generator("default"));
    assert_eq!(registry.count_by_kind(PluginKind::Generator), 1);

    // 2 transforms (mask + filter)
    assert!(registry.get_transform("mask").is_some());
    assert!(registry.get_transform("filter").is_some());
    assert_eq!(registry.count_by_kind(PluginKind::Transform), 2);
}

#[test]
fn test_builtin_exporter_metadata() {
    let mut registry = PluginRegistry::new();
    register_builtin_plugins(&mut registry, None).unwrap();

    let json_plugin = registry.get_exporter_plugin("json").unwrap();
    let meta = json_plugin.metadata();
    assert_eq!(meta.name, "json");
    assert_eq!(meta.kind, PluginKind::Exporter);

    let csv_plugin = registry.get_exporter_plugin("csv").unwrap();
    assert_eq!(csv_plugin.format_name(), "csv");
    assert_eq!(csv_plugin.file_extension(), "csv");
}

#[test]
fn test_builtin_generator_metadata() {
    let mut registry = PluginRegistry::new();
    register_builtin_plugins(&mut registry, None).unwrap();

    let gen = registry.get_generator_plugin("default").unwrap();
    let meta = gen.metadata();
    assert_eq!(meta.name, "default");
    assert_eq!(meta.kind, PluginKind::Generator);
}

#[test]
fn test_double_registration_fails() {
    let mut registry = PluginRegistry::new();
    register_builtin_plugins(&mut registry, None).unwrap();

    // Attempting to register again should fail
    let result = register_builtin_plugins(&mut registry, None);
    assert!(result.is_err());
}

// ---------------------------------------------------------------------------
// ServiceContainer integration
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_service_container_uses_registry() {
    let config = GenerationConfig {
        version: "1.0".to_string(),
        metadata: None,
        generation: GenerationSettings {
            seed: Some(42),
            row_count: 5,
            ..Default::default()
        },
        schemas: vec![SchemaConfig {
            name: "test_users".to_string(),
            version: None,
            fields: vec![
                FieldConfig {
                    name: "id".to_string(),
                    field_type: FieldTypeConfig::Integer {
                        min: Some(1),
                        max: Some(1000),
                        distribution: None,
                    },
                    required: Some(true),
                    constraints: None,
                    default: None,
                    description: None,
                },
                FieldConfig {
                    name: "name".to_string(),
                    field_type: FieldTypeConfig::String {
                        min_length: Some(3),
                        max_length: Some(20),
                        pattern: None,
                    },
                    required: Some(true),
                    constraints: None,
                    default: None,
                    description: None,
                },
            ],
            dependencies: None,
            constraints: None,
            correlations: None,
            temporal: None,
            quality_profile: None,
        }],
        export: Some(ExportConfig {
            format: "json".to_string(),
            output: OutputConfig {
                path: "/tmp/syngen_test_plugin_{schema_name}.json".to_string(),
                partition_by: None,
                compression: None,
            },
            json_schema: None,
        }),
        validation: None,
        integration: None,
        plugins: None,
    };

    let container = synthetic_data_application::ServiceContainer::from_config(config).unwrap();

    // Verify registry is populated
    assert!(container.registry().has_exporter("json"));
    assert!(container.registry().has_generator("default"));
    assert!(container.transform_pipeline().is_empty());

    // Generate
    let results = container.generate_all(None).await.unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].schema_name, "test_users");
    assert_eq!(results[0].row_count, 5);

    // Cleanup
    let _ = std::fs::remove_file(&results[0].export_path);
    let _ = std::fs::remove_file(&results[0].schema_path);
}

#[test]
fn test_service_container_validates_unknown_transform() {
    let config = GenerationConfig {
        version: "1.0".to_string(),
        metadata: None,
        generation: GenerationSettings {
            seed: Some(42),
            row_count: 5,
            ..Default::default()
        },
        schemas: vec![SchemaConfig {
            name: "test".to_string(),
            version: None,
            fields: vec![FieldConfig {
                name: "id".to_string(),
                field_type: FieldTypeConfig::Integer {
                    min: None,
                    max: None,
                    distribution: None,
                },
                required: None,
                constraints: None,
                default: None,
                description: None,
            }],
            dependencies: None,
            constraints: None,
            correlations: None,
            temporal: None,
            quality_profile: None,
        }],
        export: None,
        validation: None,
        integration: None,
        plugins: Some(PluginsConfig {
            transforms: Some(vec![TransformPluginConfig {
                name: "nonexistent_transform".to_string(),
                options: None,
            }]),
        }),
    };

    // Building the container should fail because the transform isn't registered
    let result = synthetic_data_application::ServiceContainer::from_config(config);
    assert!(result.is_err());
    let err_msg = format!("{}", result.err().unwrap());
    assert!(err_msg.contains("nonexistent_transform"));
}

#[tokio::test]
async fn test_service_container_with_transform_pipeline() {
    let config = GenerationConfig {
        version: "1.0".to_string(),
        metadata: None,
        generation: GenerationSettings {
            seed: Some(42),
            row_count: 10,
            ..Default::default()
        },
        schemas: vec![SchemaConfig {
            name: "transform_test".to_string(),
            version: None,
            fields: vec![
                FieldConfig {
                    name: "age".to_string(),
                    field_type: FieldTypeConfig::Integer {
                        min: Some(1),
                        max: Some(100),
                        distribution: None,
                    },
                    required: Some(true),
                    constraints: None,
                    default: None,
                    description: None,
                },
                FieldConfig {
                    name: "name".to_string(),
                    field_type: FieldTypeConfig::String {
                        min_length: Some(3),
                        max_length: Some(10),
                        pattern: None,
                    },
                    required: Some(true),
                    constraints: None,
                    default: None,
                    description: None,
                },
            ],
            dependencies: None,
            constraints: None,
            correlations: None,
            temporal: None,
            quality_profile: None,
        }],
        export: Some(ExportConfig {
            format: "json".to_string(),
            output: OutputConfig {
                path: "/tmp/syngen_test_transform_{schema_name}.json".to_string(),
                partition_by: None,
                compression: None,
            },
            json_schema: None,
        }),
        validation: None,
        integration: None,
        plugins: Some(PluginsConfig {
            transforms: Some(vec![TransformPluginConfig {
                name: "mask".to_string(),
                options: None,
            }]),
        }),
    };

    let container = synthetic_data_application::ServiceContainer::from_config(config).unwrap();
    assert!(!container.transform_pipeline().is_empty());

    let results = container.generate_all(None).await.unwrap();
    assert_eq!(results.len(), 1);
    // With mask transform, rows should still exist but strings should be masked
    assert!(results[0].row_count > 0);

    // Cleanup
    let _ = std::fs::remove_file(&results[0].export_path);
    let _ = std::fs::remove_file(&results[0].schema_path);
}

#[test]
fn test_service_container_validate_reports_unknown_format() {
    let config = GenerationConfig {
        version: "1.0".to_string(),
        metadata: None,
        generation: GenerationSettings {
            seed: None,
            row_count: 10,
            ..Default::default()
        },
        schemas: vec![SchemaConfig {
            name: "test".to_string(),
            version: None,
            fields: vec![FieldConfig {
                name: "id".to_string(),
                field_type: FieldTypeConfig::Uuid { version: None },
                required: None,
                constraints: None,
                default: None,
                description: None,
            }],
            dependencies: None,
            constraints: None,
            correlations: None,
            temporal: None,
            quality_profile: None,
        }],
        export: Some(ExportConfig {
            format: "xml".to_string(),
            output: OutputConfig {
                path: "/tmp/test.xml".to_string(),
                partition_by: None,
                compression: None,
            },
            json_schema: None,
        }),
        validation: None,
        integration: None,
        plugins: None,
    };

    let container = synthetic_data_application::ServiceContainer::from_config(config).unwrap();
    let errors = container.validate().unwrap();
    assert!(!errors.is_empty());
    assert!(errors[0].contains("xml"));
}
