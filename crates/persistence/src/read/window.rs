//! The span of complete days that day-based estimates look at.

use time::{Date, Duration};

/// `[from, today)`: the `days` complete UTC days before `today`.
///
/// `today` must be a UTC date. Today's own row is still being written, so it
/// never counts; the sold estimate of the item list and the deal candidates use
/// this one definition.
pub(super) fn complete_days(today: Date, days: u16) -> (Date, Date) {
    let from = today.checked_sub(Duration::days(i64::from(days))).unwrap_or(Date::MIN);
    (from, today)
}

#[cfg(test)]
mod tests {
    use time::macros::date;

    use super::*;

    #[test]
    fn the_window_ends_before_today_and_starts_days_back() {
        assert_eq!(
            complete_days(date!(2026 - 12 - 01), 14),
            (date!(2026 - 11 - 17), date!(2026 - 12 - 01))
        );
        assert_eq!(
            complete_days(date!(2026 - 12 - 01), 0),
            (date!(2026 - 12 - 01), date!(2026 - 12 - 01)),
            "empty"
        );
    }

    #[test]
    fn a_window_before_the_first_date_does_not_panic() {
        assert_eq!(complete_days(Date::MIN, 14).0, Date::MIN, "clamped");
    }
}
