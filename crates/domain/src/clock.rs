//! Clock abstraction so "now" is injectable.
//!
//! Time-dependent logic takes a `&dyn Clock` (or `Arc<dyn Clock>`) instead of reading the wall clock;
//! repository methods take `now` as a parameter. `SystemClock` is the one
//! sanctioned reader of the wall clock; tests use [`FixedClock`].

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use time::OffsetDateTime;

/// Microseconds since the Unix epoch, saturating at the `i64` range.
fn to_micros(t: OffsetDateTime) -> i64 {
    i64::try_from(t.unix_timestamp_nanos() / 1_000).unwrap_or(i64::MAX)
}

/// Inverse of [`to_micros`]; the Unix epoch for an out-of-range value (never
/// happens for real instants).
fn from_micros(micros: i64) -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(micros).saturating_mul(1_000))
        .unwrap_or(OffsetDateTime::UNIX_EPOCH)
}

/// Source of "now". Production uses [`SystemClock`]; tests use [`FixedClock`].
pub trait Clock: Send + Sync + std::fmt::Debug {
    fn now(&self) -> OffsetDateTime;
}

/// The real wall clock.
#[derive(Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    #[expect(
        clippy::disallowed_methods,
        reason = "SystemClock is the one sanctioned reader of the wall clock"
    )]
    fn now(&self) -> OffsetDateTime {
        OffsetDateTime::now_utc()
    }
}

/// Lock-free settable clock. The instant is microseconds since the Unix epoch
/// in an atomic, so reads never block and writes never panic. Clones share the
/// instant.
#[derive(Debug, Clone)]
pub struct FixedClock {
    micros: Arc<AtomicI64>,
}

impl FixedClock {
    #[must_use]
    pub fn new(at: OffsetDateTime) -> Self {
        Self { micros: Arc::new(AtomicI64::new(to_micros(at))) }
    }

    /// Move the clock to `at`.
    pub fn set(&self, at: OffsetDateTime) {
        self.micros.store(to_micros(at), Ordering::SeqCst);
    }
}

impl Clock for FixedClock {
    fn now(&self) -> OffsetDateTime {
        from_micros(self.micros.load(Ordering::SeqCst))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_clock_returns_the_set_instant() {
        let t = time::macros::datetime!(2026-06-15 06:00:00 UTC);
        assert_eq!(FixedClock::new(t).now(), t, "initial instant");
    }

    #[test]
    fn fixed_clock_set_moves_now() {
        let t0 = time::macros::datetime!(2026-01-01 00:00:00 UTC);
        let t1 = time::macros::datetime!(2026-06-08 06:00:00 UTC);
        let c = FixedClock::new(t0);
        c.set(t1);
        assert_eq!(c.now(), t1, "moved");
    }

    #[test]
    fn fixed_clock_clones_share_the_same_instant() {
        let c = FixedClock::new(time::macros::datetime!(2026-01-01 00:00:00 UTC));
        let c2 = c.clone();
        let t1 = time::macros::datetime!(2026-12-31 23:00:00 UTC);
        c.set(t1);
        assert_eq!(c2.now(), t1, "shared atomic");
    }

    #[test]
    fn fixed_clock_keeps_microsecond_precision() {
        let t = time::macros::datetime!(2026-06-15 06:00:00.123456 UTC);
        assert_eq!(FixedClock::new(t).now(), t, "micros survive the round trip");
    }

    #[test]
    fn system_clock_reads_a_plausible_wall_time() {
        let now = SystemClock.now();
        assert!(now > time::macros::datetime!(2026-01-01 00:00:00 UTC), "after 2026-01-01");
    }

    #[test]
    fn clocks_work_as_trait_objects() {
        let c: Arc<dyn Clock> =
            Arc::new(FixedClock::new(time::macros::datetime!(2026-01-01 00:00:00 UTC)));
        assert_eq!(c.now().year(), 2026, "dyn dispatch");
    }
}
