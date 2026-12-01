//! What storing a snapshot wrote and how long each step took.

#![expect(
    clippy::redundant_pub_crate,
    reason = "unreachable_pub demands pub(crate) for items of a private module; the two lints contradict each other"
)]

use std::time::Duration;

use rauction_domain::MonotonicClock;

/// How the staged listings of a stored snapshot reached the `listings` table.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Written {
    /// Listings the house had no row for.
    pub inserted: u32,
    /// Known listings with other values than stored, and ended ones that came back.
    pub updated: u32,
    /// Listings staged with exactly their stored values: their rows were not written.
    pub unchanged: u32,
}

/// Time spent per step of a stored snapshot, in the order the steps run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StoreTimings {
    /// Lock, duplicate, stale and shrink checks and the scan row.
    pub guards: Duration,
    /// Session settings, the temp table and its fill.
    pub stage: Duration,
    pub decreases: Duration,
    pub retract: Duration,
    pub update: Duration,
    pub insert: Duration,
    pub close: Duration,
    pub item_stats: Duration,
    pub daily: Duration,
    pub touch: Duration,
    pub commit: Duration,
}

impl StoreTimings {
    /// The sum of all steps.
    #[must_use]
    pub fn total(&self) -> Duration {
        [
            self.guards,
            self.stage,
            self.decreases,
            self.retract,
            self.update,
            self.insert,
            self.close,
            self.item_stats,
            self.daily,
            self.touch,
            self.commit,
        ]
        .into_iter()
        .fold(Duration::ZERO, Duration::saturating_add)
    }
}

/// Successive readings of a monotonic clock: each lap is the time since the previous one.
pub(crate) struct Laps<'a> {
    timer: &'a dyn MonotonicClock,
    last: Duration,
}

impl<'a> Laps<'a> {
    pub(crate) fn start(timer: &'a dyn MonotonicClock) -> Self {
        Self { timer, last: timer.elapsed() }
    }

    pub(crate) fn lap(&mut self) -> Duration {
        let now = self.timer.elapsed();
        let lap = now.saturating_sub(self.last);
        self.last = now;
        lap
    }
}

#[cfg(test)]
mod tests {
    use rauction_domain::StepMonotonic;

    use super::*;

    #[test]
    fn each_lap_is_the_time_since_the_previous_reading() {
        let clock = StepMonotonic::new(Duration::from_millis(5));
        let mut laps = Laps::start(&clock);
        assert_eq!(laps.lap(), Duration::from_millis(5), "first lap");
        assert_eq!(laps.lap(), Duration::from_millis(5), "second lap");
    }

    #[test]
    fn the_total_adds_every_step() {
        let ms = Duration::from_millis;
        let timings =
            StoreTimings { guards: ms(1), stage: ms(2), commit: ms(4), ..Default::default() };
        assert_eq!(timings.total(), ms(7), "sum of the steps");
    }
}
