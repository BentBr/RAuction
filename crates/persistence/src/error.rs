//! The crate's error and the reading of stored value sets.
#![expect(
    clippy::redundant_pub_crate,
    reason = "the unreachable_pub lint forbids a bare pub in a private module, so pub(crate) is the only fit"
)]

use std::str::FromStr;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum PersistenceError {
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("a stored document does not match its type: {0}")]
    Json(#[from] serde_json::Error),
    #[error("the stored {column} `{text}` is outside its value set")]
    UnknownStored { column: &'static str, text: String },
    #[error("{0} does not fit its database column")]
    OutOfRange(&'static str),
    #[error("invalid database url: {0}")]
    InvalidUrl(String),
    #[error("this database belongs to region {stored}, but the configuration says {configured}")]
    InstallationMismatch { stored: String, configured: String },
}

impl PersistenceError {
    /// Whether the database could not be reached or did not answer in time
    /// (pool exhausted or closed, connection lost, statement timeout, server shutting
    /// down or out of connections) as opposed to a fault in a query or its data.
    #[must_use]
    pub fn is_unavailable(&self) -> bool {
        match self {
            Self::Sqlx(error) => sqlx_unavailable(error),
            Self::Json(_)
            | Self::UnknownStored { .. }
            | Self::OutOfRange(_)
            | Self::InvalidUrl(_)
            | Self::InstallationMismatch { .. } => false,
        }
    }
}

impl PersistenceError {
    /// Whether the database did not answer in time (a pool that gave no connection in time or a
    /// statement cancelled by the statement timeout), as opposed to being unreachable.
    #[must_use]
    pub fn is_timeout(&self) -> bool {
        match self {
            Self::Sqlx(sqlx::Error::PoolTimedOut) => true,
            Self::Sqlx(sqlx::Error::Database(database)) => {
                database.code().is_some_and(|code| code == "57014")
            }
            Self::Sqlx(_)
            | Self::Json(_)
            | Self::UnknownStored { .. }
            | Self::OutOfRange(_)
            | Self::InvalidUrl(_)
            | Self::InstallationMismatch { .. } => false,
        }
    }
}

/// The member of a fixed value set that the text of `column` names.
///
/// # Errors
/// [`PersistenceError::UnknownStored`] for text outside the set; a stored value is never
/// dropped or defaulted.
pub(crate) fn stored<T: FromStr>(column: &'static str, text: &str) -> Result<T, PersistenceError> {
    text.parse().map_err(|_| PersistenceError::UnknownStored { column, text: text.to_owned() })
}

/// [`stored`] for a nullable column.
pub(crate) fn stored_opt<T: FromStr>(
    column: &'static str,
    text: Option<&str>,
) -> Result<Option<T>, PersistenceError> {
    text.map(|text| stored(column, text)).transpose()
}

/// Postgres error classes that mean "try again later": 57 (operator intervention, such as
/// `57014` query cancelled by the statement timeout), 08 (connection exception) and `53300`
/// (too many connections).
fn sqlx_unavailable(error: &sqlx::Error) -> bool {
    match error {
        sqlx::Error::PoolTimedOut | sqlx::Error::PoolClosed | sqlx::Error::Io(_) => true,
        sqlx::Error::Database(database) => database.code().is_some_and(|code| {
            code.starts_with("57") || code.starts_with("08") || code == "53300"
        }),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use rauction_domain::{Faction, ScanStatus};

    use super::*;

    #[test]
    fn stored_text_reads_as_its_member_and_unknown_text_is_an_error() {
        assert_eq!(stored::<ScanStatus>("scans.status", "ok").unwrap(), ScanStatus::Ok, "member");
        let error = stored::<ScanStatus>("scans.status", "done").unwrap_err();
        assert_eq!(
            error.to_string(),
            "the stored scans.status `done` is outside its value set",
            "names the column and the text"
        );
        assert!(!error.is_unavailable() && !error.is_timeout(), "a data fault, not an outage");
    }

    #[test]
    fn a_null_column_stays_none_and_unknown_text_is_still_an_error() {
        assert_eq!(stored_opt::<Faction>("markets.faction", None).unwrap(), None, "null");
        assert_eq!(
            stored_opt::<Faction>("markets.faction", Some("horde")).unwrap(),
            Some(Faction::Horde),
            "member"
        );
        assert!(stored_opt::<Faction>("markets.faction", Some("pirate")).is_err(), "unknown");
    }
}
