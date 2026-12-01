//! Deal scoring thresholds. Ratios are integer basis points (10000 = 100 %).

use std::collections::HashMap;

use serde::Deserialize;

use crate::common::{ConfigError, load_env, load_map, require_bps, require_positive};

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct DealSettings {
    #[serde(rename = "deals_window_days", default = "default_window_days")]
    pub window_days: u16,
    #[serde(rename = "deals_min_days", default = "default_min_days")]
    pub min_days: u16,
    #[serde(rename = "deals_min_sold_per_day", default = "default_min_sold")]
    pub min_sold_per_day: u32,
    #[serde(rename = "deals_min_discount_bps", default = "default_min_discount")]
    pub min_discount_bps: u32,
    #[serde(rename = "deals_max_share_bps", default = "default_max_share")]
    pub max_share_bps: u32,
    #[serde(rename = "ah_cut_bps", default = "default_ah_cut")]
    /// Cut of Alliance and Horde houses (and of a market without a faction).
    pub ah_cut_bps: u32,
    /// Cut of the neutral (Blackwater) houses.
    #[serde(rename = "ah_cut_neutral_bps", default = "default_ah_cut_neutral")]
    pub ah_cut_neutral_bps: u32,
}

const fn default_window_days() -> u16 {
    14
}
const fn default_min_days() -> u16 {
    5
}
const fn default_min_sold() -> u32 {
    20
}
const fn default_min_discount() -> u32 {
    2500
}
const fn default_max_share() -> u32 {
    2000
}
const fn default_ah_cut() -> u32 {
    500
}
const fn default_ah_cut_neutral() -> u32 {
    1500
}

impl DealSettings {
    /// # Errors
    /// Returns an error on unparsable values, zero day counts or basis
    /// points above 10000.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::validated(load_env()?)
    }

    /// # Errors
    /// Returns an error on unparsable values, zero day counts or basis
    /// points above 10000.
    pub fn from_map(map: &HashMap<String, String>) -> Result<Self, ConfigError> {
        Self::validated(load_map(map)?)
    }

    fn validated(self) -> Result<Self, ConfigError> {
        require_positive("DEALS_WINDOW_DAYS", u64::from(self.window_days))?;
        require_positive("DEALS_MIN_DAYS", u64::from(self.min_days))?;
        require_bps("DEALS_MIN_DISCOUNT_BPS", self.min_discount_bps)?;
        require_bps("DEALS_MAX_SHARE_BPS", self.max_share_bps)?;
        require_bps("AH_CUT_BPS", self.ah_cut_bps)?;
        require_bps("AH_CUT_NEUTRAL_BPS", self.ah_cut_neutral_bps)?;
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::test_map;

    #[test]
    fn deal_defaults() {
        let d = DealSettings::from_map(&HashMap::new()).unwrap();
        assert_eq!((d.window_days, d.min_days, d.min_sold_per_day), (14, 5, 20));
        assert_eq!((d.min_discount_bps, d.max_share_bps, d.ah_cut_bps), (2500, 2000, 500));
        assert_eq!(d.ah_cut_neutral_bps, 1500, "neutral houses take 15 %");
    }

    #[test]
    fn the_neutral_cut_can_be_overridden() {
        let m = test_map(&[("AH_CUT_NEUTRAL_BPS", "2000")]);
        let d = DealSettings::from_map(&m).unwrap();
        assert_eq!((d.ah_cut_bps, d.ah_cut_neutral_bps), (500, 2000), "only the neutral cut moves");
    }

    #[test]
    fn a_neutral_cut_above_10000_is_rejected() {
        let m = test_map(&[("AH_CUT_NEUTRAL_BPS", "10001")]);
        assert!(matches!(DealSettings::from_map(&m), Err(ConfigError::Validation(_))));
    }

    #[test]
    fn bps_above_10000_rejected() {
        let m = test_map(&[("DEALS_MIN_DISCOUNT_BPS", "10001")]);
        assert!(matches!(DealSettings::from_map(&m), Err(ConfigError::Validation(_))));
    }

    #[test]
    fn bps_of_exactly_10000_accepted() {
        let m = test_map(&[("AH_CUT_BPS", "10000")]);
        assert_eq!(DealSettings::from_map(&m).unwrap().ah_cut_bps, 10_000);
    }

    #[test]
    fn every_bps_field_is_checked() {
        for name in
            ["DEALS_MIN_DISCOUNT_BPS", "DEALS_MAX_SHARE_BPS", "AH_CUT_BPS", "AH_CUT_NEUTRAL_BPS"]
        {
            let m = test_map(&[(name, "10001")]);
            assert!(DealSettings::from_map(&m).is_err(), "{name} not validated");
        }
    }

    #[test]
    fn zero_day_counts_rejected() {
        for name in ["DEALS_WINDOW_DAYS", "DEALS_MIN_DAYS"] {
            let m = test_map(&[(name, "0")]);
            assert!(DealSettings::from_map(&m).is_err(), "{name} accepted zero");
        }
    }
}
