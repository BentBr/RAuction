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

use async_trait::async_trait;
use db::TestDb;
use fake_catalogue::FakeCatalogue;
use rauction_domain::{
    CatalogueItem, CatalogueSource, FixedClock, ItemClass, ItemId, ResolvedItem, SourceError,
    Tooltip,
};
use rauction_persistence::{Db, store_snapshot};
use rauction_scanner::{ScannerError, Shutdown, sync_catalogue};
use time::OffsetDateTime;
use time::macros::datetime;

const NOW: OffsetDateTime = datetime!(2026-11-30 12:00 UTC);

async fn db() -> (TestDb, Db) {
    let test_db = TestDb::new().await;
    let db = Db::from(test_db.pool.clone());
    (test_db, db)
}

async fn item_count(test_db: &TestDb) -> i64 {
    sqlx::query_scalar!("SELECT count(*) FROM items")
        .fetch_one(&test_db.pool)
        .await
        .unwrap()
        .unwrap()
}

fn never() -> Shutdown {
    Shutdown::channel().1
}

async fn list_items(db: &Db, ids: &[i32]) {
    let listings = ids.iter().zip(1_i64..).map(|(item, auction)| fixtures::listing(auction, *item));
    let listings: Vec<_> = listings.collect();
    let house = rauction_domain::HouseId(1);
    let kind = rauction_domain::SnapshotKind::Items;
    store_snapshot(db, house, kind, NOW, NOW, &listings, 0).await.unwrap();
}

#[tokio::test]
async fn syncs_2500_items_in_pages_of_1000_and_stops_at_the_empty_page() {
    let (test_db, db) = db().await;
    let source = FakeCatalogue::new(2500);

    let stored =
        sync_catalogue(&db, &source, &FixedClock::new(NOW), 1000, 30, 90, &never()).await.unwrap();

    assert_eq!(stored, 2500, "all items stored");
    assert_eq!(item_count(&test_db).await, 2500, "rows in the table");
    assert_eq!(
        *source.page_calls.lock().unwrap(),
        vec![0, 1000, 2000, 2500],
        "cursor advances by the highest id and the last call is the empty page"
    );
    test_db.teardown().await;
}

#[tokio::test]
async fn classes_and_subclasses_are_stored() {
    let (test_db, db) = db().await;
    sync_catalogue(&db, &FakeCatalogue::new(1), &FixedClock::new(NOW), 1000, 30, 90, &never())
        .await
        .unwrap();

    let sub = sqlx::query_scalar!("SELECT name FROM item_subclasses WHERE class_id = 2 AND id = 7")
        .fetch_one(&test_db.pool)
        .await
        .unwrap();
    assert_eq!(sub, "Sword", "subclass stored");
    test_db.teardown().await;
}

#[tokio::test]
async fn a_source_that_keeps_returning_the_same_page_is_an_error_not_a_loop() {
    let (test_db, db) = db().await;
    let mut source = FakeCatalogue::new(5);
    source.stuck = true;

    let result = sync_catalogue(&db, &source, &FixedClock::new(NOW), 1000, 30, 90, &never()).await;

    assert!(
        matches!(result, Err(ScannerError::NoProgress { after: ItemId(5) })),
        "stops with NoProgress at 5, got {result:?}"
    );
    assert_eq!(source.page_calls.lock().unwrap().len(), 2, "second call detects the repeat");
    assert_eq!(item_count(&test_db).await, 5, "the first page was stored");
    test_db.teardown().await;
}

#[tokio::test]
async fn icons_are_resolved_for_listed_items_only_and_none_is_remembered() {
    let (test_db, db) = db().await;
    let mut source = FakeCatalogue::new(4);
    source.icon_none.insert(2);
    list_items(&db, &[1, 2, 3]).await;

    sync_catalogue(&db, &source, &FixedClock::new(NOW), 1000, 30, 90, &never()).await.unwrap();

    let icons = sqlx::query!("SELECT id, icon_url FROM items ORDER BY id")
        .fetch_all(&test_db.pool)
        .await
        .unwrap();
    let icons: Vec<(i32, Option<String>)> = icons.into_iter().map(|r| (r.id, r.icon_url)).collect();
    assert_eq!(
        icons,
        vec![
            (1, Some("https://example.test/1.jpg".to_owned())),
            (2, Some(String::new())),
            (3, Some("https://example.test/3.jpg".to_owned())),
            (4, None),
        ],
        "listed items resolved, unlisted left alone, none stored as empty"
    );
    assert_eq!(*source.icon_calls.lock().unwrap(), vec![1, 2, 3], "one lookup per item");

    sync_catalogue(&db, &source, &FixedClock::new(NOW), 1000, 30, 90, &never()).await.unwrap();
    assert_eq!(source.icon_calls.lock().unwrap().len(), 3, "a second sync looks nothing up again");
    test_db.teardown().await;
}

#[tokio::test]
async fn a_failing_icon_lookup_is_skipped_and_does_not_loop() {
    let (test_db, db) = db().await;
    let mut source = FakeCatalogue::new(3);
    source.icon_failures.insert(1);
    list_items(&db, &[1, 2, 3]).await;

    let stored =
        sync_catalogue(&db, &source, &FixedClock::new(NOW), 1000, 30, 90, &never()).await.unwrap();

    assert_eq!(stored, 3, "the sync still succeeds");
    let first = sqlx::query_scalar!("SELECT icon_url FROM items WHERE id = 1")
        .fetch_one(&test_db.pool)
        .await
        .unwrap();
    assert_eq!(first, None, "the failed item is retried at the next sync");
    let calls = source.icon_calls.lock().unwrap().clone();
    assert_eq!(
        calls.iter().filter(|id| **id == 1).count(),
        1,
        "looked up once per sync: {calls:?}"
    );
    test_db.teardown().await;
}

#[tokio::test]
async fn an_auth_failure_on_an_icon_lookup_aborts_the_sync() {
    struct AuthFails(FakeCatalogue);
    #[async_trait]
    impl CatalogueSource for AuthFails {
        async fn item_page(&self, a: ItemId) -> Result<Vec<CatalogueItem>, SourceError> {
            self.0.item_page(a).await
        }
        async fn item(&self, id: ItemId) -> Result<Option<ResolvedItem>, SourceError> {
            self.0.item(id).await
        }
        async fn tooltip(&self, id: ItemId) -> Result<Option<Tooltip>, SourceError> {
            self.0.tooltip(id).await
        }
        async fn classes(&self) -> Result<Vec<ItemClass>, SourceError> {
            self.0.classes().await
        }
        async fn icon_url(&self, _id: ItemId) -> Result<Option<String>, SourceError> {
            Err(SourceError::Auth)
        }
    }
    let (test_db, db) = db().await;
    list_items(&db, &[1]).await;

    let result = sync_catalogue(
        &db,
        &AuthFails(FakeCatalogue::new(1)),
        &FixedClock::new(NOW),
        1000,
        30,
        90,
        &never(),
    )
    .await;

    assert!(matches!(result, Err(ScannerError::Source(SourceError::Auth))), "got {result:?}");
    test_db.teardown().await;
}

#[tokio::test]
async fn a_requested_shutdown_stops_between_pages() {
    let (test_db, db) = db().await;
    let (trigger, stop) = Shutdown::channel();
    trigger.trigger();

    let stored =
        sync_catalogue(&db, &FakeCatalogue::new(2500), &FixedClock::new(NOW), 1000, 30, 90, &stop)
            .await
            .unwrap();

    assert_eq!(stored, 0, "nothing fetched after the request");
    test_db.teardown().await;
}

// --- listed items missing from the catalogue -----------------------------

#[tokio::test]
async fn listed_items_missing_from_the_search_are_looked_up_and_unresolvable_ones_get_a_placeholder()
 {
    let (test_db, db) = db().await;
    let mut source = FakeCatalogue::new(2);
    source.resolvable.extend([50, 51]);
    list_items(&db, &[1, 2, 50, 51, 52]).await;

    let stored =
        sync_catalogue(&db, &source, &FixedClock::new(NOW), 1000, 30, 90, &never()).await.unwrap();

    assert_eq!(stored, 4, "two from the search, two resolved one by one");
    assert_eq!(*source.item_calls.lock().unwrap(), vec![50, 51, 52], "only the missing ones");
    let rows = sqlx::query!(
        "SELECT id, name, lookup_failed_at, icon_url FROM items WHERE id >= 50 ORDER BY id"
    )
    .fetch_all(&test_db.pool)
    .await
    .unwrap();
    let rows: Vec<(i32, String, bool, Option<String>)> = rows
        .into_iter()
        .map(|r| (r.id, r.name, r.lookup_failed_at.is_some(), r.icon_url))
        .collect();
    assert_eq!(
        rows,
        vec![
            (50, "Item 50".to_owned(), false, Some("https://example.test/50.jpg".to_owned())),
            (51, "Item 51".to_owned(), false, Some("https://example.test/51.jpg".to_owned())),
            (52, String::new(), true, Some("https://example.test/52.jpg".to_owned())),
        ],
        "found items are named; the unresolved one is a placeholder that still got its icon"
    );
    test_db.teardown().await;
}

#[tokio::test]
async fn a_placeholder_is_not_asked_for_again_before_seven_days_have_passed() {
    let (test_db, db) = db().await;
    let source = FakeCatalogue::new(1);
    list_items(&db, &[1, 52]).await;
    let clock = FixedClock::new(NOW);

    sync_catalogue(&db, &source, &clock, 1000, 30, 90, &never()).await.unwrap();
    sync_catalogue(&db, &source, &clock, 1000, 30, 90, &never()).await.unwrap();
    assert_eq!(*source.item_calls.lock().unwrap(), vec![52], "once");

    clock.set(NOW + time::Duration::days(6));
    sync_catalogue(&db, &source, &clock, 1000, 30, 90, &never()).await.unwrap();
    assert_eq!(source.item_calls.lock().unwrap().len(), 1, "day 6: still not due");

    clock.set(NOW + time::Duration::days(8));
    sync_catalogue(&db, &source, &clock, 1000, 30, 90, &never()).await.unwrap();
    assert_eq!(*source.item_calls.lock().unwrap(), vec![52, 52], "day 8: tried again");
    test_db.teardown().await;
}

#[tokio::test]
async fn a_transient_lookup_error_is_neither_a_placeholder_nor_a_loop() {
    let (test_db, db) = db().await;
    let mut source = FakeCatalogue::new(1);
    source.item_failures.insert(52);
    source.resolvable.insert(53);
    list_items(&db, &[1, 52, 53]).await;

    sync_catalogue(&db, &source, &FixedClock::new(NOW), 1000, 30, 90, &never()).await.unwrap();

    assert_eq!(*source.item_calls.lock().unwrap(), vec![52, 53], "one try each, then on");
    let row = sqlx::query_scalar!("SELECT count(*) FROM items WHERE id = 52")
        .fetch_one(&test_db.pool)
        .await
        .unwrap();
    assert_eq!(row, Some(0), "no placeholder: it is retried at the next sync");
    test_db.teardown().await;
}

#[tokio::test]
async fn an_auth_failure_on_an_item_lookup_aborts_the_sync() {
    struct AuthFails(FakeCatalogue);
    #[async_trait]
    impl CatalogueSource for AuthFails {
        async fn item_page(&self, a: ItemId) -> Result<Vec<CatalogueItem>, SourceError> {
            self.0.item_page(a).await
        }
        async fn item(&self, _id: ItemId) -> Result<Option<ResolvedItem>, SourceError> {
            Err(SourceError::Auth)
        }
        async fn tooltip(&self, id: ItemId) -> Result<Option<Tooltip>, SourceError> {
            self.0.tooltip(id).await
        }
        async fn classes(&self) -> Result<Vec<ItemClass>, SourceError> {
            self.0.classes().await
        }
        async fn icon_url(&self, id: ItemId) -> Result<Option<String>, SourceError> {
            self.0.icon_url(id).await
        }
    }
    let (test_db, db) = db().await;
    list_items(&db, &[1, 52]).await;

    let result = sync_catalogue(
        &db,
        &AuthFails(FakeCatalogue::new(1)),
        &FixedClock::new(NOW),
        1000,
        30,
        90,
        &never(),
    )
    .await;

    assert!(matches!(result, Err(ScannerError::Source(SourceError::Auth))), "got {result:?}");
    test_db.teardown().await;
}

#[tokio::test]
async fn the_name_pass_stops_for_this_sync_after_five_failed_requests_in_a_row() {
    let (test_db, db) = db().await;
    let ids: Vec<i32> = (60..70).collect();
    list_items(&db, &ids).await;
    let mut source = FakeCatalogue::new(0);
    source.item_failures.extend(ids.iter().copied());

    sync_catalogue(&db, &source, &FixedClock::new(NOW), 1000, 30, 90, &never()).await.unwrap();

    assert_eq!(
        source.item_calls.lock().unwrap().clone(),
        vec![60, 61, 62, 63, 64],
        "five failed lookups end the pass"
    );
    test_db.teardown().await;
}

#[tokio::test]
async fn the_icon_pass_stops_for_this_sync_after_five_failed_requests_in_a_row() {
    let (test_db, db) = db().await;
    let ids: Vec<i32> = (1..=9).collect();
    list_items(&db, &ids).await;
    let mut source = FakeCatalogue::new(9);
    source.icon_failures.extend(ids.iter().copied());

    sync_catalogue(&db, &source, &FixedClock::new(NOW), 1000, 30, 90, &never()).await.unwrap();

    assert_eq!(source.icon_calls.lock().unwrap().len(), 5, "five failed lookups end the pass");
    test_db.teardown().await;
}

#[tokio::test]
async fn names_behind_items_that_fail_with_a_500_are_served_in_the_next_sync() {
    let (test_db, db) = db().await;
    let ids: Vec<i32> = (60..=66).collect();
    list_items(&db, &ids).await;
    let mut source = FakeCatalogue::new(0);
    source.resolvable.extend([65, 66]);
    source.item_errors.extend((60..=64).map(|id| (id, SourceError::Status(500))));

    sync_catalogue(&db, &source, &FixedClock::new(NOW), 1000, 30, 90, &never()).await.unwrap();
    assert_eq!(item_count(&test_db).await, 0, "the first sync stops after five 500s");
    sync_catalogue(&db, &source, &FixedClock::new(NOW), 1000, 30, 90, &never()).await.unwrap();

    let named: i64 = sqlx::query_scalar!("SELECT count(*) FROM items WHERE name <> ''")
        .fetch_one(&test_db.pool)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(named, 2, "65 and 66 are named although 60 to 64 still fail");
    test_db.teardown().await;
}

#[tokio::test]
async fn names_behind_items_with_an_error_of_their_own_are_served_in_the_same_sync() {
    let (test_db, db) = db().await;
    let ids: Vec<i32> = (60..=67).collect();
    list_items(&db, &ids).await;
    let mut source = FakeCatalogue::new(0);
    source.resolvable.extend([66, 67]);
    source.item_errors.extend((60..=65).map(|id| (id, SourceError::Decode("bad".to_owned()))));

    sync_catalogue(&db, &source, &FixedClock::new(NOW), 1000, 30, 90, &never()).await.unwrap();

    assert_eq!(source.item_calls.lock().unwrap().len(), 8, "every item is asked once");
    assert_eq!(item_count(&test_db).await, 2, "66 and 67 are stored");
    test_db.teardown().await;
}

#[tokio::test]
async fn icons_behind_items_that_fail_with_a_500_are_served_in_the_next_sync() {
    let (test_db, db) = db().await;
    let ids: Vec<i32> = (1..=7).collect();
    list_items(&db, &ids).await;
    let mut source = FakeCatalogue::new(7);
    source.icon_errors.extend((1..=5).map(|id| (id, SourceError::Status(503))));

    sync_catalogue(&db, &source, &FixedClock::new(NOW), 1000, 30, 90, &never()).await.unwrap();
    assert_eq!(source.icon_calls.lock().unwrap().clone(), vec![1, 2, 3, 4, 5], "first sync");
    sync_catalogue(&db, &source, &FixedClock::new(NOW), 1000, 30, 90, &never()).await.unwrap();

    let with_icon: i64 =
        sqlx::query_scalar!("SELECT count(*) FROM items WHERE icon_url IS NOT NULL")
            .fetch_one(&test_db.pool)
            .await
            .unwrap()
            .unwrap();
    assert_eq!(with_icon, 2, "6 and 7 got their icons in the second sync");
    test_db.teardown().await;
}
