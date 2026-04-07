//! Default data generator - main implementation of DataGeneratorPort
//!
//! This is the primary implementation of DataGeneratorPort that coordinates
//! different type-specific generators (string, integer, float, etc.)
//! Now supports Array, Object, Json, Reference types and distribution-aware generation.

#[allow(unused_imports)]
use super::{
    boolean::BooleanGenerator, correlation::CorrelationEngine, datetime::DateTimeGenerator,
    float::FloatGenerator, integer::IntegerGenerator, reference::ReferenceResolver,
    string::StringGenerator, uuid::UuidGenerator,
};
use async_trait::async_trait;
use futures::Stream;
use rayon::prelude::*;
use std::collections::HashMap;
use std::pin::Pin;
use std::sync::{Arc, RwLock};
use synthetic_data_core::domain::distributions::{Distribution, FieldCorrelation};
use synthetic_data_core::{domain::*, ports::*, Result};

/// Default implementation of DataGeneratorPort
///
/// Coordinates different type-specific generators to create complete data rows
/// based on schemas. Supports all field types including Array, Object, Json, and Reference.
///
/// When `parallel` is `true` (the default), row assembly uses a rayon thread pool.
/// The pool size is controlled by `generation.parallelism.threads` in the YAML config.
/// When `parallel` is `false`, row assembly is fully sequential.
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
    /// Reference resolver for cross-schema FK resolution
    reference_resolver: Option<Arc<ReferenceResolver>>,
    /// Per-field distribution overrides (field_name -> Distribution)
    distributions: Arc<RwLock<HashMap<String, Distribution>>>,
    /// Per-schema field correlations (set before each schema generation)
    correlations: Arc<RwLock<Vec<FieldCorrelation>>>,
    /// Seed for correlation engine
    seed: Option<u64>,
    /// Whether row assembly uses parallel iteration
    parallel: bool,
    /// Custom rayon thread pool (None = use rayon global pool)
    thread_pool: Option<Arc<rayon::ThreadPool>>,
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
            reference_resolver: None,
            distributions: Arc::new(RwLock::new(HashMap::new())),
            correlations: Arc::new(RwLock::new(Vec::new())),
            seed,
            parallel: true,
            thread_pool: None,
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
            reference_resolver: None,
            distributions: Arc::new(RwLock::new(HashMap::new())),
            correlations: Arc::new(RwLock::new(Vec::new())),
            seed,
            parallel: true,
            thread_pool: None,
        }
    }

    /// Create with default string generator (backward compatibility)
    pub fn with_default_string_generator(seed: Option<u64>) -> Self {
        Self::with_seed(seed)
    }

    /// Configure parallelism for row assembly.
    ///
    /// When `enabled` is `true`, a custom rayon `ThreadPool` is built with the
    /// given thread count (or the rayon default if `threads` is `None`).
    /// When `enabled` is `false`, row assembly switches to sequential iteration.
    pub fn set_parallelism(
        &mut self,
        enabled: bool,
        threads: Option<usize>,
    ) -> std::result::Result<(), rayon::ThreadPoolBuildError> {
        self.parallel = enabled;
        if enabled {
            if let Some(n) = threads {
                let pool = rayon::ThreadPoolBuilder::new().num_threads(n).build()?;
                self.thread_pool = Some(Arc::new(pool));
            }
            // else: use rayon global pool (default num_cpus)
        } else {
            self.thread_pool = None;
        }
        Ok(())
    }

    /// Set the reference resolver for cross-schema FK resolution.
    pub fn set_reference_resolver(&mut self, resolver: Arc<ReferenceResolver>) {
        self.reference_resolver = Some(resolver);
    }

    /// Set per-field distribution overrides for the current schema generation.
    ///
    /// Distributions are keyed by field name. When a field has an entry here,
    /// the generator uses the specified distribution instead of uniform random.
    pub fn set_distributions(&self, distributions: HashMap<String, Distribution>) {
        let mut lock = self.distributions.write().unwrap();
        *lock = distributions;
    }

    /// Set per-schema field correlations.
    ///
    /// When correlations are present, row generation uses a two-pass approach:
    /// independent fields are generated first, then correlated target fields
    /// are derived from their source values via the CorrelationEngine.
    pub fn set_correlations(&self, correlations: Vec<FieldCorrelation>) {
        let mut lock = self.correlations.write().unwrap();
        *lock = correlations;
    }

    /// Check whether correlations are active for the current schema.
    fn has_correlations(&self) -> bool {
        let lock = self.correlations.read().unwrap();
        !lock.is_empty()
    }

    /// Generate a single row with correlation awareness (two-pass).
    ///
    /// Pass 1: generate all independent fields normally.
    /// Pass 2: for each correlated target field, derive value from its source.
    fn generate_row_correlated(&self, schema: &DataSchema) -> Result<DataRow> {
        let correlations = self.correlations.read().unwrap().clone();
        // Pass None for seed: the main generator already seeded the thread-local
        // RNG at construction time. Re-seeding per row would reset the RNG state
        // and produce identical correlated values across all rows.
        let engine = CorrelationEngine::new(correlations, None);

        let field_names: Vec<String> = schema.fields.iter().map(|f| f.name.clone()).collect();
        let (independent, dependent) = engine.generation_order(&field_names)?;

        let ctx = GenerationContext::from_schema(schema);
        let mut row = DataRow::new();

        // Build a field lookup for quick access
        let field_map: HashMap<&str, &FieldDefinition> =
            schema.fields.iter().map(|f| (f.name.as_str(), f)).collect();

        // Pass 1: generate independent fields
        for field_name in &independent {
            if let Some(field_def) = field_map.get(field_name.as_str()) {
                let value = self.generate_value_sync(field_def)?;
                row.set_field(field_name.clone(), value, Some(&ctx));
            }
        }

        // Pass 2: generate dependent fields using correlation engine
        for target_name in &dependent {
            let corrs = engine.get_correlations_for_target(target_name);

            let mut correlated_value = None;
            for corr in &corrs {
                if let Some(source_val) = row.get_field(&corr.source_field, Some(&ctx)) {
                    if let Some(val) =
                        engine.apply_correlation(&corr.source_field, target_name, source_val)?
                    {
                        correlated_value = Some(val);
                        break;
                    }
                }
            }

            let value = if let Some(cv) = correlated_value {
                cv
            } else {
                // Fallback: generate independently if correlation couldn't be applied
                if let Some(field_def) = field_map.get(target_name.as_str()) {
                    self.generate_value_sync(field_def)?
                } else {
                    DataValue::Null
                }
            };

            row.set_field(target_name.clone(), value, Some(&ctx));
        }

        Ok(row)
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
                let dist_lock = self.distributions.read().unwrap();
                let value = if let Some(dist) = dist_lock.get(&field.name) {
                    self.integer_generator
                        .generate_with_distribution(field, dist)?
                } else {
                    self.integer_generator.generate(field)?
                };
                Ok(DataValue::Integer(value))
            }
            FieldType::Float { .. } => {
                let dist_lock = self.distributions.read().unwrap();
                let value = if let Some(dist) = dist_lock.get(&field.name) {
                    self.float_generator
                        .generate_with_distribution(field, dist)?
                } else {
                    self.float_generator.generate(field)?
                };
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
            FieldType::Reference {
                field_name,
                schema_name,
                ..
            } => {
                if let Some(ref_schema) = schema_name {
                    // Cross-schema reference: resolve from cached parent data
                    if let Some(resolver) = &self.reference_resolver {
                        resolver.resolve_cross_schema(ref_schema, field_name)
                    } else {
                        // No resolver available — generate UUID placeholder
                        Ok(DataValue::Uuid(uuid::Uuid::new_v4()))
                    }
                } else {
                    // Intra-row reference — handled at row assembly level
                    Ok(DataValue::Uuid(uuid::Uuid::new_v4()))
                }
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
                let dist_lock = self.distributions.read().unwrap();
                let integers = if let Some(dist) = dist_lock.get(&field.name) {
                    self.integer_generator
                        .generate_batch_with_distribution(field, count, dist)?
                } else {
                    self.integer_generator.generate_batch_sync(field, count)?
                };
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
                let dist_lock = self.distributions.read().unwrap();
                let floats = if let Some(dist) = dist_lock.get(&field.name) {
                    self.float_generator
                        .generate_batch_with_distribution(field, count, dist)?
                } else {
                    self.float_generator.generate_batch_sync(field, count)?
                };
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
        if self.has_correlations() {
            return self.generate_row_correlated(schema);
        }

        let ctx = GenerationContext::from_schema(schema);
        let mut row = DataRow::new();

        for field_def in &schema.fields {
            let value = self.generate_value_sync(field_def)?;
            row.set_field(field_def.name.clone(), value, Some(&ctx));
        }

        Ok(row)
    }

    async fn generate_rows(&self, schema: &DataSchema, count: usize) -> Result<Vec<DataRow>> {
        // When correlations are active, fall back to row-by-row generation
        // because target values depend on source values within the same row.
        if self.has_correlations() {
            let mut rows = Vec::with_capacity(count);
            for _ in 0..count {
                rows.push(self.generate_row_correlated(schema)?);
            }
            return Ok(rows);
        }

        let field_count = schema.fields.len();
        let mut field_values: Vec<Vec<DataValue>> = Vec::with_capacity(field_count);

        for field_def in &schema.fields {
            let values = self.generate_values(field_def, count).await?;
            field_values.push(values);
        }

        let ctx = GenerationContext::from_schema(schema);
        let now = chrono::Utc::now();
        let use_vec = field_count < 10;

        // Row assembly closure — works for both parallel and sequential paths.
        let assemble_row = |i: usize, uuid: uuid::Uuid| -> DataRow {
            if use_vec {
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
                    id: uuid,
                    fields: Fields::Small(fields_vec),
                    sequence: i as u64,
                    generated_at: now,
                }
            } else {
                let mut fields = HashMap::with_capacity(field_count);
                for (field_idx, field_name) in ctx.field_names.iter().enumerate() {
                    fields.insert(
                        field_name.clone(),
                        Arc::new(field_values[field_idx][i].clone()),
                    );
                }
                DataRow {
                    id: uuid,
                    fields: Fields::Large(fields),
                    sequence: i as u64,
                    generated_at: now,
                }
            }
        };

        let rows: Vec<DataRow> = if self.parallel {
            // Parallel path — use custom pool if configured, otherwise rayon global pool.
            let parallel_work = || {
                let uuids: Vec<uuid::Uuid> = (0..count)
                    .into_par_iter()
                    .with_min_len(1000)
                    .map(|_| uuid::Uuid::new_v4())
                    .collect();

                (0..count)
                    .into_par_iter()
                    .with_min_len(1000)
                    .map(|i| assemble_row(i, uuids[i]))
                    .collect()
            };

            if let Some(pool) = &self.thread_pool {
                pool.install(parallel_work)
            } else {
                parallel_work()
            }
        } else {
            // Sequential path — no rayon, single-threaded row assembly.
            let uuids: Vec<uuid::Uuid> = (0..count).map(|_| uuid::Uuid::new_v4()).collect();
            (0..count).map(|i| assemble_row(i, uuids[i])).collect()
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

        // Clone all state needed by the stream closure
        let string_gen = self.string_generator.clone();
        let int_gen = self.integer_generator.clone();
        let float_gen = self.float_generator.clone();
        let bool_gen = self.boolean_generator.clone();
        let dt_gen = self.datetime_generator.clone();
        let uuid_gen = self.uuid_generator.clone();
        let ref_resolver = self.reference_resolver.clone();
        let dists = self.distributions.clone();
        let corrs = self.correlations.clone();
        let seed = self.seed;
        let parallel = self.parallel;
        let thread_pool = self.thread_pool.clone();

        let stream = futures::stream::unfold(
            (
                0usize,
                remaining,
                schema,
                string_gen,
                int_gen,
                float_gen,
                bool_gen,
                dt_gen,
                uuid_gen,
                ref_resolver,
                dists,
                corrs,
                seed,
                parallel,
                thread_pool,
            ),
            move |(
                generated,
                remaining,
                schema,
                sg,
                ig,
                fg,
                bg,
                dg,
                ug,
                rr,
                ds,
                cr,
                sd,
                par,
                tp,
            )| async move {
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
                    reference_resolver: rr.clone(),
                    distributions: ds.clone(),
                    correlations: cr.clone(),
                    seed: sd,
                    parallel: par,
                    thread_pool: tp.clone(),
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
                        rr,
                        ds,
                        cr,
                        sd,
                        par,
                        tp,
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

    #[tokio::test]
    async fn test_generate_integer_with_normal_distribution() {
        let generator = DefaultDataGenerator::with_seed(Some(42));

        // Set a normal distribution centered at 500 with small std_dev
        let mut distributions = HashMap::new();
        distributions.insert(
            "score".to_string(),
            Distribution::Normal {
                mean: 500.0,
                std_dev: 50.0,
            },
        );
        generator.set_distributions(distributions);

        let field = FieldDefinition {
            name: "score".to_string(),
            field_type: FieldType::Integer {
                min: Some(0),
                max: Some(1000),
            },
            constraints: vec![],
            required: true,
            default: None,
            description: None,
        };

        let values = generator.generate_values(&field, 1000).await.unwrap();
        assert_eq!(values.len(), 1000);

        // All values should be in range
        let integers: Vec<i64> = values
            .iter()
            .map(|v| match v {
                DataValue::Integer(i) => *i,
                _ => panic!("Expected Integer"),
            })
            .collect();
        assert!(integers.iter().all(|&v| (0..=1000).contains(&v)));

        // Mean should be near 500 (within ~50 for 1000 samples)
        let mean = integers.iter().sum::<i64>() as f64 / integers.len() as f64;
        assert!(
            (mean - 500.0).abs() < 50.0,
            "Mean {} should be near 500",
            mean
        );
    }

    #[tokio::test]
    async fn test_generate_float_with_normal_distribution() {
        let generator = DefaultDataGenerator::with_seed(Some(42));

        let mut distributions = HashMap::new();
        distributions.insert(
            "temperature".to_string(),
            Distribution::Normal {
                mean: 37.0,
                std_dev: 0.5,
            },
        );
        generator.set_distributions(distributions);

        let field = FieldDefinition {
            name: "temperature".to_string(),
            field_type: FieldType::Float {
                min: Some(35.0),
                max: Some(42.0),
                precision: Some(1),
            },
            constraints: vec![],
            required: true,
            default: None,
            description: None,
        };

        let values = generator.generate_values(&field, 1000).await.unwrap();
        assert_eq!(values.len(), 1000);

        let floats: Vec<f64> = values
            .iter()
            .map(|v| match v {
                DataValue::Float(f) => *f,
                _ => panic!("Expected Float"),
            })
            .collect();

        // All values clamped to [35.0, 42.0]
        assert!(floats.iter().all(|&v| (35.0..=42.0).contains(&v)));

        // Mean should be near 37.0
        let mean = floats.iter().sum::<f64>() / floats.len() as f64;
        assert!(
            (mean - 37.0).abs() < 1.0,
            "Mean {} should be near 37.0",
            mean
        );

        // Precision should be 1 decimal place
        for &v in &floats {
            let rounded = (v * 10.0).round() / 10.0;
            assert!(
                (v - rounded).abs() < f64::EPSILON,
                "Precision violated: {}",
                v
            );
        }
    }

    #[tokio::test]
    async fn test_generate_single_value_with_distribution() {
        let generator = DefaultDataGenerator::with_seed(Some(42));

        let mut distributions = HashMap::new();
        distributions.insert(
            "amount".to_string(),
            Distribution::Normal {
                mean: 100.0,
                std_dev: 10.0,
            },
        );
        generator.set_distributions(distributions);

        let field = FieldDefinition {
            name: "amount".to_string(),
            field_type: FieldType::Float {
                min: Some(0.0),
                max: Some(500.0),
                precision: Some(2),
            },
            constraints: vec![],
            required: true,
            default: None,
            description: None,
        };

        // Single value generation should also respect distribution
        let value = generator.generate_value(&field).await.unwrap();
        match value {
            DataValue::Float(f) => {
                assert!((0.0..=500.0).contains(&f));
            }
            _ => panic!("Expected Float"),
        }
    }

    #[tokio::test]
    async fn test_distribution_cleared_between_schemas() {
        let generator = DefaultDataGenerator::with_seed(Some(42));

        // Set distribution
        let mut distributions = HashMap::new();
        distributions.insert(
            "val".to_string(),
            Distribution::Normal {
                mean: 50.0,
                std_dev: 5.0,
            },
        );
        generator.set_distributions(distributions);

        // Clear distributions (simulates switching to a schema without distributions)
        generator.set_distributions(HashMap::new());

        let field = FieldDefinition {
            name: "val".to_string(),
            field_type: FieldType::Integer {
                min: Some(0),
                max: Some(100),
            },
            constraints: vec![],
            required: true,
            default: None,
            description: None,
        };

        // Should use uniform distribution now — values should spread across full range
        let values = generator.generate_values(&field, 500).await.unwrap();
        let integers: Vec<i64> = values
            .iter()
            .map(|v| match v {
                DataValue::Integer(i) => *i,
                _ => panic!("Expected Integer"),
            })
            .collect();

        // With uniform [0,100] over 500 samples, expect max > 80 and min < 20
        let max_val = *integers.iter().max().unwrap();
        let min_val = *integers.iter().min().unwrap();
        assert!(max_val > 80, "Max {} too low for uniform", max_val);
        assert!(min_val < 20, "Min {} too high for uniform", min_val);
    }

    #[tokio::test]
    async fn test_generate_rows_with_distribution() {
        let generator = DefaultDataGenerator::with_seed(Some(42));

        let mut distributions = HashMap::new();
        distributions.insert(
            "age".to_string(),
            Distribution::Normal {
                mean: 35.0,
                std_dev: 10.0,
            },
        );
        generator.set_distributions(distributions);

        let schema = DataSchemaBuilder::new("people".to_string(), "1.0".to_string())
            .add_field(
                FieldDefinitionBuilder::new(
                    "name".to_string(),
                    FieldType::String {
                        min_length: Some(3),
                        max_length: Some(10),
                        pattern: None,
                    },
                )
                .required(true)
                .build(),
            )
            .add_field(
                FieldDefinitionBuilder::new(
                    "age".to_string(),
                    FieldType::Integer {
                        min: Some(18),
                        max: Some(80),
                    },
                )
                .required(true)
                .build(),
            )
            .build()
            .unwrap();

        let rows = generator.generate_rows(&schema, 500).await.unwrap();
        assert_eq!(rows.len(), 500);

        // Extract ages and verify distribution shape
        let ctx = GenerationContext::from_schema(&schema);
        let ages: Vec<i64> = rows
            .iter()
            .filter_map(|row| match row.get_field_value("age", Some(&ctx)) {
                Some(DataValue::Integer(i)) => Some(*i),
                _ => None,
            })
            .collect();

        assert_eq!(ages.len(), 500);
        assert!(ages.iter().all(|&a| (18..=80).contains(&a)));

        // Mean should be near 35
        let mean = ages.iter().sum::<i64>() as f64 / ages.len() as f64;
        assert!(
            (mean - 35.0).abs() < 5.0,
            "Mean age {} should be near 35",
            mean
        );
    }

    #[tokio::test]
    async fn test_linear_correlation_produces_correlated_output() {
        use synthetic_data_core::domain::distributions::{CorrelationType, FieldCorrelation};

        let generator = DefaultDataGenerator::with_seed(Some(42));

        // Set up: x is integer [0, 100], y = 2.0 * x + noise(0.0)
        let correlations = vec![FieldCorrelation {
            source_field: "x".to_string(),
            target_field: "y".to_string(),
            correlation_type: CorrelationType::Linear {
                coefficient: 2.0,
                noise: 0.0,
            },
        }];
        generator.set_correlations(correlations);

        let schema = DataSchemaBuilder::new("corr_test".to_string(), "1.0".to_string())
            .add_field(
                FieldDefinitionBuilder::new(
                    "x".to_string(),
                    FieldType::Integer {
                        min: Some(0),
                        max: Some(100),
                    },
                )
                .required(true)
                .build(),
            )
            .add_field(
                FieldDefinitionBuilder::new(
                    "y".to_string(),
                    FieldType::Float {
                        min: None,
                        max: None,
                        precision: None,
                    },
                )
                .required(true)
                .build(),
            )
            .build()
            .unwrap();

        let rows = generator.generate_rows(&schema, 100).await.unwrap();
        assert_eq!(rows.len(), 100);

        let ctx = GenerationContext::from_schema(&schema);
        for row in &rows {
            let x = match row.get_field_value("x", Some(&ctx)) {
                Some(DataValue::Integer(i)) => *i as f64,
                other => panic!("Expected Integer for x, got {:?}", other),
            };
            let y = match row.get_field_value("y", Some(&ctx)) {
                Some(DataValue::Float(f)) => *f,
                other => panic!("Expected Float for y, got {:?}", other),
            };
            // With zero noise, y should be exactly 2.0 * x
            assert!(
                (y - 2.0 * x).abs() < 0.01,
                "y={} should be 2*x={} for x={}",
                y,
                2.0 * x,
                x
            );
        }
    }

    #[tokio::test]
    async fn test_derived_correlation_expression() {
        use synthetic_data_core::domain::distributions::{CorrelationType, FieldCorrelation};

        let generator = DefaultDataGenerator::with_seed(Some(99));

        // price_with_tax = price * 1.1
        let correlations = vec![FieldCorrelation {
            source_field: "price".to_string(),
            target_field: "price_with_tax".to_string(),
            correlation_type: CorrelationType::Derived {
                expression: "source * 1.1".to_string(),
            },
        }];
        generator.set_correlations(correlations);

        let schema = DataSchemaBuilder::new("invoice".to_string(), "1.0".to_string())
            .add_field(
                FieldDefinitionBuilder::new(
                    "price".to_string(),
                    FieldType::Float {
                        min: Some(10.0),
                        max: Some(500.0),
                        precision: Some(2),
                    },
                )
                .required(true)
                .build(),
            )
            .add_field(
                FieldDefinitionBuilder::new(
                    "price_with_tax".to_string(),
                    FieldType::Float {
                        min: None,
                        max: None,
                        precision: None,
                    },
                )
                .required(true)
                .build(),
            )
            .build()
            .unwrap();

        let rows = generator.generate_rows(&schema, 50).await.unwrap();
        let ctx = GenerationContext::from_schema(&schema);

        for row in &rows {
            let price = match row.get_field_value("price", Some(&ctx)) {
                Some(DataValue::Float(f)) => *f,
                other => panic!("Expected Float for price, got {:?}", other),
            };
            let taxed = match row.get_field_value("price_with_tax", Some(&ctx)) {
                Some(DataValue::Float(f)) => *f,
                other => panic!("Expected Float for price_with_tax, got {:?}", other),
            };
            assert!(
                (taxed - price * 1.1).abs() < 0.01,
                "price_with_tax={} should be price*1.1={}",
                taxed,
                price * 1.1
            );
        }
    }

    #[tokio::test]
    async fn test_categorical_correlation() {
        use synthetic_data_core::domain::distributions::{CorrelationType, FieldCorrelation};

        let generator = DefaultDataGenerator::with_seed(Some(77));

        // category (enum: "food", "tech") -> amount (weighted values)
        let mut mapping = std::collections::HashMap::new();
        mapping.insert(
            DataValue::String("food".to_string()),
            vec![(DataValue::Float(25.0), 1.0)],
        );
        mapping.insert(
            DataValue::String("tech".to_string()),
            vec![(DataValue::Float(999.0), 1.0)],
        );

        let correlations = vec![FieldCorrelation {
            source_field: "category".to_string(),
            target_field: "amount".to_string(),
            correlation_type: CorrelationType::Categorical { mapping },
        }];
        generator.set_correlations(correlations);

        let schema = DataSchemaBuilder::new("purchases".to_string(), "1.0".to_string())
            .add_field(
                FieldDefinitionBuilder::new(
                    "category".to_string(),
                    FieldType::String {
                        min_length: None,
                        max_length: None,
                        pattern: Some(StringPattern::Enum(vec![
                            "food".to_string(),
                            "tech".to_string(),
                        ])),
                    },
                )
                .required(true)
                .build(),
            )
            .add_field(
                FieldDefinitionBuilder::new(
                    "amount".to_string(),
                    FieldType::Float {
                        min: None,
                        max: None,
                        precision: None,
                    },
                )
                .required(true)
                .build(),
            )
            .build()
            .unwrap();

        let rows = generator.generate_rows(&schema, 50).await.unwrap();
        let ctx = GenerationContext::from_schema(&schema);

        for row in &rows {
            let category = match row.get_field_value("category", Some(&ctx)) {
                Some(DataValue::String(s)) => s.clone(),
                other => panic!("Expected String for category, got {:?}", other),
            };
            let amount = match row.get_field_value("amount", Some(&ctx)) {
                Some(DataValue::Float(f)) => *f,
                other => panic!("Expected Float for amount, got {:?}", other),
            };

            match category.as_str() {
                "food" => assert!(
                    (amount - 25.0).abs() < f64::EPSILON,
                    "food amount should be 25.0, got {}",
                    amount
                ),
                "tech" => assert!(
                    (amount - 999.0).abs() < f64::EPSILON,
                    "tech amount should be 999.0, got {}",
                    amount
                ),
                other => panic!("Unexpected category: {}", other),
            }
        }
    }

    #[tokio::test]
    async fn test_no_correlations_uses_fast_path() {
        // Ensure that when no correlations are set, the batch (columnar) fast path is used
        let generator = DefaultDataGenerator::with_seed(Some(42));
        assert!(!generator.has_correlations());

        let schema = DataSchemaBuilder::new("fast".to_string(), "1.0".to_string())
            .add_field(
                FieldDefinitionBuilder::new(
                    "val".to_string(),
                    FieldType::Integer {
                        min: Some(0),
                        max: Some(100),
                    },
                )
                .required(true)
                .build(),
            )
            .build()
            .unwrap();

        let rows = generator.generate_rows(&schema, 1000).await.unwrap();
        assert_eq!(rows.len(), 1000);
    }
}
