//! Scan cadence, Blizzard lookup rate and retention windows.

use std::collections::HashMap;

use serde::Deserialize;

use crate::common::{ConfigError, load_env, load_map, require_positive};

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct ScanSettings {
    #[serde(rename = "scan_interval_seconds", default = "default_interval")]
    pub interval_seconds: u64,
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
    /// Returns an error on unparsable values or a zero interval / lookup rate.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::validated(load_env()?)
    }

    /// # Errors
    /// Returns an error on unparsable values or a zero interval / lookup rate.
    pub fn from_map(map: &HashMap<String, String>) -> Result<Self, ConfigError> {
        Self::validated(load_map(map)?)
    }

    fn validated(self) -> Result<Self, ConfigError> {
        require_positive("SCAN_INTERVAL_SECONDS", self.interval_seconds)?;
        require_positive("ITEM_LOOKUPS_PER_SECOND", u64::from(self.item_lookups_per_second))?;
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
}
