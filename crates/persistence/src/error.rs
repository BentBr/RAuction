use std::fmt;

use thiserror::Error;

/// The region and ruleset an installation serves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallationKey {
    pub region: String,
    pub ruleset_id: i32,
}

impl fmt::Display for InstallationKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ruleset {}", self.region, self.ruleset_id)
    }
}

#[derive(Debug, Error)]
pub enum PersistenceError {
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("{0} does not fit its database column")]
    OutOfRange(&'static str),
    #[error("invalid database url: {0}")]
    InvalidUrl(String),
    #[error("this database belongs to {stored}, but the configuration says {configured}")]
    InstallationMismatch { stored: InstallationKey, configured: InstallationKey },
}
