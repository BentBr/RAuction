//! A prune in progress never delays a scan round.

#[path = "../../persistence/tests/common/mod.rs"]
mod db;
#[path = "common/fake_source.rs"]
#[expect(dead_code, reason = "this test needs neither failing houses nor shutdown triggers")]
mod fake_source;
#[path = "common/fixtures.rs"]
#[expect(dead_code, reason = "this test needs only the fresh snapshot fixtures")]
mod fixtures;
#[path = "common/sets.rs"]
mod sets;

use std::sync::Arc;
use std::time::Duration as StdDuration;

use db::TestDb;
use fake_source::FakeSource;
use rauction_config::ScanSettings;
use rauction_domain::{AuctionSource, Clock, FixedClock, Schedule};
use rauction_persistence::Db;
use rauction_scanner::{PruneLimits, ScanReport, Scanner, Shutdown, prune_loop};
use sets::sets_for;
use time::macros::datetime;
use tokio::sync::watch;

#[tokio::test]
async fn a_round_is_not_delayed_by_a_prune_that_is_paused_between_batches() {
    let test_db = TestDb::new().await;
    let db = Db::from(test_db.pool.clone());
    let now = datetime!(2026-11-30 12:00 UTC);
    let old = datetime!(2026-10-01 12:00 UTC);
    sqlx::query!(
        "INSERT INTO listings (house_id, auction_id, kind, item_id, quantity, unit_price, \
         time_left, first_seen_at, last_seen_at, ended_at, outcome) \
         SELECT 9, g, 'items', 1, 1, 1, 'LONG', $1, $1, $1, 'unknown' \
         FROM generate_series(1::bigint, 200::bigint) AS g",
        old
    )
    .execute(&test_db.pool)
    .await
    .unwrap();

    // The prune deletes one batch, then pauses for a minute.
    let slow = PruneLimits {
        batch_rows: 10,
        pause: StdDuration::from_mins(1),
        check_every: StdDuration::from_millis(20),
    };
    let clock = FixedClock::new(now);
    let (round_done, first_round) = watch::channel(true);
    let (trigger, stop) = Shutdown::channel();
    let prune = tokio::spawn(prune_loop(
        db.clone(),
        Arc::new(clock.clone()),
        ScanSettings::from_map(&std::collections::HashMap::new()).unwrap(),
        slow,
        first_round,
        stop.clone(),
    ));
    loop {
        let left = sqlx::query_scalar!("SELECT count(*) FROM listings WHERE house_id = 9")
            .fetch_one(&test_db.pool)
            .await
            .unwrap()
            .unwrap();
        if left < 200 {
            assert!(left > 0, "the prune is paused with rows still to delete");
            break;
        }
        tokio::time::sleep(StdDuration::from_millis(5)).await;
    }

    let source = Arc::new(FakeSource::new(&[110]));
    source.script_fresh_all(&[110], datetime!(2026-11-30 11:58 UTC));
    let concrete: Arc<FakeSource> = Arc::clone(&source);
    let dynamic: Arc<dyn AuctionSource> = concrete;
    let clock_dyn: Arc<dyn Clock> = Arc::new(clock);
    let schedule =
        Schedule { period_secs: 3600, window_secs: 600, retry_secs: 60, interval_secs: 600 };
    let mut scanner = Scanner::new(dynamic, clock_dyn, schedule, sets_for(&[110]));
    let round = tokio::time::timeout(StdDuration::from_secs(5), scanner.run_due(&db, &stop))
        .await
        .expect("the round finishes while the prune is paused");

    assert_eq!(
        round,
        ScanReport { stored: 2, unchanged: 0, failed: 0, rejected: 0 },
        "both endpoints stored"
    );
    round_done.send_replace(true);
    trigger.trigger();
    prune.await.unwrap();
    test_db.teardown().await;
}
