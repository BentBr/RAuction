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

/// Another item's rows on every one of the 14 days of the window, selling nothing.
async fn house_has_data_on_every_day(db: &TestDb) {
    for back in 1..=14 {
        daily(db, HOUSE, 2, "c", today() - Duration::days(back), 700, 0).await;
    }
}

#[tokio::test]
async fn an_item_listed_on_few_days_is_averaged_over_the_days_the_house_has_data() {
    let db = seeded().await;
    house_has_data_on_every_day(&db).await;
    daily(&db, HOUSE, 1, "", today() - Duration::days(3), 100, 10).await;
    daily(&db, HOUSE, 1, "", today() - Duration::days(9), 100, 18).await;

    assert_eq!(sold_of_item(&db, 1).await, 2, "28 sold over 14 days of house data, not over 2");
    let variants = item_variants(&handle(&db), HOUSE, ItemId(1), today()).await.unwrap();
    assert_eq!(variants[0].sold_per_day, 2, "the variant row follows the same rule");
    db.teardown().await;
}

#[tokio::test]
async fn a_house_with_fewer_days_of_data_than_the_window_divides_by_those_days() {
    let db = seeded().await;
    for back in 1..=4 {
        daily(&db, HOUSE, 2, "c", today() - Duration::days(back), 700, 0).await;
    }
    daily(&db, HOUSE, 1, "", today() - Duration::days(2), 100, 10).await;
    // Older than the window: neither its units nor its day count.
    daily(&db, HOUSE, 1, "", today() - Duration::days(15), 100, 1000).await;
    daily(&db, HOUSE, 2, "c", today() - Duration::days(15), 700, 0).await;

    assert_eq!(sold_of_item(&db, 1).await, 2, "10 sold over the 4 days the house has data");
    db.teardown().await;
}

#[tokio::test]
async fn variants_and_the_item_share_the_house_day_count() {
    let db = seeded().await;
    house_has_data_on_every_day(&db).await;
    daily(&db, HOUSE, 2, "a", today() - Duration::days(1), 500, 14).await;
    daily(&db, HOUSE, 2, "b", today() - Duration::days(2), 600, 28).await;

    assert_eq!(sold_of_item(&db, 2).await, 3, "42 sold over 14 days");
    let variants = item_variants(&handle(&db), HOUSE, ItemId(2), today()).await.unwrap();
    let per_day: Vec<(String, i64)> =
        variants.iter().map(|v| (v.variant.as_str().to_owned(), v.sold_per_day)).collect();
    assert_eq!(
        per_day,
        vec![("a".to_owned(), 1), ("b".to_owned(), 2), ("c".to_owned(), 0)],
        "14 over 14 days is 1, 28 over 14 days is 2, none is 0"
    );
    db.teardown().await;
}

#[tokio::test]
async fn ranking_by_sold_per_day_uses_the_house_day_count_too() {
    let db = seeded().await;
    house_has_data_on_every_day(&db).await;
    daily(&db, HOUSE, 1, "", today() - Duration::days(1), 100, 28).await;
    let filter = ItemFilter { listed_only: true, ..ItemFilter::default() };

    let (rows, _) = list_items(
        &handle(&db),
        HOUSE,
        &filter,
        ItemSort::SoldPerDay,
        true,
        Page::new(1, 10),
        today(),
    )
    .await
    .unwrap();

    assert_eq!(
        (rows[0].item_id, rows[0].sold_per_day),
        (ItemId(1), 2),
        "28 over 14 days, ranked first"
    );
    db.teardown().await;
}
