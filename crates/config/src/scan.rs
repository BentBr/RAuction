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
    #[serde(rename = "item_lookups_per_second", default = "default_lookups")]
    pub item_lookups_per_second: u32,
    #[serde(rename = "retention_item_stats_days", default = "default_stats_days")]
    pub retention_item_stats_days: u16,
    #[serde(rename = "retention_ended_listings_days", default = "default_ended_days")]
    pub retention_ended_listings_days: u16,
    #[serde(rename = "retention_scans_days", default = "default_scans_days")]
    pub retention_scans_days: u16,
}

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
const fn default_stats_days() -> u16 {
    30
}
const fn default_ended_days() -> u16 {
    30
}
const fn default_scans_days() -> u16 {
    90
}

impl ScanSettings {
    /// # Errors
    /// Returns an error on unparsable values a zero cadence value or an inconsistent window.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::validated(load_env()?)
    }

    /// # Errors
    /// Returns an error on unparsable values a zero cadence value or an inconsistent window.
    pub fn from_map(map: &HashMap<String, String>) -> Result<Self, ConfigError> {
        Self::validated(load_map(map)?)
    }

    fn validated(self) -> Result<Self, ConfigError> {
        require_positive("SCAN_INTERVAL_SECONDS", self.interval_seconds)?;
        require_positive("SCAN_EXPECTED_PERIOD_SECONDS", self.expected_period_seconds)?;
        require_positive("SCAN_WINDOW_SECONDS", self.window_seconds)?;
        require_positive("SCAN_RETRY_SECONDS", self.retry_seconds)?;
        require_positive("ITEM_LOOKUPS_PER_SECOND", u64::from(self.item_lookups_per_second))?;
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
            (s.retention_item_stats_days, s.retention_ended_listings_days, s.retention_scans_days),
            (30, 30, 90)
        );
    }

    #[test]
    fn scan_overrides_are_read() {
        let m = test_map(&[("SCAN_INTERVAL_SECONDS", "60"), ("RETENTION_SCANS_DAYS", "7")]);
        let s = ScanSettings::from_map(&m).unwrap();
        assert_eq!((s.interval_seconds, s.retention_scans_days), (60, 7));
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
}
