//! Item names: where they came from, the periodic re-check, and placeholders.
#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "test helpers outside #[test] fns: unwrap is the assertion, date arithmetic cannot overflow"
)]

mod common;
#[path = "common/catalogue_fixtures.rs"]
mod fixtures;

use common::TestDb;
use fixtures::{item, t0};
use rauction_domain::{ItemId, NameSource, ResolvedItem};
use rauction_persistence::catalogue::{
    items_due_for_name_check, record_lookup_failed, record_name_checked, upsert_items,
    upsert_resolved_item,
};
use time::OffsetDateTime;

// --- name source and the periodic re-check -----------------------------------

const RECHECK_DAYS: i64 = 30;

fn resolved(id: i32, name: &str, source: NameSource) -> ResolvedItem {
    ResolvedItem { item: item(id, name), source, tooltip: None }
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
