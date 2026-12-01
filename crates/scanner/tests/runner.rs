//! The update-aware loop: which endpoints are due, when the next check is, and shutdown.

#[path = "../../persistence/tests/common/mod.rs"]
mod db;
#[path = "common/fake_source.rs"]
mod fake_source;
#[path = "common/fixtures.rs"]
mod fixtures;
#[path = "common/sets.rs"]
mod sets;

use std::sync::Arc;
use std::time::Duration as StdDuration;

use db::TestDb;
use fake_source::FakeSource;
use fixtures::{COMMODITIES, ITEMS, fresh_commodities, fresh_with, not_modified};
use rauction_domain::{AuctionSource, Clock, FixedClock, HouseId, HouseSet, Schedule, SourceError};
use rauction_persistence::Db;
use rauction_scanner::{ScanReport, Scanner, Shutdown};
use sets::sets_for;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};

const SCHEDULE: Schedule =
    Schedule { period_secs: 3600, window_secs: 600, retry_secs: 60, interval_secs: 600 };
const T0: OffsetDateTime = datetime!(2026-11-30 10:00 UTC);
/// Published at 09:58:40: the next expected publication is 10:58:40, its window opens 10:48:40.
const M0: OffsetDateTime = datetime!(2026-11-30 09:58:40 UTC);

struct Fixture {
    test_db: TestDb,
    db: Db,
    source: Arc<FakeSource>,
    clock: FixedClock,
    scanner: Scanner,
    sets: Vec<HouseSet>,
    stop: Shutdown,
}

async fn fixture(houses: &[i32]) -> Fixture {
    let test_db = TestDb::new().await;
    let db = Db::from(test_db.pool.clone());
    let source = Arc::new(FakeSource::new(houses));
    let clock = FixedClock::new(T0);
    let (_trigger, stop) = Shutdown::channel();
    let sets = sets_for(houses);
    let scanner = new_scanner(&source, &clock, &sets);
    Fixture { test_db, db, source, clock, scanner, sets, stop }
}

fn new_scanner(source: &Arc<FakeSource>, clock: &FixedClock, sets: &[HouseSet]) -> Scanner {
    let concrete: Arc<FakeSource> = Arc::clone(source);
    let dynamic: Arc<dyn AuctionSource> = concrete;
    let clock: Arc<dyn Clock> = Arc::new(clock.clone());
    Scanner::new(dynamic, clock, SCHEDULE, sets.to_vec())
}

const fn counts(stored: u32, unchanged: u32, failed: u32, rejected: u32) -> ScanReport {
    ScanReport { stored, unchanged, failed, rejected }
}

#[tokio::test]
async fn everything_is_due_at_first_then_only_what_the_schedule_says() {
    let mut f = fixture(&[110]).await;
    f.source.script_fresh_all(&[110], M0);

    let first = f.scanner.run_due(&f.db, &f.stop).await;
    assert_eq!(first, counts(2, 0, 0, 0), "first round stores both kinds");
    assert_eq!(f.scanner.next_wake(), Some(T0 + Duration::minutes(10)), "now + interval");

    f.clock.set(T0 + Duration::minutes(5));
    f.source.clear_calls();
    let idle = f.scanner.run_due(&f.db, &f.stop).await;
    assert_eq!(idle, counts(0, 0, 0, 0), "nothing due yet");
    assert!(f.source.calls().is_empty(), "no request before the next check time");

    f.clock.set(T0 + Duration::minutes(10));
    f.source.script_all(&[110], &not_modified());
    let due = f.scanner.run_due(&f.db, &f.stop).await;
    assert_eq!(due, counts(0, 2, 0, 0), "due at the interval");
    f.test_db.teardown().await;
}

#[tokio::test]
async fn inside_the_hot_window_it_checks_every_retry_period_until_new_data() {
    let mut f = fixture(&[110]).await;
    f.source.script_fresh_all(&[110], M0);
    f.scanner.run_due(&f.db, &f.stop).await;

    // 10:50 is inside [10:48:40, 11:08:40].
    f.clock.set(datetime!(2026-11-30 10:50 UTC));
    f.source.script_all(&[110], &not_modified());
    f.scanner.run_due(&f.db, &f.stop).await;
    assert_eq!(f.scanner.next_wake(), Some(datetime!(2026-11-30 10:51 UTC)), "now + retry");

    // New data arrives: the next window follows the new Last-Modified (11:03:10 + 1 h).
    let m1 = datetime!(2026-11-30 10:59:10 UTC);
    f.clock.set(datetime!(2026-11-30 11:00 UTC));
    f.source.script_fresh_all(&[110], m1);
    let stored = f.scanner.run_due(&f.db, &f.stop).await;
    assert_eq!(stored, counts(2, 0, 0, 0), "stored");
    assert_eq!(
        f.scanner.next_wake(),
        Some(datetime!(2026-11-30 11:10 UTC)),
        "back to the interval, before the next window opens at 11:49:10"
    );
    f.test_db.teardown().await;
}

#[tokio::test]
async fn the_next_check_never_overshoots_the_window_start() {
    let mut f = fixture(&[110]).await;
    f.source.script_fresh_all(&[110], M0);
    f.scanner.run_due(&f.db, &f.stop).await;

    f.clock.set(datetime!(2026-11-30 10:45 UTC));
    f.source.script_all(&[110], &not_modified());
    f.scanner.run_due(&f.db, &f.stop).await;

    assert_eq!(
        f.scanner.next_wake(),
        Some(datetime!(2026-11-30 10:48:40 UTC)),
        "window start, not 10:55"
    );
    f.test_db.teardown().await;
}

#[tokio::test]
async fn a_restart_seeds_the_state_from_the_stored_modified_times() {
    let mut f = fixture(&[110]).await;
    f.source.script_fresh_all(&[110], M0);
    f.scanner.run_due(&f.db, &f.stop).await;

    // Seeded from the stored time: 10:55 is inside the window around 10:58:40, so the
    // first check is one retry period away.
    let mut restarted = new_scanner(&f.source, &f.clock, &f.sets);
    f.clock.set(datetime!(2026-11-30 10:55 UTC));
    f.source.clear_calls();
    let idle = restarted.run_due(&f.db, &f.stop).await;
    assert_eq!(idle, counts(0, 0, 0, 0), "not due at the instant of the restart");
    assert_eq!(restarted.next_wake(), Some(datetime!(2026-11-30 10:56 UTC)), "retry period");

    f.clock.set(datetime!(2026-11-30 10:56 UTC));
    f.source.script_all(&[110], &not_modified());
    let round = restarted.run_due(&f.db, &f.stop).await;

    assert_eq!(round, counts(0, 2, 0, 0), "checked when due");
    assert!(
        f.source.calls().iter().all(|c| c.since == Some(M0)),
        "asks with the stored Last-Modified"
    );
    f.test_db.teardown().await;
}

#[tokio::test]
async fn a_failing_endpoint_that_never_stored_backs_off_instead_of_spinning() {
    let mut f = fixture(&[110]).await;
    f.source.script(110, ITEMS, Err(SourceError::Status(500)));
    f.source.script(110, COMMODITIES, fresh_commodities(M0));

    let round = f.scanner.run_due(&f.db, &f.stop).await;

    assert_eq!(round, counts(1, 0, 1, 0), "one failed, one stored");
    // Items has no stored time: it must wait a whole interval, not be due again at once.
    let wake = f.scanner.next_wake().unwrap();
    assert_eq!(wake, T0 + Duration::minutes(10), "interval, not immediately");
    f.test_db.teardown().await;
}

#[tokio::test]
async fn a_rejected_snapshot_is_not_downloaded_again_while_unchanged() {
    let mut f = fixture(&[110]).await;
    f.source.script(110, ITEMS, fresh_with(M0, 1200));
    f.source.script(110, COMMODITIES, fresh_commodities(M0));
    f.scanner.run_due(&f.db, &f.stop).await;

    let m1 = M0 + Duration::hours(1);
    f.clock.set(datetime!(2026-11-30 10:50 UTC));
    f.source.clear_calls();
    f.source.script(110, ITEMS, fresh_with(m1, 100));
    f.source.script(110, COMMODITIES, not_modified());
    let rejected = f.scanner.run_due(&f.db, &f.stop).await;
    assert_eq!(rejected, counts(0, 1, 0, 1), "rejected");

    f.clock.set(datetime!(2026-11-30 11:00 UTC));
    f.source.clear_calls();
    f.source.script(110, ITEMS, not_modified());
    f.source.script(110, COMMODITIES, not_modified());
    f.scanner.run_due(&f.db, &f.stop).await;

    let items_call = f.source.calls().into_iter().find(|c| c.kind == ITEMS).unwrap();
    assert_eq!(
        items_call.since,
        Some(m1),
        "asks with the rejected snapshot's time: no 30 MB repeat"
    );
    f.test_db.teardown().await;
}

#[tokio::test]
async fn a_failing_house_index_is_retried_after_the_interval_not_every_second() {
    let mut f = fixture(&[110]).await;
    f.source.fail_houses(SourceError::Decode("not the shape we expect".to_owned()));

    let round = f.scanner.run_due(&f.db, &f.stop).await;

    assert_eq!(round, counts(0, 0, 0, 0), "nothing to scan without houses");
    assert_eq!(f.scanner.next_wake(), Some(T0 + Duration::minutes(10)), "next try in one interval");
    assert_eq!(f.scanner.sleep_for(), StdDuration::from_mins(10), "the loop sleeps until then");

    f.clock.set(T0 + Duration::minutes(10));
    f.source.set_houses(&[110]);
    f.source.script_fresh_all(&[110], M0);
    let recovered = f.scanner.run_due(&f.db, &f.stop).await;
    assert_eq!(recovered, counts(2, 0, 0, 0), "the house index works again, scanning starts");
    f.test_db.teardown().await;
}

#[tokio::test]
async fn shutdown_finishes_the_current_house_and_skips_the_rest() {
    let mut f = fixture(&[110, 125]).await;
    let (trigger, stop) = Shutdown::channel();
    f.source.script_fresh_all(&[110, 125], M0);
    f.source.trigger_shutdown_on_first_snapshot(trigger);

    let round = f.scanner.run_due(&f.db, &stop).await;

    assert_eq!(round, counts(2, 0, 0, 0), "both kinds of the first house, nothing else");
    let houses: Vec<HouseId> = f.source.calls().iter().map(|c| c.house).collect();
    assert_eq!(houses, vec![HouseId(110), HouseId(110)], "125 was not started");
    f.test_db.teardown().await;
}

#[tokio::test]
async fn a_round_follows_the_configured_house_order_with_both_kinds_of_a_house_together() {
    let mut f = fixture(&[125, 110, 117]).await;
    f.source.script_fresh_all(&[125, 110, 117], M0);

    let round = f.scanner.run_due(&f.db, &f.stop).await;

    assert_eq!(round, counts(6, 0, 0, 0), "all six stored");
    let order: Vec<(i32, &str)> =
        f.source.calls().iter().map(|c| (c.house.0, c.kind.as_str())).collect();
    assert_eq!(
        order,
        vec![
            (125, ITEMS.as_str()),
            (125, COMMODITIES.as_str()),
            (110, ITEMS.as_str()),
            (110, COMMODITIES.as_str()),
            (117, ITEMS.as_str()),
            (117, COMMODITIES.as_str()),
        ],
        "configuration order, not house ID order; items then commodities of each house"
    );
    f.test_db.teardown().await;
}

#[tokio::test]
async fn the_configured_order_holds_when_the_house_index_fails_and_the_stored_markets_stand_in() {
    let mut f = fixture(&[125, 110, 117]).await;
    f.source.script_fresh_all(&[125, 110, 117], M0);
    f.scanner.run_due(&f.db, &f.stop).await;

    // After the index refresh period and inside the next hot window; the index is down now, so
    // the stored markets (listed by house ID) stand in.
    f.clock.set(datetime!(2026-11-30 11:05 UTC));
    f.source.fail_houses(SourceError::Status(500));
    f.source.script_all(&[125, 110, 117], &not_modified());
    f.source.clear_calls();
    let round = f.scanner.run_due(&f.db, &f.stop).await;

    assert_eq!(round, counts(0, 6, 0, 0), "all six checked");
    let order: Vec<(i32, &str)> =
        f.source.calls().iter().map(|c| (c.house.0, c.kind.as_str())).collect();
    assert_eq!(
        order,
        vec![
            (125, ITEMS.as_str()),
            (125, COMMODITIES.as_str()),
            (110, ITEMS.as_str()),
            (110, COMMODITIES.as_str()),
            (117, ITEMS.as_str()),
            (117, COMMODITIES.as_str()),
        ],
        "configuration order without the index too"
    );
    f.test_db.teardown().await;
}

#[tokio::test]
async fn a_shutdown_requested_up_front_checks_nothing() {
    let mut f = fixture(&[110]).await;
    let (trigger, stop) = Shutdown::channel();
    trigger.trigger();

    let round = f.scanner.run_due(&f.db, &stop).await;

    assert_eq!(round, counts(0, 0, 0, 0), "nothing checked");
    assert!(f.source.calls().is_empty(), "no request");
    f.test_db.teardown().await;
}

#[tokio::test]
async fn sleep_for_is_at_least_one_second_and_reaches_the_next_check() {
    let mut f = fixture(&[110]).await;
    assert_eq!(f.scanner.sleep_for(), StdDuration::from_secs(1), "nothing scheduled yet");
    f.source.script_fresh_all(&[110], M0);
    f.scanner.run_due(&f.db, &f.stop).await;
    assert_eq!(f.scanner.sleep_for(), StdDuration::from_mins(10), "until now + interval");

    f.clock.set(T0 + Duration::seconds(599) + Duration::milliseconds(500));
    assert_eq!(f.scanner.sleep_for(), StdDuration::from_secs(1), "never below a second");
    f.test_db.teardown().await;
}

#[tokio::test]
async fn shutdown_wait_returns_once_triggered() {
    let (trigger, mut stop) = Shutdown::channel();
    assert!(!stop.is_requested(), "not requested yet");
    trigger.trigger();
    stop.wait().await;
    assert!(stop.is_requested(), "requested");
}
