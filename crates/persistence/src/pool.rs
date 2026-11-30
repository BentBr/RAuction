use std::str::FromStr;
use std::time::Duration;

use sqlx::PgPool;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};

use crate::error::PersistenceError;

const MAX_CONNECTIONS: u32 = 10;
const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(5);

/// Open a connection pool to Postgres at `url`.
///
/// # Errors
/// [`PersistenceError::InvalidUrl`] when the URL cannot be parsed (the URL is
/// never echoed, it embeds the password), [`PersistenceError::Sqlx`] when the
/// server cannot be reached.
pub async fn connect(url: &str) -> Result<PgPool, PersistenceError> {
    let options = PgConnectOptions::from_str(url)
        .map_err(|_| PersistenceError::InvalidUrl("not a valid postgres url".to_owned()))?
        .application_name("rauction");
    let pool = PgPoolOptions::new()
        .max_connections(MAX_CONNECTIONS)
        .acquire_timeout(ACQUIRE_TIMEOUT)
        .connect_with(options)
        .await?;
    Ok(pool)
}
