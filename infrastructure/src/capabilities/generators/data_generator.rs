//! Default data generator - main implementation of DataGeneratorPort
//!
//! This is the primary implementation of DataGeneratorPort that coordinates
//! different type-specific generators (string, integer, float, etc.)
//! Now supports Array, Object, Json, Reference types and distribution-aware generation.

#[allow(unused_imports)]
use super::{
    boolean::BooleanGenerator, datetime::DateTimeGenerator, float::FloatGenerator,
    integer::IntegerGenerator, string::StringGenerator, uuid::UuidGenerator,
};
use async_trait::async_trait;
use futures::Stream;
use rayon::prelude::*;
use std::collections::HashMap;
use std::pin::Pin;
use std::sync::Arc;
use synthetic_data_core::{domain::*, ports::*, Result};

/// Default implementation of DataGeneratorPort
///
/// Coordinates different type-specific generators to create complete data rows
/// based on schemas. Supports all field types including Array, Object, Json, and Reference.
#[derive(Clone)]
pub struct DefaultDataGenerator {
    /// String generator for string fields
    string_generator: Arc<StringGenerator>,
    /// Integer generator for integer fields
    integer_generator: Arc<IntegerGenerator>,
    /// Float generator for float fields
    float_generator: Arc<FloatGenerator>,
    /// Boolean generator for boolean fields
    boolean_generator: Arc<BooleanGenerator>,
    /// DateTime generator for datetime fields
    datetime_generator: Arc<DateTimeGenerator>,
    /// UUID generator for UUID fields
    uuid_generator: Arc<UuidGenerator>,
}

impl DefaultDataGenerator {
    /// Create a new default data generator
    pub fn new(string_generator: Arc<StringGenerator>) -> Self {
        let seed = None;
        Self {
            string_generator,
            integer_generator: Arc::new(IntegerGenerator::new(seed)),
            float_generator: Arc::new(FloatGenerator::new(seed)),
            boolean_generator: Arc::new(BooleanGenerator::new(seed)),
            datetime_generator: Arc::new(DateTimeGenerator::new(seed)),
            uuid_generator: Arc::new(UuidGenerator::new(seed)),
        }
    }

    /// Create with default generators and seed
    pub fn with_seed(seed: Option<u64>) -> Self {
        Self {
            string_generator: Arc::new(StringGenerator::new(seed)),
            integer_generator: Arc::new(IntegerGenerator::new(seed)),
            float_generator: Arc::new(FloatGenerator::new(seed)),
            boolean_generator: Arc::new(BooleanGenerator::new(seed)),
            datetime_generator: Arc::new(DateTimeGenerator::new(seed)),
            uuid_generator: Arc::new(UuidGenerator::new(seed)),
        }
    }

    /// Create with default string generator (backward compatibility)
    pub fn with_default_string_generator(seed: Option<u64>) -> Self {
        Self::with_seed(seed)
    }

    /// Generate a value for an Array field type
    fn generate_array_value(
        &self,
        element_type: &FieldType,
        min_length: Option<usize>,
        max_length: Option<usize>,
    ) -> Result<DataValue> {
        let min = min_length.unwrap_or(1);
        let max = max_length.unwrap_or(5);
        let len = if min == max {
            min
        } else {
            use rand::Rng;
            let mut rng = rand::rng();
            rng.random_range(min..=max)
        };

        let mut values = Vec::with_capacity(len);
        for _ in 0..len {
            let temp_field = FieldDefinition {
                name: "_array_element".to_string(),
                field_type: element_type.clone(),
                constraints: vec![],
                required: true,
                default: None,
                description: None,
            };
            // Use sync generation to avoid async recursion issues
            let value = self.generate_value_sync(&temp_field)?;
            values.push(value);
        }

        Ok(DataValue::Array(values))
    }

    /// Generate a value for an Object field type
    fn generate_object_value(&self, fields: &[ObjectField]) -> Result<DataValue> {
        let mut map = HashMap::with_capacity(fields.len());

        for obj_field in fields {
            if !obj_field.required {
                use rand::Rng;
                let mut rng = rand::rng();
                if rng.random_range(0.0..1.0_f64) > 0.7 {
                    continue; // Skip optional fields 30% of the time
                }
            }

            let temp_field = FieldDefinition {
                name: obj_field.name.clone(),
                field_type: obj_field.field_type.clone(),
                constraints: vec![],
                required: obj_field.required,
                default: None,
                description: None,
            };

            let value = self.generate_value_sync(&temp_field)?;
            map.insert(obj_field.name.clone(), value);
        }

        Ok(DataValue::Object(map))
    }

    /// Generate a value for a Json field type
    fn generate_json_value(&self, schema: &Option<JsonSchema>) -> Result<DataValue> {
        if let Some(json_schema) = schema {
            // Generate JSON based on the provided schema
            let json = generate_json_from_schema(&json_schema.schema)?;
            Ok(DataValue::Json(json))
        } else {
            // Generate a simple random JSON object
            let mut obj = serde_json::Map::new();
            use rand::Rng;
            let mut rng = rand::rng();
            let num_fields = rng.random_range(1..=5);

            for i in 0..num_fields {
                let key = format!("field_{}", i);
                let value = match rng.random_range(0..4) {
                    0 => serde_json::Value::String(format!("value_{}", rng.random_range(0..100))),
                    1 => serde_json::Value::Number(serde_json::Number::from(
                        rng.random_range(0..1000),
                    )),
                    2 => serde_json::Value::Bool(rng.random_bool(0.5)),
                    _ => serde_json::Value::Null,
                };
                obj.insert(key, value);
            }

            Ok(DataValue::Json(serde_json::Value::Object(obj)))
        }
    }

    /// Synchronous value generation (for recursive types like Array/Object)
    fn generate_value_sync(&self, field: &FieldDefinition) -> Result<DataValue> {
        match &field.field_type {
            FieldType::String { .. } => {
                let value = self.string_generator.generate_sync(field)?;
                Ok(DataValue::String(value))
            }
            FieldType::Integer { .. } => {
                let value = self.integer_generator.generate(field)?;
                Ok(DataValue::Integer(value))
            }
            FieldType::Float { .. } => {
                let value = self.float_generator.generate(field)?;
                Ok(DataValue::Float(value))
            }
            FieldType::Boolean { .. } => {
                let value = self.boolean_generator.generate(field)?;
                Ok(DataValue::Boolean(value))
            }
            FieldType::DateTime { .. } => {
                let value = self.datetime_generator.generate(field)?;
                Ok(DataValue::DateTime(value))
            }
            FieldType::Uuid { .. } => {
                let value = self.uuid_generator.generate(field)?;
                Ok(DataValue::Uuid(value))
            }
            FieldType::Json { schema } => self.generate_json_value(schema),
            FieldType::Array {
                element_type,
                min_length,
                max_length,
            } => self.generate_array_value(element_type, *min_length, *max_length),
            FieldType::Object { fields } => self.generate_object_value(fields),
            FieldType::Reference { .. } => {
                // Generate a UUID placeholder for FK references
                // Actual cross-schema resolution uses previously generated datasets
                Ok(DataValue::Uuid(uuid::Uuid::new_v4()))
            }
        }
    }
}

/// Generate JSON value from a JSON Schema definition
fn generate_json_from_schema(schema: &serde_json::Value) -> Result<serde_json::Value> {
    use rand::Rng;
    let mut rng = rand::rng();

    match schema.get("type").and_then(|t| t.as_str()) {
        Some("string") => Ok(serde_json::Value::String(format!(
            "str_{}",
            rng.random_range(0..10000)
        ))),
        Some("number") | Some("integer") => Ok(serde_json::Value::Number(
            serde_json::Number::from(rng.random_range(0..10000)),
        )),
        Some("boolean") => Ok(serde_json::Value::Bool(rng.random_bool(0.5))),
        Some("array") => {
            let items = schema
                .get("items")
                .cloned()
                .unwrap_or(serde_json::json!({"type": "string"}));
            let len = rng.random_range(1..=5);
            let mut arr = Vec::with_capacity(len);
            for _ in 0..len {
                arr.push(generate_json_from_schema(&items)?);
            }
            Ok(serde_json::Value::Array(arr))
        }
        Some("object") => {
            let mut obj = serde_json::Map::new();
            if let Some(properties) = schema.get("properties").and_then(|p| p.as_object()) {
                for (key, prop_schema) in properties {
                    obj.insert(key.clone(), generate_json_from_schema(prop_schema)?);
                }
            }
            Ok(serde_json::Value::Object(obj))
        }
        _ => Ok(serde_json::Value::Null),
    }
}

#[async_trait]
impl DataGeneratorPort for DefaultDataGenerator {
    async fn generate_value(&self, field: &FieldDefinition) -> Result<DataValue> {
        self.generate_value_sync(field)
    }

    async fn generate_values(
        &self,
        field: &FieldDefinition,
        count: usize,
    ) -> Result<Vec<DataValue>> {
        match &field.field_type {
            FieldType::String { .. } => {
                let strings = self.string_generator.generate_batch_sync(field, count)?;
                let values: Vec<DataValue> = {
                    let mut vec = Vec::with_capacity(strings.len());
                    for s in strings {
                        vec.push(DataValue::String(s));
                    }
                    vec
                };
                Ok(values)
            }
            FieldType::Integer { .. } => {
                let integers = self.integer_generator.generate_batch_sync(field, count)?;
                let values: Vec<DataValue> = {
                    let mut vec = Vec::with_capacity(integers.len());
                    for i in integers {
                        vec.push(DataValue::Integer(i));
                    }
                    vec
                };
                Ok(values)
            }
            FieldType::Float { .. } => {
                let floats = self.float_generator.generate_batch_sync(field, count)?;
                let values: Vec<DataValue> = {
                    let mut vec = Vec::with_capacity(floats.len());
                    for f in floats {
                        vec.push(DataValue::Float(f));
                    }
                    vec
                };
                Ok(values)
            }
            FieldType::Boolean { .. } => {
                let booleans = self.boolean_generator.generate_batch_sync(field, count)?;
                let values: Vec<DataValue> = {
                    let mut vec = Vec::with_capacity(booleans.len());
                    for b in booleans {
                        vec.push(DataValue::Boolean(b));
                    }
                    vec
                };
                Ok(values)
            }
            FieldType::DateTime { .. } => {
                let datetimes = self.datetime_generator.generate_batch_sync(field, count)?;
                let values: Vec<DataValue> = {
                    let mut vec = Vec::with_capacity(datetimes.len());
                    for dt in datetimes {
                        vec.push(DataValue::DateTime(dt));
                    }
                    vec
                };
                Ok(values)
            }
            FieldType::Uuid { .. } => {
                let uuids = self.uuid_generator.generate_batch_sync(field, count)?;
                let values: Vec<DataValue> = {
                    let mut vec = Vec::with_capacity(uuids.len());
                    for u in uuids {
                        vec.push(DataValue::Uuid(u));
                    }
                    vec
                };
                Ok(values)
            }
            _ => {
                // For Array, Object, Json, Reference - generate one by one
                let mut values = Vec::with_capacity(count);
                for _ in 0..count {
                    values.push(self.generate_value_sync(field)?);
                }
                Ok(values)
            }
        }
    }

    async fn generate_row(&self, schema: &DataSchema) -> Result<DataRow> {
        let ctx = GenerationContext::from_schema(schema);
        let mut row = DataRow::new();

        for field_def in &schema.fields {
            let value = self.generate_value_sync(field_def)?;
            row.set_field(field_def.name.clone(), value, Some(&ctx));
        }

        Ok(row)
    }

    async fn generate_rows(&self, schema: &DataSchema, count: usize) -> Result<Vec<DataRow>> {
        let field_count = schema.fields.len();
        let mut field_values: Vec<Vec<DataValue>> = Vec::with_capacity(field_count);

        for field_def in &schema.fields {
            let values = self.generate_values(field_def, count).await?;
            field_values.push(values);
        }

        let ctx = GenerationContext::from_schema(schema);

        let uuids: Vec<uuid::Uuid> = (0..count)
            .into_par_iter()
            .with_min_len(1000)
            .map(|_| uuid::Uuid::new_v4())
            .collect();

        let now = chrono::Utc::now();
        let use_vec = field_count < 10;

        let rows: Vec<DataRow> = if use_vec {
            (0..count)
                .into_par_iter()
                .with_min_len(1000)
                .map(|i| {
                    let mut fields_vec = vec![None; field_count];
                    match field_count {
                        1 => {
                            fields_vec[0] = Some(field_values[0][i].clone());
                        }
                        2 => {
                            fields_vec[0] = Some(field_values[0][i].clone());
                            fields_vec[1] = Some(field_values[1][i].clone());
                        }
                        3 => {
                            fields_vec[0] = Some(field_values[0][i].clone());
                            fields_vec[1] = Some(field_values[1][i].clone());
                            fields_vec[2] = Some(field_values[2][i].clone());
                        }
                        4 => {
                            fields_vec[0] = Some(field_values[0][i].clone());
                            fields_vec[1] = Some(field_values[1][i].clone());
                            fields_vec[2] = Some(field_values[2][i].clone());
                            fields_vec[3] = Some(field_values[3][i].clone());
                        }
                        _ => {
                            for field_idx in 0..field_count {
                                fields_vec[field_idx] = Some(field_values[field_idx][i].clone());
                            }
                        }
                    }

                    DataRow {
                        id: uuids[i],
                        fields: Fields::Small(fields_vec),
                        sequence: i as u64,
                        generated_at: now,
                    }
                })
                .collect()
        } else {
            (0..count)
                .into_par_iter()
                .with_min_len(1000)
                .map(|i| {
                    let mut fields = HashMap::with_capacity(field_count);
                    for (field_idx, field_name) in ctx.field_names.iter().enumerate() {
                        fields.insert(
                            field_name.clone(),
                            Arc::new(field_values[field_idx][i].clone()),
                        );
                    }

                    DataRow {
                        id: uuids[i],
                        fields: Fields::Large(fields),
                        sequence: i as u64,
                        generated_at: now,
                    }
                })
                .collect()
        };

        Ok(rows)
    }

    async fn generate_rows_stream(
        &self,
        schema: &DataSchema,
        count: usize,
        batch_size: usize,
    ) -> Result<Pin<Box<dyn Stream<Item = Result<Vec<DataRow>>> + Send>>> {
        let schema = schema.clone();
        let batch_size = batch_size.max(1);
        let remaining = count;

        // We need to create an Arc of self to share across async blocks
        // Since DefaultDataGenerator fields are all Send + Sync, we clone the relevant state
        let string_gen = self.string_generator.clone();
        let int_gen = self.integer_generator.clone();
        let float_gen = self.float_generator.clone();
        let bool_gen = self.boolean_generator.clone();
        let dt_gen = self.datetime_generator.clone();
        let uuid_gen = self.uuid_generator.clone();

        let stream = futures::stream::unfold(
            (
                0usize, remaining, schema, string_gen, int_gen, float_gen, bool_gen, dt_gen,
                uuid_gen,
            ),
            move |(generated, remaining, schema, sg, ig, fg, bg, dg, ug)| async move {
                if generated >= remaining {
                    return None;
                }

                let this_batch = batch_size.min(remaining - generated);
                let generator = DefaultDataGenerator {
                    string_generator: sg.clone(),
                    integer_generator: ig.clone(),
                    float_generator: fg.clone(),
                    boolean_generator: bg.clone(),
                    datetime_generator: dg.clone(),
                    uuid_generator: ug.clone(),
                };

                let result = generator.generate_rows(&schema, this_batch).await;
                Some((
                    result,
                    (
                        generated + this_batch,
                        remaining,
                        schema,
                        sg,
                        ig,
                        fg,
                        bg,
                        dg,
                        ug,
                    ),
                ))
            },
        );

        Ok(Box::pin(stream))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use synthetic_data_core::domain::builders::{DataSchemaBuilder, FieldDefinitionBuilder};

    #[tokio::test]
    async fn test_generate_value_string() {
        let generator = DefaultDataGenerator::with_default_string_generator(None);

        let field = FieldDefinition {
            name: "name".to_string(),
            field_type: FieldType::String {
                min_length: Some(5),
                max_length: Some(10),
                pattern: None,
            },
            constraints: vec![],
            required: true,
            default: None,
            description: None,
        };

        let value = generator.generate_value(&field).await.unwrap();

        match value {
            DataValue::String(s) => {
                assert!(s.len() >= 5 && s.len() <= 10);
            }
            _ => panic!("Expected String value"),
        }
    }

    #[tokio::test]
    async fn test_generate_array() {
        let generator = DefaultDataGenerator::with_default_string_generator(None);

        let field = FieldDefinition {
            name: "tags".to_string(),
            field_type: FieldType::Array {
                element_type: Box::new(FieldType::Integer {
                    min: Some(1),
                    max: Some(100),
                }),
                min_length: Some(3),
                max_length: Some(5),
            },
            constraints: vec![],
            required: true,
            default: None,
            description: None,
        };

        let value = generator.generate_value(&field).await.unwrap();

        match value {
            DataValue::Array(arr) => {
                assert!(arr.len() >= 3 && arr.len() <= 5);
                for v in &arr {
                    assert!(matches!(v, DataValue::Integer(_)));
                }
            }
            _ => panic!("Expected Array value"),
        }
    }

    #[tokio::test]
    async fn test_generate_object() {
        let generator = DefaultDataGenerator::with_default_string_generator(None);

        let field = FieldDefinition {
            name: "address".to_string(),
            field_type: FieldType::Object {
                fields: vec![
                    ObjectField {
                        name: "street".to_string(),
                        field_type: FieldType::String {
                            min_length: Some(5),
                            max_length: Some(30),
                            pattern: None,
                        },
                        required: true,
                    },
                    ObjectField {
                        name: "city".to_string(),
                        field_type: FieldType::String {
                            min_length: Some(3),
                            max_length: Some(20),
                            pattern: None,
                        },
                        required: true,
                    },
                ],
            },
            constraints: vec![],
            required: true,
            default: None,
            description: None,
        };

        let value = generator.generate_value(&field).await.unwrap();

        match value {
            DataValue::Object(map) => {
                assert!(map.contains_key("street"));
                assert!(map.contains_key("city"));
            }
            _ => panic!("Expected Object value"),
        }
    }

    #[tokio::test]
    async fn test_generate_json() {
        let generator = DefaultDataGenerator::with_default_string_generator(None);

        let field = FieldDefinition {
            name: "metadata".to_string(),
            field_type: FieldType::Json { schema: None },
            constraints: vec![],
            required: true,
            default: None,
            description: None,
        };

        let value = generator.generate_value(&field).await.unwrap();
        assert!(matches!(value, DataValue::Json(_)));
    }

    #[tokio::test]
    async fn test_generate_row() {
        let generator = DefaultDataGenerator::with_default_string_generator(None);

        let schema = DataSchemaBuilder::new("test".to_string(), "1.0".to_string())
            .add_field(
                FieldDefinitionBuilder::new(
                    "name".to_string(),
                    FieldType::String {
                        min_length: Some(5),
                        max_length: Some(20),
                        pattern: None,
                    },
                )
                .required(true)
                .build(),
            )
            .add_field(
                FieldDefinitionBuilder::new(
                    "email".to_string(),
                    FieldType::String {
                        min_length: None,
                        max_length: None,
                        pattern: Some(StringPattern::Email),
                    },
                )
                .required(true)
                .build(),
            )
            .build()
            .unwrap();

        let row = generator.generate_row(&schema).await.unwrap();

        let ctx = GenerationContext::from_schema(&schema);
        assert!(row.get_field("name", Some(&ctx)).is_some());
        assert!(row.get_field("email", Some(&ctx)).is_some());
    }

    #[tokio::test]
    async fn test_generate_rows() {
        let generator = DefaultDataGenerator::with_default_string_generator(None);

        let schema = DataSchemaBuilder::new("test".to_string(), "1.0".to_string())
            .add_field(
                FieldDefinitionBuilder::new(
                    "name".to_string(),
                    FieldType::String {
                        min_length: Some(5),
                        max_length: Some(20),
                        pattern: None,
                    },
                )
                .required(true)
                .build(),
            )
            .build()
            .unwrap();

        let rows = generator.generate_rows(&schema, 10).await.unwrap();
        assert_eq!(rows.len(), 10);

        let ctx = GenerationContext::from_schema(&schema);
        for row in rows {
            assert!(row.get_field_value("name", Some(&ctx)).is_some());
        }
    }

    #[tokio::test]
    async fn test_generate_values_batch() {
        let generator = DefaultDataGenerator::with_default_string_generator(None);

        let field = FieldDefinition {
            name: "name".to_string(),
            field_type: FieldType::String {
                min_length: Some(5),
                max_length: Some(10),
                pattern: None,
            },
            constraints: vec![],
            required: true,
            default: None,
            description: None,
        };

        let values = generator.generate_values(&field, 50).await.unwrap();
        assert_eq!(values.len(), 50);

        for value in values {
            match value {
                DataValue::String(s) => {
                    assert!(s.len() >= 5 && s.len() <= 10);
                }
                _ => panic!("Expected String value"),
            }
        }
    }
}
