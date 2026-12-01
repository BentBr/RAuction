//! The scanner's settings and their mapping onto the crates it drives.

use rauction_blizzard::BlizzardConfig;
use rauction_config::{
    BlizzardSettings, ConfigError, DatabaseSettings, InstallationSettings, ScanSettings,
};
use rauction_domain::{HouseSet, Schedule};

use crate::error::ScannerError;

/// Everything the scanner reads from the environment.
#[derive(Debug, Clone)]
pub struct Settings {
    pub database: DatabaseSettings,
    pub blizzard: BlizzardSettings,
    /// The region and the house sets to scan.
    pub installation: InstallationSettings,
    pub scan: ScanSettings,
}

impl Settings {
    /// # Errors
    /// [`ConfigError`] for a missing or invalid variable.
    pub fn from_env() -> Result<Self, ConfigError> {
        Ok(Self {
            database: DatabaseSettings::from_env()?,
            blizzard: BlizzardSettings::from_env()?,
            installation: InstallationSettings::from_env()?,
            scan: ScanSettings::from_env()?,
        })
    }
}

/// The Blizzard client's configuration for these settings.
#[must_use]
pub fn blizzard_config(settings: &BlizzardSettings) -> BlizzardConfig {
    BlizzardConfig {
        client_id: settings.client_id.clone(),
        client_secret: settings.client_secret.clone(),
        oauth_url: settings.oauth_url.clone(),
        api_url: settings.api_url.clone(),
        namespace_dynamic: settings.namespace_dynamic.clone(),
        namespace_static: settings.namespace_static.clone(),
        namespace_item_fallback: settings.namespace_item_fallback.clone(),
        locale: settings.locale.clone(),
        ruleset_id: settings.ruleset_id,
    }
}

/// The configured house sets, in configuration order.
#[must_use]
pub fn house_sets(settings: &InstallationSettings) -> Vec<HouseSet> {
    settings.house_sets.iter().map(|s| HouseSet::from_ids(&s.key, s.houses())).collect()
}

/// The scan cadence for these settings.
///
/// # Errors
/// [`ScannerError::Setting`] when a value does not fit the schedule's `i64` seconds.
pub fn schedule(settings: &ScanSettings) -> Result<Schedule, ScannerError> {
    let secs = |value: u64, name: &'static str| {
        i64::try_from(value).map_err(|_| ScannerError::Setting(name))
    };
    Ok(Schedule {
        period_secs: secs(settings.expected_period_seconds, "SCAN_EXPECTED_PERIOD_SECONDS")?,
        window_secs: secs(settings.window_seconds, "SCAN_WINDOW_SECONDS")?,
        retry_secs: secs(settings.retry_seconds, "SCAN_RETRY_SECONDS")?,
        interval_secs: secs(settings.interval_seconds, "SCAN_INTERVAL_SECONDS")?,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn map(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect()
    }

    #[test]
    fn blizzard_settings_map_field_for_field_without_leaking_the_secret() {
        let settings = BlizzardSettings::from_map(&map(&[
            ("BNET_CLIENT_ID", "id"),
            ("BNET_CLIENT_SECRET", "s3cr3t"),
            ("BNET_RULESET_ID", "15"),
            ("BNET_LOCALE", "de_DE"),
        ]))
        .unwrap();

        let config = blizzard_config(&settings);

        assert_eq!(config.client_id, "id", "id");
        assert_eq!(config.client_secret, "s3cr3t", "secret is passed on");
        assert_eq!(config.ruleset_id, 15, "ruleset");
        assert_eq!(config.locale, "de_DE", "locale");
        assert_eq!(config.namespace_dynamic, "dynamic-forever-eu", "dynamic namespace");
        assert_eq!(config.namespace_static, "static-forever-eu", "static namespace");
        assert_eq!(
            config.namespace_item_fallback, "static-classic1x-eu",
            "item fallback namespace"
        );
        assert!(!format!("{config:?}").contains("s3cr3t"), "debug output hides the secret");
    }

    #[test]
    fn house_sets_map_in_configuration_order() {
        let installation =
            InstallationSettings::from_map(&map(&[("BNET_HOUSE_SETS", "normal:4,5,6;pvp:1,2,3")]))
                .unwrap();

        let sets = house_sets(&installation);

        let keys: Vec<(&str, i32, i32, i32)> =
            sets.iter().map(|s| (s.key.as_str(), s.alliance.0, s.horde.0, s.neutral.0)).collect();
        assert_eq!(keys, vec![("normal", 4, 5, 6), ("pvp", 1, 2, 3)], "alliance, horde, neutral");
    }

    #[test]
    fn schedule_maps_the_four_cadence_values() {
        let scan = ScanSettings::from_map(&map(&[
            ("SCAN_INTERVAL_SECONDS", "300"),
            ("SCAN_EXPECTED_PERIOD_SECONDS", "1800"),
            ("SCAN_WINDOW_SECONDS", "120"),
            ("SCAN_RETRY_SECONDS", "30"),
        ]))
        .unwrap();

        let s = schedule(&scan).unwrap();

        assert_eq!(
            (s.period_secs, s.window_secs, s.retry_secs, s.interval_secs),
            (1800, 120, 30, 300),
            "period, window, retry, interval"
        );
    }

    #[test]
    fn a_value_beyond_i64_is_a_setting_error() {
        let mut scan = ScanSettings::from_map(&HashMap::new()).unwrap();
        scan.expected_period_seconds = u64::MAX;
        assert!(matches!(schedule(&scan), Err(ScannerError::Setting(_))), "too large");
    }
}
