//! Progress lines of the catalogue passes, so an operator can see that names, tooltips and
//! icons are being looked up: one line when a pass starts, then one every 1,000 items or 60
//! seconds, whichever comes first.

#![expect(
    clippy::redundant_pub_crate,
    reason = "the unreachable_pub lint forbids a bare pub here, so pub(crate) is the only fit"
)]

use std::time::Duration;

use rauction_domain::MonotonicClock;
use tracing::info;

/// A progress line after this many items.
const EVERY_ITEMS: u64 = 1_000;
/// A progress line after this long without one.
const EVERY: Duration = Duration::from_mins(1);

/// Whether a progress line is due: `items` done and `elapsed` time since the last line.
pub(crate) const fn progress_due(items: u64, elapsed: Duration) -> bool {
    items >= EVERY_ITEMS || elapsed.as_secs() >= EVERY.as_secs()
}

/// Logs the start and the progress of one pass. Time comes from the injected monotonic clock.
#[derive(Debug)]
pub(crate) struct Progress<'a> {
    pass: &'static str,
    clock: &'a dyn MonotonicClock,
    done: u64,
    logged_done: u64,
    logged_at: Duration,
}

impl<'a> Progress<'a> {
    /// Log that `pass` starts and begin counting.
    pub(crate) fn start(pass: &'static str, clock: &'a dyn MonotonicClock) -> Self {
        info!(pass, "catalogue pass started");
        Self { pass, clock, done: 0, logged_done: 0, logged_at: clock.elapsed() }
    }

    /// `items` more were looked up; logs a line when one is due and says so.
    pub(crate) fn advance(&mut self, items: u64) -> bool {
        self.done = self.done.saturating_add(items);
        let since = self.done.saturating_sub(self.logged_done);
        let now = self.clock.elapsed();
        if !progress_due(since, now.saturating_sub(self.logged_at)) {
            return false;
        }
        info!(pass = self.pass, looked_up = self.done, "catalogue pass progress");
        self.logged_done = self.done;
        self.logged_at = now;
        true
    }
}

#[cfg(test)]
mod tests {
    use rauction_domain::StepMonotonic;

    use super::*;

    #[test]
    fn a_progress_line_follows_a_thousand_items_however_fast() {
        let clock = StepMonotonic::new(Duration::from_secs(1));
        let mut progress = Progress::start("test", &clock);

        assert!(!progress.advance(999), "999 items in two seconds");
        assert!(progress.advance(1), "the thousandth item");
        assert!(!progress.advance(1), "counting starts over after a line");
    }

    #[test]
    fn a_progress_line_follows_a_minute_however_few_items() {
        // Every reading advances 20 seconds: the start reads 20, the checks read 40, 60, 80.
        let clock = StepMonotonic::new(Duration::from_secs(20));
        let mut progress = Progress::start("test", &clock);

        assert!(!progress.advance(1), "20 seconds since the start");
        assert!(!progress.advance(1), "40 seconds");
        assert!(progress.advance(1), "60 seconds");
        assert!(!progress.advance(1), "20 seconds since that line");
    }

    #[test]
    fn a_line_is_due_after_a_thousand_items_or_a_minute() {
        assert!(!progress_due(999, Duration::from_secs(59)), "neither yet");
        assert!(progress_due(1_000, Duration::from_secs(1)), "a thousand items");
        assert!(progress_due(1, Duration::from_mins(1)), "a minute, even for one item");
        assert!(!progress_due(0, Duration::ZERO), "nothing happened");
    }
}
