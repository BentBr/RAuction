#![expect(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] fns: unwrap is the assertion"
)]

#[path = "../../persistence/tests/common/mod.rs"]
mod db;
#[path = "common/fake_source.rs"]
#[expect(dead_code, reason = "this test never requests shutdown")]
mod fake_source;
#[path = "common/fixtures.rs"]
mod fixtures;
#[path = "common/sets.rs"]
mod sets;

use db::TestDb;
use fake_source::FakeSource;
use fixtures::{COMMODITIES, ITEMS, fresh, fresh_commodities, fresh_with, not_modified};
use rauction_domain::{Faction, FixedClock, HouseId, HouseSet, SourceError};
use rauction_persistence::{Db, markets};
use rauction_scanner::{ScanReport, scan_once};
use sets::sets_for;
use sqlx::PgPool;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};

const T0: OffsetDateTime = datetime!(2026-11-30 10:00 UTC);
const M0: OffsetDateTime = datetime!(2026-11-30 09:58:40 UTC);

const fn report(stored: u32, unchanged: u32, failed: u32, rejected: u32) -> ScanReport {
    ScanReport { stored, unchanged, failed, rejected }
}

async fn scans(pool: &PgPool, status: &str) -> i64 {
    sqlx::query_scalar!("SELECT count(*) FROM scans WHERE status = $1", status)
        .fetch_one(pool)
        .await
        .unwrap()
        .unwrap()
}

async fn active_listings(pool: &PgPool, house: i32) -> i64 {
    sqlx::query_scalar!(
        "SELECT count(*) FROM listings WHERE house_id = $1 AND ended_at IS NULL",
        house
    )
    .fetch_one(pool)
    .await
    .unwrap()
    .unwrap()
}

/// Two houses, one first round at `T0` that stores all four endpoints.
async fn first_round() -> (TestDb, Db, FakeSource, FixedClock) {
    let test_db = TestDb::new().await;
    let db = Db::from(test_db.pool.clone());
    let source = FakeSource::new(&[110, 125]);
    source.script_fresh_all(&[110, 125], M0);
    let clock = FixedClock::new(T0);
    let first = scan_once(&db, &source, &clock, &sets_for(&[110, 125])).await;
    assert_eq!(first, report(4, 0, 0, 0), "first round stores everything");
    (test_db, db, source, clock)
}

#[tokio::test]
async fn two_houses_both_kinds_fresh_store_four_ok_scans() {
    let (test_db, _db, _source, _clock) = first_round().await;

    assert_eq!(scans(&test_db.pool, "ok").await, 4, "four ok scans");
    assert_eq!(scans(&test_db.pool, "failed").await, 0, "no failures");
    test_db.teardown().await;
}

#[tokio::test]
async fn an_unchanged_round_moves_only_the_checked_time() {
    let (test_db, db, source, clock) = first_round().await;
    let later = T0 + Duration::minutes(10);
    clock.set(later);
    source.clear_calls();
    source.script_all(&[110, 125], &not_modified());

    let second = scan_once(&db, &source, &clock, &sets_for(&[110, 125])).await;

    assert_eq!(second, report(0, 4, 0, 0), "everything unchanged");
    assert_eq!(scans(&test_db.pool, "ok").await, 4, "no new scan rows");
    for call in source.calls() {
        assert_eq!(call.since, Some(M0), "asks with the stored Last-Modified: {call:?}");
    }
    for row in markets::list(&db).await.unwrap() {
        assert_eq!(row.items_checked_at, Some(later), "items checked time moved");
        assert_eq!(row.commodities_checked_at, Some(later), "commodities checked time moved");
        assert_eq!(row.items_modified_at, Some(M0), "modified time stays");
    }
    test_db.teardown().await;
}

#[tokio::test]
async fn one_failing_endpoint_is_recorded_and_the_others_still_store() {
    let (test_db, db, source, clock) = first_round().await;
    let before = active_listings(&test_db.pool, 110).await;
    let m1 = M0 + Duration::hours(1);
    clock.set(T0 + Duration::hours(1));
    source.script(110, ITEMS, Err(SourceError::Status(503)));
    source.script(110, COMMODITIES, fresh_commodities(m1));
    source.script(125, ITEMS, fresh(m1));
    source.script(125, COMMODITIES, fresh_commodities(m1));

    let second = scan_once(&db, &source, &clock, &sets_for(&[110, 125])).await;

    assert_eq!(second, report(3, 0, 1, 0), "one failed, three stored");
    let failed = sqlx::query!("SELECT house_id, kind, error FROM scans WHERE status = 'failed'")
        .fetch_all(&test_db.pool)
        .await
        .unwrap();
    assert_eq!(failed.len(), 1, "one failed scan row");
    let row = failed.first().unwrap();
    assert_eq!((row.house_id, row.kind.as_str()), (110, "items"), "for house 110 items");
    assert_eq!(row.error.as_deref(), Some("unexpected status 503"), "error text");
    let items_active = sqlx::query_scalar!(
        "SELECT count(*) FROM listings WHERE house_id = 110 AND kind = 'items' AND ended_at IS NULL"
    )
    .fetch_one(&test_db.pool)
    .await
    .unwrap()
    .unwrap();
    assert_eq!(items_active, 2, "house 110 item listings untouched");
    assert!(active_listings(&test_db.pool, 110).await >= before, "nothing of 110 was ended");
    test_db.teardown().await;
}

#[tokio::test]
async fn a_house_that_disappears_is_not_scanned_but_stays_in_markets() {
    let (test_db, db, source, clock) = first_round().await;
    clock.set(T0 + Duration::minutes(10));
    source.clear_calls();
    source.set_houses(&[110]);
    source.script_all(&[110], &not_modified());

    let second = scan_once(&db, &source, &clock, &sets_for(&[110, 125])).await;

    assert_eq!(second, report(0, 2, 0, 0), "only house 110 is checked");
    assert!(source.calls().iter().all(|c| c.house == HouseId(110)), "125 was not asked for");
    let ids: Vec<i32> = markets::list(&db).await.unwrap().iter().map(|r| r.house_id.0).collect();
    assert_eq!(ids, vec![110, 125], "125 stays in markets");
    test_db.teardown().await;
}

#[tokio::test]
async fn an_unreachable_house_index_falls_back_to_the_stored_markets() {
    let (test_db, db, source, clock) = first_round().await;
    clock.set(T0 + Duration::minutes(10));
    source.fail_houses(SourceError::Status(500));
    source.script_all(&[110, 125], &not_modified());

    let second = scan_once(&db, &source, &clock, &sets_for(&[110, 125])).await;

    assert_eq!(second, report(0, 4, 0, 0), "known houses are still checked");
    test_db.teardown().await;
}

#[tokio::test]
async fn not_modified_without_a_stored_snapshot_is_a_failure() {
    let test_db = TestDb::new().await;
    let db = Db::from(test_db.pool.clone());
    let source = FakeSource::new(&[110]);
    source.script(110, ITEMS, not_modified());
    source.script(110, COMMODITIES, fresh_commodities(M0));

    let first = scan_once(&db, &source, &FixedClock::new(T0), &sets_for(&[110])).await;

    assert_eq!(first, report(1, 0, 1, 0), "the 304 is not treated as unchanged");
    let error = sqlx::query_scalar!("SELECT error FROM scans WHERE status = 'failed'")
        .fetch_one(&test_db.pool)
        .await
        .unwrap();
    assert!(error.unwrap().contains("no snapshot"), "the failure says why");
    test_db.teardown().await;
}

#[tokio::test]
async fn a_snapshot_stored_twice_or_older_counts_as_unchanged() {
    let (test_db, db, source, clock) = first_round().await;
    clock.set(T0 + Duration::minutes(10));
    source.script(110, ITEMS, fresh(M0));
    source.script(110, COMMODITIES, fresh_commodities(M0 - Duration::hours(1)));
    source.script_all(&[125], &not_modified());

    let second = scan_once(&db, &source, &clock, &sets_for(&[110, 125])).await;

    assert_eq!(second, report(0, 4, 0, 0), "duplicate and stale are unchanged");
    assert_eq!(scans(&test_db.pool, "ok").await, 4, "nothing stored twice");
    assert_eq!(
        markets::list(&db).await.unwrap().first().unwrap().items_checked_at,
        Some(T0 + Duration::minutes(10)),
        "the checked time still moved"
    );
    test_db.teardown().await;
}

#[tokio::test]
async fn a_snapshot_under_half_the_previous_one_is_rejected_and_counted() {
    let test_db = TestDb::new().await;
    let db = Db::from(test_db.pool.clone());
    let source = FakeSource::new(&[110]);
    source.script(110, ITEMS, fresh_with(M0, 1200));
    source.script(110, COMMODITIES, fresh_commodities(M0));
    let clock = FixedClock::new(T0);
    scan_once(&db, &source, &clock, &sets_for(&[110])).await;
    let m1 = M0 + Duration::hours(1);
    source.script(110, ITEMS, fresh_with(m1, 100));
    source.script(110, COMMODITIES, not_modified());

    let second = scan_once(&db, &source, &clock, &sets_for(&[110])).await;

    assert_eq!(second, report(0, 1, 0, 1), "one rejected, the commodities unchanged");
    assert_eq!(scans(&test_db.pool, "rejected").await, 1, "a rejected scan row");
    assert_eq!(active_listings(&test_db.pool, 110).await, 1202, "nothing was ended");
    test_db.teardown().await;
}

#[tokio::test]
async fn an_auth_failure_is_recorded_and_the_loop_goes_on() {
    let test_db = TestDb::new().await;
    let db = Db::from(test_db.pool.clone());
    let source = FakeSource::new(&[110, 125]);
    source.script(110, ITEMS, Err(SourceError::Auth));
    source.script(110, COMMODITIES, Err(SourceError::Http("connection reset".to_owned())));
    source.script(125, ITEMS, fresh(M0));
    source.script(125, COMMODITIES, Err(SourceError::Decode("bad json".to_owned())));

    let first = scan_once(&db, &source, &FixedClock::new(T0), &sets_for(&[110, 125])).await;

    assert_eq!(first, report(1, 0, 3, 0), "three failures, one stored");
    assert_eq!(scans(&test_db.pool, "failed").await, 3, "all three recorded");
    test_db.teardown().await;
}

fn pvp() -> Vec<HouseSet> {
    vec![HouseSet::new("pvp", 110, 113, 116)]
}

#[tokio::test]
async fn only_the_configured_houses_are_requested_and_stored() {
    let test_db = TestDb::new().await;
    let db = Db::from(test_db.pool.clone());
    let source = FakeSource::new(&[110, 113, 116, 112, 115, 118]);
    source.script_fresh_all(&[110, 113, 116], M0);

    let first = scan_once(&db, &source, &FixedClock::new(T0), &pvp()).await;

    assert_eq!(first, report(6, 0, 0, 0), "both kinds of the three configured houses");
    let mut asked: Vec<i32> = source.calls().iter().map(|c| c.house.0).collect();
    asked.sort_unstable();
    asked.dedup();
    assert_eq!(asked, vec![110, 113, 116], "112, 115 and 118 are never requested");
    let stored: Vec<i32> = markets::list(&db).await.unwrap().iter().map(|m| m.house_id.0).collect();
    assert_eq!(stored, vec![110, 113, 116], "no market for a house no set names");
    test_db.teardown().await;
}

#[tokio::test]
async fn a_configured_house_missing_from_the_index_is_skipped_without_a_failure() {
    let test_db = TestDb::new().await;
    let db = Db::from(test_db.pool.clone());
    let source = FakeSource::new(&[110, 113]);
    source.script_fresh_all(&[110, 113], M0);

    let first = scan_once(&db, &source, &FixedClock::new(T0), &pvp()).await;

    assert_eq!(first, report(4, 0, 0, 0), "the two listed houses are scanned");
    assert!(source.calls().iter().all(|c| c.house.0 != 116), "116 is not requested");
    assert_eq!(scans(&test_db.pool, "failed").await, 0, "skipping is not a failure");
    test_db.teardown().await;
}

#[tokio::test]
async fn markets_carry_their_ruleset_and_faction_and_a_removed_house_loses_them() {
    let test_db = TestDb::new().await;
    let db = Db::from(test_db.pool.clone());
    let source = FakeSource::new(&[110, 113, 116]);
    source.script_fresh_all(&[110, 113, 116], M0);
    let clock = FixedClock::new(T0);
    scan_once(&db, &source, &clock, &pvp()).await;
    let placed = |rows: Vec<rauction_persistence::MarketRow>| -> Vec<(i32, Option<String>, Option<Faction>)> {
        rows.into_iter().map(|m| (m.house_id.0, m.ruleset, m.faction)).collect()
    };
    assert_eq!(
        placed(markets::list(&db).await.unwrap()),
        vec![
            (110, Some("pvp".to_owned()), Some(Faction::Alliance)),
            (113, Some("pvp".to_owned()), Some(Faction::Horde)),
            (116, Some("pvp".to_owned()), Some(Faction::Neutral)),
        ],
        "after the first round"
    );

    // The configuration changes: 116 is no longer named, 110 and 113 swap their roles.
    let changed = vec![HouseSet::new("normal", 113, 110, 119)];
    clock.set(T0 + Duration::hours(2));
    source.script_all(&[110, 113], &not_modified());
    scan_once(&db, &source, &clock, &changed).await;

    assert_eq!(
        placed(markets::list(&db).await.unwrap()),
        vec![
            (110, Some("normal".to_owned()), Some(Faction::Horde)),
            (113, Some("normal".to_owned()), Some(Faction::Alliance)),
            (116, None, None),
        ],
        "moved, and cleared for the removed house"
    );
    test_db.teardown().await;
}

#[tokio::test]
async fn without_a_house_index_only_the_configured_stored_markets_are_scanned() {
    let (test_db, db, source, clock) = first_round().await;
    clock.set(T0 + Duration::minutes(10));
    source.clear_calls();
    source.fail_houses(SourceError::Decode("not the shape we expect".to_owned()));
    source.script_all(&[110], &not_modified());

    let second = scan_once(&db, &source, &clock, &sets_for(&[110])).await;

    assert_eq!(second, report(0, 2, 0, 0), "only house 110 of the two stored markets");
    assert!(source.calls().iter().all(|c| c.house.0 == 110), "125 is not named by any set");
    test_db.teardown().await;
}
