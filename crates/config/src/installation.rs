//! The region and ruleset one installation serves. Read by every binary that
//! checks the installation against the database; carries no credential.

use std::collections::HashMap;

use serde::Deserialize;

use crate::common::{ConfigError, load_env, load_map};

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct InstallationSettings {
    #[serde(rename = "bnet_region", default = "default_region")]
    pub region: String,
    /// 1 `PvP`, 2 Normal, 3 Roleplay, 15 Roleplay `PvP`.
    #[serde(rename = "bnet_ruleset_id", default = "default_ruleset_id")]
    pub ruleset_id: i32,
}

fn default_region() -> String {
    "eu".to_owned()
}
const fn default_ruleset_id() -> i32 {
    1
}

impl InstallationSettings {
    /// # Errors
    /// Returns an error when `BNET_RULESET_ID` is not a number.
    pub fn from_env() -> Result<Self, ConfigError> {
        load_env()
    }

    /// # Errors
    /// Returns an error when `BNET_RULESET_ID` is not a number.
    pub fn from_map(map: &HashMap<String, String>) -> Result<Self, ConfigError> {
        load_map(map)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::test_map;

    #[test]
    fn defaults_are_eu_pvp() {
        let s = InstallationSettings::from_map(&HashMap::new()).unwrap();
        assert_eq!((s.region.as_str(), s.ruleset_id), ("eu", 1));
    }

    #[test]
    fn values_are_read_without_any_credential() {
        let m = test_map(&[("BNET_REGION", "us"), ("BNET_RULESET_ID", "15")]);
        let s = InstallationSettings::from_map(&m).unwrap();
        assert_eq!((s.region.as_str(), s.ruleset_id), ("us", 15));
    }

    #[test]
    fn a_ruleset_that_is_not_a_number_is_rejected() {
        let m = test_map(&[("BNET_RULESET_ID", "pvp")]);
        assert!(InstallationSettings::from_map(&m).is_err());
    }
}
