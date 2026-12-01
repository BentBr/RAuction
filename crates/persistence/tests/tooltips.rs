#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "test helpers outside #[test] fns: unwrap is the assertion, date arithmetic cannot overflow"
)]

mod common;
#[path = "common/catalogue_fixtures.rs"]
mod fixtures;
#[path = "common/listed_fixtures.rs"]
mod listed;
#[path = "common/tooltip_fixtures.rs"]
mod stored;

use common::TestDb;
use fixtures::{item, t0};
use listed::{daily_row, list_items_at};
use rauction_domain::{Copper, ItemId, TOOLTIP_SHAPE, Tooltip, TooltipSource, TooltipStat};
use rauction_persistence::catalogue::{record_lookup_failed, upsert_items};
use rauction_persistence::tooltips::{
    TooltipBounds, items_needing_tooltip, tooltip, upsert_tooltip,
};
use stored::raw_tooltip_row;
use time::Duration;

const RETRY_DAYS: i64 = 7;
const CLASSIC_DAYS: i64 = 30;
const FOREVER_DAYS: i64 = 90;

fn bounds_at(now: time::OffsetDateTime) -> TooltipBounds {
    TooltipBounds {
        retry_before: now - Duration::days(RETRY_DAYS),
        classic_before: now - Duration::days(CLASSIC_DAYS),
        forever_before: now - Duration::days(FOREVER_DAYS),
    }
}

fn helm(source: TooltipSource) -> Tooltip {
    let mut tip = Tooltip::empty(source);
    tip.slot = Some("Head".to_owned());
    tip.armor = Some("376 Armor".to_owned());
    tip.stats.push(TooltipStat { text: "+15 Spell Power".to_owned(), equip_bonus: true });
    tip.sell_price = Some(Copper(10_255));
    tip
}

/// Catalogue rows for the given IDs: a tooltip belongs to an item.
async fn seed(db: &TestDb, ids: &[i32]) {
    let items: Vec<_> = ids.iter().map(|id| item(*id, "Item")).collect();
    upsert_items(&db.pool, &items, t0()).await.unwrap();
}

async fn needing(db: &TestDb, now: time::OffsetDateTime) -> Vec<i32> {
    items_needing_tooltip(&db.pool, &bounds_at(now), 100)
        .await
        .unwrap()
        .into_iter()
        .map(|id| id.0)
        .collect()
}

#[tokio::test]
async fn a_stored_tooltip_reads_back_with_its_source_and_time() {
    let db = TestDb::new().await;
    seed(&db, &[1]).await;
    upsert_tooltip(&db.pool, ItemId(1), Some(&helm(TooltipSource::Forever)), t0()).await.unwrap();

    let stored = tooltip(&db.pool, ItemId(1)).await.unwrap().unwrap();

    assert_eq!(stored.tooltip, Some(helm(TooltipSource::Forever)), "our own type round trips");
    assert_eq!(stored.fetched_at, t0(), "fetched at the given time");
    let source = sqlx::query_scalar!("SELECT source FROM item_tooltips WHERE item_id = 1")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(source.as_deref(), Some("forever"), "the source column repeats the body");
    db.teardown().await;
}

#[tokio::test]
async fn a_miss_is_a_row_without_a_body_and_an_unknown_item_has_no_row() {
    let db = TestDb::new().await;
    seed(&db, &[2]).await;
    upsert_tooltip(&db.pool, ItemId(2), None, t0()).await.unwrap();

    let stored = tooltip(&db.pool, ItemId(2)).await.unwrap().unwrap();

    assert_eq!(stored.tooltip, None, "looked up, nothing there");
    assert_eq!(stored.fetched_at, t0(), "when it was looked up");
    assert!(tooltip(&db.pool, ItemId(3)).await.unwrap().is_none(), "never looked up");
    db.teardown().await;
}

#[tokio::test]
async fn storing_again_replaces_the_row_a_classic_body_by_a_forever_one_and_a_miss_by_a_body() {
    let db = TestDb::new().await;
    seed(&db, &[1, 2]).await;
    let later = t0() + Duration::days(31);
    upsert_tooltip(&db.pool, ItemId(1), Some(&helm(TooltipSource::Classic)), t0()).await.unwrap();
    upsert_tooltip(&db.pool, ItemId(1), Some(&helm(TooltipSource::Forever)), later).await.unwrap();
    upsert_tooltip(&db.pool, ItemId(2), None, t0()).await.unwrap();
    upsert_tooltip(&db.pool, ItemId(2), Some(&helm(TooltipSource::Classic)), later).await.unwrap();

    let one = tooltip(&db.pool, ItemId(1)).await.unwrap().unwrap();
    let two = tooltip(&db.pool, ItemId(2)).await.unwrap().unwrap();

    assert_eq!(one.tooltip.map(|t| t.source), Some(TooltipSource::Forever), "classic replaced");
    assert_eq!(one.fetched_at, later, "new time");
    assert_eq!(two.tooltip.map(|t| t.source), Some(TooltipSource::Classic), "miss replaced");
    let rows = sqlx::query_scalar!("SELECT count(*) FROM item_tooltips")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(rows, Some(2), "one row per item");
    db.teardown().await;
}

#[tokio::test]
async fn the_database_refuses_a_source_without_a_body_and_an_unknown_source() {
    let db = TestDb::new().await;
    seed(&db, &[1, 2]).await;
    let no_body = sqlx::query!(
        "INSERT INTO item_tooltips (item_id, source, body, fetched_at) \
         VALUES (1, 'forever', NULL, $1)",
        t0()
    )
    .execute(&db.pool)
    .await;
    let unknown = sqlx::query!(
        "INSERT INTO item_tooltips (item_id, source, body, fetched_at) \
         VALUES (2, 'other', '{}'::jsonb, $1)",
        t0()
    )
    .execute(&db.pool)
    .await;

    assert!(no_body.is_err(), "a source needs a body");
    assert!(unknown.is_err(), "only forever and classic");
    db.teardown().await;
}

#[tokio::test]
async fn listed_items_without_a_row_need_a_tooltip_in_id_order() {
    let db = TestDb::new().await;
    upsert_items(&db.pool, &[item(5, "Listed"), item(2, "Seen"), item(9, "Unlisted")], t0())
        .await
        .unwrap();
    list_items_at(&db, &[5], t0()).await;
    daily_row(&db, 2, t0().date() - Duration::days(3)).await;

    assert_eq!(needing(&db, t0()).await, vec![2, 5], "listed or seen in the window");
    db.teardown().await;
}

#[tokio::test]
async fn items_outside_the_window_placeholders_and_unknown_items_are_left_alone() {
    let db = TestDb::new().await;
    upsert_items(&db.pool, &[item(1, "Old"), item(2, "Listed")], t0()).await.unwrap();
    record_lookup_failed(&db.pool, ItemId(3), t0()).await.unwrap();
    daily_row(&db, 1, t0().date() - Duration::days(30)).await;
    // Listed but with no catalogue row at all (item 4), and a placeholder (item 3).
    list_items_at(&db, &[2, 3, 4], t0()).await;

    assert_eq!(needing(&db, t0()).await, vec![2], "only the named, listed item");
    db.teardown().await;
}

#[tokio::test]
async fn each_kind_of_row_comes_due_after_its_own_period() {
    let db = TestDb::new().await;
    let names: Vec<_> = (1..=4).map(|i| item(i, "Item")).collect();
    upsert_items(&db.pool, &names, t0()).await.unwrap();
    list_items_at(&db, &[1, 2, 3, 4], t0()).await;
    upsert_tooltip(&db.pool, ItemId(1), None, t0()).await.unwrap();
    upsert_tooltip(&db.pool, ItemId(2), Some(&helm(TooltipSource::Classic)), t0()).await.unwrap();
    upsert_tooltip(&db.pool, ItemId(3), Some(&helm(TooltipSource::Forever)), t0()).await.unwrap();
    upsert_tooltip(&db.pool, ItemId(4), Some(&helm(TooltipSource::Forever)), t0()).await.unwrap();

    let at = |days| t0() + Duration::days(days);
    assert!(needing(&db, at(0)).await.is_empty(), "everything is fresh");
    assert_eq!(needing(&db, at(RETRY_DAYS)).await, Vec::<i32>::new(), "a miss on the boundary");
    assert_eq!(needing(&db, at(RETRY_DAYS + 1)).await, vec![1], "the miss after the retry period");
    assert_eq!(needing(&db, at(CLASSIC_DAYS)).await, vec![1], "classic exactly on the boundary");
    assert_eq!(needing(&db, at(CLASSIC_DAYS + 1)).await, vec![1, 2], "classic re-check");
    assert_eq!(needing(&db, at(FOREVER_DAYS)).await, vec![1, 2], "forever on the boundary");
    assert_eq!(needing(&db, at(FOREVER_DAYS + 1)).await, vec![1, 2, 3, 4], "forever re-check");
    db.teardown().await;
}

#[tokio::test]
async fn the_limit_caps_the_batch_and_zero_returns_nothing() {
    let db = TestDb::new().await;
    let names: Vec<_> = (1..=3).map(|i| item(i, "Item")).collect();
    upsert_items(&db.pool, &names, t0()).await.unwrap();
    list_items_at(&db, &[1, 2, 3], t0()).await;

    let two = items_needing_tooltip(&db.pool, &bounds_at(t0()), 2).await.unwrap();
    let none = items_needing_tooltip(&db.pool, &bounds_at(t0()), 0).await.unwrap();

    assert_eq!(two, vec![ItemId(1), ItemId(2)], "the lowest IDs first");
    assert!(none.is_empty(), "limit zero");
    db.teardown().await;
}

#[tokio::test]
async fn a_body_of_an_older_shape_reads_as_no_tooltip_and_is_selected_for_refetch() {
    let db = TestDb::new().await;
    seed(&db, &[1, 2]).await;
    let body = serde_json::to_string(&helm(TooltipSource::Forever)).unwrap();
    raw_tooltip_row(&db, 1, "forever", &body, TOOLTIP_SHAPE - 1, t0()).await;
    raw_tooltip_row(&db, 2, "forever", &body, TOOLTIP_SHAPE, t0()).await;
    list_items_at(&db, &[1, 2], t0()).await;

    assert!(tooltip(&db.pool, ItemId(1)).await.unwrap().is_none(), "outdated: not served");
    assert!(tooltip(&db.pool, ItemId(2)).await.unwrap().is_some(), "current: served");
    assert_eq!(needing(&db, t0()).await, vec![1], "only the outdated row is fetched again");
    db.teardown().await;
}

#[tokio::test]
async fn a_garbage_body_reads_as_no_tooltip_and_is_selected_for_refetch() {
    let db = TestDb::new().await;
    seed(&db, &[1, 2, 3]).await;
    raw_tooltip_row(&db, 1, "forever", "\"junk\"", TOOLTIP_SHAPE, t0()).await;
    raw_tooltip_row(&db, 2, "classic", r#"{"source":"forever"}"#, TOOLTIP_SHAPE, t0()).await;
    raw_tooltip_row(&db, 3, "forever", r#"{"source":"forever","stats":5}"#, TOOLTIP_SHAPE, t0())
        .await;
    list_items_at(&db, &[1, 2, 3], t0()).await;

    for id in [1, 3] {
        assert!(tooltip(&db.pool, ItemId(id)).await.unwrap().is_none(), "item {id}: no tooltip");
    }
    assert_eq!(
        needing(&db, t0()).await,
        vec![1, 2],
        "a body that is no object or names another source than its column is selected; a wrong type inside is only caught on read"
    );
    db.teardown().await;
}

#[tokio::test]
async fn an_outdated_row_is_replaced_whatever_the_new_result_is() {
    let db = TestDb::new().await;
    seed(&db, &[1]).await;
    let body = serde_json::to_string(&helm(TooltipSource::Forever)).unwrap();
    raw_tooltip_row(&db, 1, "forever", &body, TOOLTIP_SHAPE - 1, t0()).await;

    upsert_tooltip(&db.pool, ItemId(1), Some(&helm(TooltipSource::Classic)), t0()).await.unwrap();

    let stored = tooltip(&db.pool, ItemId(1)).await.unwrap().unwrap();
    assert_eq!(
        stored.tooltip.map(|t| t.source),
        Some(TooltipSource::Classic),
        "no hold on old data"
    );
    db.teardown().await;
}

async fn source_of(db: &TestDb, item: i32) -> Option<TooltipSource> {
    tooltip(&db.pool, ItemId(item)).await.unwrap().and_then(|s| s.tooltip).map(|t| t.source)
}

#[tokio::test]
async fn a_first_worse_result_keeps_the_better_tooltip_and_the_same_result_again_replaces_it() {
    let db = TestDb::new().await;
    seed(&db, &[1]).await;
    list_items_at(&db, &[1], t0()).await;
    let forever = helm(TooltipSource::Forever);
    upsert_tooltip(&db.pool, ItemId(1), Some(&forever), t0()).await.unwrap();

    let first = t0() + Duration::days(100);
    upsert_tooltip(&db.pool, ItemId(1), Some(&helm(TooltipSource::Classic)), first).await.unwrap();
    assert_eq!(source_of(&db, 1).await, Some(TooltipSource::Forever), "kept after one Classic");
    assert!(!needing(&db, first).await.contains(&1), "not asked again right away");
    assert!(
        !needing(&db, first + Duration::days(RETRY_DAYS)).await.contains(&1),
        "nor on the boundary"
    );
    assert_eq!(needing(&db, first + Duration::days(RETRY_DAYS + 1)).await, vec![1], "after");

    let second = first + Duration::days(RETRY_DAYS + 1);
    upsert_tooltip(&db.pool, ItemId(1), Some(&helm(TooltipSource::Classic)), second).await.unwrap();
    assert_eq!(source_of(&db, 1).await, Some(TooltipSource::Classic), "the repeat replaces it");
    db.teardown().await;
}

#[tokio::test]
async fn a_nothing_found_result_follows_the_same_rule_and_a_different_one_starts_over() {
    let db = TestDb::new().await;
    seed(&db, &[1]).await;
    upsert_tooltip(&db.pool, ItemId(1), Some(&helm(TooltipSource::Forever)), t0()).await.unwrap();
    let day = |n| t0() + Duration::days(n);

    upsert_tooltip(&db.pool, ItemId(1), None, day(100)).await.unwrap();
    assert_eq!(source_of(&db, 1).await, Some(TooltipSource::Forever), "a miss is held");
    upsert_tooltip(&db.pool, ItemId(1), Some(&helm(TooltipSource::Classic)), day(108))
        .await
        .unwrap();
    assert_eq!(source_of(&db, 1).await, Some(TooltipSource::Forever), "a different worse result");
    upsert_tooltip(&db.pool, ItemId(1), None, day(116)).await.unwrap();
    assert_eq!(source_of(&db, 1).await, Some(TooltipSource::Forever), "the miss starts over");
    upsert_tooltip(&db.pool, ItemId(1), None, day(124)).await.unwrap();
    assert_eq!(source_of(&db, 1).await, None, "the miss repeated");
    let stored = tooltip(&db.pool, ItemId(1)).await.unwrap().unwrap();
    assert_eq!((stored.tooltip, stored.fetched_at), (None, day(124)), "now a recorded miss");
    db.teardown().await;
}

#[tokio::test]
async fn a_good_result_clears_a_held_downgrade() {
    let db = TestDb::new().await;
    seed(&db, &[1]).await;
    upsert_tooltip(&db.pool, ItemId(1), Some(&helm(TooltipSource::Forever)), t0()).await.unwrap();
    upsert_tooltip(&db.pool, ItemId(1), None, t0() + Duration::days(10)).await.unwrap();
    upsert_tooltip(
        &db.pool,
        ItemId(1),
        Some(&helm(TooltipSource::Forever)),
        t0() + Duration::days(20),
    )
    .await
    .unwrap();

    upsert_tooltip(&db.pool, ItemId(1), None, t0() + Duration::days(30)).await.unwrap();

    assert_eq!(source_of(&db, 1).await, Some(TooltipSource::Forever), "the old hold was cleared");
    db.teardown().await;
}

#[tokio::test]
async fn a_classic_body_is_kept_on_a_first_miss_too() {
    let db = TestDb::new().await;
    seed(&db, &[1]).await;
    upsert_tooltip(&db.pool, ItemId(1), Some(&helm(TooltipSource::Classic)), t0()).await.unwrap();

    upsert_tooltip(&db.pool, ItemId(1), None, t0() + Duration::days(31)).await.unwrap();

    assert_eq!(source_of(&db, 1).await, Some(TooltipSource::Classic), "kept");
    db.teardown().await;
}

#[tokio::test]
async fn a_tooltip_needs_its_item_and_goes_with_it() {
    let db = TestDb::new().await;
    seed(&db, &[1]).await;
    upsert_tooltip(&db.pool, ItemId(1), None, t0()).await.unwrap();

    let orphan = upsert_tooltip(&db.pool, ItemId(9), None, t0()).await;
    assert!(orphan.is_err(), "no tooltip without an items row");

    sqlx::query!("DELETE FROM items").execute(&db.pool).await.unwrap();
    let rows = sqlx::query_scalar!("SELECT count(*) FROM item_tooltips")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(rows, Some(0), "clearing items leaves no tooltip behind");
    db.teardown().await;
}

#[tokio::test]
async fn a_held_result_keeps_the_time_it_was_first_seen_whichever_pass_sees_it_again() {
    let db = TestDb::new().await;
    seed(&db, &[1]).await;
    list_items_at(&db, &[1], t0()).await;
    upsert_tooltip(&db.pool, ItemId(1), Some(&helm(TooltipSource::Forever)), t0()).await.unwrap();
    let day = |n| t0() + Duration::days(n);

    upsert_tooltip(&db.pool, ItemId(1), None, day(100)).await.unwrap();
    upsert_tooltip(&db.pool, ItemId(1), None, day(100)).await.unwrap();
    assert_eq!(
        source_of(&db, 1).await,
        Some(TooltipSource::Forever),
        "the same pass twice in a row"
    );
    upsert_tooltip(&db.pool, ItemId(1), None, day(101)).await.unwrap();
    assert_eq!(source_of(&db, 1).await, Some(TooltipSource::Forever), "another pass a day later");
    upsert_tooltip(&db.pool, ItemId(1), None, day(106)).await.unwrap();
    assert_eq!(source_of(&db, 1).await, Some(TooltipSource::Forever), "still inside the period");
    assert!(needing(&db, day(106)).await.is_empty(), "not asked for before the period is over");
    assert_eq!(needing(&db, day(108)).await, vec![1], "asked for again once it is");
    upsert_tooltip(&db.pool, ItemId(1), None, day(107)).await.unwrap();
    assert_eq!(
        source_of(&db, 1).await,
        None,
        "replaced once the period since the first sighting is over"
    );
    db.teardown().await;
}

#[tokio::test]
async fn two_different_worse_results_that_alternate_never_replace_the_stored_tooltip() {
    let db = TestDb::new().await;
    seed(&db, &[1]).await;
    upsert_tooltip(&db.pool, ItemId(1), Some(&helm(TooltipSource::Forever)), t0()).await.unwrap();
    let classic = helm(TooltipSource::Classic);

    for (n, result) in [(100, None), (110, Some(&classic)), (120, None), (130, Some(&classic))] {
        upsert_tooltip(&db.pool, ItemId(1), result, t0() + Duration::days(n)).await.unwrap();
    }

    assert_eq!(source_of(&db, 1).await, Some(TooltipSource::Forever), "the stored tooltip stays");
    db.teardown().await;
}
