#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "test helpers outside #[test] fns: unwrap is the assertion, fixture arithmetic cannot overflow"
)]

#[path = "../../persistence/tests/common/mod.rs"]
mod db;

use std::collections::HashMap;

use db::TestDb;
use rauction_config::ScanSettings;
use rauction_domain::FixedClock;
use rauction_persistence::Db;
use rauction_scanner::{prune, prune_due};
use time::macros::{date, datetime};
use time::{Duration, OffsetDateTime};

const NOW: OffsetDateTime = datetime!(2026-11-30 12:00 UTC);

fn ago(days: i64) -> OffsetDateTime {
    NOW - Duration::days(days)
}

fn settings(env: &[(&str, &str)]) -> ScanSettings {
    let map: HashMap<String, String> =
        env.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect();
    ScanSettings::from_map(&map).unwrap()
}

#[tokio::test]
async fn each_configured_window_applies_to_its_own_table() {
    let test_db = TestDb::new().await;
    let db = Db::from(test_db.pool.clone());
    // Distinct windows so a mixed-up mapping shows: scans 40, ended listings 20, stats 10 days.
    let cfg = settings(&[
        ("RETENTION_SCANS_DAYS", "40"),
        ("RETENTION_ENDED_LISTINGS_DAYS", "20"),
        ("RETENTION_ITEM_STATS_DAYS", "10"),
    ]);
    for age in [5, 45] {
        sqlx::query!(
            "INSERT INTO scans (house_id, kind, started_at, status) VALUES (1, 'items', $1, 'failed')",
            ago(age)
        )
        .execute(&test_db.pool)
        .await
        .unwrap();
    }
    let scan = sqlx::query_scalar!("SELECT id FROM scans WHERE started_at = $1", ago(5))
        .fetch_one(&test_db.pool)
        .await
        .unwrap();
    for (auction, age) in [(1_i64, 15_i64), (2, 25)] {
        sqlx::query!(
            "INSERT INTO listings (house_id, auction_id, kind, item_id, quantity, unit_price, \
             time_left, first_seen_at, last_seen_at, ended_at, outcome) \
             VALUES (1, $1, 'items', 1, 1, 1, 'LONG', $2, $2, $2, 'unknown')",
            auction,
            ago(age)
        )
        .execute(&test_db.pool)
        .await
        .unwrap();
    }
    for age in [5, 15] {
        sqlx::query!(
            "INSERT INTO item_stats (scan_id, house_id, item_id, min_price, median_price, \
             quantity, listing_count, at) VALUES ($1, 1, $2, 1, 1, 1, 1, $3)",
            scan,
            i32::try_from(age).unwrap(),
            ago(age)
        )
        .execute(&test_db.pool)
        .await
        .unwrap();
    }

    prune(&db, &FixedClock::new(NOW), &cfg).await.unwrap();

    let scans = sqlx::query_scalar!("SELECT count(*) FROM scans").fetch_one(&test_db.pool).await;
    assert_eq!(scans.unwrap(), Some(1), "the 45-day-old scan is gone, the 5-day-old stays");
    let auctions = sqlx::query_scalar!("SELECT auction_id FROM listings")
        .fetch_all(&test_db.pool)
        .await
        .unwrap();
    assert_eq!(auctions, vec![1], "the 25-day-old ended listing is gone");
    let stats = sqlx::query_scalar!("SELECT item_id FROM item_stats")
        .fetch_all(&test_db.pool)
        .await
        .unwrap();
    assert_eq!(stats, vec![5], "the 15-day-old stats row is gone");
    test_db.teardown().await;
}

#[test]
fn prune_runs_on_the_first_round_of_each_utc_day() {
    assert!(prune_due(None, datetime!(2026-11-30 00:00:01 UTC)), "never pruned");
    assert!(
        !prune_due(Some(date!(2026 - 11 - 30)), datetime!(2026-11-30 23:59:59 UTC)),
        "same day"
    );
    assert!(prune_due(Some(date!(2026 - 11 - 30)), datetime!(2026-12-01 00:00:00 UTC)), "next day");
    assert!(
        !prune_due(Some(date!(2026 - 11 - 30)), datetime!(2026-12-01 00:30:00 +2)),
        "00:30 at +02:00 is 22:30 UTC on the 30th: still the same UTC day"
    );
}
