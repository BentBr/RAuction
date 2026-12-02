//! Failed lookups older than the discovery window are pruned, in bounded batches.
#![expect(clippy::unwrap_used, reason = "test helper outside #[test] fns: unwrap is the assertion")]

mod common;

use common::TestDb;
use rauction_domain::ItemId;
use rauction_persistence::lookup_failures::{LookupPass, record_failed};
use rauction_persistence::prune::{Retention, prune_batch};
use time::Duration;
use time::macros::datetime;

const NOW: time::OffsetDateTime = datetime!(2026-12-01 12:00 UTC);
const RETENTION: Retention =
    Retention { scans_days: 90, ended_listings_days: 30, item_stats_days: 8, item_daily_days: 400 };

async fn remaining(db: &TestDb) -> Vec<i32> {
    sqlx::query_scalar!("SELECT item_id FROM lookup_failures ORDER BY item_id")
        .fetch_all(&db.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn failures_older_than_the_discovery_window_go_and_the_window_edge_stays() {
    let db = TestDb::new().await;
    let days = |n| NOW - Duration::days(n);
    for (item, age) in [(1, 20), (2, 9), (3, 8), (4, 1)] {
        record_failed(&db.pool, ItemId(item), LookupPass::Tooltip, days(age)).await.unwrap();
    }
    record_failed(&db.pool, ItemId(1), LookupPass::Icon, days(30)).await.unwrap();

    let pruned = prune_batch(&db.pool, NOW, &RETENTION, 100).await.unwrap();

    assert_eq!(pruned.lookup_failures, 3, "two tooltip rows and the icon row of item 1");
    assert_eq!(remaining(&db).await, vec![3, 4], "the 8 day old row is on the edge and stays");
    assert!(!pruned.more, "nothing left to do");
    db.teardown().await;
}

#[tokio::test]
async fn failures_are_pruned_in_bounded_batches_oldest_first() {
    let db = TestDb::new().await;
    for item in 1..=5 {
        let at = NOW - Duration::days(10 + i64::from(item));
        record_failed(&db.pool, ItemId(item), LookupPass::Name, at).await.unwrap();
    }

    let first = prune_batch(&db.pool, NOW, &RETENTION, 2).await.unwrap();
    assert_eq!((first.lookup_failures, first.more), (2, true), "a full batch, more to do");
    assert_eq!(remaining(&db).await, vec![1, 2, 3], "the two oldest (items 5 and 4) went first");

    prune_batch(&db.pool, NOW, &RETENTION, 2).await.unwrap();
    let last = prune_batch(&db.pool, NOW, &RETENTION, 2).await.unwrap();
    assert_eq!((last.lookup_failures, last.more), (1, false), "the last one");
    assert!(remaining(&db).await.is_empty(), "all gone");
    db.teardown().await;
}
