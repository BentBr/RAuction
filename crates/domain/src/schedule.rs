//! When to check an auction endpoint next.
//!
//! Blizzard publishes each house about once per hour. The scanner checks often
//! in a hot window around the expected publication and slowly elsewhere.
//! Pure arithmetic on instants: no clock, no I/O.

use time::{Duration, OffsetDateTime};

/// Scan cadence, all in whole seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Schedule {
    /// Expected time between two publications.
    pub period_secs: i64,
    /// Half-width of the hot window around the expected publication.
    pub window_secs: i64,
    /// Check spacing inside the hot window.
    pub retry_secs: i64,
    /// Check spacing outside the hot window (never sleeps past the next window).
    pub interval_secs: i64,
}

impl Schedule {
    const fn after(now: OffsetDateTime, secs: i64) -> Option<OffsetDateTime> {
        now.checked_add(Duration::seconds(secs))
    }
}

/// When to check an endpoint next. `last_modified` is the stored `Last-Modified`,
/// `now` the time of the check just made.
///
/// With `expected = last_modified + period`: inside `[expected - window,
/// expected + window]` the next check is `now + retry`; before the window it is
/// `min(now + interval, expected - window)`. When the window is already past,
/// `expected` moves forward by whole periods until the window is not, so a long
/// outage does not leave the scanner outside every window. Without a
/// `last_modified` the next check is `now`. Overflow falls back to
/// `now + interval`.
#[must_use]
pub fn next_check(
    last_modified: Option<OffsetDateTime>,
    now: OffsetDateTime,
    s: &Schedule,
) -> OffsetDateTime {
    let Some(last) = last_modified else {
        return now;
    };
    window_decision(last, now, s).or_else(|| Schedule::after(now, s.interval_secs)).unwrap_or(now)
}

fn window_decision(
    last: OffsetDateTime,
    now: OffsetDateTime,
    s: &Schedule,
) -> Option<OffsetDateTime> {
    let expected = expected_publication(last, now, s.period_secs, s.window_secs)?;
    let window = Duration::seconds(s.window_secs);
    let start = expected.checked_sub(window)?;
    let end = expected.checked_add(window)?;
    if now >= start && now <= end {
        return Schedule::after(now, s.retry_secs);
    }
    Some(Schedule::after(now, s.interval_secs)?.min(start))
}

/// The expected publication after `last` (`last + period`), moved forward by whole periods
/// until its window of `window_secs` on each side is not past `now`. `None` for a period
/// that is not positive or on overflow.
fn expected_publication(
    last: OffsetDateTime,
    now: OffsetDateTime,
    period_secs: i64,
    window_secs: i64,
) -> Option<OffsetDateTime> {
    if period_secs <= 0 {
        return None;
    }
    let period = Duration::seconds(period_secs);
    let window = Duration::seconds(window_secs);
    let mut expected = last.checked_add(period)?;
    let first_end = expected.checked_add(window)?;
    if first_end < now {
        // Whole periods in one step, then at most a couple of single steps for the remainder.
        let lag = now.unix_timestamp().checked_sub(first_end.unix_timestamp())?;
        let skip = lag.checked_div(period_secs)?.checked_mul(period_secs)?;
        expected = expected.checked_add(Duration::seconds(skip))?;
        while expected.checked_add(window)? < now {
            expected = expected.checked_add(period)?;
        }
    }
    Some(expected)
}

/// When the next publication is expected.
///
/// The stored `Last-Modified` plus `period_secs`, moved
/// forward by whole periods while that lies before `now` (the rule the schedule applies after
/// an outage, without a window). A publication due exactly now is still expected now.
/// `None` when nothing was published yet, the period is not positive or on overflow.
#[must_use]
pub fn next_expected(
    last_modified: Option<OffsetDateTime>,
    now: OffsetDateTime,
    period_secs: i64,
) -> Option<OffsetDateTime> {
    expected_publication(last_modified?, now, period_secs, 0)
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;

    const S: Schedule =
        Schedule { period_secs: 3600, window_secs: 600, retry_secs: 60, interval_secs: 600 };
    const LAST: OffsetDateTime = datetime!(2026-11-30 20:23:35 UTC);

    fn next(now: OffsetDateTime) -> OffsetDateTime {
        next_check(Some(LAST), now, &S)
    }

    #[test]
    fn well_before_the_window_waits_one_interval() {
        assert_eq!(next(datetime!(2026-11-30 20:24:00 UTC)), datetime!(2026-11-30 20:34:00 UTC));
    }

    #[test]
    fn never_sleeps_past_the_window_start() {
        assert_eq!(next(datetime!(2026-11-30 21:10:00 UTC)), datetime!(2026-11-30 21:13:35 UTC));
    }

    #[test]
    fn inside_the_window_retries_quickly() {
        for (now, want) in [
            (datetime!(2026-11-30 21:13:35 UTC), datetime!(2026-11-30 21:14:35 UTC)),
            (datetime!(2026-11-30 21:25:00 UTC), datetime!(2026-11-30 21:26:00 UTC)),
            (datetime!(2026-11-30 21:33:35 UTC), datetime!(2026-11-30 21:34:35 UTC)),
        ] {
            assert_eq!(next(now), want, "now {now}");
        }
    }

    #[test]
    fn past_the_window_falls_back_and_targets_the_following_window() {
        assert_eq!(next(datetime!(2026-11-30 21:33:36 UTC)), datetime!(2026-11-30 21:43:36 UTC));
        assert_eq!(next(datetime!(2026-11-30 22:05:00 UTC)), datetime!(2026-11-30 22:13:35 UTC));
    }

    #[test]
    fn a_long_outage_lands_in_a_later_window() {
        let now = LAST + Duration::hours(5) + Duration::minutes(1);
        assert_eq!(next(now), now + Duration::seconds(60), "inside the window around last + 5 h");
    }

    #[test]
    fn a_long_outage_between_windows_targets_the_next_window() {
        let now = LAST + Duration::hours(5) + Duration::minutes(45);
        assert_eq!(next(now), LAST + Duration::hours(5) + Duration::minutes(50), "window start");
    }

    #[test]
    fn no_stored_snapshot_means_check_now() {
        let now = datetime!(2026-11-30 20:24:00 UTC);
        assert_eq!(next_check(None, now, &S), now, "immediately");
    }

    #[test]
    fn overflow_falls_back_to_the_interval_instead_of_panicking() {
        let last = datetime!(9999-12-31 23:59:59 UTC);
        let now = datetime!(9999-12-30 00:00:00 UTC);
        assert_eq!(
            next_check(Some(last), now, &S),
            now + Duration::seconds(600),
            "now + interval on overflow"
        );
    }

    #[test]
    fn a_zero_period_is_treated_as_overflow_not_a_division_by_zero() {
        let s = Schedule { period_secs: 0, ..S };
        let now = datetime!(2026-11-30 20:24:00 UTC);
        assert_eq!(next_check(Some(LAST), now, &s), now + Duration::seconds(600), "interval");
    }

    #[test]
    fn the_next_expected_publication_is_one_period_after_the_last_and_moves_past_now() {
        let at = |now| next_expected(Some(LAST), now, 3600);
        assert_eq!(
            at(datetime!(2026-11-30 20:30:00 UTC)),
            Some(datetime!(2026-11-30 21:23:35 UTC)),
            "fresh"
        );
        assert_eq!(
            at(datetime!(2026-11-30 21:23:35 UTC)),
            Some(datetime!(2026-11-30 21:23:35 UTC)),
            "due now"
        );
        assert_eq!(
            at(datetime!(2026-11-30 21:23:36 UTC)),
            Some(datetime!(2026-11-30 22:23:35 UTC)),
            "one second late"
        );
        assert_eq!(
            at(datetime!(2026-12-01 03:00:00 UTC)),
            Some(datetime!(2026-12-01 03:23:35 UTC)),
            "overdue by several periods"
        );
        assert_eq!(next_expected(None, LAST, 3600), None, "nothing published yet");
        assert_eq!(next_expected(Some(LAST), LAST, 0), None, "no period");
    }
}
