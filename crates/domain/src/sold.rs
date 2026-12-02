//! The sold estimate rule: what a listing that vanished from a new snapshot
//! most likely became.

use crate::listing::TimeLeft;

/// How a missing listing is closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ListingOutcome {
    /// Counts as sold at its unit price. Estimated: cancellations are included.
    SoldEst,
    /// May have expired; counts as neither sold nor expired.
    Unknown,
}

impl ListingOutcome {
    /// Every outcome.
    pub const ALL: [Self; 2] = [Self::SoldEst, Self::Unknown];

    /// The stored text.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SoldEst => "sold_est",
            Self::Unknown => "unknown",
        }
    }
}

/// Outcome for a listing missing from a snapshot taken `elapsed_secs` after
/// the one it was last seen in, with `last_seen` as its last time-left bucket.
///
/// Sold when strictly less time passed than the bucket guarantees (it cannot
/// have expired yet). A negative `elapsed_secs` (clock skew) is `Unknown`, so
/// it can never produce a fake sale.
#[must_use]
pub const fn outcome_for_missing(elapsed_secs: i64, last_seen: TimeLeft) -> ListingOutcome {
    if elapsed_secs >= 0 && elapsed_secs < last_seen.min_remaining_secs() {
        ListingOutcome::SoldEst
    } else {
        ListingOutcome::Unknown
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::listing::TimeLeft;

    #[test]
    fn sold_rule_examples() {
        assert_eq!(outcome_for_missing(3600, TimeLeft::Long), ListingOutcome::SoldEst, "1h < 2h");
        assert_eq!(
            outcome_for_missing(7200, TimeLeft::Long),
            ListingOutcome::Unknown,
            "boundary: not less"
        );
        assert_eq!(outcome_for_missing(3600, TimeLeft::Medium), ListingOutcome::Unknown, "medium");
        assert_eq!(
            outcome_for_missing(60, TimeLeft::Short),
            ListingOutcome::Unknown,
            "short never sold"
        );
        assert_eq!(
            outcome_for_missing(18_000, TimeLeft::VeryLong),
            ListingOutcome::SoldEst,
            "5h outage"
        );
    }

    #[test]
    fn short_is_never_sold_even_at_zero_elapsed() {
        assert_eq!(
            outcome_for_missing(0, TimeLeft::Short),
            ListingOutcome::Unknown,
            "0 < 0 is false"
        );
    }

    #[test]
    fn negative_elapsed_is_unknown_not_a_fake_sale() {
        assert_eq!(
            outcome_for_missing(-1, TimeLeft::VeryLong),
            ListingOutcome::Unknown,
            "clock skew"
        );
    }

    #[test]
    fn outcome_text() {
        assert_eq!(ListingOutcome::SoldEst.as_str(), "sold_est", "sold");
        assert_eq!(ListingOutcome::Unknown.as_str(), "unknown", "unknown");
    }
}
