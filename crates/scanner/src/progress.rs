//! Progress lines of the catalogue passes, so an operator can see that names, tooltips and
//! icons are being looked up: one line when a pass starts, then one every 1,000 items or 60
//! seconds, whichever comes first.

#![expect(
    clippy::redundant_pub_crate,
    reason = "the unreachable_pub lint forbids a bare pub here, so pub(crate) is the only fit"
)]

use std::time::Duration;

use tokio::time::Instant;
use tracing::info;

/// A progress line after this many items.
const EVERY_ITEMS: u64 = 1_000;
/// A progress line after this long without one.
const EVERY: Duration = Duration::from_mins(1);

/// Whether a progress line is due: `items` done and `elapsed` time since the last line.
pub(crate) const fn progress_due(items: u64, elapsed: Duration) -> bool {
    items >= EVERY_ITEMS || elapsed.as_secs() >= EVERY.as_secs()
}

/// Logs the start and the progress of one pass.
#[derive(Debug)]
pub(crate) struct Progress {
    pass: &'static str,
    done: u64,
    logged_done: u64,
    logged_at: Instant,
}

impl Progress {
    /// Log that `pass` starts and begin counting.
    pub(crate) fn start(pass: &'static str) -> Self {
        info!(pass, "catalogue pass started");
        Self { pass, done: 0, logged_done: 0, logged_at: Instant::now() }
    }

    /// `items` more were looked up; logs a line when one is due.
    pub(crate) fn advance(&mut self, items: u64) {
        self.done = self.done.saturating_add(items);
        let since = self.done.saturating_sub(self.logged_done);
        if progress_due(since, self.logged_at.elapsed()) {
            info!(pass = self.pass, looked_up = self.done, "catalogue pass progress");
            self.logged_done = self.done;
            self.logged_at = Instant::now();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_due_after_a_thousand_items_or_a_minute() {
        assert!(!progress_due(999, Duration::from_secs(59)), "neither yet");
        assert!(progress_due(1_000, Duration::from_secs(1)), "a thousand items");
        assert!(progress_due(1, Duration::from_mins(1)), "a minute, even for one item");
        assert!(!progress_due(0, Duration::ZERO), "nothing happened");
    }
}
