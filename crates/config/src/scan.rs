//! Scan cadence, Blizzard lookup rate and retention windows.

use std::collections::HashMap;

use serde::Deserialize;

use crate::common::{ConfigError, load_env, load_map, require_positive};

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct ScanSettings {
    #[serde(rename = "scan_interval_seconds", default = "default_interval")]
    pub interval_seconds: u64,
    /// Expected time between two publications of one endpoint.
    #[serde(rename = "scan_expected_period_seconds", default = "default_period")]
    pub expected_period_seconds: u64,
    /// Half-width of the hot window around the expected publication.
    #[serde(rename = "scan_window_seconds", default = "default_window")]
    pub window_seconds: u64,
    /// Check spacing inside the hot window.
    #[serde(rename = "scan_retry_seconds", default = "default_retry")]
    pub retry_seconds: u64,
    /// Item lookups per second. Counts items, not requests: an item the catalogue
    /// namespace does not know is asked for in the fallback namespace too.
    #[serde(rename = "item_lookups_per_second", default = "default_lookups")]
    pub item_lookups_per_second: u32,
    /// Names that came from the fallback namespace are looked up again after this
    /// many days.
    #[serde(rename = "item_fallback_recheck_days", default = "default_recheck_days")]
    pub item_fallback_recheck_days: u16,
    /// Tooltips that came from the Forever namespace are looked up again after this
    /// many days (Classic-sourced ones follow `ITEM_FALLBACK_RECHECK_DAYS`).
    #[serde(rename = "item_tooltip_recheck_days", default = "default_tooltip_recheck_days")]
    pub item_tooltip_recheck_days: u16,
    #[serde(rename = "retention_item_stats_days", default = "default_stats_days")]
    pub retention_item_stats_days: u16,
    #[serde(rename = "retention_ended_listings_days", default = "default_ended_days")]
    pub retention_ended_listings_days: u16,
    #[serde(rename = "retention_scans_days", default = "default_scans_days")]
    pub retention_scans_days: u16,
    /// Daily summary rows (`item_daily`), the history behind the month, quarter and
    /// all-time charts and the deal windows. The `all` history range reaches back no
    /// further than this.
    #[serde(rename = "retention_item_daily_days", default = "default_daily_days")]
    pub retention_item_daily_days: u16,
}

/// The week history reads the 7 days before today plus today's scans.
const MIN_ITEM_STATS_DAYS: u16 = 8;
/// Deal windows reach 30 complete days before today; one more day of margin.
const MIN_ITEM_DAILY_DAYS: u16 = 31;

/// A rate above this pauses less than a millisecond between items, which the
/// timer cannot tell apart from no pause.
const MAX_LOOKUPS_PER_SECOND: u32 = 1000;

const fn default_interval() -> u64 {
    600
}
const fn default_period() -> u64 {
    3600
}
const fn default_window() -> u64 {
    600
}
const fn default_retry() -> u64 {
    60
}
const fn default_lookups() -> u32 {
    10
}
const fn default_recheck_days() -> u16 {
    30
}
const fn default_tooltip_recheck_days() -> u16 {
    90
}
const fn default_stats_days() -> u16 {
    MIN_ITEM_STATS_DAYS
}
const fn default_ended_days() -> u16 {
    30
}
const fn default_scans_days() -> u16 {
    90
}
const fn default_daily_days() -> u16 {
    400
}

impl ScanSettings {
    /// # Errors
    /// Returns an error on unparsable values, a zero cadence, re-check (names or tooltips) or lookup value, a lookup rate
    /// above 1000, a retention below its minimum (item statistics 8 days, daily rows 31) or an
    /// inconsistent window or retention pair.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::validated(load_env()?)
    }

    /// # Errors
    /// Returns an error on unparsable values, a zero cadence, re-check (names or tooltips) or lookup value, a lookup rate
    /// above 1000, a retention below its minimum (item statistics 8 days, daily rows 31) or an
    /// inconsistent window or retention pair.
    pub fn from_map(map: &HashMap<String, String>) -> Result<Self, ConfigError> {
        Self::validated(load_map(map)?)
    }

    fn validated(self) -> Result<Self, ConfigError> {
        require_positive("SCAN_INTERVAL_SECONDS", self.interval_seconds)?;
        require_positive("SCAN_EXPECTED_PERIOD_SECONDS", self.expected_period_seconds)?;
        require_positive("SCAN_WINDOW_SECONDS", self.window_seconds)?;
        require_positive("SCAN_RETRY_SECONDS", self.retry_seconds)?;
        require_positive("ITEM_LOOKUPS_PER_SECOND", u64::from(self.item_lookups_per_second))?;
        if self.item_lookups_per_second > MAX_LOOKUPS_PER_SECOND {
            return Err(ConfigError::Validation(format!(
                "ITEM_LOOKUPS_PER_SECOND must be at most {MAX_LOOKUPS_PER_SECOND}"
            )));
        }
        require_positive("ITEM_FALLBACK_RECHECK_DAYS", u64::from(self.item_fallback_recheck_days))?;
        require_positive("ITEM_TOOLTIP_RECHECK_DAYS", u64::from(self.item_tooltip_recheck_days))?;
        require_positive("RETENTION_ITEM_STATS_DAYS", u64::from(self.retention_item_stats_days))?;
        require_positive(
            "RETENTION_ENDED_LISTINGS_DAYS",
            u64::from(self.retention_ended_listings_days),
        )?;
        require_positive("RETENTION_SCANS_DAYS", u64::from(self.retention_scans_days))?;
        if self.retention_item_stats_days < MIN_ITEM_STATS_DAYS {
            return Err(ConfigError::Validation(format!(
                "RETENTION_ITEM_STATS_DAYS must be at least {MIN_ITEM_STATS_DAYS} \
                 (the week history reads 7 days plus today)"
            )));
        }
        if self.retention_item_daily_days < MIN_ITEM_DAILY_DAYS {
            return Err(ConfigError::Validation(format!(
                "RETENTION_ITEM_DAILY_DAYS must be at least {MIN_ITEM_DAILY_DAYS} \
                 (deal windows reach 30 days)"
            )));
        }
        if self.retention_scans_days < self.retention_item_stats_days {
            return Err(ConfigError::Validation(
                "RETENTION_SCANS_DAYS must be at least RETENTION_ITEM_STATS_DAYS \
                 (statistics belong to a scan and are removed with it, so a shorter \
                 scans window would shorten the statistics window)"
                    .to_owned(),
            ));
        }
        if self.retry_seconds > self.interval_seconds {
            return Err(ConfigError::Validation(
                "SCAN_RETRY_SECONDS must be at most SCAN_INTERVAL_SECONDS".to_owned(),
            ));
        }
        if self.window_seconds >= self.expected_period_seconds {
            return Err(ConfigError::Validation(
                "SCAN_WINDOW_SECONDS must be below SCAN_EXPECTED_PERIOD_SECONDS".to_owned(),
            ));
        }
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::test_map;

    #[test]
    fn scan_defaults() {
        let s = ScanSettings::from_map(&HashMap::new()).unwrap();
        assert_eq!(s.interval_seconds, 600);
        assert_eq!(s.item_lookups_per_second, 10);
        assert_eq!(
            (
                s.retention_item_stats_days,
                s.retention_ended_listings_days,
                s.retention_scans_days,
                s.retention_item_daily_days
            ),
            (8, 30, 90, 400)
        );
    }

    #[test]
    fn item_stats_retention_must_cover_the_week_history() {
        let short = test_map(&[("RETENTION_ITEM_STATS_DAYS", "7")]);
        assert!(
            matches!(ScanSettings::from_map(&short), Err(ConfigError::Validation(_))),
            "the week history reads 7 days plus today"
        );
        let edge = test_map(&[("RETENTION_ITEM_STATS_DAYS", "8")]);
        assert_eq!(
            ScanSettings::from_map(&edge).unwrap().retention_item_stats_days,
            8,
            "8 is the minimum"
        );
    }

    #[test]
    fn item_daily_retention_must_cover_the_longest_deal_window() {
        let short = test_map(&[("RETENTION_ITEM_DAILY_DAYS", "30")]);
        assert!(
            matches!(ScanSettings::from_map(&short), Err(ConfigError::Validation(_))),
            "deal windows reach 30 days plus a day of margin"
        );
        let zero = test_map(&[("RETENTION_ITEM_DAILY_DAYS", "0")]);
        assert!(matches!(ScanSettings::from_map(&zero), Err(ConfigError::Validation(_))), "zero");
        let edge = test_map(&[("RETENTION_ITEM_DAILY_DAYS", "31")]);
        assert_eq!(
            ScanSettings::from_map(&edge).unwrap().retention_item_daily_days,
            31,
            "31 is the minimum"
        );
        let junk = test_map(&[("RETENTION_ITEM_DAILY_DAYS", "long")]);
        assert!(matches!(ScanSettings::from_map(&junk), Err(ConfigError::Env(_))), "not a number");
    }

    #[test]
    fn scan_overrides_are_read() {
        let m = test_map(&[("SCAN_INTERVAL_SECONDS", "60"), ("RETENTION_SCANS_DAYS", "45")]);
        let s = ScanSettings::from_map(&m).unwrap();
        assert_eq!((s.interval_seconds, s.retention_scans_days), (60, 45));
    }

    #[test]
    fn fallback_recheck_defaults_to_30_days_and_can_be_overridden() {
        let s = ScanSettings::from_map(&HashMap::new()).unwrap();
        assert_eq!(s.item_fallback_recheck_days, 30, "default");
        let m = test_map(&[("ITEM_FALLBACK_RECHECK_DAYS", "7")]);
        assert_eq!(ScanSettings::from_map(&m).unwrap().item_fallback_recheck_days, 7, "override");
    }

    #[test]
    fn fallback_recheck_of_zero_days_is_rejected() {
        let m = test_map(&[("ITEM_FALLBACK_RECHECK_DAYS", "0")]);
        assert!(matches!(ScanSettings::from_map(&m), Err(ConfigError::Validation(_))), "zero");
        let junk = test_map(&[("ITEM_FALLBACK_RECHECK_DAYS", "soon")]);
        assert!(matches!(ScanSettings::from_map(&junk), Err(ConfigError::Env(_))), "not a number");
    }

    #[test]
    fn tooltip_recheck_defaults_to_90_days_and_can_be_overridden() {
        let s = ScanSettings::from_map(&HashMap::new()).unwrap();
        assert_eq!(s.item_tooltip_recheck_days, 90, "default");
        let m = test_map(&[("ITEM_TOOLTIP_RECHECK_DAYS", "14")]);
        assert_eq!(ScanSettings::from_map(&m).unwrap().item_tooltip_recheck_days, 14, "override");
    }

    #[test]
    fn tooltip_recheck_of_zero_days_or_junk_is_rejected() {
        let m = test_map(&[("ITEM_TOOLTIP_RECHECK_DAYS", "0")]);
        assert!(matches!(ScanSettings::from_map(&m), Err(ConfigError::Validation(_))), "zero");
        let junk = test_map(&[("ITEM_TOOLTIP_RECHECK_DAYS", "never")]);
        assert!(matches!(ScanSettings::from_map(&junk), Err(ConfigError::Env(_))), "not a number");
    }

    #[test]
    fn interval_zero_rejected() {
        let m = test_map(&[("SCAN_INTERVAL_SECONDS", "0")]);
        assert!(matches!(ScanSettings::from_map(&m), Err(ConfigError::Validation(_))));
    }

    #[test]
    fn lookups_zero_rejected() {
        let m = test_map(&[("ITEM_LOOKUPS_PER_SECOND", "0")]);
        assert!(ScanSettings::from_map(&m).is_err());
    }

    #[test]
    fn non_numeric_rejected() {
        let m = test_map(&[("SCAN_INTERVAL_SECONDS", "soon")]);
        assert!(matches!(ScanSettings::from_map(&m), Err(ConfigError::Env(_))));
    }

    #[test]
    fn window_defaults() {
        let s = ScanSettings::from_map(&HashMap::new()).unwrap();
        assert_eq!(
            (s.expected_period_seconds, s.window_seconds, s.retry_seconds),
            (3600, 600, 60),
            "period, window, retry"
        );
    }

    #[test]
    fn window_overrides_are_read() {
        let m = test_map(&[
            ("SCAN_EXPECTED_PERIOD_SECONDS", "1800"),
            ("SCAN_WINDOW_SECONDS", "120"),
            ("SCAN_RETRY_SECONDS", "30"),
        ]);
        let s = ScanSettings::from_map(&m).unwrap();
        assert_eq!(
            (s.expected_period_seconds, s.window_seconds, s.retry_seconds),
            (1800, 120, 30),
            "overrides"
        );
    }

    #[test]
    fn window_values_must_be_positive() {
        for name in ["SCAN_EXPECTED_PERIOD_SECONDS", "SCAN_WINDOW_SECONDS", "SCAN_RETRY_SECONDS"] {
            let m = test_map(&[(name, "0")]);
            assert!(
                matches!(ScanSettings::from_map(&m), Err(ConfigError::Validation(_))),
                "{name} = 0 rejected"
            );
        }
    }

    #[test]
    fn retry_may_not_exceed_the_interval() {
        let m = test_map(&[("SCAN_INTERVAL_SECONDS", "60"), ("SCAN_RETRY_SECONDS", "61")]);
        assert!(
            matches!(ScanSettings::from_map(&m), Err(ConfigError::Validation(_))),
            "retry > interval"
        );
        let ok = test_map(&[("SCAN_INTERVAL_SECONDS", "60"), ("SCAN_RETRY_SECONDS", "60")]);
        assert!(ScanSettings::from_map(&ok).is_ok(), "equal is fine");
    }

    #[test]
    fn window_must_be_shorter_than_the_period() {
        let m =
            test_map(&[("SCAN_EXPECTED_PERIOD_SECONDS", "600"), ("SCAN_WINDOW_SECONDS", "600")]);
        assert!(
            matches!(ScanSettings::from_map(&m), Err(ConfigError::Validation(_))),
            "window == period"
        );
    }

    #[test]
    fn retention_windows_must_be_above_zero() {
        for name in
            ["RETENTION_ITEM_STATS_DAYS", "RETENTION_ENDED_LISTINGS_DAYS", "RETENTION_SCANS_DAYS"]
        {
            let m = test_map(&[(name, "0")]);
            assert!(
                matches!(ScanSettings::from_map(&m), Err(ConfigError::Validation(_))),
                "{name} = 0 rejected"
            );
        }
    }

    #[test]
    fn scans_must_be_kept_at_least_as_long_as_item_stats() {
        let m = test_map(&[("RETENTION_SCANS_DAYS", "29"), ("RETENTION_ITEM_STATS_DAYS", "30")]);
        assert!(
            matches!(ScanSettings::from_map(&m), Err(ConfigError::Validation(_))),
            "statistics are removed with their scan, so a shorter scans window shortens theirs"
        );
        let equal =
            test_map(&[("RETENTION_SCANS_DAYS", "30"), ("RETENTION_ITEM_STATS_DAYS", "30")]);
        assert!(ScanSettings::from_map(&equal).is_ok(), "equal is fine");
    }

    #[test]
    fn lookup_rate_above_1000_is_rejected_because_it_could_not_throttle() {
        let m = test_map(&[("ITEM_LOOKUPS_PER_SECOND", "1001")]);
        assert!(matches!(ScanSettings::from_map(&m), Err(ConfigError::Validation(_))), "1001");
        let ok = test_map(&[("ITEM_LOOKUPS_PER_SECOND", "1000")]);
        assert!(ScanSettings::from_map(&ok).is_ok(), "1000 is the limit");
    }
}
