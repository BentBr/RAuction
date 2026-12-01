use thiserror::Error;

#[derive(Debug, Error)]
pub enum PersistenceError {
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("a stored document does not match its type: {0}")]
    Json(#[from] serde_json::Error),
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
            | Self::OutOfRange(_)
            | Self::InvalidUrl(_)
            | Self::InstallationMismatch { .. } => false,
        }
    }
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
