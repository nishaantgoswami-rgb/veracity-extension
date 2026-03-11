//! Exponential backoff for retry logic.
//!
//! Provides configurable exponential backoff with:
//! - Base delay (default 1000ms)
//! - Max delay cap (default 300000ms = 5 minutes)
//! - Max attempts (default 3 for per-op, 5 for batch)
//! - Retry schedule: 1s, 2s, 4s, 8s... capped at max_delay

#![allow(dead_code)]

use std::time::Duration;

pub struct ExponentialBackoff {
    pub attempt: u32,
    pub base_delay_ms: u64,
    pub max_delay_ms: u64,
    pub max_attempts: u32,
}

impl ExponentialBackoff {
    pub fn new(base_delay_ms: u64, max_delay_ms: u64, max_attempts: u32) -> Self {
        Self {
            attempt: 0,
            base_delay_ms,
            max_delay_ms,
            max_attempts,
        }
    }

    pub fn for_per_op() -> Self {
        Self::new(1000, 300_000, 3)
    }

    pub fn for_per_op_with_config(max_attempts: u32) -> Self {
        Self::new(1000, 300_000, max_attempts)
    }

    pub fn for_batch() -> Self {
        Self::new(1000, 300_000, 5)
    }

    pub fn for_batch_with_config(max_attempts: u32) -> Self {
        Self::new(1000, 300_000, max_attempts)
    }

    pub fn next_delay(&mut self) -> Option<Duration> {
        if self.attempt >= self.max_attempts {
            return None;
        }

        let delay = self.base_delay_ms * (2u64.pow(self.attempt));
        let capped = delay.min(self.max_delay_ms);
        self.attempt += 1;

        Some(Duration::from_millis(capped))
    }

    pub fn reset(&mut self) {
        self.attempt = 0;
    }

    pub fn is_exhausted(&self) -> bool {
        self.attempt >= self.max_attempts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_backoff_returns_none_after_max_attempts() {
        let mut backoff = ExponentialBackoff::for_per_op();
        assert!(backoff.next_delay().is_some());
        assert!(backoff.next_delay().is_some());
        assert!(backoff.next_delay().is_some());
        assert!(backoff.next_delay().is_none());
    }

    #[test]
    fn test_backoff_exponential_increase() {
        let mut backoff = ExponentialBackoff::new(1000, 300_000, 5);

        let d1 = backoff.next_delay().unwrap();
        assert_eq!(d1.as_millis(), 1000);

        let d2 = backoff.next_delay().unwrap();
        assert_eq!(d2.as_millis(), 2000);

        let d3 = backoff.next_delay().unwrap();
        assert_eq!(d3.as_millis(), 4000);
    }

    #[test]
    fn test_backoff_respects_max_delay() {
        let mut backoff = ExponentialBackoff::new(1000, 1500, 10);

        let d1 = backoff.next_delay().unwrap();
        assert_eq!(d1.as_millis(), 1000);

        let d2 = backoff.next_delay().unwrap();
        assert_eq!(d2.as_millis(), 1500);

        let d3 = backoff.next_delay().unwrap();
        assert_eq!(d3.as_millis(), 1500);
    }

    #[test]
    fn test_backoff_reset() {
        let mut backoff = ExponentialBackoff::for_per_op();

        backoff.next_delay();
        backoff.next_delay();
        assert!(backoff.next_delay().is_some());
        assert!(backoff.next_delay().is_none());

        backoff.reset();
        assert!(backoff.next_delay().is_some());
    }

    #[test]
    fn test_backoff_is_exhausted() {
        let mut backoff = ExponentialBackoff::for_per_op();

        assert!(!backoff.is_exhausted());
        backoff.next_delay();
        assert!(!backoff.is_exhausted());
        backoff.next_delay();
        assert!(!backoff.is_exhausted());
        backoff.next_delay();
        assert!(backoff.is_exhausted());
    }
}
