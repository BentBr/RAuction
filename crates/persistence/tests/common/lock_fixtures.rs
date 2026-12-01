//! Holding a table and a connection with a short statement timeout, to make a query slow.
#![expect(
    clippy::unwrap_used,
    unreachable_pub,
    reason = "test helpers outside #[test] fns: unwrap is the assertion; pub items sit in a private test module"
)]

use rauction_persistence::Db;
use sqlx::{Postgres, Transaction};

use crate::common::TestDb;

/// A transaction that holds an exclusive lock on `markets`; roll it back to release.
pub async fn lock_markets(db: &TestDb) -> Transaction<'static, Postgres> {
    let mut tx = db.pool.begin().await.unwrap();
    sqlx::query("LOCK TABLE markets IN ACCESS EXCLUSIVE MODE").execute(&mut *tx).await.unwrap();
    tx
}

/// A second handle to the test database whose statements time out after `millis`.
pub async fn with_statement_timeout(db: &TestDb, millis: u64) -> Db {
    let options =
        (*db.pool.connect_options()).clone().options([("statement_timeout", millis.to_string())]);
    Db::from(sqlx::postgres::PgPoolOptions::new().connect_with(options).await.unwrap())
}
