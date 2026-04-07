//! Token bucket rate limiter for streaming delivery
//!
//! Controls the rate at which rows are delivered to consumers,
//! preventing overwhelming slow consumers while allowing bursts.

use std::sync::Arc;
use tokio::sync::Mutex;
use tokio::time::{Duration, Instant};

/// Token bucket rate limiter
pub struct RateLimiter {
    inner: Arc<Mutex<RateLimiterInner>>,
}

struct RateLimiterInner {
    /// Maximum tokens (rows) per second
    rate: f64,
    /// Maximum burst size
    burst: f64,
    /// Current available tokens
    tokens: f64,
    /// Last refill time
    last_refill: Instant,
}

impl RateLimiter {
    /// Create a new rate limiter
    pub fn new(rows_per_second: usize, burst_size: Option<usize>) -> Self {
        let rate = rows_per_second as f64;
        let burst = burst_size.unwrap_or(rows_per_second * 2) as f64;

        Self {
            inner: Arc::new(Mutex::new(RateLimiterInner {
                rate,
                burst,
                tokens: burst, // Start full
                last_refill: Instant::now(),
            })),
        }
    }

    /// Acquire tokens for sending rows. Returns the number of tokens acquired.
    /// Waits if necessary to respect the rate limit.
    pub async fn acquire(&self, requested: usize) -> usize {
        loop {
            let mut inner = self.inner.lock().await;
            inner.refill();

            if inner.tokens >= 1.0 {
                let available = inner.tokens.min(requested as f64) as usize;
                let available = available.max(1); // At least 1
                inner.tokens -= available as f64;
                return available;
            }

            // Calculate wait time for at least 1 token
            let wait_secs = (1.0 - inner.tokens) / inner.rate;
            let wait_duration = Duration::from_secs_f64(wait_secs);
            drop(inner); // Release lock while waiting

            tokio::time::sleep(wait_duration).await;
        }
    }

    /// Try to acquire tokens without waiting. Returns 0 if none available.
    pub async fn try_acquire(&self, requested: usize) -> usize {
        let mut inner = self.inner.lock().await;
        inner.refill();

        if inner.tokens >= 1.0 {
            let available = inner.tokens.min(requested as f64) as usize;
            let available = available.max(1);
            inner.tokens -= available as f64;
            available
        } else {
            0
        }
    }
}

impl RateLimiterInner {
    fn refill(&mut self) {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_refill).as_secs_f64();
        self.tokens = (self.tokens + elapsed * self.rate).min(self.burst);
        self.last_refill = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_rate_limiter_basic() {
        let limiter = RateLimiter::new(1000, Some(100));
        let acquired = limiter.acquire(50).await;
        assert!(acquired > 0 && acquired <= 50);
    }

    #[tokio::test]
    async fn test_rate_limiter_try_acquire() {
        let limiter = RateLimiter::new(1000, Some(100));
        let acquired = limiter.try_acquire(50).await;
        assert!(acquired > 0);
    }

    #[tokio::test]
    async fn test_rate_limiter_burst() {
        let limiter = RateLimiter::new(100, Some(200));
        // Should be able to burst up to 200
        let acquired = limiter.acquire(200).await;
        assert_eq!(acquired, 200);
        // Now tokens should be depleted
        let acquired = limiter.try_acquire(100).await;
        assert_eq!(acquired, 0);
    }
}
