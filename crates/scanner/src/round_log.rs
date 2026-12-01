//! How a scan round is logged. Inside the hot window every endpoint has its own retry time, so
//! rounds fire every few seconds and nearly all of them find nothing new: only a round that
//! stored, failed or rejected something is an info line, the quiet ones are debug lines, and one
//! info summary at most every ten minutes says that the checks go on. The first round after start
//! is always an info line, so a restart is visible, and a summary names the age of the oldest
//! stored publication, so a house that stays stale for hours stands out.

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
    /// checks since the last summary (at least one), all unchanged, and the age of the oldest
    /// stored publication among the endpoints.
    Summary { checks: u64, oldest_publication_age: Option<Duration> },
}

/// How long ago `published` was at `now`, to the second.
const fn age_of(published: OffsetDateTime, now: OffsetDateTime) -> Duration {
    Duration::seconds(now.unix_timestamp().saturating_sub(published.unix_timestamp()))
}

/// Decides the log level of each round and keeps the count of the quiet ones.
#[derive(Debug, Default)]
pub(crate) struct RoundLogger {
    started: bool,
    quiet_checks: u64,
    window_start: Option<OffsetDateTime>,
}

impl RoundLogger {
    /// `oldest` is the oldest newest-publication time over the endpoints, when any is known.
    pub(crate) fn decide(
        &mut self,
        report: &ScanReport,
        now: OffsetDateTime,
        oldest: Option<OffsetDateTime>,
    ) -> RoundLog {
        let first = !std::mem::replace(&mut self.started, true);
        let start = *self.window_start.get_or_insert(now);
        if first || report.stored > 0 || report.failed > 0 || report.rejected > 0 {
            return RoundLog::Info;
        }
        self.quiet_checks = self.quiet_checks.saturating_add(u64::from(report.unchanged));
        let due = now.checked_sub(QUIET_SUMMARY_EVERY).is_some_and(|due| start <= due);
        if due && self.quiet_checks > 0 {
            let checks = std::mem::take(&mut self.quiet_checks);
            self.window_start = Some(now);
            return RoundLog::Summary {
                checks,
                oldest_publication_age: oldest.map(|published| age_of(published, now)),
            };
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

    /// A logger that has seen its first round already.
    fn started() -> RoundLogger {
        let mut logger = RoundLogger::default();
        logger.decide(&quiet(1), T0, None);
        logger
    }

    fn summary(checks: u64, age: Option<Duration>) -> RoundLog {
        RoundLog::Summary { checks, oldest_publication_age: age }
    }

    #[test]
    fn the_first_round_after_start_is_an_info_line_even_when_nothing_changed() {
        let mut logger = RoundLogger::default();
        assert_eq!(logger.decide(&quiet(6), T0, None), RoundLog::Info, "first round");
        assert_eq!(logger.decide(&quiet(6), T0, None), RoundLog::Debug, "the next quiet one");
    }

    #[test]
    fn a_round_that_stored_failed_or_rejected_something_is_an_info_line() {
        let mut logger = started();
        for report in [
            ScanReport { stored: 1, ..ScanReport::default() },
            ScanReport { failed: 1, unchanged: 5, ..ScanReport::default() },
            ScanReport { rejected: 2, ..ScanReport::default() },
        ] {
            assert_eq!(logger.decide(&report, T0, None), RoundLog::Info, "{report:?}");
        }
    }

    #[test]
    fn quiet_rounds_are_debug_lines_and_one_summary_counts_them_every_ten_minutes() {
        let mut logger = started();
        let at = |secs| T0 + Duration::seconds(secs);
        assert_eq!(logger.decide(&quiet(3), at(1), None), RoundLog::Debug);
        assert_eq!(logger.decide(&quiet(2), at(5), None), RoundLog::Debug);
        assert_eq!(logger.decide(&quiet(4), at(599), None), RoundLog::Debug);

        // The first round's check is not part of the quiet count: 3 + 2 + 4 + 1.
        assert_eq!(logger.decide(&quiet(1), at(600), None), summary(10, None), "the window");
        assert_eq!(logger.decide(&quiet(7), at(601), None), RoundLog::Debug);
        assert_eq!(logger.decide(&quiet(1), at(1200), None), summary(8, None), "a new window");
    }

    #[test]
    fn a_summary_never_reports_zero_checks_and_comes_with_the_first_round_that_checked_something() {
        let mut logger = started();
        let at = |minutes| T0 + Duration::minutes(minutes);

        assert_eq!(
            logger.decide(&ScanReport::default(), at(11), None),
            RoundLog::Debug,
            "no check"
        );
        assert_eq!(logger.decide(&quiet(2), at(12), None), summary(2, None), "then one that did");
    }

    #[test]
    fn rounds_with_something_to_say_do_not_end_the_quiet_window_or_its_count() {
        let mut logger = started();
        logger.decide(&quiet(2), T0 + Duration::minutes(1), None);
        let stored = ScanReport { stored: 1, ..ScanReport::default() };
        assert_eq!(logger.decide(&stored, T0 + Duration::minutes(5), None), RoundLog::Info);

        let line = logger.decide(&quiet(1), T0 + Duration::minutes(10), None);

        assert_eq!(line, summary(3, None), "the window and its count go on");
    }

    #[test]
    fn a_summary_names_the_age_of_the_oldest_stored_publication() {
        let mut logger = started();
        let now = T0 + Duration::minutes(10);
        let oldest = T0 - Duration::hours(3);

        let line = logger.decide(&quiet(4), now, Some(oldest));

        assert_eq!(line, summary(4, Some(Duration::hours(3) + Duration::minutes(10))));
    }
}
