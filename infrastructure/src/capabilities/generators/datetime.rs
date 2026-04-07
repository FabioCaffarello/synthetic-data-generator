//! DateTime generator
//!
//! Generates datetime values with support for ranges and formats.

use chrono::{DateTime, TimeZone, Utc};
use rand::Rng;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use std::sync::Mutex;
use synthetic_data_core::{domain::*, CoreError, Result};

/// DateTime generator
pub struct DateTimeGenerator {
    rng: Mutex<ChaCha8Rng>,
}

impl DateTimeGenerator {
    /// Create a new datetime generator
    pub fn new(seed: Option<u64>) -> Self {
        let rng = if let Some(s) = seed {
            ChaCha8Rng::seed_from_u64(s)
        } else {
            ChaCha8Rng::seed_from_u64(rand::random())
        };

        Self {
            rng: Mutex::new(rng),
        }
    }

    /// Generate a single datetime value
    pub fn generate(&self, field: &FieldDefinition) -> Result<DateTime<Utc>> {
        match &field.field_type {
            FieldType::DateTime {
                start,
                end,
                format: _,
            } => {
                let mut rng = self.rng.lock().unwrap();

                // SAFETY: Known valid constant date; unwrap is infallible.
                let start_dt =
                    start.unwrap_or_else(|| Utc.with_ymd_and_hms(1970, 1, 1, 0, 0, 0).unwrap());
                // Use fixed default end date for reproducibility (2030-01-01)
                // SAFETY: Known valid constant date; unwrap is infallible.
                let end_dt =
                    end.unwrap_or_else(|| Utc.with_ymd_and_hms(2030, 1, 1, 0, 0, 0).unwrap());

                if start_dt > end_dt {
                    return Err(CoreError::Generation {
                        message: format!(
                            "Invalid datetime range for field '{}': start ({}) > end ({})",
                            field.name, start_dt, end_dt
                        ),
                    });
                }

                // Calculate range in seconds
                let start_secs = start_dt.timestamp();
                let end_secs = end_dt.timestamp();
                let range_secs = end_secs - start_secs;

                // Generate random offset
                let offset_secs = rng.random_range(0..=range_secs);
                let generated_secs = start_secs + offset_secs;

                // Convert back to DateTime
                let generated_dt =
                    DateTime::from_timestamp(generated_secs, 0).ok_or_else(|| {
                        CoreError::Generation {
                            message: format!(
                                "Failed to generate datetime for field '{}'",
                                field.name
                            ),
                        }
                    })?;

                Ok(generated_dt)
            }
            _ => Err(CoreError::Generation {
                message: format!("Field '{}' is not a datetime type", field.name),
            }),
        }
    }

    /// Generate a batch of datetime values (synchronous, optimized)
    pub fn generate_batch_sync(
        &self,
        field: &FieldDefinition,
        count: usize,
    ) -> Result<Vec<DateTime<Utc>>> {
        match &field.field_type {
            FieldType::DateTime {
                start,
                end,
                format: _,
            } => {
                // SAFETY: Known valid constant date; unwrap is infallible.
                let start_dt =
                    start.unwrap_or_else(|| Utc.with_ymd_and_hms(1970, 1, 1, 0, 0, 0).unwrap());
                // Use fixed default end date for reproducibility (2030-01-01)
                // SAFETY: Known valid constant date; unwrap is infallible.
                let end_dt =
                    end.unwrap_or_else(|| Utc.with_ymd_and_hms(2030, 1, 1, 0, 0, 0).unwrap());

                if start_dt > end_dt {
                    return Err(CoreError::Generation {
                        message: format!(
                            "Invalid datetime range for field '{}': start ({}) > end ({})",
                            field.name, start_dt, end_dt
                        ),
                    });
                }

                let start_secs = start_dt.timestamp();
                let end_secs = end_dt.timestamp();
                let range_secs = end_secs - start_secs;

                let mut rng = self.rng.lock().unwrap();
                let mut values = Vec::with_capacity(count);

                for _ in 0..count {
                    let offset_secs = rng.random_range(0..=range_secs);
                    let generated_secs = start_secs + offset_secs;

                    if let Some(dt) = DateTime::from_timestamp(generated_secs, 0) {
                        values.push(dt);
                    } else {
                        return Err(CoreError::Generation {
                            message: format!(
                                "Failed to generate datetime for field '{}'",
                                field.name
                            ),
                        });
                    }
                }

                Ok(values)
            }
            _ => Err(CoreError::Generation {
                message: format!("Field '{}' is not a datetime type", field.name),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_datetime() {
        let gen = DateTimeGenerator::new(Some(42));
        let start = Utc.with_ymd_and_hms(2024, 1, 1, 0, 0, 0).unwrap();
        let end = Utc.with_ymd_and_hms(2024, 12, 31, 23, 59, 59).unwrap();

        let field = FieldDefinition {
            name: "created_at".to_string(),
            field_type: FieldType::DateTime {
                start: Some(start),
                end: Some(end),
                format: None,
            },
            constraints: vec![],
            required: true,
            default: None,
            description: None,
        };

        let value = gen.generate(&field).unwrap();
        assert!(value >= start && value <= end);
    }
}
