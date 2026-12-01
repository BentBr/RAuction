//! The newest successful scan of a house and kind keeps its statistics.
#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "test helpers outside #[test] fns: unwrap is the assertion, fixture arithmetic cannot overflow"
)]

mod common;

use common::TestDb;
use rauction_persistence::prune::{Retention, prune_batch};
use sqlx::PgPool;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};

const NOW: OffsetDateTime = datetime!(2026-11-30 12:00 UTC);
const ALL: i64 = 10_000;

fn days_ago(days: i64) -> OffsetDateTime {
    NOW - Duration::days(days)
}

/// `rows` statistics rows of one scan, all stamped `at`.
async fn bulk_stats(pool: &PgPool, scan_id: i64, rows: i32, at: OffsetDateTime) {
    sqlx::query(
        "INSERT INTO item_stats (scan_id, house_id, item_id, min_price, median_price, quantity, \
         listing_count, at) SELECT $1, 1, g, 1, 1, 1, 1, $3 FROM generate_series(1, $2) g",
    )
    .bind(scan_id)
    .bind(rows)
    .bind(at)
    .execute(pool)
    .await
    .unwrap();
}

const SHORT: Retention =
    Retention { scans_days: 90, ended_listings_days: 30, item_stats_days: 8, item_daily_days: 400 };

async fn kind_scan(pool: &PgPool, house: i32, kind: &str, age: i64) -> i64 {
    sqlx::query_scalar(
        "INSERT INTO scans (house_id, kind, started_at, source_modified_at, status) \
         VALUES ($1, $2, $3, $3, 'ok') RETURNING id",
    )
    .bind(house)
    .bind(kind)
    .bind(days_ago(age))
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn stats_of(pool: &PgPool, scan_id: i64) -> i64 {
    sqlx::query_scalar::<_, i64>("SELECT count(*) FROM item_stats WHERE scan_id = $1")
        .bind(scan_id)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn the_newest_ok_scan_of_a_house_and_kind_keeps_its_statistics_past_the_window() {
    let db = TestDb::new().await;
    let older = kind_scan(&db.pool, 1, "items", 20).await;
    let newest = kind_scan(&db.pool, 1, "items", 10).await;
    let commodities = kind_scan(&db.pool, 1, "commodities", 12).await;
    let other_house = kind_scan(&db.pool, 2, "items", 15).await;
    for scan_id in [older, newest, commodities, other_house] {
        bulk_stats(&db.pool, scan_id, 3, days_ago(10)).await;
    }

    prune_batch(&db.pool, NOW, &SHORT, ALL).await.unwrap();

    assert_eq!(stats_of(&db.pool, older).await, 0, "an older scan loses its statistics");
    assert_eq!(stats_of(&db.pool, newest).await, 3, "the newest ok scan keeps them");
    assert_eq!(stats_of(&db.pool, commodities).await, 3, "per kind");
    assert_eq!(stats_of(&db.pool, other_house).await, 3, "per house");
    db.teardown().await;
}

#[tokio::test]
async fn a_newer_scan_releases_the_statistics_of_the_one_before() {
    let db = TestDb::new().await;
    let previous = kind_scan(&db.pool, 1, "items", 10).await;
    let current = kind_scan(&db.pool, 1, "items", 1).await;
    bulk_stats(&db.pool, previous, 3, days_ago(10)).await;
    bulk_stats(&db.pool, current, 3, days_ago(1)).await;

    prune_batch(&db.pool, NOW, &SHORT, ALL).await.unwrap();

    assert_eq!(stats_of(&db.pool, previous).await, 0, "no longer the newest");
    assert_eq!(stats_of(&db.pool, current).await, 3, "inside the window");
    db.teardown().await;
}

#[tokio::test]
async fn the_newest_ok_scan_survives_the_scans_window_with_its_statistics() {
    let db = TestDb::new().await;
    let newest = kind_scan(&db.pool, 1, "items", 120).await;
    bulk_stats(&db.pool, newest, 3, days_ago(120)).await;

    let pruned = prune_batch(&db.pool, NOW, &SHORT, ALL).await.unwrap();

    assert_eq!((pruned.scans, pruned.item_stats), (0, 0), "nothing of it goes");
    assert_eq!(stats_of(&db.pool, newest).await, 3, "the current prices stay readable");
    db.teardown().await;
}

#[tokio::test]
async fn a_newer_failed_scan_does_not_move_the_protection_off_the_newest_ok_scan() {
    let db = TestDb::new().await;
    let newest_ok = kind_scan(&db.pool, 1, "items", 12).await;
    let older_ok = kind_scan(&db.pool, 1, "items", 20).await;
    let failed: i64 = sqlx::query_scalar(
        "INSERT INTO scans (house_id, kind, started_at, status) \
         VALUES (1, 'items', $1, 'failed') RETURNING id",
    )
    .bind(days_ago(2))
    .fetch_one(&db.pool)
    .await
    .unwrap();
    bulk_stats(&db.pool, newest_ok, 3, days_ago(12)).await;
    bulk_stats(&db.pool, older_ok, 3, days_ago(20)).await;

    prune_batch(&db.pool, NOW, &SHORT, ALL).await.unwrap();

    assert_eq!(stats_of(&db.pool, newest_ok).await, 3, "the newest ok scan keeps its statistics");
    assert_eq!(stats_of(&db.pool, older_ok).await, 0, "the older ok scan loses them");
    let left = sqlx::query_scalar::<_, i64>("SELECT count(*) FROM scans WHERE id = $1")
        .bind(failed)
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(left, 1, "the recent failed scan stays");
    db.teardown().await;
}
