#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "test helpers outside #[test] fns: unwrap is the assertion, fixture arithmetic cannot overflow"
)]

#[path = "../../persistence/tests/common/mod.rs"]
mod db;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration as StdDuration;

use db::TestDb;
use rauction_config::ScanSettings;
use rauction_domain::FixedClock;
use rauction_persistence::Db;
use rauction_scanner::{PruneLimits, Shutdown, prune, prune_due, prune_loop};
use time::macros::{date, datetime};
use time::{Duration, OffsetDateTime};
use tokio::sync::watch;

/// Small batches and no pause: many batches, fast.
const QUICK: PruneLimits = PruneLimits {
    batch_rows: 10,
    pause: StdDuration::ZERO,
    check_every: StdDuration::from_millis(20),
};

const NOW: OffsetDateTime = datetime!(2026-11-30 12:00 UTC);

fn never() -> Shutdown {
    Shutdown::channel().1
}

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

    let run = prune(&db, &FixedClock::new(NOW), &cfg, &QUICK, &never()).await.unwrap();
    assert!(run.completed, "ran to the end");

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

#[tokio::test]
async fn the_daily_window_applies_to_item_daily_rows() {
    let test_db = TestDb::new().await;
    let db = Db::from(test_db.pool.clone());
    let cfg = settings(&[("RETENTION_ITEM_DAILY_DAYS", "40")]);
    for (item, age) in [(1_i32, 35_i64), (2, 45)] {
        sqlx::query!(
            "INSERT INTO item_daily (house_id, day, item_id, min_price, median_price, \
             avg_quantity) VALUES (1, $1, $2, 1, 1, 1)",
            ago(age).date(),
            item
        )
        .execute(&test_db.pool)
        .await
        .unwrap();
    }

    let run = prune(&db, &FixedClock::new(NOW), &cfg, &QUICK, &never()).await.unwrap();

    assert!(run.completed, "ran to the end");
    assert_eq!(run.pruned.item_daily, 1, "the 45-day-old daily row is counted");
    let items = sqlx::query_scalar!("SELECT item_id FROM item_daily")
        .fetch_all(&test_db.pool)
        .await
        .unwrap();
    assert_eq!(items, vec![1], "the 35-day-old daily row stays");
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

/// `count` ended listings that ended `age_days` ago, plus the IDs offset by `first`.
async fn seed_ended(db: &TestDb, first: i64, count: i64, age_days: i64) {
    sqlx::query!(
        "INSERT INTO listings (house_id, auction_id, kind, item_id, quantity, unit_price, \
         time_left, first_seen_at, last_seen_at, ended_at, outcome) \
         SELECT 1, g, 'items', 1, 1, 1, 'LONG', $3, $3, $3, 'unknown' \
         FROM generate_series($1::bigint, $1::bigint + $2::bigint - 1) AS g",
        first,
        count,
        ago(age_days)
    )
    .execute(&db.pool)
    .await
    .unwrap();
}

async fn listing_count(db: &TestDb) -> i64 {
    sqlx::query_scalar!("SELECT count(*) FROM listings").fetch_one(&db.pool).await.unwrap().unwrap()
}

fn defaults() -> ScanSettings {
    settings(&[])
}

#[tokio::test]
async fn a_prune_of_more_rows_than_one_batch_removes_exactly_the_rows_past_the_window() {
    let test_db = TestDb::new().await;
    let db = Db::from(test_db.pool.clone());
    seed_ended(&test_db, 1, 35, 40).await; // past the 30-day window
    seed_ended(&test_db, 1000, 5, 10).await; // inside it

    let run = prune(&db, &FixedClock::new(NOW), &defaults(), &QUICK, &never()).await.unwrap();

    assert!(run.completed, "ran to the end");
    assert_eq!(run.pruned.listings, 35, "all 35 old rows over four batches of 10");
    assert_eq!(listing_count(&test_db).await, 5, "the recent ones stay");
    test_db.teardown().await;
}

#[tokio::test]
async fn a_stop_request_between_batches_ends_it_early_and_a_later_run_finishes_the_job() {
    let test_db = TestDb::new().await;
    let db = Db::from(test_db.pool.clone());
    seed_ended(&test_db, 1, 300, 40).await;
    seed_ended(&test_db, 10_000, 5, 10).await;
    let slow = PruneLimits { pause: StdDuration::from_millis(40), ..QUICK };
    let (trigger, stop) = Shutdown::channel();
    let task = tokio::spawn({
        let db = db.clone();
        async move { prune(&db, &FixedClock::new(NOW), &defaults(), &slow, &stop).await }
    });

    // Wait until the first batch went through, then ask it to stop.
    while listing_count(&test_db).await == 305 {
        tokio::time::sleep(StdDuration::from_millis(5)).await;
    }
    trigger.trigger();
    let interrupted = task.await.unwrap().unwrap();

    assert!(!interrupted.completed, "stopped before the end");
    let left = listing_count(&test_db).await;
    assert!(left > 5 && left < 305, "partly pruned, some old rows remain: {left}");

    let finished = prune(&db, &FixedClock::new(NOW), &defaults(), &QUICK, &never()).await.unwrap();
    assert!(finished.completed, "a later run finishes");
    assert_eq!(listing_count(&test_db).await, 5, "only the recent rows are left");
    test_db.teardown().await;
}

#[tokio::test]
async fn a_stop_requested_up_front_deletes_nothing() {
    let test_db = TestDb::new().await;
    let db = Db::from(test_db.pool.clone());
    seed_ended(&test_db, 1, 20, 40).await;
    let (trigger, stop) = Shutdown::channel();
    trigger.trigger();

    let run = prune(&db, &FixedClock::new(NOW), &defaults(), &QUICK, &stop).await.unwrap();

    assert!(!run.completed, "not completed");
    assert_eq!(listing_count(&test_db).await, 20, "nothing deleted");
    test_db.teardown().await;
}

#[tokio::test]
async fn the_background_prune_waits_for_the_first_scan_round_and_runs_once_per_utc_day() {
    let test_db = TestDb::new().await;
    let db = Db::from(test_db.pool.clone());
    seed_ended(&test_db, 1, 25, 40).await;
    let clock = FixedClock::new(NOW);
    let (round_done, first_round) = watch::channel(false);
    let (trigger, stop) = Shutdown::channel();
    let task = tokio::spawn(prune_loop(
        db.clone(),
        Arc::new(clock.clone()),
        defaults(),
        QUICK,
        first_round,
        stop,
    ));

    tokio::time::sleep(StdDuration::from_millis(150)).await;
    assert_eq!(listing_count(&test_db).await, 25, "nothing is pruned before the first round");

    round_done.send_replace(true);
    wait_for_count(&test_db, 0).await;

    // The same UTC day: rows that become old later are not touched.
    seed_ended(&test_db, 500, 5, 40).await;
    tokio::time::sleep(StdDuration::from_millis(150)).await;
    assert_eq!(listing_count(&test_db).await, 5, "once per UTC day");

    clock.set(NOW + Duration::days(1));
    wait_for_count(&test_db, 0).await;

    trigger.trigger();
    task.await.unwrap();
    test_db.teardown().await;
}

async fn wait_for_count(db: &TestDb, want: i64) {
    for _ in 0..200 {
        if listing_count(db).await == want {
            return;
        }
        tokio::time::sleep(StdDuration::from_millis(25)).await;
    }
    assert_eq!(listing_count(db).await, want, "did not reach the expected row count in time");
}
