//! A monotonic timer so durations are injectable.
//!
//! Code that measures how long something took asks a `&dyn MonotonicClock` instead of
//! reading `Instant::now` itself; [`SystemMonotonic`] is the one reader, [`StepMonotonic`]
//! gives tests deterministic readings.

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// Time since an arbitrary origin that never goes backwards. Only differences between two
/// readings mean anything.
pub trait MonotonicClock: Send + Sync + std::fmt::Debug {
    fn elapsed(&self) -> Duration;
}

/// The real monotonic clock, counting from its creation.
#[derive(Debug, Clone, Copy)]
pub struct SystemMonotonic {
    origin: Instant,
}

impl SystemMonotonic {
    #[must_use]
    pub fn new() -> Self {
        Self { origin: Instant::now() }
    }
}

impl Default for SystemMonotonic {
    fn default() -> Self {
        Self::new()
    }
}

impl MonotonicClock for SystemMonotonic {
    fn elapsed(&self) -> Duration {
        self.origin.elapsed()
    }
}

/// A clock that advances by a fixed step on every reading: the first reading is one step,
/// the second two, and so on.
#[derive(Debug)]
pub struct StepMonotonic {
    step: Duration,
    readings: AtomicU32,
}

impl StepMonotonic {
    #[must_use]
    pub const fn new(step: Duration) -> Self {
        Self { step, readings: AtomicU32::new(0) }
    }
}

impl MonotonicClock for StepMonotonic {
    fn elapsed(&self) -> Duration {
        let reading = self.readings.fetch_add(1, Ordering::Relaxed).saturating_add(1);
        self.step.saturating_mul(reading)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_step_clock_advances_one_step_per_reading() {
        let clock = StepMonotonic::new(Duration::from_micros(250));

        let readings = [clock.elapsed(), clock.elapsed(), clock.elapsed()];

        assert_eq!(
            readings,
            [Duration::from_micros(250), Duration::from_micros(500), Duration::from_micros(750)]
        );
    }

    #[test]
    fn the_system_clock_never_goes_backwards() {
        let clock = SystemMonotonic::new();

        let first = clock.elapsed();
        let second = clock.elapsed();

        assert!(second >= first, "{second:?} before {first:?}");
    }
}
