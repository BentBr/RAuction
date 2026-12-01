//! Holding a table and a connection with a short statement timeout, to make a query slow.
#![expect(
    clippy::unwrap_used,
    unreachable_pub,
    reason = "test helpers outside #[test] fns: unwrap is the assertion; pub items sit in a private test module"
)]

use std::time::Duration;

use rauction_persistence::{ConnectOptions, Db};
use sqlx::{ConnectOptions as _, Postgres, Transaction};

use crate::common::TestDb;

/// A transaction that holds an exclusive lock on `markets`; roll it back to release.
pub async fn lock_markets(db: &TestDb) -> Transaction<'static, Postgres> {
    let mut tx = db.pool.begin().await.unwrap();
    sqlx::query("LOCK TABLE markets IN ACCESS EXCLUSIVE MODE").execute(&mut *tx).await.unwrap();
    tx
}

/// A second, read-only handle to the test database whose statements time out after `millis`.
pub async fn with_statement_timeout(db: &TestDb, millis: u64) -> Db {
    let options = ConnectOptions { statement_timeout: Some(Duration::from_millis(millis)) };
    let url = db.pool.connect_options().to_url_lossy();
    Db::connect_read_only(url.as_str(), &options).await.unwrap()
}
