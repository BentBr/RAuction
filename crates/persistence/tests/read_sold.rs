//! The sold estimate shown by the item list and the variant list.
#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "test helpers outside #[test] fns: unwrap is the assertion, date arithmetic cannot overflow"
)]

#[path = "common/read_catalogue_fixtures.rs"]
mod catalogue_fixtures;
mod common;
#[path = "common/read_daily_fixtures.rs"]
mod daily_fixtures;
#[path = "common/read_fixtures.rs"]
mod fixtures;

use catalogue_fixtures::{catalogue_item, seed_catalogue, seed_classes};
use common::TestDb;
use daily_fixtures::{daily, today};
use fixtures::{HOUSE, handle, items_snapshot, t0};
use rauction_domain::views::{ItemFilter, ItemSort, Page};
use rauction_domain::{HouseId, ItemId};
use rauction_persistence::read::{item_variants, list_items};
use time::Duration;

async fn seeded() -> TestDb {
    let db = TestDb::new().await;
    seed_classes(&db).await;
    seed_catalogue(
        &db,
        &[
            catalogue_item(1, "Linen Cloth", "COMMON", 0, 1, 1),
            catalogue_item(2, "Iron Sword", "EPIC", 2, 7, 20),
        ],
    )
    .await;
    items_snapshot(
        &db,
        t0(),
        &[(1, 1, "", 1, 100), (2, 2, "a", 1, 500), (3, 2, "b", 1, 600), (4, 2, "c", 1, 700)],
    )
    .await;
    db
}

async fn sold_of_item(db: &TestDb, item: i32) -> i64 {
    let filter = ItemFilter { listed_only: true, ..ItemFilter::default() };
    let (rows, _) =
        list_items(&handle(db), HOUSE, &filter, ItemSort::Name, false, Page::new(1, 100), today())
            .await
            .unwrap();
    rows.iter().find(|r| r.item_id == ItemId(item)).unwrap().sold_per_day
}

#[tokio::test]
async fn sold_per_day_is_rounded_down() {
    let db = seeded().await;
    daily(&db, HOUSE, 1, "", today() - Duration::days(1), 100, 3).await;
    daily(&db, HOUSE, 1, "", today() - Duration::days(2), 100, 4).await;

    assert_eq!(sold_of_item(&db, 1).await, 3, "7 sold over 2 days is 3, not 4");
    let variants = item_variants(&handle(&db), HOUSE, ItemId(1), today()).await.unwrap();
    assert_eq!(variants[0].sold_per_day, 3, "the same for the variant list");
    db.teardown().await;
}

#[tokio::test]
async fn an_item_floors_once_over_its_variants() {
    let db = seeded().await;
    for variant in ["a", "b", "c"] {
        daily(&db, HOUSE, 2, variant, today() - Duration::days(1), 500, 1).await;
        daily(&db, HOUSE, 2, variant, today() - Duration::days(2), 500, 0).await;
    }

    assert_eq!(sold_of_item(&db, 2).await, 1, "3 sold over 2 days is 1, not three times 0 or 1");
    let variants = item_variants(&handle(&db), HOUSE, ItemId(2), today()).await.unwrap();
    assert_eq!(
        variants.iter().map(|v| v.sold_per_day).collect::<Vec<_>>(),
        vec![0, 0, 0],
        "each variant alone is 0.5 a day, rounded down"
    );
    db.teardown().await;
}

#[tokio::test]
async fn today_is_not_a_complete_day() {
    let db = seeded().await;
    daily(&db, HOUSE, 1, "", today(), 100, 500).await;

    assert_eq!(sold_of_item(&db, 1).await, 0, "no complete day yet");
    db.teardown().await;
}

#[tokio::test]
async fn another_houses_days_do_not_count() {
    let db = seeded().await;
    daily(&db, HOUSE, 1, "", today() - Duration::days(1), 100, 6).await;
    daily(&db, HouseId(2), 1, "", today() - Duration::days(1), 100, 600).await;

    assert_eq!(sold_of_item(&db, 1).await, 6, "house 2 stays out");
    let sorted = ItemFilter { listed_only: true, ..ItemFilter::default() };
    let (rows, _) = list_items(
        &handle(&db),
        HOUSE,
        &sorted,
        ItemSort::SoldPerDay,
        true,
        Page::new(1, 10),
        today(),
    )
    .await
    .unwrap();
    assert_eq!(rows[0].sold_per_day, 6, "also when ranking by it");
    db.teardown().await;
}
