//! One item as a whole (the row the list would show) and whether an item is known in a house.
#![expect(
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
use fixtures::{HOUSE, handle, items_snapshot, snapshot, t0};
use rauction_domain::views::{ItemFilter, ItemSort, Page};
use rauction_domain::{HouseId, ItemId, SnapshotKind};
use rauction_persistence::catalogue::record_lookup_failed;
use rauction_persistence::read::{item_exists, item_row, item_variants, list_items};
use time::Duration;

/// Item 1 Iron Sword in two variants (a plain one at 500 and `b:5` at 900), item 2 a
/// catalogue item nobody sells, item 3 listed but unknown to the catalogue.
async fn seeded() -> TestDb {
    let db = TestDb::new().await;
    seed_classes(&db).await;
    seed_catalogue(
        &db,
        &[
            catalogue_item(1, "Iron Sword", "EPIC", 2, 7, 20),
            catalogue_item(2, "Dagger", "RARE", 2, 7, 5),
        ],
    )
    .await;
    items_snapshot(&db, t0(), &[(1, 1, "", 2, 500), (2, 1, "b:5", 1, 900), (3, 3, "", 4, 30)])
        .await;
    db
}

#[tokio::test]
async fn the_item_row_matches_the_row_of_the_list_with_totals_over_all_variants() {
    let db = seeded().await;
    // The plain variant sold 3 a day on days 1 and 2; `b:5` sold 1 a day on days 2 and 3: 3
    // distinct days, 8 units, floored once is 2 (floored per variant it would be 3 + 1).
    for back in [1, 2] {
        daily(&db, HOUSE, 1, "", today() - Duration::days(back), 500, 3).await;
    }
    for back in [2, 3] {
        daily(&db, HOUSE, 1, "b:5", today() - Duration::days(back), 900, 1).await;
    }

    let row = item_row(&handle(&db), HOUSE, ItemId(1), today()).await.unwrap().unwrap();

    assert_eq!((row.name.as_str(), row.min_price, row.quantity), ("Iron Sword", Some(500), 3));
    assert_eq!(row.sold_per_day, 2, "8 units over the 3 distinct days");
    let filter = ItemFilter {
        search: Some("Iron Sword".to_owned()),
        listed_only: true,
        ..ItemFilter::default()
    };
    let (listed, _) =
        list_items(&handle(&db), HOUSE, &filter, ItemSort::Name, false, Page::new(1, 10), today())
            .await
            .unwrap();
    assert_eq!(listed, vec![row], "the same row the list shows");
    db.teardown().await;
}

#[tokio::test]
async fn an_unsold_catalogue_item_has_a_row_without_a_price_and_an_unknown_one_none() {
    let db = seeded().await;

    let dagger = item_row(&handle(&db), HOUSE, ItemId(2), today()).await.unwrap().unwrap();
    assert_eq!((dagger.min_price, dagger.quantity, dagger.sold_per_day), (None, 0, 0));
    let placeholder = item_row(&handle(&db), HOUSE, ItemId(3), today()).await.unwrap().unwrap();
    assert_eq!(placeholder.name, "Item #3", "listed but not in the catalogue");
    assert!(item_row(&handle(&db), HOUSE, ItemId(99), today()).await.unwrap().is_none(), "unknown");
    assert!(
        item_row(&handle(&db), HouseId(2), ItemId(1), today())
            .await
            .unwrap()
            .unwrap()
            .min_price
            .is_none(),
        "another house sells nothing"
    );
    db.teardown().await;
}

#[tokio::test]
async fn an_item_exists_with_a_catalogue_row_a_listing_or_a_daily_row_in_the_house() {
    let db = seeded().await;
    snapshot(&db, HouseId(2), SnapshotKind::Items, t0(), &[(9, 5, "", 1, 10)]).await;
    daily(&db, HOUSE, 7, "", today() - Duration::days(1), 100, 1).await;
    let handle = handle(&db);

    assert!(item_exists(&handle, HOUSE, ItemId(2)).await.unwrap(), "catalogue only");
    assert!(item_exists(&handle, HOUSE, ItemId(3)).await.unwrap(), "listing only");
    assert!(item_exists(&handle, HOUSE, ItemId(7)).await.unwrap(), "daily row only");
    assert!(!item_exists(&handle, HOUSE, ItemId(5)).await.unwrap(), "listed in another house only");
    assert!(item_exists(&handle, HouseId(2), ItemId(5)).await.unwrap(), "listed in that house");
    assert!(!item_exists(&handle, HOUSE, ItemId(99)).await.unwrap(), "nothing anywhere");
    db.teardown().await;
}

#[tokio::test]
async fn an_unsold_placeholder_has_the_same_sold_per_day_as_its_variant_row() {
    let db = seeded().await;
    record_lookup_failed(&db.pool, ItemId(5), t0()).await.unwrap();
    for back in [1, 2] {
        daily(&db, HOUSE, 5, "", today() - Duration::days(back), 100, 6).await;
    }
    let handle = handle(&db);

    let row = item_row(&handle, HOUSE, ItemId(5), today()).await.unwrap().unwrap();
    let variants = item_variants(&handle, HOUSE, ItemId(5), today()).await.unwrap();

    assert_eq!(row.name, "Item #5", "placeholder name");
    assert_eq!(variants.len(), 1, "one priceless variant row");
    assert_eq!(variants[0].sold_per_day, 6, "the variant row has its figure");
    assert_eq!(row.sold_per_day, 6, "so does the item row");
    db.teardown().await;
}

#[tokio::test]
async fn an_item_known_only_from_daily_rows_has_a_priceless_row() {
    let db = seeded().await;
    daily(&db, HOUSE, 7, "", today() - Duration::days(1), 100, 4).await;
    let handle = handle(&db);

    let row = item_row(&handle, HOUSE, ItemId(7), today()).await.unwrap().unwrap();
    let variants = item_variants(&handle, HOUSE, ItemId(7), today()).await.unwrap();

    assert_eq!((row.name.as_str(), row.min_price, row.sold_per_day), ("Item #7", None, 4));
    assert_eq!(variants.len(), 1, "one priceless variant row");
    assert!(
        item_variants(&handle, HOUSE, ItemId(99), today()).await.unwrap().is_empty(),
        "unknown"
    );
    db.teardown().await;
}
