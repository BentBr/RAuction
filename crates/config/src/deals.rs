//! Deal scoring thresholds and the auction house fees. Ratios are integer basis points
//! (10000 = 100 %).

use std::collections::HashMap;

use serde::Deserialize;

use crate::common::{ConfigError, load_env, load_map, require_bps, require_positive};

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct DealSettings {
    /// Complete UTC days of history behind a deal, 1 to 30.
    #[serde(rename = "deals_window_days", default = "default_window_days")]
    pub window_days: u16,
    /// Days with data an item needs before it is scored, 1 up to `window_days`.
    #[serde(rename = "deals_min_days", default = "default_min_days")]
    pub min_days: u16,
    #[serde(rename = "deals_min_sold_per_day", default = "default_min_sold")]
    pub min_sold_per_day: u32,
    #[serde(rename = "deals_min_discount_bps", default = "default_min_discount")]
    pub min_discount_bps: u32,
    #[serde(rename = "deals_max_share_bps", default = "default_max_share")]
    pub max_share_bps: u32,
    /// Cut of Alliance and Horde houses (and of a market without a faction).
    #[serde(rename = "ah_cut_bps", default = "default_ah_cut")]
    pub ah_cut_bps: u32,
    /// Cut of the neutral (Blackwater) houses.
    #[serde(rename = "ah_cut_neutral_bps", default = "default_ah_cut_neutral")]
    pub ah_cut_neutral_bps: u32,
    /// Deposit of Alliance and Horde houses (and of a market without a faction): the share of
    /// a posting's vendor value paid when posting. The default is an 8 hour auction.
    #[serde(rename = "ah_deposit_bps", default = "default_ah_deposit")]
    pub ah_deposit_bps: u32,
    /// Deposit of the neutral (Blackwater) houses.
    #[serde(rename = "ah_deposit_neutral_bps", default = "default_ah_deposit_neutral")]
    pub ah_deposit_neutral_bps: u32,
}

/// The highest deposit rate in basis points: 300 %, a 24 hour auction in a neutral house.
const DEPOSIT_BPS_MAX: u32 = 30_000;

/// The longest deal window: the daily rows behind it are kept at least this long.
const MAX_DEAL_DAYS: u16 = 30;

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
const fn default_ah_deposit() -> u32 {
    2000
}
const fn default_ah_deposit_neutral() -> u32 {
    10_000
}

impl DealSettings {
    /// # Errors
    /// Returns an error on unparsable values, day counts of zero or above 30, a minimum above
    /// the window, basis points above 10000 or a deposit rate above 30000.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::validated(load_env()?)
    }

    /// # Errors
    /// Returns an error on unparsable values, day counts of zero or above 30, a minimum above
    /// the window, basis points above 10000 or a deposit rate above 30000.
    pub fn from_map(map: &HashMap<String, String>) -> Result<Self, ConfigError> {
        Self::validated(load_map(map)?)
    }

    fn validated(self) -> Result<Self, ConfigError> {
        require_positive("DEALS_WINDOW_DAYS", u64::from(self.window_days))?;
        require_positive("DEALS_MIN_DAYS", u64::from(self.min_days))?;
        for (name, days) in
            [("DEALS_WINDOW_DAYS", self.window_days), ("DEALS_MIN_DAYS", self.min_days)]
        {
            if days > MAX_DEAL_DAYS {
                return Err(ConfigError::Validation(format!(
                    "{name} must be at most {MAX_DEAL_DAYS}"
                )));
            }
        }
        if self.min_days > self.window_days {
            return Err(ConfigError::Validation(
                "DEALS_MIN_DAYS must be at most DEALS_WINDOW_DAYS".to_owned(),
            ));
        }
        require_bps("DEALS_MIN_DISCOUNT_BPS", self.min_discount_bps)?;
        require_bps("DEALS_MAX_SHARE_BPS", self.max_share_bps)?;
        require_bps("AH_CUT_BPS", self.ah_cut_bps)?;
        require_bps("AH_CUT_NEUTRAL_BPS", self.ah_cut_neutral_bps)?;
        for (name, rate) in [
            ("AH_DEPOSIT_BPS", self.ah_deposit_bps),
            ("AH_DEPOSIT_NEUTRAL_BPS", self.ah_deposit_neutral_bps),
        ] {
            if rate > DEPOSIT_BPS_MAX {
                return Err(ConfigError::Validation(format!(
                    "{name} must be at most {DEPOSIT_BPS_MAX}"
                )));
            }
        }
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
    fn the_deposit_defaults_to_an_8_hour_auction() {
        let d = DealSettings::from_map(&HashMap::new()).unwrap();
        assert_eq!(
            (d.ah_deposit_bps, d.ah_deposit_neutral_bps),
            (2000, 10_000),
            "20 % at Alliance and Horde, 100 % at the neutral house"
        );
    }

    #[test]
    fn each_deposit_rate_can_be_overridden_up_to_300_percent() {
        let m = test_map(&[("AH_DEPOSIT_BPS", "6000"), ("AH_DEPOSIT_NEUTRAL_BPS", "30000")]);
        let d = DealSettings::from_map(&m).unwrap();
        assert_eq!((d.ah_deposit_bps, d.ah_deposit_neutral_bps), (6000, 30_000), "24 hours");
        let zero = test_map(&[("AH_DEPOSIT_BPS", "0"), ("AH_DEPOSIT_NEUTRAL_BPS", "0")]);
        let free = DealSettings::from_map(&zero).unwrap();
        assert_eq!((free.ah_deposit_bps, free.ah_deposit_neutral_bps), (0, 0), "zero is allowed");
    }

    #[test]
    fn a_deposit_rate_above_30000_or_unparsable_is_rejected() {
        for name in ["AH_DEPOSIT_BPS", "AH_DEPOSIT_NEUTRAL_BPS"] {
            let m = test_map(&[(name, "30001")]);
            assert!(
                matches!(DealSettings::from_map(&m), Err(ConfigError::Validation(_))),
                "{name} = 30001 accepted"
            );
            for raw in ["-1", "twenty"] {
                let unparsable = test_map(&[(name, raw)]);
                assert!(
                    matches!(DealSettings::from_map(&unparsable), Err(ConfigError::Env(_))),
                    "{name} = {raw} accepted"
                );
            }
        }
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
    fn day_counts_above_30_are_rejected_and_30_is_accepted() {
        for name in ["DEALS_WINDOW_DAYS", "DEALS_MIN_DAYS"] {
            let m = test_map(&[("DEALS_WINDOW_DAYS", "30"), (name, "31")]);
            assert!(
                matches!(DealSettings::from_map(&m), Err(ConfigError::Validation(_))),
                "{name} = 31 accepted"
            );
        }
        let edge = test_map(&[("DEALS_WINDOW_DAYS", "30"), ("DEALS_MIN_DAYS", "30")]);
        let d = DealSettings::from_map(&edge).unwrap();
        assert_eq!((d.window_days, d.min_days), (30, 30), "30 and 30 is the upper edge");
    }

    #[test]
    fn min_days_may_not_exceed_the_window() {
        let m = test_map(&[("DEALS_WINDOW_DAYS", "7"), ("DEALS_MIN_DAYS", "8")]);
        assert!(matches!(DealSettings::from_map(&m), Err(ConfigError::Validation(_))), "8 > 7");
        let ok = test_map(&[("DEALS_WINDOW_DAYS", "7"), ("DEALS_MIN_DAYS", "7")]);
        assert!(DealSettings::from_map(&ok).is_ok(), "equal is fine");
        let default_min = test_map(&[("DEALS_WINDOW_DAYS", "4")]);
        assert!(
            matches!(DealSettings::from_map(&default_min), Err(ConfigError::Validation(_))),
            "a window of 4 days cannot meet the default minimum of 5"
        );
    }

    #[test]
    fn zero_day_counts_rejected() {
        for name in ["DEALS_WINDOW_DAYS", "DEALS_MIN_DAYS"] {
            let m = test_map(&[(name, "0")]);
            assert!(DealSettings::from_map(&m).is_err(), "{name} accepted zero");
        }
    }
}
