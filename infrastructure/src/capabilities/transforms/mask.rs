//! Mask transform — replaces field values with masked (hashed) versions.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use synthetic_data_core::domain::*;
use synthetic_data_core::plugins::{
    PluginKind, PluginMetadata, PluginVersion, TransformContext, TransformPlugin,
};
use synthetic_data_core::Result;

/// Replaces field values with deterministic masked versions.
///
/// For each configured field, the value is replaced with a hash-based mask.
/// If no fields are specified, all string fields are masked.
pub struct MaskTransform {
    fields: Option<Vec<String>>,
    metadata: PluginMetadata,
}

impl MaskTransform {
    /// Create a new mask transform.
    ///
    /// `fields` — specific field names to mask. If `None`, all string fields are masked.
    pub fn new(fields: Option<Vec<String>>) -> Self {
        Self {
            fields,
            metadata: PluginMetadata::new(
                "mask",
                PluginVersion::new(0, 1, 0),
                PluginKind::Transform,
                "Masks field values with deterministic hashed versions",
            ),
        }
    }

    fn mask_value(value: &DataValue) -> DataValue {
        match value {
            DataValue::String(s) => {
                let mut hasher = DefaultHasher::new();
                s.hash(&mut hasher);
                DataValue::String(format!("***{:x}", hasher.finish()))
            }
            DataValue::Integer(i) => {
                let mut hasher = DefaultHasher::new();
                i.hash(&mut hasher);
                let masked = (hasher.finish() % 1_000_000) as i64;
                DataValue::Integer(masked)
            }
            DataValue::Float(f) => {
                let mut hasher = DefaultHasher::new();
                f.to_bits().hash(&mut hasher);
                let masked = (hasher.finish() % 1_000_000) as f64 / 100.0;
                DataValue::Float(masked)
            }
            other => other.clone(),
        }
    }

    fn should_mask(&self, field_name: &str, field_type: &FieldType) -> bool {
        match &self.fields {
            Some(fields) => fields.iter().any(|f| f == field_name),
            None => matches!(field_type, FieldType::String { .. }),
        }
    }
}

impl TransformPlugin for MaskTransform {
    fn metadata(&self) -> &PluginMetadata {
        &self.metadata
    }

    fn transform_row(&self, mut row: DataRow, ctx: &TransformContext) -> Result<Option<DataRow>> {
        let gen_ctx = &ctx.generation_context;
        for field_def in &ctx.schema.fields {
            if self.should_mask(&field_def.name, &field_def.field_type) {
                if let Some(value) = row.get_field(&field_def.name, Some(gen_ctx)) {
                    let masked = Self::mask_value(value);
                    row.set_field(field_def.name.clone(), masked, Some(gen_ctx));
                }
            }
        }
        Ok(Some(row))
    }
}
