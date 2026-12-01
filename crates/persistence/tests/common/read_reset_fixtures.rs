//! Wiping stored statistics between two requests of a test.
#![expect(
    clippy::unwrap_used,
    unreachable_pub,
    reason = "test helpers outside #[test] fns: unwrap is the assertion; pub items sit in a private test module"
)]

use crate::common::TestDb;

/// Remove every `item_daily` row.
pub async fn clear_daily(db: &TestDb) {
    sqlx::query!("DELETE FROM item_daily").execute(&db.pool).await.unwrap();
}
