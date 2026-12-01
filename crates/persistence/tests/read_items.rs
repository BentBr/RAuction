//! The item list and an item's variants against a seeded database.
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
use fixtures::{HOUSE, handle, items_snapshot, snapshot, t0};
use rauction_domain::views::{ItemFilter, ItemRow, ItemSort, Page};
use rauction_domain::{HouseId, ItemId, SnapshotKind, Variant};
use rauction_persistence::catalogue::record_lookup_failed;
use rauction_persistence::read::{item_variants, list_items};
use time::Duration;

/// Items 1 Linen Cloth (consumable, 5 at 100, 3 at 90), 2 Iron Sword (weapon sword, epic, level 20),
/// 3 Bronze Axe (weapon axe, common, level 30), 4 Unsold Dagger (never listed),
/// and an auction for item 999999 that the catalogue lacks.
async fn seeded() -> TestDb {
    let db = TestDb::new().await;
    seed_classes(&db).await;
    seed_catalogue(
        &db,
        &[
            catalogue_item(1, "Linen Cloth", "COMMON", 0, 1, 1),
            catalogue_item(2, "Iron Sword", "EPIC", 2, 7, 20),
            catalogue_item(3, "Bronze Axe", "COMMON", 2, 8, 30),
            catalogue_item(4, "Unsold Dagger", "RARE", 2, 7, 40),
        ],
    )
    .await;
    items_snapshot(
        &db,
        t0(),
        &[
            (1, 1, "", 5, 100),
            (2, 1, "", 3, 90),
            (3, 2, "", 1, 5000),
            (4, 3, "", 2, 700),
            (5, 999_999, "", 1, 42),
        ],
    )
    .await;
    db
}

async fn list(db: &TestDb, filter: &ItemFilter) -> Vec<ItemRow> {
    list_sorted(db, filter, ItemSort::Name, false).await
}

async fn list_sorted(db: &TestDb, filter: &ItemFilter, sort: ItemSort, desc: bool) -> Vec<ItemRow> {
    list_items(&handle(db), HOUSE, filter, sort, desc, Page::new(1, 100), today()).await.unwrap().0
}

fn ids(rows: &[ItemRow]) -> Vec<i32> {
    rows.iter().map(|r| r.item_id.0).collect()
}

fn search(term: &str) -> ItemFilter {
    ItemFilter { search: Some(term.to_owned()), ..ItemFilter::default() }
}

#[tokio::test]
async fn rows_carry_price_quantity_and_category() {
    let db = seeded().await;

    let rows = list(&db, &ItemFilter { listed_only: true, ..ItemFilter::default() }).await;

    let linen = rows.iter().find(|r| r.item_id == ItemId(1)).unwrap();
    assert_eq!(linen.name, "Linen Cloth", "name");
    assert_eq!(linen.min_price, Some(90), "lowest price over the listings");
    assert_eq!(linen.quantity, 8, "units over the listings");
    assert_eq!(linen.quality.as_deref(), Some("COMMON"), "quality");
    assert_eq!((linen.class_id, linen.subclass_id), (Some(0), Some(1)), "category");
    assert_eq!(linen.variant, Variant::none(), "plain item");
    assert_eq!(linen.sold_per_day, 0, "no daily rows with sales");
    db.teardown().await;
}

#[tokio::test]
async fn filters_by_class_and_subclass() {
    let db = seeded().await;
    let listed = ItemFilter { listed_only: true, ..ItemFilter::default() };

    let weapons = list(&db, &ItemFilter { class_id: Some(2), ..listed.clone() }).await;
    assert_eq!(ids(&weapons), vec![3, 2], "weapons by name: Bronze Axe, Iron Sword");

    let swords =
        list(&db, &ItemFilter { class_id: Some(2), subclass_id: Some(7), ..listed.clone() }).await;
    assert_eq!(ids(&swords), vec![2], "swords");

    let consumables = list(&db, &ItemFilter { class_id: Some(0), ..listed }).await;
    assert_eq!(ids(&consumables), vec![1], "class 0 is a real class");
    db.teardown().await;
}

#[tokio::test]
async fn filters_by_quality_level_and_price() {
    let db = seeded().await;
    let listed = ItemFilter { listed_only: true, ..ItemFilter::default() };

    let epic = list(&db, &ItemFilter { quality: Some("epic".to_owned()), ..listed.clone() }).await;
    assert_eq!(ids(&epic), vec![2], "quality ignores case");

    let levels =
        list(&db, &ItemFilter { level_min: Some(20), level_max: Some(20), ..listed.clone() }).await;
    assert_eq!(ids(&levels), vec![2], "required level, bounds inclusive");

    let cheap = list(&db, &ItemFilter { price_max: Some(700), ..listed.clone() }).await;
    assert_eq!(ids(&cheap), vec![3, 999_999, 1], "at most 700: axe 700, 42, linen 90, by name");

    let dear = list(&db, &ItemFilter { price_min: Some(700), ..listed }).await;
    assert_eq!(ids(&dear), vec![3, 2], "at least 700");
    db.teardown().await;
}

#[tokio::test]
async fn search_is_a_case_insensitive_substring() {
    let db = seeded().await;

    assert_eq!(ids(&list(&db, &search("IRON")).await), vec![2], "case");
    assert_eq!(ids(&list(&db, &search("on")).await), vec![3, 2], "substring: Bronze, Iron");
    assert_eq!(ids(&list(&db, &search("  iron ")).await), vec![2], "trimmed");
    assert!(list(&db, &search("zzz")).await.is_empty(), "no match");
    db.teardown().await;
}

#[tokio::test]
async fn search_treats_wildcards_literally() {
    let db = TestDb::new().await;
    seed_catalogue(
        &db,
        &[
            catalogue_item(1, "100% Pure", "COMMON", 0, 1, 1),
            catalogue_item(2, "100 Pure", "COMMON", 0, 1, 1),
            catalogue_item(3, "a_b", "COMMON", 0, 1, 1),
            catalogue_item(4, "axb", "COMMON", 0, 1, 1),
            catalogue_item(5, "back\\slash", "COMMON", 0, 1, 1),
        ],
    )
    .await;

    assert_eq!(ids(&list(&db, &search("%")).await), vec![1], "percent is a character");
    assert_eq!(ids(&list(&db, &search("100%")).await), vec![1], "percent in context");
    assert_eq!(ids(&list(&db, &search("a_b")).await), vec![3], "underscore is a character");
    assert_eq!(ids(&list(&db, &search("\\")).await), vec![5], "backslash is a character");
    db.teardown().await;
}

#[tokio::test]
async fn search_by_number_also_matches_the_item_id() {
    let db = seeded().await;

    assert_eq!(ids(&list(&db, &search("2")).await), vec![2], "bare number is an id");
    assert_eq!(ids(&list(&db, &search("Item #999999")).await), vec![999_999], "item reference");
    assert_eq!(ids(&list(&db, &search("#3")).await), vec![3], "hash and number");
    db.teardown().await;
}

#[tokio::test]
async fn listed_only_hides_never_listed_items() {
    let db = seeded().await;

    let all = list(&db, &ItemFilter::default()).await;
    let listed = list(&db, &ItemFilter { listed_only: true, ..ItemFilter::default() }).await;

    let dagger = all.iter().find(|r| r.item_id == ItemId(4)).unwrap();
    assert_eq!(dagger.min_price, None, "never listed: no price");
    assert_eq!(dagger.quantity, 0, "never listed: no units");
    assert_eq!(dagger.variant, Variant::none(), "never listed: no variant");
    assert_eq!(all.len(), 5, "four catalogue items and the uncatalogued one");
    assert!(!ids(&listed).contains(&4), "hidden with listed_only");
    assert_eq!(listed.len(), 4, "the listed items");
    db.teardown().await;
}

#[tokio::test]
async fn a_listed_item_missing_from_the_catalogue_is_called_item_number() {
    let db = seeded().await;

    let rows = list(&db, &search("999999")).await;

    assert_eq!(rows.len(), 1, "found by id");
    let row = &rows[0];
    assert_eq!(row.name, "Item #999999", "fallback name");
    assert_eq!(
        (row.class_id, row.subclass_id, row.quality.clone()),
        (None, None, None),
        "no category"
    );
    assert_eq!(row.min_price, Some(42), "still priced");
    assert_eq!(
        ids(&list(&db, &search("item #9999")).await),
        vec![999_999],
        "name search works too"
    );
    db.teardown().await;
}

#[tokio::test]
async fn a_placeholder_row_reads_like_a_missing_one() {
    let db = seeded().await;
    record_lookup_failed(&db.pool, ItemId(999_999), t0()).await.unwrap();
    record_lookup_failed(&db.pool, ItemId(777), t0()).await.unwrap();

    let all = list(&db, &ItemFilter::default()).await;

    let row = all.iter().find(|r| r.item_id == ItemId(999_999)).unwrap();
    assert_eq!(row.name, "Item #999999", "empty name becomes the fallback");
    assert_eq!((row.class_id, row.quality.clone()), (None, None), "no category, no quality");
    assert!(!ids(&all).contains(&777), "an unlisted placeholder is not a catalogue item");
    db.teardown().await;
}

#[tokio::test]
async fn real_items_in_class_minus_one_keep_their_row_but_unknown_ids_have_no_category() {
    let db = TestDb::new().await;
    seed_classes(&db).await;
    seed_catalogue(
        &db,
        &[
            catalogue_item(1, "Odd Thing", "COMMON", -1, -1, 1),
            catalogue_item(2, "Known", "COMMON", 0, 1, 1),
        ],
    )
    .await;

    let rows = list(&db, &ItemFilter::default()).await;

    let odd = rows.iter().find(|r| r.item_id == ItemId(1)).unwrap();
    assert_eq!(odd.name, "Odd Thing", "a named item is not a placeholder");
    assert_eq!((odd.class_id, odd.subclass_id), (None, None), "no matching class row");
    db.teardown().await;
}

#[tokio::test]
async fn sorting_puts_missing_prices_last_either_way() {
    let db = seeded().await;
    let all = ItemFilter::default();

    let desc = list_sorted(&db, &all, ItemSort::Price, true).await;
    assert_eq!(ids(&desc), vec![2, 3, 1, 999_999, 4], "price descending, unpriced last");
    let asc = list_sorted(&db, &all, ItemSort::Price, false).await;
    assert_eq!(ids(&asc), vec![999_999, 1, 3, 2, 4], "price ascending, unpriced last");
    let name = list_sorted(&db, &all, ItemSort::Name, true).await;
    assert_eq!(
        ids(&name),
        vec![4, 1, 999_999, 2, 3],
        "name descending: Unsold, Linen, Item #, Iron, Bronze"
    );
    let quantity = list_sorted(&db, &all, ItemSort::Quantity, true).await;
    assert_eq!(ids(&quantity), vec![1, 3, 2, 999_999, 4], "quantity descending, ties by id");
    db.teardown().await;
}

#[tokio::test]
async fn sorting_by_sold_per_day() {
    let db = seeded().await;
    daily(&db, HOUSE, 2, "", today() - Duration::days(1), 5000, 30).await;
    daily(&db, HOUSE, 3, "", today() - Duration::days(1), 700, 90).await;

    let rows = list_sorted(&db, &ItemFilter::default(), ItemSort::SoldPerDay, true).await;

    assert_eq!(ids(&rows)[..2], [3, 2], "most sold first");
    assert_eq!(rows[0].sold_per_day, 90, "value");
    db.teardown().await;
}

#[tokio::test]
async fn pages_report_the_total() {
    let db = seeded().await;
    let all = ItemFilter { listed_only: true, ..ItemFilter::default() };

    let (second, total) =
        list_items(&handle(&db), HOUSE, &all, ItemSort::Name, false, Page::new(2, 1), today())
            .await
            .unwrap();
    assert_eq!(ids(&second), vec![2], "page 2 of size 1 by name: Bronze Axe, Iron Sword");
    assert_eq!(total, 4, "total counts every match");

    let (past, past_total) =
        list_items(&handle(&db), HOUSE, &all, ItemSort::Name, false, Page::new(9, 1), today())
            .await
            .unwrap();
    assert!(past.is_empty(), "past the end");
    assert_eq!(past_total, 4, "total survives an empty page");

    let (none, none_total) = list_items(
        &handle(&db),
        HOUSE,
        &search("zzz"),
        ItemSort::Name,
        false,
        Page::new(1, 10),
        today(),
    )
    .await
    .unwrap();
    assert!(none.is_empty(), "no match");
    assert_eq!(none_total, 0, "total 0");
    db.teardown().await;
}

#[tokio::test]
async fn only_the_newest_scan_of_each_kind_counts() {
    let db = seeded().await;
    items_snapshot(&db, t0() + Duration::hours(1), &[(10, 1, "", 7, 55)]).await;
    snapshot(&db, HOUSE, SnapshotKind::Commodities, t0(), &[(20, 4, "", 40, 9)]).await;

    let rows = list(&db, &ItemFilter { listed_only: true, ..ItemFilter::default() }).await;

    assert_eq!(ids(&rows), vec![1, 4], "linen still listed, dagger sold as a commodity");
    let linen = &rows[0];
    assert_eq!((linen.min_price, linen.quantity), (Some(55), 7), "newest items scan only");
    db.teardown().await;
}

#[tokio::test]
async fn houses_are_separate() {
    let db = seeded().await;
    snapshot(&db, HouseId(2), SnapshotKind::Items, t0(), &[(1, 1, "", 1, 1)]).await;

    let rows = list(&db, &ItemFilter { listed_only: true, ..ItemFilter::default() }).await;
    let linen = rows.iter().find(|r| r.item_id == ItemId(1)).unwrap();

    assert_eq!(linen.min_price, Some(90), "house 2's price does not leak in");
    db.teardown().await;
}

#[tokio::test]
async fn an_item_is_one_row_with_its_cheapest_variant() {
    let db = seeded().await;
    items_snapshot(
        &db,
        t0() + Duration::hours(1),
        &[(11, 2, "b:5", 1, 9000), (12, 2, "b:7", 2, 4000), (13, 2, "b:7", 1, 4500)],
    )
    .await;
    daily(&db, HOUSE, 2, "b:5", today() - Duration::days(1), 9000, 4).await;
    daily(&db, HOUSE, 2, "b:7", today() - Duration::days(1), 4000, 6).await;

    let rows = list(&db, &search("iron")).await;
    assert_eq!(rows.len(), 1, "variants are folded into the item");
    let row = &rows[0];
    assert_eq!(row.variant, Variant::from_stored("b:7"), "the variant holding the lowest price");
    assert_eq!((row.min_price, row.quantity), (Some(4000), 4), "lowest price, all units");
    assert_eq!(
        row.sold_per_day, 10,
        "4 + 6 over the one complete day; the plain listing that sold out today is not a complete day"
    );

    let variants = item_variants(&handle(&db), HOUSE, ItemId(2), today()).await.unwrap();
    assert_eq!(
        variants
            .iter()
            .map(|v| (v.variant.as_str().to_owned(), v.min_price, v.quantity, v.sold_per_day))
            .collect::<Vec<_>>(),
        vec![("b:7".to_owned(), Some(4000), 3, 6), ("b:5".to_owned(), Some(9000), 1, 4)],
        "cheapest variant first, each with its own numbers"
    );
    assert_eq!(variants[0].name, "Iron Sword", "catalogue details");
    db.teardown().await;
}

#[tokio::test]
async fn variants_of_an_unlisted_or_unknown_item() {
    let db = seeded().await;

    let unlisted = item_variants(&handle(&db), HOUSE, ItemId(4), today()).await.unwrap();
    assert_eq!(unlisted.len(), 1, "one row for a catalogue item nobody sells");
    assert_eq!((unlisted[0].min_price, unlisted[0].quantity), (None, 0), "no price, no units");

    let unknown = item_variants(&handle(&db), HOUSE, ItemId(31_337), today()).await.unwrap();
    assert!(unknown.is_empty(), "nothing is known about it");
    db.teardown().await;
}

#[tokio::test]
async fn sold_per_day_averages_the_14_complete_days_before_today() {
    let db = seeded().await;
    daily(&db, HOUSE, 1, "", today(), 100, 1000).await;
    daily(&db, HOUSE, 1, "", today() - Duration::days(1), 100, 20).await;
    daily(&db, HOUSE, 1, "", today() - Duration::days(2), 100, 5).await;
    daily(&db, HOUSE, 1, "", today() - Duration::days(14), 100, 7).await;
    daily(&db, HOUSE, 1, "", today() - Duration::days(15), 100, 1000).await;

    let rows = list(&db, &search("linen")).await;

    assert_eq!(
        rows[0].sold_per_day, 10,
        "(20 + 5 + 7) / 3 days rounded down; today and the 15th day back are outside"
    );
    db.teardown().await;
}

#[tokio::test]
async fn equal_sort_keys_do_not_repeat_or_skip_rows_across_pages() {
    let db = TestDb::new().await;
    seed_catalogue(
        &db,
        &(1..=5).map(|id| catalogue_item(id, "Same Name", "COMMON", 0, 1, 1)).collect::<Vec<_>>(),
    )
    .await;
    let listed: Vec<fixtures::Row> = (1..=5).map(|id| (i64::from(id), id, "", 1, 100)).collect();
    items_snapshot(&db, t0(), &listed).await;
    let filter = ItemFilter { listed_only: true, ..ItemFilter::default() };

    for sort in [ItemSort::Price, ItemSort::Quantity, ItemSort::Name, ItemSort::SoldPerDay] {
        let mut seen = Vec::new();
        for page in 1..=3 {
            let (rows, total) =
                list_items(&handle(&db), HOUSE, &filter, sort, true, Page::new(page, 2), today())
                    .await
                    .unwrap();
            assert_eq!(total, 5, "total on page {page}");
            seen.extend(ids(&rows));
        }
        assert_eq!(seen, vec![1, 2, 3, 4, 5], "every row once, in a stable order");
    }
    db.teardown().await;
}
