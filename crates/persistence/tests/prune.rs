#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "test helpers outside #[test] fns: unwrap is the assertion, fixture arithmetic cannot overflow"
)]

mod common;

use common::TestDb;
use rauction_persistence::prune::{Retention, prune};
use sqlx::PgPool;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};

const NOW: OffsetDateTime = datetime!(2026-11-30 12:00 UTC);
const RETENTION: Retention =
    Retention { scans_days: 90, ended_listings_days: 30, item_stats_days: 30 };

fn days_ago(days: i64) -> OffsetDateTime {
    NOW - Duration::days(days)
}

async fn scan(pool: &PgPool, started: OffsetDateTime, modified: OffsetDateTime) -> i64 {
    sqlx::query_scalar!(
        "INSERT INTO scans (house_id, kind, started_at, source_modified_at, status) \
         VALUES (1, 'items', $1, $2, 'ok') RETURNING id",
        started,
        modified,
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn listing(pool: &PgPool, auction: i64, ended_at: Option<OffsetDateTime>) {
    sqlx::query!(
        "INSERT INTO listings (house_id, auction_id, kind, item_id, quantity, unit_price, \
         time_left, first_seen_at, last_seen_at, ended_at, outcome) \
         VALUES (1, $1, 'items', 1, 1, 100, 'LONG', $2, $2, $3, \
                 CASE WHEN $3::timestamptz IS NULL THEN NULL ELSE 'unknown' END)",
        auction,
        days_ago(200),
        ended_at,
    )
    .execute(pool)
    .await
    .unwrap();
}

async fn sale(pool: &PgPool, scan_id: i64, at: OffsetDateTime) {
    sqlx::query!(
        "INSERT INTO sales_est (scan_id, house_id, item_id, quantity, unit_price, at) \
         VALUES ($1, 1, 1, 1, 100, $2)",
        scan_id,
        at,
    )
    .execute(pool)
    .await
    .unwrap();
}

async fn stats(pool: &PgPool, scan_id: i64, item: i32, at: OffsetDateTime) {
    sqlx::query!(
        "INSERT INTO item_stats (scan_id, house_id, item_id, min_price, median_price, quantity, \
         listing_count, at) VALUES ($1, 1, $2, 1, 1, 1, 1, $3)",
        scan_id,
        item,
        at,
    )
    .execute(pool)
    .await
    .unwrap();
}

async fn count(pool: &PgPool, table: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
        .fetch_one(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn prune_deletes_by_the_three_windows_and_keeps_the_rest() {
    let db = TestDb::new().await;
    let old_scan = scan(&db.pool, days_ago(95), days_ago(95)).await;
    let recent_scan = scan(&db.pool, days_ago(20), days_ago(20)).await;
    listing(&db.pool, 1, Some(days_ago(40))).await;
    listing(&db.pool, 2, Some(days_ago(20))).await;
    listing(&db.pool, 3, None).await;
    stats(&db.pool, recent_scan, 1, days_ago(40)).await;
    stats(&db.pool, recent_scan, 2, days_ago(10)).await;
    sale(&db.pool, recent_scan, days_ago(40)).await;
    sale(&db.pool, recent_scan, days_ago(10)).await;
    sale(&db.pool, old_scan, days_ago(10)).await;
    sqlx::query!(
        "INSERT INTO item_daily (house_id, day, item_id, min_price, median_price, avg_quantity) \
         VALUES (1, '2026-01-01', 1, 1, 1, 1)"
    )
    .execute(&db.pool)
    .await
    .unwrap();

    let pruned = prune(&db.pool, NOW, &RETENTION).await.unwrap();

    assert_eq!(count(&db.pool, "scans").await, 1, "scan older than 90 days gone");
    let kept = sqlx::query_scalar!("SELECT id FROM scans").fetch_one(&db.pool).await.unwrap();
    assert_eq!(kept, recent_scan, "the recent scan stays");
    let auctions = sqlx::query_scalar!("SELECT auction_id FROM listings ORDER BY auction_id")
        .fetch_all(&db.pool)
        .await
        .unwrap();
    assert_eq!(auctions, vec![2, 3], "old ended listing gone, recent ended and active kept");
    assert_eq!(count(&db.pool, "item_stats").await, 1, "old stats gone");
    assert_eq!(count(&db.pool, "sales_est").await, 1, "old sale gone, scan cascade took the other");
    assert_eq!(count(&db.pool, "item_daily").await, 1, "daily rows are kept for ever");
    assert_eq!(pruned.scans, 1, "scan count");
    assert_eq!(pruned.listings, 1, "listing count");
    assert_eq!(pruned.item_stats, 1, "stats count");
    assert_eq!(pruned.sales_est, 1, "sales count (the cascaded one is not counted)");
    db.teardown().await;
}

#[tokio::test]
async fn prune_is_a_no_op_on_an_empty_database_and_repeatable() {
    let db = TestDb::new().await;
    let first = prune(&db.pool, NOW, &RETENTION).await.unwrap();
    let again = prune(&db.pool, NOW, &RETENTION).await.unwrap();
    assert_eq!(first, again, "nothing to delete twice");
    assert_eq!(first.scans + first.listings + first.item_stats + first.sales_est, 0, "all zero");
    db.teardown().await;
}

#[tokio::test]
async fn prune_keeps_rows_exactly_on_the_boundary() {
    let db = TestDb::new().await;
    let on_edge = scan(&db.pool, days_ago(90), days_ago(90)).await;
    listing(&db.pool, 1, Some(days_ago(30))).await;
    stats(&db.pool, on_edge, 1, days_ago(30)).await;

    prune(&db.pool, NOW, &RETENTION).await.unwrap();

    assert_eq!(count(&db.pool, "scans").await, 1, "scan on the edge stays");
    assert_eq!(count(&db.pool, "listings").await, 1, "listing on the edge stays");
    assert_eq!(count(&db.pool, "item_stats").await, 1, "stats on the edge stay");
    db.teardown().await;
}
