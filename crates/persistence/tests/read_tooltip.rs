//! The item identity next to its stored tooltip.
#![expect(
    clippy::arithmetic_side_effects,
    reason = "the shared catalogue fixture adds to a level, which cannot overflow"
)]

#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
#[path = "common/read_catalogue_fixtures.rs"]
mod catalogue_fixtures;
mod common;
#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
#[path = "common/read_fixtures.rs"]
mod fixtures;

use catalogue_fixtures::{catalogue_item, seed_catalogue};
use common::TestDb;
use fixtures::{items_snapshot, t0};
use rauction_domain::{ItemId, Tooltip, TooltipSource};
use rauction_persistence::catalogue::{record_lookup_failed, set_icon};
use rauction_persistence::read::item_tooltip;
use rauction_persistence::tooltips::upsert_tooltip;

#[tokio::test]
async fn a_catalogue_item_with_a_tooltip_returns_both() {
    let db = TestDb::new().await;
    seed_catalogue(&db, &[catalogue_item(1, "Iron Sword", "EPIC", 2, 7, 20)]).await;
    set_icon(&db.pool, ItemId(1), Some("https://example.test/1.jpg")).await.unwrap();
    let mut tip = Tooltip::empty(TooltipSource::Classic);
    tip.damage = Some("5 - 9 Damage".to_owned());
    upsert_tooltip(&db.pool, ItemId(1), Some(&tip), t0()).await.unwrap();

    let view = item_tooltip(&db.read_only, ItemId(1)).await.unwrap().unwrap();

    assert_eq!((view.item_id, view.name.as_str()), (ItemId(1), "Iron Sword"), "identity");
    assert_eq!(view.quality.as_deref(), Some("EPIC"), "quality");
    assert_eq!((view.level, view.required_level), (30, 20), "levels");
    assert_eq!((view.class_id, view.subclass_id), (Some(2), Some(7)), "category");
    assert_eq!(view.icon_url.as_deref(), Some("https://example.test/1.jpg"), "icon");
    assert_eq!(view.tooltip, Some(tip), "tooltip");
    assert_eq!(view.fetched_at, Some(t0()), "fetched at");
    db.teardown().await;
}

#[tokio::test]
async fn a_known_item_without_a_stored_tooltip_or_with_a_miss_has_none() {
    let db = TestDb::new().await;
    seed_catalogue(
        &db,
        &[
            catalogue_item(1, "Never looked up", "COMMON", 0, 1, 1),
            catalogue_item(2, "Miss", "COMMON", 0, 1, 1),
        ],
    )
    .await;
    upsert_tooltip(&db.pool, ItemId(2), None, t0()).await.unwrap();

    let never = item_tooltip(&db.read_only, ItemId(1)).await.unwrap().unwrap();
    let miss = item_tooltip(&db.read_only, ItemId(2)).await.unwrap().unwrap();

    assert_eq!((never.tooltip, never.fetched_at), (None, None), "no row");
    assert_eq!((miss.tooltip, miss.fetched_at), (None, Some(t0())), "a miss keeps its time");
    db.teardown().await;
}

#[tokio::test]
async fn a_placeholder_counts_as_known_without_a_category() {
    let db = TestDb::new().await;
    record_lookup_failed(&db.pool, ItemId(7), t0()).await.unwrap();

    let view = item_tooltip(&db.read_only, ItemId(7)).await.unwrap().unwrap();

    assert_eq!(view.name, "", "no name yet");
    assert_eq!((view.quality, view.class_id, view.subclass_id), (None, None, None), "no data");
    db.teardown().await;
}

#[tokio::test]
async fn a_listed_item_without_a_catalogue_row_is_known_and_an_unseen_one_is_not() {
    let db = TestDb::new().await;
    items_snapshot(&db, t0(), &[(1, 5, "", 1, 100)]).await;

    let listed = item_tooltip(&db.read_only, ItemId(5)).await.unwrap().unwrap();
    let unseen = item_tooltip(&db.read_only, ItemId(6)).await.unwrap();

    assert_eq!((listed.name.as_str(), listed.level, listed.tooltip), ("", 0, None), "bare view");
    assert!(unseen.is_none(), "unknown item");
    db.teardown().await;
}
