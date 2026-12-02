//! Houses that never held a listing: the scanner checks them at the slow interval and leaves no
//! failed or rejected scans behind, and the first populated snapshot is stored normally.
#![expect(clippy::unwrap_used, reason = "the helper outside #[test] fns unwraps as its assertion")]

#[path = "../../persistence/tests/common/mod.rs"]
mod db;
#[expect(dead_code, reason = "this file uses part of the shared fake source")]
#[path = "common/fake_source.rs"]
mod fake_source;
#[path = "common/fixtures.rs"]
mod fixtures;
#[path = "common/sets.rs"]
mod sets;

use std::sync::Arc;

use db::TestDb;
use fake_source::FakeSource;
use fixtures::{COMMODITIES, ITEMS, fresh, fresh_commodities, fresh_with, not_modified};
use rauction_domain::{
    AuctionSource, Clock, FixedClock, HouseId, ScanStatus, Schedule, SourceError,
};
use rauction_persistence::read::{recent_scans, scanner_activity};
use rauction_persistence::{Db, markets};
use rauction_scanner::{ScanReport, Scanner, Shutdown};
use sets::sets_for;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};

const SCHEDULE: Schedule =
    Schedule { period_secs: 3600, window_secs: 600, retry_secs: 60, interval_secs: 600 };
const T0: OffsetDateTime = datetime!(2026-11-30 10:00 UTC);
const HOUSE: i32 = 112;

struct Fixture {
    test_db: TestDb,
    db: Db,
    source: Arc<FakeSource>,
    clock: FixedClock,
    scanner: Scanner,
    stop: Shutdown,
}

async fn fixture() -> Fixture {
    let test_db = TestDb::new().await;
    let db = Db::from(test_db.pool.clone());
    let source = Arc::new(FakeSource::new(&[HOUSE]));
    let clock = FixedClock::new(T0);
    let (_trigger, stop) = Shutdown::channel();
    let concrete: Arc<FakeSource> = Arc::clone(&source);
    let dynamic: Arc<dyn AuctionSource> = concrete;
    let shared: Arc<dyn Clock> = Arc::new(clock.clone());
    let scanner = Scanner::new(dynamic, shared, SCHEDULE, sets_for(&[HOUSE]));
    Fixture { test_db, db, source, clock, scanner, stop }
}

const fn counts(stored: u32, unchanged: u32, failed: u32, rejected: u32) -> ScanReport {
    ScanReport { stored, unchanged, failed, rejected }
}

/// The statuses of every scan of the test house, newest first.
async fn statuses(db: &Db) -> Vec<ScanStatus> {
    recent_scans(db, HouseId(HOUSE), 1000).await.unwrap().into_iter().map(|s| s.status).collect()
}

const NOT_FOUND: Result<rauction_domain::Snapshot, SourceError> = Err(SourceError::Status(404));

#[tokio::test]
async fn a_house_that_answers_404_leaves_no_scan_and_is_checked_at_the_slow_interval() {
    let mut f = fixture().await;

    for round in 0..12 {
        f.clock.set(T0 + Duration::minutes(10 * round));
        f.source.script(HOUSE, ITEMS, NOT_FOUND);
        f.source.script(HOUSE, COMMODITIES, NOT_FOUND);
        let report = f.scanner.run_due(&f.db, &f.stop).await;
        assert_eq!(report, counts(0, 2, 0, 0), "round {round}: nothing to store, nothing failed");
        assert_eq!(
            f.scanner.next_wake(),
            Some(f.clock.now() + Duration::minutes(10)),
            "round {round}: the slow interval, never a retry"
        );
    }

    assert!(statuses(&f.db).await.is_empty(), "no failed scan is ever written for an empty house");
    let calls = f.source.calls();
    assert_eq!(calls.len(), 24, "one request per kind per interval and none in between");
    assert!(calls.iter().all(|c| c.since.is_none()), "nothing was ever published");
    let activity = scanner_activity(&f.db).await.unwrap();
    assert_eq!(
        activity.last_checked_at,
        Some(T0 + Duration::minutes(110)),
        "the checks count as the scanner being alive, so health stays ok"
    );
    f.test_db.teardown().await;
}

#[tokio::test]
async fn the_first_snapshot_after_404_answers_is_stored_normally() {
    let mut f = fixture().await;
    f.source.script(HOUSE, ITEMS, NOT_FOUND);
    f.source.script(HOUSE, COMMODITIES, NOT_FOUND);
    f.scanner.run_due(&f.db, &f.stop).await;

    let published = datetime!(2026-11-30 10:12 UTC);
    f.clock.set(T0 + Duration::minutes(10));
    f.source.script(HOUSE, ITEMS, fresh(published));
    f.source.script(HOUSE, COMMODITIES, fresh_commodities(published));
    let report = f.scanner.run_due(&f.db, &f.stop).await;

    assert_eq!(report, counts(2, 0, 0, 0), "both kinds stored");
    assert_eq!(statuses(&f.db).await, vec![ScanStatus::Ok, ScanStatus::Ok], "only ok scans");
    let rows = markets::list(&f.db).await.unwrap();
    assert_eq!(rows[0].items_modified_at, Some(published), "modified time stored");
    f.test_db.teardown().await;
}

#[tokio::test]
async fn a_404_after_a_stored_snapshot_is_still_a_failure() {
    let mut f = fixture().await;
    f.source.script(HOUSE, ITEMS, fresh(datetime!(2026-11-30 09:58 UTC)));
    f.source.script(HOUSE, COMMODITIES, fresh_commodities(datetime!(2026-11-30 09:58 UTC)));
    f.scanner.run_due(&f.db, &f.stop).await;

    f.clock.set(T0 + Duration::minutes(10));
    f.source.script(HOUSE, ITEMS, NOT_FOUND);
    f.source.script(HOUSE, COMMODITIES, NOT_FOUND);
    let report = f.scanner.run_due(&f.db, &f.stop).await;

    assert_eq!(report, counts(0, 0, 2, 0), "a house that had data and vanished is a fault");
    f.test_db.teardown().await;
}

#[tokio::test]
async fn empty_snapshots_for_many_rounds_leave_no_failed_or_rejected_scan_then_listings_store() {
    let mut f = fixture().await;
    let hours = 6;

    for hour in 0..hours {
        let published = datetime!(2026-11-30 09:58 UTC) + Duration::hours(hour);
        f.clock.set(T0 + Duration::hours(hour));
        f.source.script(HOUSE, ITEMS, fresh_with(published, 0));
        f.source.script(HOUSE, COMMODITIES, fresh_with(published, 0));
        let stored = f.scanner.run_due(&f.db, &f.stop).await;
        assert_eq!(stored, counts(2, 0, 0, 0), "hour {hour}: an empty snapshot is stored");

        // The ten minutes after: the same publication, answered with 304.
        f.clock.set(T0 + Duration::hours(hour) + Duration::minutes(10));
        f.source.script(HOUSE, ITEMS, not_modified());
        f.source.script(HOUSE, COMMODITIES, not_modified());
        let unchanged = f.scanner.run_due(&f.db, &f.stop).await;
        assert_eq!(unchanged, counts(0, 2, 0, 0), "hour {hour}: unchanged is cheap");
    }
    let before = statuses(&f.db).await;
    assert!(before.iter().all(|s| *s == ScanStatus::Ok), "only ok scans: {before:?}");

    let published = datetime!(2026-11-30 09:58 UTC) + Duration::hours(hours);
    f.clock.set(T0 + Duration::hours(hours));
    f.source.script(HOUSE, ITEMS, fresh_with(published, 40));
    f.source.script(HOUSE, COMMODITIES, fresh_with(published, 40));
    let populated = f.scanner.run_due(&f.db, &f.stop).await;

    assert_eq!(
        populated,
        counts(2, 0, 0, 0),
        "the first populated snapshot is stored, not rejected"
    );
    let after = statuses(&f.db).await;
    assert!(after.iter().all(|s| *s == ScanStatus::Ok), "still only ok scans: {after:?}");
    assert_eq!(after.len(), before.len() + 2, "two more scans");
    let newest = recent_scans(&f.db, HouseId(HOUSE), 2).await.unwrap();
    assert!(newest.iter().all(|s| s.listing_count > 0), "listings were counted: {newest:?}");
    f.test_db.teardown().await;
}
