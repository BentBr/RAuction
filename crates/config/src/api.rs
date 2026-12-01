//! HTTP API settings.

use std::collections::HashMap;

use serde::Deserialize;

use crate::common::{ConfigError, load_env, load_map};

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct ApiSettings {
    #[serde(rename = "api_bind", default = "default_bind")]
    pub bind: String,
    /// Comma separated origins allowed to call the API from a browser
    /// (`API_CORS_ORIGINS`); empty allows none. Only for local development: in
    /// production the frontend is served from the same origin.
    #[serde(rename = "api_cors_origins", default)]
    pub cors_origins: String,
    /// Milliseconds after which the database cancels a statement of the API
    /// (`API_DB_STATEMENT_TIMEOUT_MS`, 1 to 600000), so a slow query cannot hold a
    /// pooled connection indefinitely; the request then answers 503.
    #[serde(rename = "api_db_statement_timeout_ms", default = "default_statement_timeout_ms")]
    pub db_statement_timeout_ms: u64,
    /// The scanner's fallback interval in seconds (`SCAN_INTERVAL_SECONDS`, above 0), the same
    /// variable the scanner reads. The health endpoint calls the scanner dead when no market was
    /// checked for twice this long.
    #[serde(rename = "scan_interval_seconds", default = "default_scan_interval_seconds")]
    pub scan_interval_seconds: u64,
    /// The expected time between two publications of one endpoint in seconds
    /// (`SCAN_EXPECTED_PERIOD_SECONDS`, above 0), the scanner's own variable: the API adds it to
    /// the last publication to say when the next one is expected.
    #[serde(rename = "scan_expected_period_seconds", default = "default_expected_period_seconds")]
    pub expected_period_seconds: u64,
}

/// The largest accepted statement timeout: ten minutes.
const MAX_STATEMENT_TIMEOUT_MS: u64 = 600_000;

const fn default_statement_timeout_ms() -> u64 {
    5000
}

const fn default_scan_interval_seconds() -> u64 {
    600
}

const fn default_expected_period_seconds() -> u64 {
    3600
}

fn default_bind() -> String {
    "0.0.0.0:8080".to_owned()
}

impl ApiSettings {
    /// # Errors
    /// Returns an error when a variable cannot be read or an origin is not a
    /// plain `http(s)://host[:port]` origin.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::validated(load_env()?)
    }

    /// # Errors
    /// Returns an error when a variable cannot be read or an origin is not a
    /// plain `http(s)://host[:port]` origin.
    pub fn from_map(map: &HashMap<String, String>) -> Result<Self, ConfigError> {
        Self::validated(load_map(map)?)
    }

    /// The allowed origins, trimmed, without empty entries.
    #[must_use]
    pub fn cors_origin_list(&self) -> Vec<String> {
        self.cors_origins
            .split(',')
            .map(str::trim)
            .filter(|origin| !origin.is_empty())
            .map(str::to_owned)
            .collect()
    }

    fn validated(self) -> Result<Self, ConfigError> {
        if !(1..=MAX_STATEMENT_TIMEOUT_MS).contains(&self.db_statement_timeout_ms) {
            return Err(ConfigError::Validation(format!(
                "API_DB_STATEMENT_TIMEOUT_MS must be between 1 and {MAX_STATEMENT_TIMEOUT_MS}"
            )));
        }
        if self.scan_interval_seconds == 0 {
            return Err(ConfigError::Validation(
                "SCAN_INTERVAL_SECONDS must be greater than 0".to_owned(),
            ));
        }
        if self.expected_period_seconds == 0 {
            return Err(ConfigError::Validation(
                "SCAN_EXPECTED_PERIOD_SECONDS must be greater than 0".to_owned(),
            ));
        }
        for origin in self.cors_origin_list() {
            let host = origin.strip_prefix("http://").or_else(|| origin.strip_prefix("https://"));
            let plain =
                host.is_some_and(|h| !h.is_empty() && !h.contains(['/', '*', ' ', '?', '#', '@']));
            if !plain {
                return Err(ConfigError::Validation(format!(
                    "API_CORS_ORIGINS entry `{origin}` must look like http://host[:port]"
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
    fn bind_defaults() {
        assert_eq!(ApiSettings::from_map(&HashMap::new()).unwrap().bind, "0.0.0.0:8080");
    }

    #[test]
    fn bind_override() {
        let m = test_map(&[("API_BIND", "127.0.0.1:9000")]);
        assert_eq!(ApiSettings::from_map(&m).unwrap().bind, "127.0.0.1:9000");
    }

    #[test]
    fn the_statement_timeout_defaults_to_five_seconds_and_can_be_set() {
        assert_eq!(ApiSettings::from_map(&HashMap::new()).unwrap().db_statement_timeout_ms, 5000);
        let m = test_map(&[("API_DB_STATEMENT_TIMEOUT_MS", "250")]);
        assert_eq!(ApiSettings::from_map(&m).unwrap().db_statement_timeout_ms, 250);
    }

    #[test]
    fn a_statement_timeout_of_zero_or_above_ten_minutes_is_rejected() {
        for bad in ["0", "600001", "-5", "soon"] {
            let m = test_map(&[("API_DB_STATEMENT_TIMEOUT_MS", bad)]);
            assert!(ApiSettings::from_map(&m).is_err(), "{bad} accepted");
        }
        let edge = test_map(&[("API_DB_STATEMENT_TIMEOUT_MS", "600000")]);
        assert!(ApiSettings::from_map(&edge).is_ok(), "ten minutes is the limit");
    }

    #[test]
    fn the_scan_interval_defaults_to_ten_minutes_and_must_be_above_zero() {
        assert_eq!(ApiSettings::from_map(&HashMap::new()).unwrap().scan_interval_seconds, 600);
        let set = test_map(&[("SCAN_INTERVAL_SECONDS", "120")]);
        assert_eq!(ApiSettings::from_map(&set).unwrap().scan_interval_seconds, 120, "override");
        for bad in ["0", "-1", "soon"] {
            let rejected = test_map(&[("SCAN_INTERVAL_SECONDS", bad)]);
            assert!(ApiSettings::from_map(&rejected).is_err(), "{bad} accepted");
        }
    }

    #[test]
    fn the_expected_period_defaults_to_an_hour_and_must_be_above_zero() {
        let default = ApiSettings::from_map(&HashMap::new()).unwrap();
        assert_eq!(default.expected_period_seconds, 3600, "default");
        let set = test_map(&[("SCAN_EXPECTED_PERIOD_SECONDS", "1800")]);
        assert_eq!(ApiSettings::from_map(&set).unwrap().expected_period_seconds, 1800, "override");
        for bad in ["0", "-1", "hourly"] {
            let rejected = test_map(&[("SCAN_EXPECTED_PERIOD_SECONDS", bad)]);
            assert!(ApiSettings::from_map(&rejected).is_err(), "{bad} accepted");
        }
    }

    #[test]
    fn no_origin_is_allowed_by_default() {
        let s = ApiSettings::from_map(&HashMap::new()).unwrap();
        assert!(s.cors_origin_list().is_empty(), "default is none");
        let blank = test_map(&[("API_CORS_ORIGINS", " , ")]);
        assert!(ApiSettings::from_map(&blank).unwrap().cors_origin_list().is_empty());
    }

    #[test]
    fn origins_are_split_and_trimmed() {
        let m = test_map(&[("API_CORS_ORIGINS", "http://rauction.docker, http://localhost:5173")]);
        assert_eq!(
            ApiSettings::from_map(&m).unwrap().cors_origin_list(),
            vec!["http://rauction.docker".to_owned(), "http://localhost:5173".to_owned()]
        );
    }

    #[test]
    fn wildcards_and_paths_are_rejected() {
        for bad in ["*", "http://*", "rauction.docker", "http://a.docker/path", "http://"] {
            let m = test_map(&[("API_CORS_ORIGINS", bad)]);
            assert!(
                matches!(ApiSettings::from_map(&m), Err(ConfigError::Validation(_))),
                "{bad} accepted"
            );
        }
    }
}
