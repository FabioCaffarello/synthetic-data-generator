//! Effective range resolution for numeric generators.
//!
//! Computes the tightest valid range by intersecting FieldType bounds
//! with FieldConstraint::Range bounds. This ensures that constraints
//! declared in the schema are respected during generation, not just
//! validated after the fact.

use synthetic_data_core::domain::FieldConstraint;
use synthetic_data_core::{CoreError, Result};

/// Extract the Range constraint bounds (if any) from a slice of constraints.
fn extract_range_constraint(constraints: &[FieldConstraint]) -> (Option<f64>, Option<f64>) {
    for c in constraints {
        if let FieldConstraint::Range { min, max } = c {
            return (*min, *max);
        }
    }
    (None, None)
}

/// Compute the effective i64 range by intersecting FieldType bounds with
/// FieldConstraint::Range bounds (converted to i64 via ceil/floor).
///
/// Returns `Err` if the resulting range is empty (min > max).
pub fn effective_i64_range(
    type_min: Option<i64>,
    type_max: Option<i64>,
    constraints: &[FieldConstraint],
    field_name: &str,
) -> Result<(i64, i64)> {
    let mut min_val = type_min.unwrap_or(0);
    let mut max_val = type_max.unwrap_or(1_000_000);

    let (c_min, c_max) = extract_range_constraint(constraints);
    if let Some(c) = c_min {
        // ceil: constraint min 18.5 → effective 19 for integers
        let c_int = c.ceil() as i64;
        if c_int > min_val {
            min_val = c_int;
        }
    }
    if let Some(c) = c_max {
        // floor: constraint max 79.5 → effective 79 for integers
        let c_int = c.floor() as i64;
        if c_int < max_val {
            max_val = c_int;
        }
    }

    if min_val > max_val {
        return Err(CoreError::Generation {
            message: format!(
                "Invalid effective range for field '{}': min ({}) > max ({}) \
                 after applying constraint narrowing",
                field_name, min_val, max_val
            ),
        });
    }

    Ok((min_val, max_val))
}

/// Compute the effective f64 range by intersecting FieldType bounds with
/// FieldConstraint::Range bounds.
///
/// Returns `Err` if the resulting range is empty (min > max).
pub fn effective_f64_range(
    type_min: Option<f64>,
    type_max: Option<f64>,
    constraints: &[FieldConstraint],
    field_name: &str,
) -> Result<(f64, f64)> {
    let mut min_val = type_min.unwrap_or(0.0);
    let mut max_val = type_max.unwrap_or(1_000_000.0);

    let (c_min, c_max) = extract_range_constraint(constraints);
    if let Some(c) = c_min {
        if c > min_val {
            min_val = c;
        }
    }
    if let Some(c) = c_max {
        if c < max_val {
            max_val = c;
        }
    }

    if min_val > max_val {
        return Err(CoreError::Generation {
            message: format!(
                "Invalid effective range for field '{}': min ({}) > max ({}) \
                 after applying constraint narrowing",
                field_name, min_val, max_val
            ),
        });
    }

    Ok((min_val, max_val))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_no_constraints_uses_type_bounds() {
        let (min, max) = effective_i64_range(Some(1), Some(100), &[], "test").unwrap();
        assert_eq!(min, 1);
        assert_eq!(max, 100);
    }

    #[test]
    fn test_constraint_narrows_range() {
        let constraints = vec![FieldConstraint::Range {
            min: Some(18.0),
            max: Some(80.0),
        }];
        let (min, max) =
            effective_i64_range(Some(0), Some(1_000_000), &constraints, "age").unwrap();
        assert_eq!(min, 18);
        assert_eq!(max, 80);
    }

    #[test]
    fn test_constraint_only_no_type_bounds() {
        let constraints = vec![FieldConstraint::Range {
            min: Some(10.0),
            max: Some(50.0),
        }];
        let (min, max) = effective_i64_range(None, None, &constraints, "score").unwrap();
        assert_eq!(min, 10);
        assert_eq!(max, 50);
    }

    #[test]
    fn test_type_bounds_tighter_than_constraint() {
        let constraints = vec![FieldConstraint::Range {
            min: Some(0.0),
            max: Some(200.0),
        }];
        // Type says 10..100, constraint says 0..200 → effective 10..100
        let (min, max) = effective_i64_range(Some(10), Some(100), &constraints, "val").unwrap();
        assert_eq!(min, 10);
        assert_eq!(max, 100);
    }

    #[test]
    fn test_empty_range_is_error() {
        let constraints = vec![FieldConstraint::Range {
            min: Some(100.0),
            max: Some(50.0),
        }];
        let result = effective_i64_range(None, None, &constraints, "bad");
        assert!(result.is_err());
    }

    #[test]
    fn test_f64_constraint_narrows_range() {
        let constraints = vec![FieldConstraint::Range {
            min: Some(0.5),
            max: Some(99.5),
        }];
        let (min, max) =
            effective_f64_range(Some(0.0), Some(1000.0), &constraints, "price").unwrap();
        assert_eq!(min, 0.5);
        assert_eq!(max, 99.5);
    }

    #[test]
    fn test_non_range_constraints_ignored() {
        let constraints = vec![
            FieldConstraint::NotNull,
            FieldConstraint::Unique,
            FieldConstraint::Range {
                min: Some(5.0),
                max: Some(50.0),
            },
        ];
        let (min, max) = effective_i64_range(None, None, &constraints, "x").unwrap();
        assert_eq!(min, 5);
        assert_eq!(max, 50);
    }

    #[test]
    fn test_partial_constraint_min_only() {
        let constraints = vec![FieldConstraint::Range {
            min: Some(25.0),
            max: None,
        }];
        let (min, max) = effective_i64_range(Some(0), Some(100), &constraints, "x").unwrap();
        assert_eq!(min, 25);
        assert_eq!(max, 100);
    }

    #[test]
    fn test_partial_constraint_max_only() {
        let constraints = vec![FieldConstraint::Range {
            min: None,
            max: Some(50.0),
        }];
        let (min, max) = effective_i64_range(Some(0), Some(100), &constraints, "x").unwrap();
        assert_eq!(min, 0);
        assert_eq!(max, 50);
    }
}
