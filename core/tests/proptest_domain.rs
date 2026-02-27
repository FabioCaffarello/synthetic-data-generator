//! Property-based tests for domain types using proptest.
//!
//! These tests verify invariants that must hold for any valid combination
//! of domain types, using randomized generation to explore edge cases.

use proptest::prelude::*;
use synthetic_data_core::domain::entities::*;
use synthetic_data_core::domain::value_objects::*;

// ---------------------------------------------------------------------------
// Arbitrary strategies
// ---------------------------------------------------------------------------

/// Strategy for generating arbitrary DataValue (excluding recursive types)
fn arb_data_value_leaf() -> impl Strategy<Value = DataValue> {
    prop_oneof![
        any::<i64>().prop_map(DataValue::Integer),
        any::<f64>()
            .prop_filter("finite floats only", |f| f.is_finite())
            .prop_map(DataValue::Float),
        any::<bool>().prop_map(DataValue::Boolean),
        "[a-zA-Z0-9_ ]{0,50}".prop_map(DataValue::String),
        Just(DataValue::Null),
    ]
}

/// Strategy for generating FieldType (non-recursive variants)
fn arb_field_type_simple() -> impl Strategy<Value = FieldType> {
    prop_oneof![
        (prop::option::of(0usize..100), prop::option::of(1usize..200)).prop_map(|(min, max)| {
            FieldType::String {
                min_length: min,
                max_length: max,
                pattern: None,
            }
        }),
        (
            prop::option::of(-1000i64..1000),
            prop::option::of(-1000i64..1000)
        )
            .prop_map(|(min, max)| FieldType::Integer { min, max }),
        (
            prop::option::of(-1e6f64..1e6),
            prop::option::of(-1e6f64..1e6),
            prop::option::of(0u32..10),
        )
            .prop_filter("finite floats", |(a, b, _)| {
                a.map_or(true, |v| v.is_finite()) && b.map_or(true, |v| v.is_finite())
            })
            .prop_map(|(min, max, prec)| FieldType::Float {
                min,
                max,
                precision: prec,
            }),
        (prop::option::of(0.0f64..1.0))
            .prop_filter("finite prob", |p| p.map_or(true, |v| v.is_finite()))
            .prop_map(|p| FieldType::Boolean {
                true_probability: p,
            }),
        Just(FieldType::Uuid {
            version: UuidVersion::Random,
        }),
    ]
}

/// Strategy for generating FieldConstraint
fn arb_field_constraint() -> impl Strategy<Value = FieldConstraint> {
    prop_oneof![
        Just(FieldConstraint::Unique),
        Just(FieldConstraint::NotNull),
        (prop::option::of(0usize..100), prop::option::of(0usize..200))
            .prop_map(|(min, max)| FieldConstraint::Length { min, max }),
        (
            prop::option::of(-1e6f64..1e6),
            prop::option::of(-1e6f64..1e6)
        )
            .prop_filter("finite", |(a, b)| {
                a.map_or(true, |v| v.is_finite()) && b.map_or(true, |v| v.is_finite())
            })
            .prop_map(|(min, max)| FieldConstraint::Range { min, max }),
    ]
}

/// Strategy for generating a valid FieldDefinition
fn arb_field_definition() -> impl Strategy<Value = FieldDefinition> {
    (
        "[a-z][a-z0-9_]{0,20}",
        arb_field_type_simple(),
        prop::collection::vec(arb_field_constraint(), 0..3),
        any::<bool>(),
    )
        .prop_map(
            |(name, field_type, constraints, required)| FieldDefinition {
                name,
                field_type,
                constraints,
                required,
                default: None,
                description: None,
            },
        )
}

/// Strategy for generating a schema with 1-10 unique-named fields
fn arb_schema() -> impl Strategy<Value = DataSchema> {
    prop::collection::vec(arb_field_definition(), 1..10).prop_map(|fields| {
        let mut schema = DataSchema::new("prop_test".to_string(), "1.0".to_string());
        let mut seen = std::collections::HashSet::new();
        for mut f in fields {
            // Ensure unique names
            let base = f.name.clone();
            let mut suffix = 0;
            while seen.contains(&f.name) {
                suffix += 1;
                f.name = format!("{}_{}", base, suffix);
            }
            seen.insert(f.name.clone());
            schema.fields.push(f);
        }
        schema
    })
}

// ---------------------------------------------------------------------------
// Property tests
// ---------------------------------------------------------------------------

proptest! {
    /// DataValue clone produces an equal value
    #[test]
    fn data_value_clone_is_equal(ref val in arb_data_value_leaf()) {
        let cloned = val.clone();
        prop_assert_eq!(val, &cloned);
    }

    /// DataValue type_name is never empty
    #[test]
    fn data_value_type_name_nonempty(ref val in arb_data_value_leaf()) {
        prop_assert!(!val.type_name().is_empty());
    }

    /// DataValue::is_null is only true for Null variant
    #[test]
    fn data_value_is_null_only_for_null(ref val in arb_data_value_leaf()) {
        if matches!(val, DataValue::Null) {
            prop_assert!(val.is_null());
        } else {
            prop_assert!(!val.is_null());
        }
    }

    /// Hash consistency: equal values produce equal hashes
    #[test]
    fn data_value_hash_consistent(ref val in arb_data_value_leaf()) {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let mut h1 = DefaultHasher::new();
        let mut h2 = DefaultHasher::new();
        val.hash(&mut h1);
        val.clone().hash(&mut h2);
        prop_assert_eq!(h1.finish(), h2.finish());
    }

    /// FieldType::is_compatible_with matches the corresponding DataValue variant
    #[test]
    fn field_type_compatible_with_matching_value(
        i in any::<i64>(),
        f in any::<f64>().prop_filter("finite", |v| v.is_finite()),
        b in any::<bool>(),
        s in "[a-zA-Z0-9]{0,30}",
    ) {
        let int_type = FieldType::Integer { min: None, max: None };
        let float_type = FieldType::Float { min: None, max: None, precision: None };
        let bool_type = FieldType::Boolean { true_probability: None };
        let str_type = FieldType::String { min_length: None, max_length: None, pattern: None };

        prop_assert!(int_type.is_compatible_with(&DataValue::Integer(i)));
        prop_assert!(float_type.is_compatible_with(&DataValue::Float(f)));
        prop_assert!(bool_type.is_compatible_with(&DataValue::Boolean(b)));
        prop_assert!(str_type.is_compatible_with(&DataValue::String(s)));
    }

    /// NotNull constraint rejects Null and accepts non-null values
    #[test]
    fn not_null_constraint_rejects_null(ref val in arb_data_value_leaf()) {
        let constraint = FieldConstraint::NotNull;
        if val.is_null() {
            prop_assert!(constraint.validate(val).is_err());
        } else {
            prop_assert!(constraint.validate(val).is_ok());
        }
    }

    /// Range constraint validates correctly for integers
    #[test]
    fn range_constraint_integers(
        value in -100i64..100,
        min in prop::option::of(-50i64..0),
        max in prop::option::of(0i64..50),
    ) {
        let constraint = FieldConstraint::Range {
            min: min.map(|v| v as f64),
            max: max.map(|v| v as f64),
        };
        let dv = DataValue::Integer(value);
        let result = constraint.validate(&dv);

        let below_min = min.is_some_and(|m| (value as f64) < m as f64);
        let above_max = max.is_some_and(|m| (value as f64) > m as f64);

        if below_min || above_max {
            prop_assert!(result.is_err());
        } else {
            prop_assert!(result.is_ok());
        }
    }

    /// Length constraint validates correctly for strings
    #[test]
    fn length_constraint_strings(
        s in "[a-z]{0,30}",
        min_len in prop::option::of(0usize..10),
        max_len in prop::option::of(5usize..20),
    ) {
        let constraint = FieldConstraint::Length { min: min_len, max: max_len };
        let dv = DataValue::String(s.clone());
        let result = constraint.validate(&dv);

        let too_short = min_len.is_some_and(|m| s.len() < m);
        let too_long = max_len.is_some_and(|m| s.len() > m);

        if too_short || too_long {
            prop_assert!(result.is_err());
        } else {
            prop_assert!(result.is_ok());
        }
    }

    /// Schema with unique field names always passes basic validation
    #[test]
    fn schema_validates_with_unique_fields(schema in arb_schema()) {
        // Schema has at least 1 field and unique names — validate() should pass
        prop_assert!(schema.validate().is_ok());
    }

    /// DataRow set/get roundtrip preserves values for small schemas
    #[test]
    fn datarow_set_get_roundtrip(ref val in arb_data_value_leaf(), name in "[a-z]{1,10}") {
        let mut schema = DataSchema::new("rt".to_string(), "1.0".to_string());
        schema.fields.push(FieldDefinition {
            name: name.clone(),
            field_type: FieldType::String { min_length: None, max_length: None, pattern: None },
            constraints: vec![],
            required: false,
            default: None,
            description: None,
        });
        let ctx = GenerationContext::from_schema(&schema);
        let mut row = DataRow::new();
        row.set_field(name.clone(), val.clone(), Some(&ctx));
        let got = row.get_field_value(&name, Some(&ctx));
        prop_assert_eq!(got, Some(val));
    }

    /// DataSet add_row rejects type-incompatible values
    #[test]
    fn dataset_rejects_wrong_type(i in any::<i64>()) {
        let mut schema = DataSchema::new("ds".to_string(), "1.0".to_string());
        schema.fields.push(FieldDefinition {
            name: "name".to_string(),
            field_type: FieldType::String { min_length: None, max_length: None, pattern: None },
            constraints: vec![],
            required: true,
            default: None,
            description: None,
        });
        let mut ds = DataSet::new("ds".to_string(), schema);
        let ctx = GenerationContext::from_schema(&ds.schema);
        let mut row = DataRow::new();
        row.set_field("name".to_string(), DataValue::Integer(i), Some(&ctx));
        // Integer in a String field should be rejected
        prop_assert!(ds.add_row(row).is_err());
    }
}
