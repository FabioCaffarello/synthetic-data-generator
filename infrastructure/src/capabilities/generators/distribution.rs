//! Distribution sampler for config-driven value generation
//!
//! Wraps `rand_distr` distributions to provide a unified sampling interface.
//! Uses thread-local RNG to eliminate Mutex contention.

use rand::Rng;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use rand_distr::{self as distr, Distribution as RandDistribution};
use std::cell::RefCell;
use synthetic_data_core::domain::distributions::Distribution;
use synthetic_data_core::{CoreError, Result};

thread_local! {
    static THREAD_RNG: RefCell<ChaCha8Rng> = RefCell::new(
        ChaCha8Rng::seed_from_u64(rand::random())
    );
}

/// Distribution sampler that generates values according to statistical distributions
pub struct DistributionSampler {
    _seed: Option<u64>,
}

impl DistributionSampler {
    /// Create a new distribution sampler
    pub fn new(seed: Option<u64>) -> Self {
        if let Some(s) = seed {
            THREAD_RNG.with(|rng| {
                *rng.borrow_mut() = ChaCha8Rng::seed_from_u64(s);
            });
        }
        Self { _seed: seed }
    }

    /// Sample a f64 value from the given distribution
    pub fn sample_f64(&self, dist: &Distribution) -> Result<f64> {
        THREAD_RNG.with(|rng| {
            let mut rng = rng.borrow_mut();
            self.sample_f64_with_rng(dist, &mut rng)
        })
    }

    /// Sample an i64 value from the given distribution, clamped to [min, max]
    pub fn sample_i64(&self, dist: &Distribution, min: i64, max: i64) -> Result<i64> {
        let value = self.sample_f64(dist)?;
        let clamped = value.round().clamp(min as f64, max as f64) as i64;
        Ok(clamped)
    }

    /// Sample multiple f64 values
    pub fn sample_f64_batch(&self, dist: &Distribution, count: usize) -> Result<Vec<f64>> {
        THREAD_RNG.with(|rng| {
            let mut rng = rng.borrow_mut();
            let mut values = Vec::with_capacity(count);
            for _ in 0..count {
                values.push(self.sample_f64_with_rng(dist, &mut rng)?);
            }
            Ok(values)
        })
    }

    /// Sample multiple i64 values, clamped to [min, max]
    pub fn sample_i64_batch(
        &self,
        dist: &Distribution,
        count: usize,
        min: i64,
        max: i64,
    ) -> Result<Vec<i64>> {
        THREAD_RNG.with(|rng| {
            let mut rng = rng.borrow_mut();
            let mut values = Vec::with_capacity(count);
            for _ in 0..count {
                let v = self.sample_f64_with_rng(dist, &mut rng)?;
                values.push(v.round().clamp(min as f64, max as f64) as i64);
            }
            Ok(values)
        })
    }

    fn sample_f64_with_rng(&self, dist: &Distribution, rng: &mut ChaCha8Rng) -> Result<f64> {
        match dist {
            Distribution::Uniform => Ok(rng.random::<f64>()),
            Distribution::Normal { mean, std_dev } => {
                let d = distr::Normal::new(*mean, *std_dev).map_err(|e| CoreError::Generation {
                    message: format!("Invalid Normal distribution params: {}", e),
                })?;
                Ok(d.sample(rng))
            }
            Distribution::LogNormal { mean, std_dev } => {
                let d =
                    distr::LogNormal::new(*mean, *std_dev).map_err(|e| CoreError::Generation {
                        message: format!("Invalid LogNormal distribution params: {}", e),
                    })?;
                Ok(d.sample(rng))
            }
            Distribution::Exponential { lambda } => {
                let d = distr::Exp::new(*lambda).map_err(|e| CoreError::Generation {
                    message: format!("Invalid Exponential distribution params: {}", e),
                })?;
                Ok(d.sample(rng))
            }
            Distribution::Poisson { lambda } => {
                let d = distr::Poisson::new(*lambda).map_err(|e| CoreError::Generation {
                    message: format!("Invalid Poisson distribution params: {}", e),
                })?;
                let val: f64 = d.sample(rng);
                Ok(val)
            }
            Distribution::Zipf { n, exponent } => {
                let d =
                    distr::Zipf::new(*n as f64, *exponent).map_err(|e| CoreError::Generation {
                        message: format!("Invalid Zipf distribution params: {}", e),
                    })?;
                let val: f64 = d.sample(rng);
                Ok(val)
            }
            Distribution::Binomial { n, p } => {
                let d = distr::Binomial::new(*n, *p).map_err(|e| CoreError::Generation {
                    message: format!("Invalid Binomial distribution params: {}", e),
                })?;
                let val: u64 = d.sample(rng);
                Ok(val as f64)
            }
            Distribution::WeightedChoice { weights } => {
                if weights.is_empty() {
                    return Err(CoreError::Generation {
                        message: "WeightedChoice distribution has no weights".to_string(),
                    });
                }
                let total: f64 = weights.iter().map(|(_, w)| w).sum();
                let mut r = rng.random::<f64>() * total;
                for (val, weight) in weights {
                    r -= weight;
                    if r <= 0.0 {
                        return match val {
                            synthetic_data_core::domain::DataValue::Integer(i) => Ok(*i as f64),
                            synthetic_data_core::domain::DataValue::Float(f) => Ok(*f),
                            _ => Ok(0.0),
                        };
                    }
                }
                // SAFETY: weights is guaranteed non-empty (early return above).
                // Fallback to last value due to floating-point rounding.
                match &weights.last().unwrap().0 {
                    synthetic_data_core::domain::DataValue::Integer(i) => Ok(*i as f64),
                    synthetic_data_core::domain::DataValue::Float(f) => Ok(*f),
                    _ => Ok(0.0),
                }
            }
        }
    }

    /// Sample a weighted DataValue choice
    pub fn sample_weighted_value(
        &self,
        weights: &[(synthetic_data_core::domain::DataValue, f64)],
    ) -> Result<synthetic_data_core::domain::DataValue> {
        if weights.is_empty() {
            return Err(CoreError::Generation {
                message: "WeightedChoice has no weights".to_string(),
            });
        }

        THREAD_RNG.with(|rng| {
            let mut rng = rng.borrow_mut();
            let total: f64 = weights.iter().map(|(_, w)| w).sum();
            let mut r = rng.random::<f64>() * total;
            for (val, weight) in weights {
                r -= weight;
                if r <= 0.0 {
                    return Ok(val.clone());
                }
            }
            // SAFETY: weights is guaranteed non-empty (early return above).
            Ok(weights.last().unwrap().0.clone())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_uniform_distribution() {
        let sampler = DistributionSampler::new(Some(42));
        let value = sampler.sample_f64(&Distribution::Uniform).unwrap();
        assert!((0.0..=1.0).contains(&value));
    }

    #[test]
    fn test_normal_distribution() {
        let sampler = DistributionSampler::new(Some(42));
        let values = sampler
            .sample_f64_batch(
                &Distribution::Normal {
                    mean: 100.0,
                    std_dev: 10.0,
                },
                1000,
            )
            .unwrap();

        let mean: f64 = values.iter().sum::<f64>() / values.len() as f64;
        // Mean should be within ~5% of 100
        assert!((mean - 100.0).abs() < 5.0, "Mean was {}", mean);
    }

    #[test]
    fn test_exponential_distribution() {
        let sampler = DistributionSampler::new(Some(42));
        let value = sampler
            .sample_f64(&Distribution::Exponential { lambda: 1.0 })
            .unwrap();
        assert!(value >= 0.0);
    }

    #[test]
    fn test_poisson_distribution() {
        let sampler = DistributionSampler::new(Some(42));
        let value = sampler
            .sample_f64(&Distribution::Poisson { lambda: 5.0 })
            .unwrap();
        assert!(value >= 0.0);
    }

    #[test]
    fn test_binomial_distribution() {
        let sampler = DistributionSampler::new(Some(42));
        let value = sampler
            .sample_f64(&Distribution::Binomial { n: 10, p: 0.5 })
            .unwrap();
        assert!((0.0..=10.0).contains(&value));
    }

    #[test]
    fn test_i64_clamping() {
        let sampler = DistributionSampler::new(Some(42));
        let value = sampler
            .sample_i64(
                &Distribution::Normal {
                    mean: 50.0,
                    std_dev: 5.0,
                },
                0,
                100,
            )
            .unwrap();
        assert!((0..=100).contains(&value));
    }

    #[test]
    fn test_batch_generation() {
        let sampler = DistributionSampler::new(Some(42));
        let values = sampler
            .sample_i64_batch(
                &Distribution::Normal {
                    mean: 50.0,
                    std_dev: 10.0,
                },
                100,
                0,
                100,
            )
            .unwrap();
        assert_eq!(values.len(), 100);
        assert!(values.iter().all(|&v| (0..=100).contains(&v)));
    }
}
