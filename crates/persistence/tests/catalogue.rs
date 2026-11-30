#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "test helpers outside #[test] fns: unwrap is the assertion, date arithmetic cannot overflow"
)]

mod common;

use common::TestDb;
use rauction_domain::{
    AuctionId, CatalogueItem, Copper, HouseId, ItemClass, ItemId, Listing, NameSource,
    ResolvedItem, SnapshotKind, TimeLeft, Variant,
};
use rauction_persistence::catalogue::{
    items_due_for_name_check, items_missing_icon, items_to_resolve, record_lookup_failed,
    record_name_checked, set_icon, upsert_classes, upsert_items, upsert_resolved_item,
};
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

// --- items that auctions list but the catalogue lacks --------------------

const RETRY_DAYS: i64 = 7;

fn retry_before(now: OffsetDateTime) -> OffsetDateTime {
    now - time::Duration::days(RETRY_DAYS)
}

#[tokio::test]
async fn items_to_resolve_are_listed_ids_without_a_row_in_id_order() {
    let db = TestDb::new().await;
    upsert_items(&db.pool, &[item(1, "Known"), item(2, "Known, never listed")], t0())
        .await
        .unwrap();
    list_items(&db, &[5, 1, 3]).await;
    sqlx::query!(
        "INSERT INTO item_daily (house_id, day, item_id, variant, min_price, median_price, \
         avg_quantity) VALUES (1, '2026-11-01', 4, '', 10, 10, 1)"
    )
    .execute(&db.pool)
    .await
    .unwrap();

    let ids = items_to_resolve(&db.pool, retry_before(t0()), 10).await.unwrap();

    assert_eq!(
        ids,
        vec![ItemId(3), ItemId(4), ItemId(5)],
        "listed or in item_daily, no row, by id"
    );
    let limited = items_to_resolve(&db.pool, retry_before(t0()), 2).await.unwrap();
    assert_eq!(limited, vec![ItemId(3), ItemId(4)], "limit applies");
    db.teardown().await;
}

#[tokio::test]
async fn a_failed_lookup_leaves_a_placeholder_that_is_retried_only_after_seven_days() {
    let db = TestDb::new().await;
    list_items(&db, &[7]).await;
    let failed_at = t0();

    record_lookup_failed(&db.pool, ItemId(7), failed_at).await.unwrap();

    let row =
        sqlx::query!("SELECT name, quality, lookup_failed_at, icon_url FROM items WHERE id = 7")
            .fetch_one(&db.pool)
            .await
            .unwrap();
    assert_eq!((row.name.as_str(), row.quality.as_str()), ("", ""), "empty placeholder");
    assert_eq!(row.lookup_failed_at, Some(failed_at), "failure time recorded");
    assert_eq!(row.icon_url, None, "the icon is still to be looked up");

    let day_6 = failed_at + time::Duration::days(6);
    let day_7 = failed_at + time::Duration::days(7);
    let day_8 = failed_at + time::Duration::days(8);
    assert!(items_to_resolve(&db.pool, retry_before(day_6), 10).await.unwrap().is_empty(), "day 6");
    assert!(
        items_to_resolve(&db.pool, retry_before(day_7), 10).await.unwrap().is_empty(),
        "exactly 7 days"
    );
    assert_eq!(
        items_to_resolve(&db.pool, retry_before(day_8), 10).await.unwrap(),
        vec![ItemId(7)],
        "day 8: due again"
    );
    assert_eq!(
        items_missing_icon(&db.pool, 10).await.unwrap(),
        vec![ItemId(7)],
        "the icon lookup runs for a placeholder"
    );
    db.teardown().await;
}

#[tokio::test]
async fn a_second_failure_moves_the_time_and_never_blanks_a_real_item() {
    let db = TestDb::new().await;
    upsert_items(&db.pool, &[item(1, "Real")], t0()).await.unwrap();
    record_lookup_failed(&db.pool, ItemId(7), t0()).await.unwrap();
    let later = t0() + time::Duration::days(8);

    record_lookup_failed(&db.pool, ItemId(7), later).await.unwrap();
    record_lookup_failed(&db.pool, ItemId(1), later).await.unwrap();

    let at = sqlx::query_scalar!("SELECT lookup_failed_at FROM items WHERE id = 7")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(at, Some(later), "the time moved, no second row");
    let real = sqlx::query!("SELECT name, quality FROM items WHERE id = 1")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!((real.name.as_str(), real.quality.as_str()), ("Real", "COMMON"), "kept");
    db.teardown().await;
}

#[tokio::test]
async fn resolving_a_placeholder_fills_it_in_clears_the_failure_and_keeps_the_icon() {
    let db = TestDb::new().await;
    record_lookup_failed(&db.pool, ItemId(7), t0()).await.unwrap();
    set_icon(&db.pool, ItemId(7), Some("https://example.test/7.jpg")).await.unwrap();

    upsert_items(&db.pool, &[item(7, "Found at last")], t0() + time::Duration::days(8))
        .await
        .unwrap();

    let row = sqlx::query!("SELECT name, lookup_failed_at, icon_url FROM items WHERE id = 7")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(row.name, "Found at last", "name");
    assert_eq!(row.lookup_failed_at, None, "failure cleared");
    assert_eq!(row.icon_url.as_deref(), Some("https://example.test/7.jpg"), "icon kept");
    db.teardown().await;
}

// --- name source and the periodic re-check -----------------------------------

const RECHECK_DAYS: i64 = 30;

fn resolved(id: i32, name: &str, source: NameSource) -> ResolvedItem {
    ResolvedItem { item: item(id, name), source }
}

fn checked_before(now: OffsetDateTime) -> OffsetDateTime {
    now - time::Duration::days(RECHECK_DAYS)
}

async fn name_state(db: &TestDb, id: i32) -> (String, String, Option<OffsetDateTime>) {
    let row =
        sqlx::query!("SELECT name, name_source, name_checked_at FROM items WHERE id = $1", id)
            .fetch_one(&db.pool)
            .await
            .unwrap();
    (row.name, row.name_source, row.name_checked_at)
}

#[tokio::test]
async fn items_from_the_search_are_stored_as_catalogue_with_the_check_time() {
    let db = TestDb::new().await;
    upsert_items(&db.pool, &[item(1, "Sword")], t0()).await.unwrap();
    assert_eq!(
        name_state(&db, 1).await,
        ("Sword".to_owned(), "catalogue".to_owned(), Some(t0())),
        "source and check time"
    );
    db.teardown().await;
}

#[tokio::test]
async fn a_resolved_item_records_its_source_and_the_check_time() {
    let db = TestDb::new().await;
    upsert_resolved_item(&db.pool, &resolved(1, "Sword", NameSource::Fallback), t0())
        .await
        .unwrap();
    upsert_resolved_item(&db.pool, &resolved(2, "Shield", NameSource::Catalogue), t0())
        .await
        .unwrap();
    assert_eq!(
        name_state(&db, 1).await,
        ("Sword".to_owned(), "fallback".to_owned(), Some(t0())),
        "fallback item"
    );
    assert_eq!(
        name_state(&db, 2).await,
        ("Shield".to_owned(), "catalogue".to_owned(), Some(t0())),
        "catalogue item"
    );
    db.teardown().await;
}

#[tokio::test]
async fn items_are_due_for_a_name_check_only_after_the_recheck_period() {
    let db = TestDb::new().await;
    let now = t0() + time::Duration::days(100);
    let age = |days: i64| now - time::Duration::days(days);
    for (id, days) in [(1, 29), (2, 30), (3, 31)] {
        upsert_resolved_item(&db.pool, &resolved(id, "Named", NameSource::Fallback), age(days))
            .await
            .unwrap();
    }
    upsert_resolved_item(&db.pool, &resolved(4, "Official", NameSource::Catalogue), age(90))
        .await
        .unwrap();

    let due = items_due_for_name_check(&db.pool, checked_before(now), 10).await.unwrap();

    assert_eq!(due, vec![ItemId(3)], "day 31 is due; day 30 exactly and day 29 are not");
    let later =
        items_due_for_name_check(&db.pool, checked_before(now + time::Duration::days(1)), 10)
            .await
            .unwrap();
    assert_eq!(later, vec![ItemId(3), ItemId(2)], "a day later day 30 is due too, oldest first");
    let limited =
        items_due_for_name_check(&db.pool, checked_before(now + time::Duration::days(5)), 1)
            .await
            .unwrap();
    assert_eq!(limited, vec![ItemId(3)], "the limit applies, oldest first");
    db.teardown().await;
}

#[tokio::test]
async fn a_catalogue_hit_switches_a_fallback_item_to_the_catalogue_name() {
    let db = TestDb::new().await;
    upsert_resolved_item(&db.pool, &resolved(1, "Classic Name", NameSource::Fallback), t0())
        .await
        .unwrap();
    let later = t0() + time::Duration::days(31);

    upsert_resolved_item(&db.pool, &resolved(1, "Forever Name", NameSource::Catalogue), later)
        .await
        .unwrap();

    assert_eq!(
        name_state(&db, 1).await,
        ("Forever Name".to_owned(), "catalogue".to_owned(), Some(later)),
        "source and name switch"
    );
    assert!(
        items_due_for_name_check(&db.pool, checked_before(later + time::Duration::days(60)), 10)
            .await
            .unwrap()
            .is_empty(),
        "a catalogue item is never re-checked"
    );
    db.teardown().await;
}

#[tokio::test]
async fn the_keyset_pass_switches_a_fallback_item_to_the_catalogue() {
    let db = TestDb::new().await;
    upsert_resolved_item(&db.pool, &resolved(1, "Classic Name", NameSource::Fallback), t0())
        .await
        .unwrap();
    let later = t0() + time::Duration::days(2);

    upsert_items(&db.pool, &[item(1, "Forever Name")], later).await.unwrap();

    assert_eq!(
        name_state(&db, 1).await,
        ("Forever Name".to_owned(), "catalogue".to_owned(), Some(later)),
        "Forever listing the item makes it a catalogue item"
    );
    db.teardown().await;
}

#[tokio::test]
async fn a_fallback_hit_updates_the_name_and_the_check_time() {
    let db = TestDb::new().await;
    upsert_resolved_item(&db.pool, &resolved(1, "Old Name", NameSource::Fallback), t0())
        .await
        .unwrap();
    let later = t0() + time::Duration::days(31);

    upsert_resolved_item(&db.pool, &resolved(1, "New Name", NameSource::Fallback), later)
        .await
        .unwrap();

    assert_eq!(
        name_state(&db, 1).await,
        ("New Name".to_owned(), "fallback".to_owned(), Some(later)),
        "renamed, still fallback"
    );
    db.teardown().await;
}

#[tokio::test]
async fn a_miss_keeps_the_name_and_only_moves_the_check_time() {
    let db = TestDb::new().await;
    upsert_resolved_item(&db.pool, &resolved(1, "Classic Name", NameSource::Fallback), t0())
        .await
        .unwrap();
    let later = t0() + time::Duration::days(31);

    record_name_checked(&db.pool, ItemId(1), later).await.unwrap();

    assert_eq!(
        name_state(&db, 1).await,
        ("Classic Name".to_owned(), "fallback".to_owned(), Some(later)),
        "name and source kept, time moved"
    );
    assert!(
        items_due_for_name_check(&db.pool, checked_before(later), 10).await.unwrap().is_empty(),
        "not due again until the period is over"
    );
    db.teardown().await;
}

// --- placeholders -------------------------------------------------------------

#[tokio::test]
async fn a_placeholder_stays_out_of_every_real_category() {
    let db = TestDb::new().await;
    record_lookup_failed(&db.pool, ItemId(7), t0()).await.unwrap();
    let row = sqlx::query!("SELECT class_id, subclass_id FROM items WHERE id = 7")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!((row.class_id, row.subclass_id), (-1, -1), "class 0 is Consumable, so -1");
    db.teardown().await;
}

#[tokio::test]
async fn a_failed_lookup_never_touches_an_item_that_has_a_name() {
    let db = TestDb::new().await;
    upsert_items(&db.pool, &[item(1, "Sword")], t0()).await.unwrap();

    record_lookup_failed(&db.pool, ItemId(1), t0() + time::Duration::days(1)).await.unwrap();

    let row = sqlx::query!("SELECT name, class_id, lookup_failed_at FROM items WHERE id = 1")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(row.name, "Sword", "name kept");
    assert_eq!(row.class_id, 2, "category kept");
    assert_eq!(row.lookup_failed_at, None, "no failure recorded on a named row");
    db.teardown().await;
}

#[tokio::test]
async fn a_failed_lookup_moves_the_failure_time_of_a_placeholder() {
    let db = TestDb::new().await;
    record_lookup_failed(&db.pool, ItemId(7), t0()).await.unwrap();
    let later = t0() + time::Duration::days(8);

    record_lookup_failed(&db.pool, ItemId(7), later).await.unwrap();

    let failed = sqlx::query_scalar!("SELECT lookup_failed_at FROM items WHERE id = 7")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(failed, Some(later), "the placeholder's time moved");
    db.teardown().await;
}
