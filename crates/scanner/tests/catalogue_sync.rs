#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "test helpers outside #[test] fns: unwrap is the assertion, fixture arithmetic cannot overflow"
)]

#[path = "../../persistence/tests/common/mod.rs"]
mod db;
#[path = "common/fixtures.rs"]
#[expect(dead_code, reason = "this test uses only the listing fixture")]
mod fixtures;

use std::collections::HashSet;
use std::sync::Mutex;

use async_trait::async_trait;
use db::TestDb;
use rauction_domain::{CatalogueItem, CatalogueSource, FixedClock, ItemClass, ItemId, SourceError};
use rauction_persistence::{Db, store_snapshot};
use rauction_scanner::{ScannerError, Shutdown, sync_catalogue};
use time::OffsetDateTime;
use time::macros::datetime;

const NOW: OffsetDateTime = datetime!(2026-11-30 12:00 UTC);

fn item(id: i32) -> CatalogueItem {
    CatalogueItem {
        id: ItemId(id),
        name: format!("Item {id}"),
        quality: "COMMON".to_owned(),
        class_id: 2,
        subclass_id: 7,
        level: 1,
        required_level: 1,
        media_id: id,
    }
}

/// A catalogue of items `1..=total`, served in pages of `page_size`, with scripted icons.
#[derive(Debug)]
struct FakeCatalogue {
    total: i32,
    page_size: usize,
    /// Return the first page again and again, ignoring the cursor.
    stuck: bool,
    page_calls: Mutex<Vec<i32>>,
    icon_failures: HashSet<i32>,
    icon_none: HashSet<i32>,
    icon_calls: Mutex<Vec<i32>>,
}

impl FakeCatalogue {
    fn new(total: i32) -> Self {
        Self {
            total,
            page_size: 1000,
            stuck: false,
            page_calls: Mutex::new(Vec::new()),
            icon_failures: HashSet::new(),
            icon_none: HashSet::new(),
            icon_calls: Mutex::new(Vec::new()),
        }
    }
}

#[async_trait]
impl CatalogueSource for FakeCatalogue {
    async fn item_page(&self, after_id: ItemId) -> Result<Vec<CatalogueItem>, SourceError> {
        self.page_calls.lock().unwrap().push(after_id.0);
        let after = if self.stuck { 0 } else { after_id.0 };
        Ok(((after + 1)..=self.total).take(self.page_size).map(item).collect())
    }

    async fn classes(&self) -> Result<Vec<ItemClass>, SourceError> {
        Ok(vec![ItemClass {
            id: 2,
            name: "Weapon".to_owned(),
            subclasses: vec![(7, "Sword".to_owned())],
        }])
    }

    async fn icon_url(&self, id: ItemId) -> Result<Option<String>, SourceError> {
        self.icon_calls.lock().unwrap().push(id.0);
        if self.icon_failures.contains(&id.0) {
            return Err(SourceError::Status(429));
        }
        if self.icon_none.contains(&id.0) {
            return Ok(None);
        }
        Ok(Some(format!("https://example.test/{}.jpg", id.0)))
    }
}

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

    let stored = sync_catalogue(&db, &source, &FixedClock::new(NOW), 1000, &never()).await.unwrap();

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
    sync_catalogue(&db, &FakeCatalogue::new(1), &FixedClock::new(NOW), 1000, &never())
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

    let result = sync_catalogue(&db, &source, &FixedClock::new(NOW), 1000, &never()).await;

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

    sync_catalogue(&db, &source, &FixedClock::new(NOW), 1000, &never()).await.unwrap();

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

    sync_catalogue(&db, &source, &FixedClock::new(NOW), 1000, &never()).await.unwrap();
    assert_eq!(source.icon_calls.lock().unwrap().len(), 3, "a second sync looks nothing up again");
    test_db.teardown().await;
}

#[tokio::test]
async fn a_failing_icon_lookup_is_skipped_and_does_not_loop() {
    let (test_db, db) = db().await;
    let mut source = FakeCatalogue::new(3);
    source.icon_failures.insert(1);
    list_items(&db, &[1, 2, 3]).await;

    let stored = sync_catalogue(&db, &source, &FixedClock::new(NOW), 1000, &never()).await.unwrap();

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

    let stored = sync_catalogue(&db, &FakeCatalogue::new(2500), &FixedClock::new(NOW), 1000, &stop)
        .await
        .unwrap();

    assert_eq!(stored, 0, "nothing fetched after the request");
    test_db.teardown().await;
}
