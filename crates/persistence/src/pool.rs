use std::ops::Deref;
use std::str::FromStr;
use std::time::Duration;

use sqlx::PgPool;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};

use crate::error::PersistenceError;

const MAX_CONNECTIONS: u32 = 10;
const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(5);

/// How a pool is opened beyond the URL.
#[derive(Debug, Clone, Copy, Default)]
pub struct ConnectOptions {
    /// Cancel any statement that runs longer than this (Postgres `statement_timeout`), so a
    /// slow query cannot hold a pooled connection indefinitely. `None` sets no limit.
    pub statement_timeout: Option<Duration>,
}

/// Open a connection pool to Postgres at `url`.
///
/// # Errors
/// [`PersistenceError::InvalidUrl`] when the URL cannot be parsed (the URL is
/// never echoed, it embeds the password), [`PersistenceError::Sqlx`] when the
/// server cannot be reached.
pub async fn connect(url: &str) -> Result<PgPool, PersistenceError> {
    connect_with(url, &ConnectOptions::default()).await
}

/// [`connect`] with `options`.
///
/// # Errors
/// As [`connect`].
pub async fn connect_with(url: &str, options: &ConnectOptions) -> Result<PgPool, PersistenceError> {
    let mut connection = PgConnectOptions::from_str(url)
        .map_err(|_| PersistenceError::InvalidUrl("not a valid postgres url".to_owned()))?
        .application_name("rauction");
    if let Some(limit) = options.statement_timeout {
        connection = connection.options([("statement_timeout", limit.as_millis().to_string())]);
    }
    let pool = PgPoolOptions::new()
        .max_connections(MAX_CONNECTIONS)
        .acquire_timeout(ACQUIRE_TIMEOUT)
        .connect_with(connection)
        .await?;
    Ok(pool)
}

/// The connection pool as this crate hands it to binaries.
///
/// Binaries that may not depend on sqlx (the scanner, the API) hold a `Db` and
/// pass `&db` to the repository functions: it derefs to the pool they take.
/// [`connect`] stays for callers that need the raw pool (the migrator, tests).
#[derive(Debug, Clone)]
pub struct Db {
    pool: PgPool,
}

impl Db {
    /// [`connect`], wrapped.
    ///
    /// # Errors
    /// As [`connect`].
    pub async fn connect(url: &str) -> Result<Self, PersistenceError> {
        connect(url).await.map(Self::from)
    }

    /// [`connect_with`], wrapped.
    ///
    /// # Errors
    /// As [`connect`].
    pub async fn connect_with(
        url: &str,
        options: &ConnectOptions,
    ) -> Result<Self, PersistenceError> {
        connect_with(url, options).await.map(Self::from)
    }
}

impl From<PgPool> for Db {
    fn from(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl Deref for Db {
    type Target = PgPool;

    fn deref(&self) -> &PgPool {
        &self.pool
    }
}
