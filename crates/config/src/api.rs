//! HTTP API settings.

use std::collections::HashMap;

use serde::Deserialize;

use crate::common::{ConfigError, load_env, load_map};

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct ApiSettings {
    #[serde(rename = "api_bind", default = "default_bind")]
    pub bind: String,
}

fn default_bind() -> String {
    "0.0.0.0:8080".to_owned()
}

impl ApiSettings {
    /// # Errors
    /// Returns an error when `API_BIND` cannot be read.
    pub fn from_env() -> Result<Self, ConfigError> {
        load_env()
    }

    /// # Errors
    /// Returns an error when `API_BIND` cannot be read.
    pub fn from_map(map: &HashMap<String, String>) -> Result<Self, ConfigError> {
        load_map(map)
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
}
