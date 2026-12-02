//! Items whose lookup failed come after the ones that were never tried.
#![expect(
    clippy::arithmetic_side_effects,
    reason = "date arithmetic in the fixtures cannot overflow"
)]

mod common;
#[path = "common/catalogue_fixtures.rs"]
mod fixtures;
#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
#[path = "common/listed_fixtures.rs"]
mod listed;

use common::TestDb;
use fixtures::{item, t0};
use listed::list_items_at;
use rauction_domain::{ItemId, NameSource, Tooltip, TooltipSource};
use rauction_persistence::catalogue::{
    items_due_for_name_check, items_missing_icon, items_to_resolve, set_icon, upsert_items,
    upsert_items_from,
};
use rauction_persistence::lookup_failures::{LookupPass, clear_failed, record_failed};
use rauction_persistence::tooltips::{TooltipBounds, items_needing_tooltip, upsert_tooltip};
use time::Duration;

fn ids(list: Vec<ItemId>) -> Vec<i32> {
    list.into_iter().map(|id| id.0).collect()
}

fn hours(n: i64) -> time::OffsetDateTime {
    t0() + Duration::hours(n)
}

#[tokio::test]
async fn the_name_pass_lists_never_tried_items_first_then_the_oldest_failure_and_the_latest_failure_last()
 {
    let db = TestDb::new().await;
    list_items_at(&db, &[1, 2, 3, 4], t0()).await;
    record_failed(&db.pool, ItemId(1), LookupPass::Name, hours(2)).await.unwrap();
    record_failed(&db.pool, ItemId(2), LookupPass::Name, hours(1)).await.unwrap();

    let due = items_to_resolve(&db.pool, t0() - Duration::days(7), 10).await.unwrap();

    assert_eq!(
        ids(due),
        vec![3, 4, 2, 1],
        "never tried first, then the oldest failure, the most recently failed last"
    );
    clear_failed(&db.pool, ItemId(1), LookupPass::Name).await.unwrap();
    let again = items_to_resolve(&db.pool, t0() - Duration::days(7), 10).await.unwrap();
    assert_eq!(ids(again), vec![1, 3, 4, 2], "an answered lookup is back in id order");
    db.teardown().await;
}

#[tokio::test]
async fn a_failure_is_per_pass_and_a_second_one_moves_the_time() {
    let db = TestDb::new().await;
    list_items_at(&db, &[1, 2], t0()).await;
    record_failed(&db.pool, ItemId(1), LookupPass::Icon, hours(1)).await.unwrap();
    record_failed(&db.pool, ItemId(1), LookupPass::Name, hours(1)).await.unwrap();
    record_failed(&db.pool, ItemId(2), LookupPass::Name, hours(2)).await.unwrap();
    record_failed(&db.pool, ItemId(1), LookupPass::Name, hours(3)).await.unwrap();

    let due = items_to_resolve(&db.pool, t0() - Duration::days(7), 10).await.unwrap();

    assert_eq!(ids(due), vec![2, 1], "item 1 failed later than item 2 in the name pass");
    db.teardown().await;
}

#[tokio::test]
async fn the_recheck_icon_and_tooltip_passes_order_by_their_own_failures() {
    let db = TestDb::new().await;
    let items: Vec<_> = (1..=3).map(|i| item(i, "Item")).collect();
    upsert_items_from(&db.pool, &items, NameSource::Fallback, t0()).await.unwrap();
    list_items_at(&db, &[1, 2, 3], t0()).await;
    record_failed(&db.pool, ItemId(1), LookupPass::Recheck, hours(1)).await.unwrap();
    record_failed(&db.pool, ItemId(1), LookupPass::Icon, hours(1)).await.unwrap();
    record_failed(&db.pool, ItemId(1), LookupPass::Tooltip, hours(1)).await.unwrap();

    let recheck = items_due_for_name_check(&db.pool, hours(1), 10).await.unwrap();
    let icons = items_missing_icon(&db.pool, t0() - Duration::days(7), 10).await.unwrap();
    let bounds = TooltipBounds {
        retry_before: t0() - Duration::days(7),
        classic_before: t0() - Duration::days(30),
        forever_before: t0() - Duration::days(90),
    };
    let tooltips = items_needing_tooltip(&db.pool, &bounds, 10).await.unwrap();

    assert_eq!(ids(recheck), vec![2, 3, 1], "re-check");
    assert_eq!(ids(icons), vec![2, 3, 1], "icons");
    assert_eq!(ids(tooltips), vec![2, 3, 1], "tooltips");
    db.teardown().await;
}

#[tokio::test]
async fn failed_items_only_fill_up_what_the_never_tried_ones_leave_of_the_limit() {
    let db = TestDb::new().await;
    list_items_at(&db, &[1, 2, 3, 4, 5], t0()).await;
    record_failed(&db.pool, ItemId(1), LookupPass::Name, hours(2)).await.unwrap();
    record_failed(&db.pool, ItemId(2), LookupPass::Name, hours(1)).await.unwrap();
    let retry = t0() - Duration::days(7);

    let two = items_to_resolve(&db.pool, retry, 2).await.unwrap();
    let four = items_to_resolve(&db.pool, retry, 4).await.unwrap();
    let all = items_to_resolve(&db.pool, retry, 10).await.unwrap();

    assert_eq!(ids(two), vec![3, 4], "enough never-tried items: no failed one");
    assert_eq!(ids(four), vec![3, 4, 5, 2], "then the oldest failure");
    assert_eq!(ids(all), vec![3, 4, 5, 2, 1], "the most recently failed last");
    db.teardown().await;
}

#[tokio::test]
async fn a_failure_row_of_an_item_that_is_no_candidate_any_more_is_not_returned() {
    let db = TestDb::new().await;
    list_items_at(&db, &[1], t0()).await;
    record_failed(&db.pool, ItemId(1), LookupPass::Name, hours(1)).await.unwrap();
    record_failed(&db.pool, ItemId(9), LookupPass::Name, hours(1)).await.unwrap();

    let due = items_to_resolve(&db.pool, t0() - Duration::days(7), 10).await.unwrap();

    assert_eq!(ids(due), vec![1], "item 9 was never listed and has no row");
    db.teardown().await;
}

#[tokio::test]
async fn failed_items_that_are_no_longer_due_are_left_out_of_every_list() {
    let db = TestDb::new().await;
    let items: Vec<_> = (1..=2).map(|i| item(i, "Item")).collect();
    upsert_items_from(&db.pool, &items, NameSource::Fallback, t0()).await.unwrap();
    list_items_at(&db, &[1, 2], t0()).await;
    for kind in [LookupPass::Recheck, LookupPass::Icon, LookupPass::Tooltip] {
        for id in [1, 2] {
            record_failed(&db.pool, ItemId(id), kind, hours(1)).await.unwrap();
        }
    }
    // Item 2 is settled in all three: named by the main namespace, with an icon, tooltip fresh.
    upsert_items(&db.pool, &items[1..], t0()).await.unwrap();
    set_icon(&db.pool, ItemId(2), Some("https://example.test/2.jpg")).await.unwrap();
    let forever = Tooltip::empty(TooltipSource::Forever);
    upsert_tooltip(&db.pool, ItemId(2), Some(&forever), t0()).await.unwrap();
    let bounds = TooltipBounds {
        retry_before: t0() - Duration::days(7),
        classic_before: t0() - Duration::days(30),
        forever_before: t0() - Duration::days(90),
    };

    let recheck = items_due_for_name_check(&db.pool, hours(1), 10).await.unwrap();
    let icons = items_missing_icon(&db.pool, t0() - Duration::days(7), 10).await.unwrap();
    let tooltips = items_needing_tooltip(&db.pool, &bounds, 10).await.unwrap();

    assert_eq!(ids(recheck), vec![1], "re-check: item 2 is named by the main namespace now");
    assert_eq!(ids(icons), vec![1], "icons: item 2 has its icon");
    assert_eq!(ids(tooltips), vec![1], "tooltips: item 2's tooltip is not due");
    db.teardown().await;
}
