//! The statement timeout of a connection option and how a timed-out query is classified.
#![expect(
    clippy::disallowed_methods,
    clippy::expect_used,
    reason = "the test connects to the database named in DATABASE_URL, like the shared harness"
)]

use std::time::Duration;

use rauction_persistence::{ConnectOptions, Db, PersistenceError};

fn url() -> String {
    std::env::var("DATABASE_URL")
        .expect("DATABASE_URL must be set; run via ./scripts/cargo-in-network.sh")
}

#[tokio::test]
async fn a_query_over_the_statement_timeout_is_cancelled_and_counts_as_unavailable() {
    let options = ConnectOptions { statement_timeout: Some(Duration::from_millis(200)) };
    let db = Db::connect_with(&url(), &options).await.expect("connect");

    let slow = sqlx::query("SELECT pg_sleep(3)").execute(&*db).await.expect_err("cancelled");

    let slow = PersistenceError::from(slow);
    assert!(slow.is_unavailable(), "a timeout is not an internal fault");
    assert!(slow.is_timeout(), "and it is reported as a timeout, not as unreachable");
    let fast = sqlx::query("SELECT 1").execute(&*db).await;
    assert!(fast.is_ok(), "the connection serves the next query: {fast:?}");
}

#[tokio::test]
async fn without_a_timeout_a_slower_query_finishes() {
    let db = Db::connect_with(&url(), &ConnectOptions::default()).await.expect("connect");

    let outcome = sqlx::query("SELECT pg_sleep(0.3)").execute(&*db).await;

    assert!(outcome.is_ok(), "no timeout by default: {outcome:?}");
}

#[test]
fn only_connection_level_failures_are_unavailable() {
    for (error, unavailable) in [
        (sqlx::Error::PoolTimedOut, true),
        (sqlx::Error::PoolClosed, true),
        (sqlx::Error::Io(std::io::Error::other("connection refused")), true),
        (sqlx::Error::RowNotFound, false),
        (sqlx::Error::ColumnNotFound("x".to_owned()), false),
    ] {
        let text = format!("{error:?}");
        assert_eq!(PersistenceError::from(error).is_unavailable(), unavailable, "{text}");
    }
    assert!(!PersistenceError::OutOfRange("x").is_unavailable(), "other kinds are internal");
}

#[test]
fn a_pool_timeout_is_a_timeout_and_a_closed_pool_is_not() {
    assert!(PersistenceError::from(sqlx::Error::PoolTimedOut).is_timeout(), "pool timeout");
    assert!(!PersistenceError::from(sqlx::Error::PoolClosed).is_timeout(), "closed pool");
    assert!(!PersistenceError::OutOfRange("x").is_timeout(), "other kinds");
}
