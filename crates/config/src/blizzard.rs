//! Battle.net API settings.

use std::collections::HashMap;
use std::fmt;

use serde::Deserialize;

use crate::common::{ConfigError, load_env, load_map};

#[derive(Clone, Deserialize, PartialEq, Eq)]
pub struct BlizzardSettings {
    #[serde(rename = "bnet_client_id")]
    pub client_id: String,
    #[serde(rename = "bnet_client_secret")]
    pub client_secret: String,
    #[serde(rename = "bnet_oauth_url", default = "default_oauth_url")]
    pub oauth_url: String,
    #[serde(rename = "bnet_api_url", default = "default_api_url")]
    pub api_url: String,
    #[serde(rename = "bnet_region", default = "default_region")]
    pub region: String,
    #[serde(rename = "bnet_namespace_dynamic", default = "default_namespace_dynamic")]
    pub namespace_dynamic: String,
    #[serde(rename = "bnet_namespace_static", default = "default_namespace_static")]
    pub namespace_static: String,
    /// Static namespace asked for an item the main one has no record of; empty
    /// disables the fallback. Classic Era knows the vanilla items Forever lists
    /// but its own search does not return.
    #[serde(rename = "bnet_namespace_item_fallback", default = "default_namespace_item_fallback")]
    pub namespace_item_fallback: String,
    #[serde(rename = "bnet_locale", default = "default_locale")]
    pub locale: String,
    /// The ruleset ID in Blizzard's route path. Blizzard ignores it: every ruleset lists the
    /// same houses. Which ruleset a house belongs to is `BNET_HOUSE_SETS`.
    #[serde(rename = "bnet_ruleset_id", default = "default_ruleset_id")]
    pub ruleset_id: i32,
}

fn default_oauth_url() -> String {
    "https://oauth.battle.net/token".to_owned()
}
fn default_api_url() -> String {
    "https://eu.api.blizzard.com".to_owned()
}
fn default_region() -> String {
    "eu".to_owned()
}
fn default_namespace_dynamic() -> String {
    "dynamic-forever-eu".to_owned()
}
fn default_namespace_static() -> String {
    "static-forever-eu".to_owned()
}
fn default_namespace_item_fallback() -> String {
    "static-classic1x-eu".to_owned()
}
fn default_locale() -> String {
    "en_GB".to_owned()
}
const fn default_ruleset_id() -> i32 {
    1
}

impl fmt::Debug for BlizzardSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BlizzardSettings")
            .field("client_id", &self.client_id)
            .field("client_secret", &"***")
            .field("oauth_url", &self.oauth_url)
            .field("api_url", &self.api_url)
            .field("region", &self.region)
            .field("namespace_dynamic", &self.namespace_dynamic)
            .field("namespace_static", &self.namespace_static)
            .field("namespace_item_fallback", &self.namespace_item_fallback)
            .field("locale", &self.locale)
            .field("ruleset_id", &self.ruleset_id)
            .finish()
    }
}

impl BlizzardSettings {
    /// # Errors
    /// Returns an error when the client id or secret is missing or a value is invalid.
    pub fn from_env() -> Result<Self, ConfigError> {
        load_env()
    }

    /// # Errors
    /// Returns an error when the client id or secret is missing or a value is invalid.
    pub fn from_map(map: &HashMap<String, String>) -> Result<Self, ConfigError> {
        load_map(map)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::test_map;

    fn creds() -> HashMap<String, String> {
        test_map(&[("BNET_CLIENT_ID", "id"), ("BNET_CLIENT_SECRET", "s3cr3t")])
    }

    #[test]
    fn blizzard_requires_credentials() {
        assert!(BlizzardSettings::from_map(&HashMap::new()).is_err());
        assert!(BlizzardSettings::from_map(&test_map(&[("BNET_CLIENT_ID", "id")])).is_err());
        assert!(BlizzardSettings::from_map(&test_map(&[("BNET_CLIENT_SECRET", "x")])).is_err());
    }

    #[test]
    fn blizzard_defaults() {
        let b = BlizzardSettings::from_map(&creds()).unwrap();
        assert_eq!(b.oauth_url, "https://oauth.battle.net/token");
        assert_eq!(b.api_url, "https://eu.api.blizzard.com");
        assert_eq!((b.region.as_str(), b.locale.as_str()), ("eu", "en_GB"));
        assert_eq!(b.namespace_dynamic, "dynamic-forever-eu");
        assert_eq!(b.namespace_static, "static-forever-eu");
        assert_eq!(b.namespace_item_fallback, "static-classic1x-eu");
        assert_eq!(b.ruleset_id, 1);
    }

    #[test]
    fn blizzard_ruleset_override_and_invalid() {
        let mut m = creds();
        m.insert("BNET_RULESET_ID".into(), "15".into());
        assert_eq!(BlizzardSettings::from_map(&m).unwrap().ruleset_id, 15);
        m.insert("BNET_RULESET_ID".into(), "pvp".into());
        assert!(BlizzardSettings::from_map(&m).is_err());
    }

    #[test]
    fn the_item_fallback_namespace_can_be_changed_or_switched_off() {
        let mut m = creds();
        m.insert("BNET_NAMESPACE_ITEM_FALLBACK".into(), "static-classic-eu".into());
        assert_eq!(
            BlizzardSettings::from_map(&m).unwrap().namespace_item_fallback,
            "static-classic-eu"
        );
        m.insert("BNET_NAMESPACE_ITEM_FALLBACK".into(), String::new());
        assert_eq!(
            BlizzardSettings::from_map(&m).unwrap().namespace_item_fallback,
            "",
            "empty disables"
        );
    }

    #[test]
    fn blizzard_debug_hides_secret() {
        let b = BlizzardSettings::from_map(&creds()).unwrap();
        let shown = format!("{b:?}");
        assert!(!shown.contains("s3cr3t"));
        assert!(shown.contains("\"***\""));
    }
}
