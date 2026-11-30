#![expect(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] fns: unwrap is the assertion"
)]

mod common;

use common::TestDb;
use rauction_domain::{
    AuctionId, CatalogueItem, Copper, HouseId, ItemClass, ItemId, Listing, SnapshotKind, TimeLeft,
    Variant,
};
use rauction_persistence::catalogue::{items_missing_icon, set_icon, upsert_classes, upsert_items};
use rauction_persistence::store_snapshot;
use time::OffsetDateTime;
use time::macros::datetime;

const fn t0() -> OffsetDateTime {
    datetime!(2026-11-30 10:00 UTC)
}

fn item(id: i32, name: &str) -> CatalogueItem {
    CatalogueItem {
        id: ItemId(id),
        name: name.to_owned(),
        quality: "COMMON".to_owned(),
        class_id: 2,
        subclass_id: 7,
        level: 10,
        required_level: 5,
        media_id: id,
    }
}

async fn icon_of(db: &TestDb, id: i32) -> Option<String> {
    sqlx::query_scalar!("SELECT icon_url FROM items WHERE id = $1", id)
        .fetch_one(&db.pool)
        .await
        .unwrap()
}

/// Store one items snapshot that lists the given items, so they count as "are or were listed".
async fn list_items(db: &TestDb, items: &[i32]) {
    let listings: Vec<Listing> = (1_i64..)
        .zip(items)
        .map(|(auction, item)| Listing {
            auction_id: AuctionId(auction),
            item_id: ItemId(*item),
            variant: Variant::none(),
            quantity: 1,
            unit_price: Copper(100),
            bid: None,
            time_left: TimeLeft::Long,
        })
        .collect();
    let at = t0();
    store_snapshot(&db.pool, HouseId(1), SnapshotKind::Items, at, at, &listings, 0).await.unwrap();
}

#[tokio::test]
async fn upsert_items_twice_updates_fields_and_keeps_the_icon() {
    let db = TestDb::new().await;
    let now = datetime!(2026-11-30 10:00 UTC);
    let later = datetime!(2026-12-01 10:00 UTC);

    let written =
        upsert_items(&db.pool, &[item(1, "Sword"), item(2, "Shield")], now).await.unwrap();
    assert_eq!(written, 2, "two rows written");
    set_icon(&db.pool, ItemId(1), Some("https://example.test/1.jpg")).await.unwrap();

    upsert_items(&db.pool, &[item(1, "Better Sword")], later).await.unwrap();

    let row = sqlx::query!("SELECT name, synced_at, icon_url FROM items WHERE id = 1")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(row.name, "Better Sword", "name updated");
    assert_eq!(row.synced_at, later, "synced_at is the passed time");
    assert_eq!(row.icon_url.as_deref(), Some("https://example.test/1.jpg"), "icon kept");
    assert_eq!(icon_of(&db, 2).await, None, "other item untouched");
    db.teardown().await;
}

#[tokio::test]
async fn upsert_items_of_nothing_writes_nothing() {
    let db = TestDb::new().await;
    let written = upsert_items(&db.pool, &[], t0()).await.unwrap();
    assert_eq!(written, 0, "nothing written");
    db.teardown().await;
}

#[tokio::test]
async fn upsert_items_keeps_a_stored_name_and_quality_when_the_new_ones_are_empty() {
    let db = TestDb::new().await;
    upsert_items(&db.pool, &[item(1, "Sword")], t0()).await.unwrap();

    let blank =
        CatalogueItem { name: String::new(), quality: String::new(), level: 12, ..item(1, "") };
    upsert_items(&db.pool, &[blank], t0()).await.unwrap();

    let row = sqlx::query!("SELECT name, quality, level FROM items WHERE id = 1")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(row.name, "Sword", "name kept");
    assert_eq!(row.quality, "COMMON", "quality kept");
    assert_eq!(row.level, 12, "other fields still update");
    db.teardown().await;
}

#[tokio::test]
async fn upsert_items_stores_an_empty_name_for_a_new_item() {
    let db = TestDb::new().await;
    upsert_items(&db.pool, &[CatalogueItem { name: String::new(), ..item(9, "") }], t0())
        .await
        .unwrap();
    let name = sqlx::query_scalar!("SELECT name FROM items WHERE id = 9")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(name, "", "a first sync may carry no name");
    db.teardown().await;
}

#[tokio::test]
async fn upsert_items_keeps_the_last_duplicate_in_one_call() {
    let db = TestDb::new().await;
    upsert_items(&db.pool, &[item(1, "First"), item(1, "Second")], t0()).await.unwrap();
    let name = sqlx::query_scalar!("SELECT name FROM items WHERE id = 1")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(name, "Second", "the last duplicate wins, no error");
    db.teardown().await;
}

#[tokio::test]
async fn items_missing_icon_only_returns_listed_items_without_an_icon() {
    let db = TestDb::new().await;
    upsert_items(
        &db.pool,
        &[
            item(1, "Listed"),
            item(2, "Never listed"),
            item(3, "Listed, gone"),
            item(4, "Has icon"),
            item(5, "Resolved to none"),
        ],
        t0(),
    )
    .await
    .unwrap();
    list_items(&db, &[1, 3, 4, 5]).await;
    set_icon(&db.pool, ItemId(4), Some("https://example.test/4.jpg")).await.unwrap();
    set_icon(&db.pool, ItemId(5), None).await.unwrap();

    let missing = items_missing_icon(&db.pool, 10).await.unwrap();
    assert_eq!(missing, vec![ItemId(1), ItemId(3)], "never-listed, iconed and '' are skipped");
    assert_eq!(icon_of(&db, 5).await.as_deref(), Some(""), "None is stored as an empty string");
    db.teardown().await;
}

#[tokio::test]
async fn items_missing_icon_counts_items_that_were_only_in_item_daily() {
    let db = TestDb::new().await;
    upsert_items(&db.pool, &[item(1, "Was listed"), item(2, "Never")], t0()).await.unwrap();
    sqlx::query!(
        "INSERT INTO item_daily (house_id, day, item_id, variant, min_price, median_price, \
         avg_quantity) VALUES (1, '2026-11-01', 1, '', 10, 10, 1)"
    )
    .execute(&db.pool)
    .await
    .unwrap();

    let missing = items_missing_icon(&db.pool, 10).await.unwrap();
    assert_eq!(missing, vec![ItemId(1)], "item_daily history counts as was listed");
    db.teardown().await;
}

#[tokio::test]
async fn items_missing_icon_respects_the_limit_and_orders_by_id() {
    let db = TestDb::new().await;
    upsert_items(&db.pool, &[item(3, "c"), item(1, "a"), item(2, "b")], t0()).await.unwrap();
    list_items(&db, &[1, 2, 3]).await;

    let missing = items_missing_icon(&db.pool, 2).await.unwrap();
    assert_eq!(missing, vec![ItemId(1), ItemId(2)], "first two by id");
    assert!(items_missing_icon(&db.pool, 0).await.unwrap().is_empty(), "limit 0");
    db.teardown().await;
}

#[tokio::test]
async fn set_icon_on_an_unknown_item_changes_nothing() {
    let db = TestDb::new().await;
    set_icon(&db.pool, ItemId(404), Some("https://example.test/x.jpg")).await.unwrap();
    let count =
        sqlx::query_scalar!("SELECT count(*) FROM items").fetch_one(&db.pool).await.unwrap();
    assert_eq!(count, Some(0), "no row appears");
    db.teardown().await;
}

#[tokio::test]
async fn upsert_classes_stores_subclasses_and_is_repeatable() {
    let db = TestDb::new().await;
    let first = vec![
        ItemClass {
            id: 7,
            name: "Trade Goods".to_owned(),
            subclasses: vec![(5, "Cloth".to_owned())],
        },
        ItemClass { id: 0, name: "Consumable".to_owned(), subclasses: vec![] },
    ];
    upsert_classes(&db.pool, &first).await.unwrap();

    let second = vec![ItemClass {
        id: 7,
        name: "Trade Goods (renamed)".to_owned(),
        subclasses: vec![(5, "Cloth (renamed)".to_owned()), (8, "Other".to_owned())],
    }];
    upsert_classes(&db.pool, &second).await.unwrap();

    let classes = sqlx::query!("SELECT id, name FROM item_classes ORDER BY id")
        .fetch_all(&db.pool)
        .await
        .unwrap();
    let classes: Vec<(i32, String)> = classes.into_iter().map(|c| (c.id, c.name)).collect();
    assert_eq!(
        classes,
        vec![(0, "Consumable".to_owned()), (7, "Trade Goods (renamed)".to_owned())],
        "renamed, untouched class kept"
    );
    let subs = sqlx::query!("SELECT class_id, id, name FROM item_subclasses ORDER BY class_id, id")
        .fetch_all(&db.pool)
        .await
        .unwrap();
    let subs: Vec<(i32, i32, String)> =
        subs.into_iter().map(|s| (s.class_id, s.id, s.name)).collect();
    assert_eq!(
        subs,
        vec![(7, 5, "Cloth (renamed)".to_owned()), (7, 8, "Other".to_owned())],
        "subclasses upserted"
    );
    db.teardown().await;
}

#[tokio::test]
async fn upsert_classes_of_nothing_is_ok() {
    let db = TestDb::new().await;
    upsert_classes(&db.pool, &[]).await.unwrap();
    db.teardown().await;
}
