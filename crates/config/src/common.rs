//! Shared loading helpers, the error type and the database settings.

use std::collections::HashMap;

use serde::Deserialize;
use serde::de::DeserializeOwned;

/// Basis points in one whole (100 %).
pub const BPS_MAX: u32 = 10_000;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ConfigError {
    #[error("missing or invalid env var: {0}")]
    Env(String),
    #[error("validation: {0}")]
    Validation(String),
}

/// Deserialise `T` from an explicit map of environment-style entries.
///
/// Keys are matched case-insensitively (envy lowercases them), so `T` names its
/// fields after the lowercase variable name via `#[serde(rename = "…")]`.
pub(crate) fn load_map<T: DeserializeOwned>(
    map: &HashMap<String, String>,
) -> Result<T, ConfigError> {
    envy::from_iter(map.iter().map(|(k, v)| (k.clone(), v.clone())))
        .map_err(|e| ConfigError::Env(e.to_string()))
}

/// Deserialise `T` from the process environment.
pub(crate) fn load_env<T: DeserializeOwned>() -> Result<T, ConfigError> {
    envy::from_env().map_err(|e| ConfigError::Env(e.to_string()))
}

pub(crate) fn require_positive(name: &str, value: u64) -> Result<(), ConfigError> {
    if value == 0 {
        return Err(ConfigError::Validation(format!("{name} must be greater than 0")));
    }
    Ok(())
}

pub(crate) fn require_bps(name: &str, value: u32) -> Result<(), ConfigError> {
    if value > BPS_MAX {
        return Err(ConfigError::Validation(format!("{name} must be at most {BPS_MAX}")));
    }
    Ok(())
}

/// Postgres connection settings.
#[derive(Clone, Deserialize, PartialEq, Eq)]
pub struct DatabaseSettings {
    #[serde(rename = "database_url")]
    pub url: String,
}

impl std::fmt::Debug for DatabaseSettings {
    // The URL embeds the password, so it never reaches logs.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DatabaseSettings").field("url", &"***").finish()
    }
}

impl DatabaseSettings {
    /// # Errors
    /// Returns an error when `DATABASE_URL` is missing.
    pub fn from_env() -> Result<Self, ConfigError> {
        load_env()
    }

    /// # Errors
    /// Returns an error when `DATABASE_URL` is missing.
    pub fn from_map(map: &HashMap<String, String>) -> Result<Self, ConfigError> {
        load_map(map)
    }
}

#[cfg(test)]
pub(crate) fn test_map(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn database_url_is_read() {
        let m = test_map(&[("DATABASE_URL", "postgres://u:p@h:5432/d")]);
        assert_eq!(DatabaseSettings::from_map(&m).unwrap().url, "postgres://u:p@h:5432/d");
    }

    #[test]
    fn database_debug_hides_url() {
        let m = test_map(&[("DATABASE_URL", "postgres://u:hunter2@h:5432/d")]);
        let shown = format!("{:?}", DatabaseSettings::from_map(&m).unwrap());
        assert!(!shown.contains("hunter2"));
        assert!(shown.contains("\"***\""));
    }

    #[test]
    fn database_url_is_required() {
        assert!(matches!(DatabaseSettings::from_map(&HashMap::new()), Err(ConfigError::Env(_))));
    }

    #[test]
    fn bps_boundary() {
        assert!(require_bps("x", BPS_MAX).is_ok());
        assert!(require_bps("x", BPS_MAX + 1).is_err());
    }

    #[test]
    fn positive_rejects_zero() {
        assert!(require_positive("x", 1).is_ok());
        assert!(require_positive("x", 0).is_err());
    }
}
