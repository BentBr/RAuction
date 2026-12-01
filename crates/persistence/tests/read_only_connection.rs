//! `Db::connect_read_only`: every connection of the pool refuses writes at the session level.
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

const WRITE: &str = "CREATE TABLE read_only_probe (id int)";

#[tokio::test]
async fn a_write_through_a_read_only_handle_is_refused_by_postgres() {
    let db = Db::connect_read_only(&url(), &ConnectOptions::default()).await.expect("connect");

    let refused = sqlx::query(WRITE).execute(&*db).await.expect_err("a write must fail");

    let code = refused.as_database_error().and_then(|e| e.code().map(std::borrow::Cow::into_owned));
    assert_eq!(code.as_deref(), Some("25006"), "read_only_sql_transaction: {refused}");
    assert!(!PersistenceError::from(refused).is_unavailable(), "a refused write is not an outage");
}

#[tokio::test]
async fn every_connection_of_the_pool_is_read_only_and_reads_still_work() {
    let db = Db::connect_read_only(&url(), &ConnectOptions::default()).await.expect("connect");

    // Hold several connections at once so the pool has to open more than one.
    let mut held = Vec::new();
    for _ in 0..3 {
        let mut connection = db.acquire().await.expect("acquire");
        let setting: String =
            sqlx::query_scalar("SELECT current_setting('default_transaction_read_only')")
                .fetch_one(&mut *connection)
                .await
                .expect("read the setting");
        assert_eq!(setting, "on", "each new connection starts read-only");
        held.push(connection);
    }
    assert_eq!(held.len(), 3, "three connections were open together");
}

#[tokio::test]
async fn a_read_only_handle_keeps_the_statement_timeout() {
    let options = ConnectOptions { statement_timeout: Some(Duration::from_millis(200)) };
    let db = Db::connect_read_only(&url(), &options).await.expect("connect");

    let slow = sqlx::query("SELECT pg_sleep(3)").execute(&*db).await.expect_err("cancelled");

    assert!(PersistenceError::from(slow).is_timeout(), "the timeout still applies");
    let setting: String =
        sqlx::query_scalar("SELECT current_setting('default_transaction_read_only')")
            .fetch_one(&*db)
            .await
            .expect("read the setting");
    assert_eq!(setting, "on", "and so does read-only");
}

#[tokio::test]
async fn the_ordinary_connection_stays_writable() {
    let db = Db::connect(&url()).await.expect("connect");

    let setting: String =
        sqlx::query_scalar("SELECT current_setting('default_transaction_read_only')")
            .fetch_one(&*db)
            .await
            .expect("read the setting");

    assert_eq!(setting, "off", "the scanner and the migrator are unchanged");
}
