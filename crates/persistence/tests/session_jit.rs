//! Every pooled connection runs without JIT compilation.
#![expect(
    clippy::disallowed_methods,
    clippy::expect_used,
    reason = "the test connects to the database named in DATABASE_URL, like the shared harness"
)]

use std::time::Duration;

use rauction_persistence::{ConnectOptions, Db};

fn url() -> String {
    std::env::var("DATABASE_URL")
        .expect("DATABASE_URL must be set; run via ./scripts/cargo-in-network.sh")
}

async fn jit(db: &Db) -> String {
    sqlx::query_scalar("SHOW jit").fetch_one(&**db).await.expect("show jit")
}

#[tokio::test]
async fn jit_is_off_on_a_plain_connection() {
    let db = Db::connect(&url()).await.expect("connect");

    assert_eq!(jit(&db).await, "off");
}

#[tokio::test]
async fn jit_is_off_next_to_the_other_session_settings() {
    let options = ConnectOptions { statement_timeout: Some(Duration::from_secs(5)) };
    let db = Db::connect_read_only(&url(), &options).await.expect("connect");

    assert_eq!(jit(&db).await, "off");
    let timeout: String =
        sqlx::query_scalar("SHOW statement_timeout").fetch_one(&*db).await.expect("show");
    assert_eq!(timeout, "5s", "the timeout still applies");
    let read_only: String = sqlx::query_scalar("SHOW default_transaction_read_only")
        .fetch_one(&*db)
        .await
        .expect("show");
    assert_eq!(read_only, "on", "and so does read only");
}
