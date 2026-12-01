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
