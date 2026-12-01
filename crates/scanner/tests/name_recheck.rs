//! Names that came from the fallback namespace are looked up again periodically.
#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "test helpers outside #[test] fns: unwrap is the assertion, fixture arithmetic cannot overflow"
)]

#[path = "../../persistence/tests/common/mod.rs"]
mod db;
#[path = "common/fake_catalogue.rs"]
mod fake_catalogue;
#[path = "common/fixtures.rs"]
#[expect(dead_code, reason = "this test uses only the listing fixture")]
mod fixtures;

use db::TestDb;
use fake_catalogue::FakeCatalogue;
use rauction_domain::{FixedClock, HouseId, SnapshotKind};
use rauction_persistence::{Db, store_snapshot};
use rauction_scanner::{ScannerError, Shutdown, sync_catalogue};
use time::macros::datetime;
use time::{Duration, OffsetDateTime};

const NOW: OffsetDateTime = datetime!(2026-11-30 12:00 UTC);
const RECHECK_DAYS: u16 = 30;

fn after_days(days: i64) -> FixedClock {
    FixedClock::new(NOW + Duration::days(days))
}

async fn setup(listed: &[i32]) -> (TestDb, Db) {
    let test_db = TestDb::new().await;
    let db = Db::from(test_db.pool.clone());
    let listings: Vec<_> =
        listed.iter().zip(1_i64..).map(|(item, n)| fixtures::listing(n, *item)).collect();
    store_snapshot(&db, HouseId(1), SnapshotKind::Items, NOW, NOW, &listings, 0).await.unwrap();
    (test_db, db)
}

async fn sync(db: &Db, source: &FakeCatalogue, clock: &FixedClock) {
    let stop = Shutdown::channel().1;
    sync_catalogue(db, source, clock, 1000, RECHECK_DAYS, 90, &stop).await.unwrap();
}

fn calls(source: &FakeCatalogue) -> Vec<i32> {
    source.item_calls.lock().unwrap().clone()
}

async fn state(test_db: &TestDb, id: i32) -> (String, String, Option<OffsetDateTime>) {
    let row =
        sqlx::query!("SELECT name, name_source, name_checked_at FROM items WHERE id = $1", id)
            .fetch_one(&test_db.pool)
            .await
            .unwrap();
    (row.name, row.name_source, row.name_checked_at)
}

/// A source whose catalogue covers item 1 and whose fallback names item 60 and 61.
fn source_with_fallback_items() -> FakeCatalogue {
    let mut source = FakeCatalogue::new(1);
    source.fallback_named.extend([60, 61]);
    source
}

#[tokio::test]
async fn a_name_from_the_fallback_is_checked_again_once_per_period_and_not_the_next_day() {
    let (test_db, db) = setup(&[1, 60]).await;
    let source = source_with_fallback_items();

    sync(&db, &source, &after_days(0)).await;
    assert_eq!(calls(&source), vec![60], "resolved once as a missing item");
    assert_eq!(
        state(&test_db, 60).await,
        ("Classic 60".to_owned(), "fallback".to_owned(), Some(NOW)),
        "stored with its source"
    );

    sync(&db, &source, &after_days(29)).await;
    assert_eq!(calls(&source), vec![60], "day 29: not due");
    sync(&db, &source, &after_days(30)).await;
    assert_eq!(calls(&source), vec![60], "exactly day 30: not due yet");

    sync(&db, &source, &after_days(31)).await;
    assert_eq!(calls(&source), vec![60, 60], "day 31: looked up again");
    assert_eq!(state(&test_db, 60).await.2, Some(NOW + Duration::days(31)), "the check time moved");

    sync(&db, &source, &after_days(32)).await;
    assert_eq!(calls(&source), vec![60, 60], "the next day: not again");
    test_db.teardown().await;
}

#[tokio::test]
async fn a_catalogue_hit_on_recheck_switches_the_item_to_the_catalogue_for_good() {
    let (test_db, db) = setup(&[1, 60]).await;
    let mut source = source_with_fallback_items();
    sync(&db, &source, &after_days(0)).await;
    source.fallback_named.clear();
    source.resolvable.insert(60);

    sync(&db, &source, &after_days(31)).await;

    assert_eq!(
        state(&test_db, 60).await,
        ("Item 60".to_owned(), "catalogue".to_owned(), Some(NOW + Duration::days(31))),
        "Forever's name and source"
    );
    sync(&db, &source, &after_days(100)).await;
    assert_eq!(calls(&source), vec![60, 60], "a catalogue item is not re-checked");
    test_db.teardown().await;
}

#[tokio::test]
async fn a_fallback_hit_on_recheck_updates_the_name_and_the_check_time() {
    let (test_db, db) = setup(&[1, 60]).await;
    let mut source = source_with_fallback_items();
    sync(&db, &source, &after_days(0)).await;
    source.fallback_named.clear();
    source.fallback_named.insert(60);
    sqlx::query!("UPDATE items SET name = 'Stale Name' WHERE id = 60")
        .execute(&test_db.pool)
        .await
        .unwrap();

    sync(&db, &source, &after_days(31)).await;

    assert_eq!(
        state(&test_db, 60).await,
        ("Classic 60".to_owned(), "fallback".to_owned(), Some(NOW + Duration::days(31))),
        "renamed from the fallback, still fallback"
    );
    test_db.teardown().await;
}

#[tokio::test]
async fn a_miss_in_both_namespaces_keeps_the_name_and_only_moves_the_check_time() {
    let (test_db, db) = setup(&[1, 60]).await;
    let mut source = source_with_fallback_items();
    sync(&db, &source, &after_days(0)).await;
    source.fallback_named.clear();

    sync(&db, &source, &after_days(31)).await;

    assert_eq!(
        state(&test_db, 60).await,
        ("Classic 60".to_owned(), "fallback".to_owned(), Some(NOW + Duration::days(31))),
        "the name is never blanked"
    );
    let failed = sqlx::query_scalar!("SELECT lookup_failed_at FROM items WHERE id = 60")
        .fetch_one(&test_db.pool)
        .await
        .unwrap();
    assert_eq!(failed, None, "a re-check miss is not a placeholder");
    sync(&db, &source, &after_days(32)).await;
    assert_eq!(calls(&source), vec![60, 60], "and it is asked again only after the period");
    test_db.teardown().await;
}

#[tokio::test]
async fn items_are_rechecked_oldest_first_and_a_transient_error_does_not_loop() {
    let (test_db, db) = setup(&[1, 60, 61]).await;
    let mut source = source_with_fallback_items();
    sync(&db, &source, &after_days(0)).await;
    // 61 was checked later than 60, so 60 is the older.
    sqlx::query!("UPDATE items SET name_checked_at = $1 WHERE id = 61", NOW + Duration::days(1))
        .execute(&test_db.pool)
        .await
        .unwrap();
    source.item_calls.lock().unwrap().clear();
    source.item_failures.insert(60);

    sync(&db, &source, &after_days(40)).await;

    assert_eq!(calls(&source), vec![60, 61], "oldest first, one try each");
    assert_eq!(
        state(&test_db, 60).await.2,
        Some(NOW),
        "the failed check leaves no trace, the next sync tries again"
    );
    test_db.teardown().await;
}

#[tokio::test]
async fn the_period_comes_from_the_setting() {
    let (test_db, db) = setup(&[1, 60]).await;
    let source = source_with_fallback_items();
    let stop = Shutdown::channel().1;
    sync_catalogue(&db, &source, &after_days(0), 1000, 7, 90, &stop).await.unwrap();

    sync_catalogue(&db, &source, &after_days(7), 1000, 7, 90, &stop).await.unwrap();
    assert_eq!(calls(&source), vec![60], "7 days with a 7 day period: not due");
    sync_catalogue(&db, &source, &after_days(8), 1000, 7, 90, &stop).await.unwrap();
    assert_eq!(calls(&source), vec![60, 60], "8 days: due");
    test_db.teardown().await;
}

#[tokio::test]
async fn an_auth_failure_during_a_recheck_aborts_the_sync() {
    let (test_db, db) = setup(&[1, 60]).await;
    let mut source = source_with_fallback_items();
    sync(&db, &source, &after_days(0)).await;
    source.item_auth_fails = true;
    let stop = Shutdown::channel().1;

    let result = sync_catalogue(&db, &source, &after_days(31), 1000, RECHECK_DAYS, 90, &stop).await;

    assert!(
        matches!(result, Err(ScannerError::Source(rauction_domain::SourceError::Auth))),
        "got {result:?}"
    );
    test_db.teardown().await;
}
