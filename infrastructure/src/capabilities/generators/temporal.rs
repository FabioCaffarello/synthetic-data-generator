//! Temporal pattern generator for DateTime fields
//!
//! Generates DateTime values following temporal patterns like business hours,
//! seasonal trends, burst patterns, and weekday weighting.

use chrono::{DateTime, Datelike, Duration, Timelike, Utc};
use rand::Rng;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use std::cell::RefCell;
use synthetic_data_core::domain::distributions::TemporalPattern;
use synthetic_data_core::{CoreError, Result};

thread_local! {
    static TEMPORAL_RNG: RefCell<ChaCha8Rng> = RefCell::new(
        ChaCha8Rng::seed_from_u64(rand::random())
    );
}

/// Generator for DateTime values following temporal patterns
pub struct TemporalPatternGenerator {
    pattern: TemporalPattern,
}

impl TemporalPatternGenerator {
    /// Create a new temporal pattern generator
    pub fn new(pattern: TemporalPattern, seed: Option<u64>) -> Self {
        if let Some(s) = seed {
            TEMPORAL_RNG.with(|rng| {
                *rng.borrow_mut() = ChaCha8Rng::seed_from_u64(s);
            });
        }
        Self { pattern }
    }

    /// Generate a DateTime value within the given range following the pattern
    pub fn generate(&self, start: DateTime<Utc>, end: DateTime<Utc>) -> Result<DateTime<Utc>> {
        match &self.pattern {
            TemporalPattern::Uniform => self.generate_uniform(start, end),
            TemporalPattern::BusinessHours { timezone: _ } => {
                self.generate_business_hours(start, end)
            }
            TemporalPattern::Seasonal {
                period_days,
                amplitude,
            } => self.generate_seasonal(start, end, *period_days, *amplitude),
            TemporalPattern::Trend { slope, noise } => {
                self.generate_trend(start, end, *slope, *noise)
            }
            TemporalPattern::Burst {
                probability,
                burst_size_range: _,
            } => self.generate_burst(start, end, *probability),
            TemporalPattern::WeekdayWeighted { weights } => {
                self.generate_weekday_weighted(start, end, weights)
            }
        }
    }

    /// Generate a batch of DateTime values
    pub fn generate_batch(
        &self,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        count: usize,
    ) -> Result<Vec<DateTime<Utc>>> {
        let mut values = Vec::with_capacity(count);
        for _ in 0..count {
            values.push(self.generate(start, end)?);
        }
        // Sort for temporal consistency
        values.sort();
        Ok(values)
    }

    fn generate_uniform(&self, start: DateTime<Utc>, end: DateTime<Utc>) -> Result<DateTime<Utc>> {
        TEMPORAL_RNG.with(|rng| {
            let mut rng = rng.borrow_mut();
            let start_secs = start.timestamp();
            let end_secs = end.timestamp();
            if start_secs >= end_secs {
                return Ok(start);
            }
            let offset = rng.random_range(0..=(end_secs - start_secs));
            DateTime::from_timestamp(start_secs + offset, 0).ok_or_else(|| CoreError::Generation {
                message: "Failed to generate datetime".to_string(),
            })
        })
    }

    fn generate_business_hours(
        &self,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<DateTime<Utc>> {
        // Generate random datetime, then adjust to business hours (9-17, Mon-Fri)
        TEMPORAL_RNG.with(|rng| {
            let mut rng = rng.borrow_mut();
            let start_secs = start.timestamp();
            let end_secs = end.timestamp();
            if start_secs >= end_secs {
                return Ok(start);
            }

            // Try up to 100 times to find a business hour
            for _ in 0..100 {
                let offset = rng.random_range(0..=(end_secs - start_secs));
                let candidate =
                    DateTime::from_timestamp(start_secs + offset, 0).ok_or_else(|| {
                        CoreError::Generation {
                            message: "Failed to generate datetime".to_string(),
                        }
                    })?;

                let weekday = candidate.weekday().num_days_from_monday();
                let hour = candidate.hour();

                // Mon-Fri (0-4), 9-17
                if weekday < 5 && (9..17).contains(&hour) {
                    return Ok(candidate);
                }
            }

            // Fallback: force to next Monday 9am
            let base = self.generate_uniform(start, end)?;
            let weekday = base.weekday().num_days_from_monday();
            let days_to_monday = if weekday < 5 { 0 } else { 7 - weekday };
            let adjusted = base + Duration::days(days_to_monday as i64);
            let adjusted = adjusted.date_naive().and_hms_opt(9, 0, 0).unwrap();
            Ok(DateTime::from_naive_utc_and_offset(adjusted, Utc))
        })
    }

    fn generate_seasonal(
        &self,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        period_days: u32,
        amplitude: f64,
    ) -> Result<DateTime<Utc>> {
        TEMPORAL_RNG.with(|rng| {
            let mut rng = rng.borrow_mut();
            let start_secs = start.timestamp();
            let end_secs = end.timestamp();
            if start_secs >= end_secs {
                return Ok(start);
            }

            let range = (end_secs - start_secs) as f64;
            let period_secs = period_days as f64 * 86400.0;

            // Use rejection sampling with sinusoidal density
            loop {
                let t = rng.random_range(0.0..range);
                let phase = 2.0 * std::f64::consts::PI * t / period_secs;
                let density = 1.0 + amplitude * phase.sin();
                let max_density = 1.0 + amplitude;

                if rng.random_range(0.0..max_density) < density {
                    let secs = start_secs + t as i64;
                    return DateTime::from_timestamp(secs, 0).ok_or_else(|| {
                        CoreError::Generation {
                            message: "Failed to generate seasonal datetime".to_string(),
                        }
                    });
                }
            }
        })
    }

    fn generate_trend(
        &self,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        slope: f64,
        noise: f64,
    ) -> Result<DateTime<Utc>> {
        TEMPORAL_RNG.with(|rng| {
            let mut rng = rng.borrow_mut();
            let start_secs = start.timestamp();
            let end_secs = end.timestamp();
            if start_secs >= end_secs {
                return Ok(start);
            }

            let range = (end_secs - start_secs) as f64;

            // Generate with linear density: f(t) = 1 + slope * t/range + noise * N(0,1)
            loop {
                let t = rng.random_range(0.0..range);
                let normalized_t = t / range;
                let density = (1.0 + slope * normalized_t).max(0.01);
                let max_density = (1.0 + slope.abs()).max(1.0) + noise * 3.0;
                let noise_val: f64 = if noise > 0.0 {
                    noise * (rng.random_range(-1.0..1.0_f64))
                } else {
                    0.0
                };
                let actual_density = (density + noise_val).max(0.01);

                if rng.random_range(0.0..max_density) < actual_density {
                    let secs = start_secs + t as i64;
                    return DateTime::from_timestamp(secs, 0).ok_or_else(|| {
                        CoreError::Generation {
                            message: "Failed to generate trend datetime".to_string(),
                        }
                    });
                }
            }
        })
    }

    fn generate_burst(
        &self,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        probability: f64,
    ) -> Result<DateTime<Utc>> {
        TEMPORAL_RNG.with(|rng| {
            let mut rng = rng.borrow_mut();
            let start_secs = start.timestamp();
            let end_secs = end.timestamp();
            if start_secs >= end_secs {
                return Ok(start);
            }

            let range = end_secs - start_secs;

            // Decide if this is a burst event (clustered) or random
            if rng.random_range(0.0..1.0_f64) < probability {
                // Burst: cluster around a random center point
                let center = rng.random_range(0..=range);
                let spread = (range as f64 * 0.01) as i64; // 1% of range
                let offset = if spread > 0 {
                    center + rng.random_range(-spread..=spread)
                } else {
                    center
                };
                let secs = start_secs + offset.clamp(0, range);
                DateTime::from_timestamp(secs, 0).ok_or_else(|| CoreError::Generation {
                    message: "Failed to generate burst datetime".to_string(),
                })
            } else {
                // Normal: uniform random
                let offset = rng.random_range(0..=range);
                DateTime::from_timestamp(start_secs + offset, 0).ok_or_else(|| {
                    CoreError::Generation {
                        message: "Failed to generate datetime".to_string(),
                    }
                })
            }
        })
    }

    fn generate_weekday_weighted(
        &self,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        weights: &[f64; 7],
    ) -> Result<DateTime<Utc>> {
        let max_weight = weights.iter().cloned().fold(0.0_f64, f64::max);
        if max_weight <= 0.0 {
            return self.generate_uniform(start, end);
        }

        TEMPORAL_RNG.with(|rng| {
            let mut rng = rng.borrow_mut();
            let start_secs = start.timestamp();
            let end_secs = end.timestamp();
            if start_secs >= end_secs {
                return Ok(start);
            }

            // Rejection sampling based on day-of-week weight
            loop {
                let offset = rng.random_range(0..=(end_secs - start_secs));
                let candidate =
                    DateTime::from_timestamp(start_secs + offset, 0).ok_or_else(|| {
                        CoreError::Generation {
                            message: "Failed to generate datetime".to_string(),
                        }
                    })?;

                let weekday = candidate.weekday().num_days_from_monday() as usize;
                let weight = weights[weekday];
                if rng.random_range(0.0..max_weight) < weight {
                    return Ok(candidate);
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn test_uniform_pattern() {
        let gen = TemporalPatternGenerator::new(TemporalPattern::Uniform, Some(42));
        let start = Utc.with_ymd_and_hms(2024, 1, 1, 0, 0, 0).unwrap();
        let end = Utc.with_ymd_and_hms(2024, 12, 31, 23, 59, 59).unwrap();

        let dt = gen.generate(start, end).unwrap();
        assert!(dt >= start && dt <= end);
    }

    #[test]
    fn test_business_hours_pattern() {
        let gen = TemporalPatternGenerator::new(
            TemporalPattern::BusinessHours {
                timezone: "UTC".to_string(),
            },
            Some(42),
        );
        let start = Utc.with_ymd_and_hms(2024, 1, 1, 0, 0, 0).unwrap();
        let end = Utc.with_ymd_and_hms(2024, 12, 31, 23, 59, 59).unwrap();

        let dt = gen.generate(start, end).unwrap();
        // Should be within the general range
        assert!(dt >= start);
    }

    #[test]
    fn test_batch_generation() {
        let gen = TemporalPatternGenerator::new(TemporalPattern::Uniform, Some(42));
        let start = Utc.with_ymd_and_hms(2024, 1, 1, 0, 0, 0).unwrap();
        let end = Utc.with_ymd_and_hms(2024, 12, 31, 23, 59, 59).unwrap();

        let values = gen.generate_batch(start, end, 100).unwrap();
        assert_eq!(values.len(), 100);

        // Should be sorted
        for window in values.windows(2) {
            assert!(window[0] <= window[1]);
        }
    }

    #[test]
    fn test_weekday_weighted() {
        // Heavy weight on Monday (index 0)
        let weights = [10.0, 1.0, 1.0, 1.0, 1.0, 0.1, 0.1];
        let gen =
            TemporalPatternGenerator::new(TemporalPattern::WeekdayWeighted { weights }, Some(42));
        let start = Utc.with_ymd_and_hms(2024, 1, 1, 0, 0, 0).unwrap();
        let end = Utc.with_ymd_and_hms(2024, 12, 31, 23, 59, 59).unwrap();

        let values = gen.generate_batch(start, end, 100).unwrap();
        let monday_count = values
            .iter()
            .filter(|dt| dt.weekday().num_days_from_monday() == 0)
            .count();

        // Monday should have more values than average (>14% = 1/7)
        assert!(monday_count > 14, "Monday count: {}", monday_count);
    }
}
