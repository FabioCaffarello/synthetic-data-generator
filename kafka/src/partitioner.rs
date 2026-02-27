//! Partitioning strategies for Kafka message distribution
//!
//! Determines how generated rows are assigned to Kafka partitions.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use synthetic_data_core::domain::{DataRow, DataValue, GenerationContext};

/// Strategy for distributing messages across Kafka partitions
#[derive(Debug, Clone, Default)]
pub enum PartitionStrategy {
    /// Round-robin across all partitions
    #[default]
    RoundRobin,
    /// Partition by a specific field value (consistent hashing)
    KeyBased { key_field: String },
    /// Hash multiple fields for partition assignment
    Hash { fields: Vec<String> },
    /// Random partition assignment
    Random,
}

impl PartitionStrategy {
    /// Compute a partition key for a row based on the strategy
    pub fn compute_key(
        &self,
        row: &DataRow,
        ctx: &GenerationContext,
        counter: u64,
    ) -> Option<String> {
        match self {
            PartitionStrategy::RoundRobin => Some(counter.to_string()),
            PartitionStrategy::KeyBased { key_field } => {
                row.get_field(key_field, Some(ctx)).map(value_to_key_string)
            }
            PartitionStrategy::Hash { fields } => {
                let mut hasher = DefaultHasher::new();
                for field_name in fields {
                    if let Some(value) = row.get_field(field_name, Some(ctx)) {
                        value_to_key_string(value).hash(&mut hasher);
                    }
                }
                Some(hasher.finish().to_string())
            }
            PartitionStrategy::Random => {
                None // Kafka will assign randomly when key is None
            }
        }
    }
}

/// Convert a DataValue to a string suitable for use as a Kafka key
fn value_to_key_string(value: &DataValue) -> String {
    match value {
        DataValue::String(s) => s.clone(),
        DataValue::Integer(i) => i.to_string(),
        DataValue::Float(f) => f.to_string(),
        DataValue::Boolean(b) => b.to_string(),
        DataValue::Uuid(u) => u.to_string(),
        DataValue::DateTime(dt) => dt.to_rfc3339(),
        DataValue::Null => "null".to_string(),
        DataValue::Json(v) => v.to_string(),
        DataValue::Array(a) => format!("{:?}", a),
        DataValue::Object(o) => format!("{:?}", o),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use synthetic_data_core::domain::*;

    fn make_test_schema() -> DataSchema {
        let mut schema = DataSchema::new("test".to_string(), "1.0".to_string());
        schema.fields.push(FieldDefinition {
            name: "id".to_string(),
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
            name: "category".to_string(),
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
        schema
    }

    #[test]
    fn test_round_robin_key() {
        let schema = make_test_schema();
        let ctx = GenerationContext::from_schema(&schema);
        let row = DataRow::new();
        let strategy = PartitionStrategy::RoundRobin;

        let key = strategy.compute_key(&row, &ctx, 42);
        assert_eq!(key, Some("42".to_string()));
    }

    #[test]
    fn test_key_based_partition() {
        let schema = make_test_schema();
        let ctx = GenerationContext::from_schema(&schema);

        let mut row = DataRow::with_capacity(2);
        row.set_field("id".to_string(), DataValue::Integer(123), Some(&ctx));
        row.set_field(
            "category".to_string(),
            DataValue::String("food".to_string()),
            Some(&ctx),
        );

        let strategy = PartitionStrategy::KeyBased {
            key_field: "category".to_string(),
        };

        let key = strategy.compute_key(&row, &ctx, 0);
        assert_eq!(key, Some("food".to_string()));
    }

    #[test]
    fn test_random_returns_none() {
        let schema = make_test_schema();
        let ctx = GenerationContext::from_schema(&schema);
        let row = DataRow::new();
        let strategy = PartitionStrategy::Random;

        let key = strategy.compute_key(&row, &ctx, 0);
        assert!(key.is_none());
    }
}
