//! How a scan round is logged. Inside the hot window every endpoint has its own retry time, so
//! rounds fire every few seconds and nearly all of them find nothing new: only a round that
//! stored, failed or rejected something is an info line, the quiet ones are debug lines, and one
//! info summary at most every ten minutes says that the checks go on.

#![expect(
    clippy::redundant_pub_crate,
    reason = "the unreachable_pub lint forbids a bare pub here, so pub(crate) is the only fit"
)]

use time::{Duration, OffsetDateTime};

use crate::scan::ScanReport;

/// The quiet rounds are summed up in one info line after this long.
const QUIET_SUMMARY_EVERY: Duration = Duration::minutes(10);

/// How to log one round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RoundLog {
    /// A round that stored, failed or rejected something: the full info line.
    Info,
    /// A quiet round: a debug line.
    Debug,
    /// A quiet round that also closes the summary window: an info line with the number of
    /// checks since the last summary, all unchanged.
    Summary { checks: u64 },
}

/// Decides the log level of each round and keeps the count of the quiet ones.
#[derive(Debug, Default)]
pub(crate) struct RoundLogger {
    quiet_checks: u64,
    window_start: Option<OffsetDateTime>,
}

impl RoundLogger {
    pub(crate) fn decide(&mut self, report: &ScanReport, now: OffsetDateTime) -> RoundLog {
        if report.stored > 0 || report.failed > 0 || report.rejected > 0 {
            return RoundLog::Info;
        }
        self.quiet_checks = self.quiet_checks.saturating_add(u64::from(report.unchanged));
        let start = *self.window_start.get_or_insert(now);
        if now.checked_sub(QUIET_SUMMARY_EVERY).is_some_and(|due| start <= due) {
            let checks = std::mem::take(&mut self.quiet_checks);
            self.window_start = Some(now);
            return RoundLog::Summary { checks };
        }
        RoundLog::Debug
    }
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;

    const T0: OffsetDateTime = datetime!(2026-12-01 12:00 UTC);

    fn quiet(unchanged: u32) -> ScanReport {
        ScanReport { unchanged, ..ScanReport::default() }
    }

    #[test]
    fn a_round_that_stored_failed_or_rejected_something_is_an_info_line() {
        let mut logger = RoundLogger::default();
        for report in [
            ScanReport { stored: 1, ..ScanReport::default() },
            ScanReport { failed: 1, unchanged: 5, ..ScanReport::default() },
            ScanReport { rejected: 2, ..ScanReport::default() },
        ] {
            assert_eq!(logger.decide(&report, T0), RoundLog::Info, "{report:?}");
        }
    }

    #[test]
    fn quiet_rounds_are_debug_lines_and_one_summary_counts_them_every_ten_minutes() {
        let mut logger = RoundLogger::default();
        assert_eq!(logger.decide(&quiet(3), T0), RoundLog::Debug, "the first quiet round");
        assert_eq!(logger.decide(&quiet(2), T0 + Duration::seconds(5)), RoundLog::Debug);
        assert_eq!(logger.decide(&quiet(4), T0 + Duration::seconds(599)), RoundLog::Debug);

        let summary = logger.decide(&quiet(1), T0 + Duration::seconds(600));
        assert_eq!(summary, RoundLog::Summary { checks: 10 }, "all quiet checks of the window");

        assert_eq!(logger.decide(&quiet(7), T0 + Duration::seconds(601)), RoundLog::Debug);
        let next = logger.decide(&quiet(1), T0 + Duration::seconds(1200));
        assert_eq!(next, RoundLog::Summary { checks: 8 }, "a new window starts at the summary");
    }

    #[test]
    fn rounds_with_something_to_say_do_not_end_the_quiet_window_or_its_count() {
        let mut logger = RoundLogger::default();
        logger.decide(&quiet(2), T0);
        assert_eq!(
            logger.decide(
                &ScanReport { stored: 1, ..ScanReport::default() },
                T0 + Duration::minutes(5)
            ),
            RoundLog::Info
        );
        let summary = logger.decide(&quiet(1), T0 + Duration::minutes(10));
        assert_eq!(summary, RoundLog::Summary { checks: 3 }, "the window and its count go on");
    }

    #[test]
    fn a_round_that_checked_nothing_is_only_a_debug_line() {
        let mut logger = RoundLogger::default();
        assert_eq!(logger.decide(&ScanReport::default(), T0), RoundLog::Debug, "nothing due");
    }
}
