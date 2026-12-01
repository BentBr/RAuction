//! The region one installation serves and the auction house sets it scans. Read by
//! every binary that checks the installation against the database; carries no credential.

use std::collections::HashMap;

use serde::Deserialize;

use crate::common::{ConfigError, load_env, load_map};
use crate::house_sets::{HouseSetting, parse_house_sets};

/// The default `BNET_HOUSE_SETS`: the five rulesets Blizzard lists under fifteen houses.
pub const DEFAULT_HOUSE_SETS: &str =
    "pvp:110,113,116;normal:111,114,117;roleplay:119,120,121;roleplay-pvp:123,124,125";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallationSettings {
    pub region: String,
    /// The ruleset of Blizzard's route path (1 `PvP`, 2 Normal, 3 Roleplay, 15 Roleplay `PvP`).
    pub ruleset_id: i32,
    /// The rulesets to scan, in configuration order, each with its three houses.
    pub house_sets: Vec<HouseSetting>,
}

/// The variables as they arrive, before the house sets are parsed.
#[derive(Debug, Deserialize)]
struct Raw {
    #[serde(rename = "bnet_region", default = "default_region")]
    region: String,
    #[serde(rename = "bnet_ruleset_id", default = "default_ruleset_id")]
    ruleset_id: i32,
    #[serde(rename = "bnet_house_sets", default = "default_house_sets")]
    house_sets: String,
}

fn default_region() -> String {
    "eu".to_owned()
}
const fn default_ruleset_id() -> i32 {
    1
}
fn default_house_sets() -> String {
    DEFAULT_HOUSE_SETS.to_owned()
}

impl InstallationSettings {
    /// # Errors
    /// Returns an error when `BNET_HOUSE_SETS` is malformed (see [`parse_house_sets`]).
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_raw(load_env()?)
    }

    /// # Errors
    /// Returns an error when `BNET_HOUSE_SETS` is malformed (see [`parse_house_sets`]).
    pub fn from_map(map: &HashMap<String, String>) -> Result<Self, ConfigError> {
        Self::from_raw(load_map(map)?)
    }

    fn from_raw(raw: Raw) -> Result<Self, ConfigError> {
        // An empty value (compose passes `${BNET_HOUSE_SETS:-}` on) means the default.
        let text = if raw.house_sets.trim().is_empty() {
            DEFAULT_HOUSE_SETS
        } else {
            raw.house_sets.as_str()
        };
        Ok(Self {
            region: raw.region,
            ruleset_id: raw.ruleset_id,
            house_sets: parse_house_sets(text)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::test_map;

    #[test]
    fn defaults_are_eu_and_the_four_known_rulesets() {
        let s = InstallationSettings::from_map(&HashMap::new()).unwrap();
        assert_eq!((s.region.as_str(), s.ruleset_id), ("eu", 1), "region and route ruleset");
        let sets: Vec<(&str, [i32; 3])> =
            s.house_sets.iter().map(|h| (h.key.as_str(), h.houses())).collect();
        assert_eq!(
            sets,
            vec![
                ("pvp", [110, 113, 116]),
                ("normal", [111, 114, 117]),
                ("roleplay", [119, 120, 121]),
                ("roleplay-pvp", [123, 124, 125]),
            ],
            "alliance, horde, neutral per ruleset in configuration order"
        );
    }

    #[test]
    fn values_are_read_without_any_credential() {
        let m = test_map(&[("BNET_REGION", "us"), ("BNET_HOUSE_SETS", "pvp:1,2,3;custom-x:4,5,6")]);
        let s = InstallationSettings::from_map(&m).unwrap();
        assert_eq!(s.region, "us", "region");
        assert_eq!(s.house_sets.len(), 2, "override replaces the default");
        assert_eq!(s.house_sets[1].key, "custom-x", "second key");
        assert_eq!(s.house_sets[1].houses(), [4, 5, 6], "second houses");
    }

    #[test]
    fn an_empty_value_means_the_default_sets() {
        let m = test_map(&[("BNET_HOUSE_SETS", "  ")]);
        assert_eq!(InstallationSettings::from_map(&m).unwrap().house_sets.len(), 4, "default");
    }

    #[test]
    fn a_ruleset_that_is_not_a_number_is_rejected() {
        let m = test_map(&[("BNET_RULESET_ID", "pvp")]);
        assert!(InstallationSettings::from_map(&m).is_err(), "not a number");
        let valid = test_map(&[("BNET_RULESET_ID", "15")]);
        assert_eq!(InstallationSettings::from_map(&valid).unwrap().ruleset_id, 15, "override");
    }

    #[test]
    fn malformed_house_sets_are_a_validation_error() {
        let m = test_map(&[("BNET_HOUSE_SETS", "pvp:1,2")]);
        assert!(matches!(InstallationSettings::from_map(&m), Err(ConfigError::Validation(_))));
    }
}
