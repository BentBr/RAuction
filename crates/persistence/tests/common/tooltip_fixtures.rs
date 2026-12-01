//! Shared by the tooltip tests: a stored row written by hand, as an older version or a bad
//! write would have left it.
#![expect(
    clippy::unwrap_used,
    unreachable_pub,
    reason = "test helper: pub items sit in a private test module, unwrap is the assertion"
)]

use time::OffsetDateTime;

use crate::common::TestDb;

/// Insert a tooltip row with the given source column, JSON body text and shape version.
pub async fn raw_tooltip_row(
    db: &TestDb,
    item: i32,
    source: &str,
    body: &str,
    shape: i16,
    fetched_at: OffsetDateTime,
) {
    sqlx::query!(
        "INSERT INTO item_tooltips (item_id, source, body, fetched_at, shape) \
         VALUES ($1, $2, $3::text::jsonb, $4, $5)",
        item,
        source,
        body,
        fetched_at,
        shape,
    )
    .execute(&db.pool)
    .await
    .unwrap();
}
