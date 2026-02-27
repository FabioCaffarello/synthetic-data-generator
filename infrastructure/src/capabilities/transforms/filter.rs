//! Filter transform — filters rows by a simple condition expression.

use synthetic_data_core::domain::*;
use synthetic_data_core::plugins::{
    PluginKind, PluginMetadata, PluginVersion, TransformContext, TransformPlugin,
};
use synthetic_data_core::{CoreError, Result};

/// Filters rows using a simple condition expression (`field op value`).
///
/// Supported operators: `=`, `!=`, `>`, `<`, `>=`, `<=`.
/// Value types are auto-detected: boolean, null, integer, float, or string.
pub struct FilterTransform {
    condition: ParsedCondition,
    metadata: PluginMetadata,
}

impl FilterTransform {
    /// Create a new filter transform from a condition string.
    ///
    /// # Examples
    ///
    /// - `"status='active'"` — keep only rows where status equals "active"
    /// - `"age>=18"` — keep only rows where age is at least 18
    pub fn new(condition: String) -> Result<Self> {
        let parsed = ParsedCondition::parse(&condition)?;
        Ok(Self {
            condition: parsed,
            metadata: PluginMetadata::new(
                "filter",
                PluginVersion::new(0, 1, 0),
                PluginKind::Transform,
                "Filters rows by condition expression",
            ),
        })
    }
}

impl TransformPlugin for FilterTransform {
    fn metadata(&self) -> &PluginMetadata {
        &self.metadata
    }

    fn transform_row(&self, row: DataRow, ctx: &TransformContext) -> Result<Option<DataRow>> {
        let gen_ctx = &ctx.generation_context;
        if let Some(value) = row.get_field(&self.condition.field, Some(gen_ctx)) {
            if self.condition.matches(value) {
                Ok(Some(row))
            } else {
                Ok(None)
            }
        } else {
            // Field not present — filter the row out
            Ok(None)
        }
    }
}

/// Parsed simple condition expression (field op value).
#[derive(Debug, Clone)]
struct ParsedCondition {
    field: String,
    op: String,
    value: DataValue,
}

impl ParsedCondition {
    fn parse(condition: &str) -> Result<Self> {
        // Try operators from longest to shortest to avoid partial matches
        for op in &["!=", ">=", "<=", "=", ">", "<"] {
            if let Some(pos) = condition.find(op) {
                let field = condition[..pos].trim().to_string();
                let raw_value = condition[pos + op.len()..].trim();
                // Strip surrounding quotes if present
                let value_str = raw_value
                    .strip_prefix('\'')
                    .and_then(|s| s.strip_suffix('\''))
                    .or_else(|| {
                        raw_value
                            .strip_prefix('"')
                            .and_then(|s| s.strip_suffix('"'))
                    })
                    .unwrap_or(raw_value);

                let value = if value_str == "true" {
                    DataValue::Boolean(true)
                } else if value_str == "false" {
                    DataValue::Boolean(false)
                } else if value_str == "null" {
                    DataValue::Null
                } else if let Ok(i) = value_str.parse::<i64>() {
                    DataValue::Integer(i)
                } else if let Ok(f) = value_str.parse::<f64>() {
                    DataValue::Float(f)
                } else {
                    DataValue::String(value_str.to_string())
                };

                return Ok(ParsedCondition {
                    field,
                    op: op.to_string(),
                    value,
                });
            }
        }

        Err(CoreError::Validation {
            message: format!(
                "Cannot parse condition '{}': expected 'field op value' (op: =, !=, >, <, >=, <=)",
                condition
            ),
        })
    }

    fn matches(&self, actual: &DataValue) -> bool {
        match self.op.as_str() {
            "=" => actual == &self.value,
            "!=" => actual != &self.value,
            ">" | ">=" | "<" | "<=" => self.compare_numeric(actual),
            _ => false,
        }
    }

    fn compare_numeric(&self, actual: &DataValue) -> bool {
        let lhs = match actual {
            DataValue::Integer(i) => *i as f64,
            DataValue::Float(f) => *f,
            _ => return false,
        };
        let rhs = match &self.value {
            DataValue::Integer(i) => *i as f64,
            DataValue::Float(f) => *f,
            _ => return false,
        };
        match self.op.as_str() {
            ">" => lhs > rhs,
            ">=" => lhs >= rhs,
            "<" => lhs < rhs,
            "<=" => lhs <= rhs,
            _ => false,
        }
    }
}
