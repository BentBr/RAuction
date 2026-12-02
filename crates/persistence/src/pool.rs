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

/// Open a connection pool to Postgres at `url`. Its connections run without JIT compilation.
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
    open(url, options, false).await
}

/// [`connect_with`] where every connection of the pool starts with
/// `default_transaction_read_only = on`, so Postgres refuses a write through it (SQLSTATE
/// 25006) even when the role may write.
///
/// # Errors
/// As [`connect`].
pub async fn connect_read_only(
    url: &str,
    options: &ConnectOptions,
) -> Result<PgPool, PersistenceError> {
    open(url, options, true).await
}

async fn open(
    url: &str,
    options: &ConnectOptions,
    read_only: bool,
) -> Result<PgPool, PersistenceError> {
    let mut connection = PgConnectOptions::from_str(url)
        .map_err(|_| PersistenceError::InvalidUrl("not a valid postgres url".to_owned()))?
        .application_name("rauction");
    // Session settings go with the startup packet, so every connection the pool opens has them.
    // Every statement here is short; compiling one costs more than it saves, and the planner
    // turns compilation on by estimated cost alone.
    let mut settings: Vec<(&str, String)> = vec![("jit", "off".to_owned())];
    if let Some(limit) = options.statement_timeout {
        settings.push(("statement_timeout", limit.as_millis().to_string()));
    }
    if read_only {
        settings.push(("default_transaction_read_only", "on".to_owned()));
    }
    connection = connection.options(settings);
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

    /// [`connect_read_only`], wrapped: the handle of a process that only reads (the API).
    ///
    /// # Errors
    /// As [`connect`].
    pub async fn connect_read_only(
        url: &str,
        options: &ConnectOptions,
    ) -> Result<Self, PersistenceError> {
        connect_read_only(url, options).await.map(Self::from)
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
