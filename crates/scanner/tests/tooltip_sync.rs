//! The tooltip pass of the catalogue sync: first fill, misses, re-checks, shared
//! lookups, failures and shutdown.
#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "test helpers outside #[test] fns: unwrap is the assertion, fixture arithmetic cannot overflow"
)]

#[path = "../../persistence/tests/common/mod.rs"]
mod db;
#[path = "common/fake_catalogue.rs"]
mod fake_catalogue;
#[path = "common/fixtures.rs"]
#[expect(dead_code, reason = "this test uses only the listing fixture")]
mod fixtures;

use db::TestDb;
use fake_catalogue::FakeCatalogue;
use rauction_domain::{FixedClock, HouseId, SnapshotKind, SourceError, Tooltip, TooltipSource};
use rauction_persistence::lookup_failures::{LookupKind, record_failed};
use rauction_persistence::tooltips::tooltip;
use rauction_persistence::{Db, store_snapshot};
use rauction_scanner::{ScannerError, Shutdown, sync_catalogue};
use time::macros::datetime;
use time::{Duration, OffsetDateTime};

const NOW: OffsetDateTime = datetime!(2026-11-30 12:00 UTC);
const FALLBACK_DAYS: u16 = 30;
const TOOLTIP_DAYS: u16 = 90;

fn after_days(days: i64) -> FixedClock {
    FixedClock::new(NOW + Duration::days(days))
}

/// A database whose house 1 lists the given items on day 0.
async fn setup(listed: &[i32]) -> (TestDb, Db) {
    let test_db = TestDb::new().await;
    let db = Db::from(test_db.pool.clone());
    let listings: Vec<_> =
        listed.iter().zip(1_i64..).map(|(item, n)| fixtures::listing(n, *item)).collect();
    store_snapshot(&db, HouseId(1), SnapshotKind::Items, NOW, NOW, &listings, 0).await.unwrap();
    (test_db, db)
}

async fn sync_at(db: &Db, source: &FakeCatalogue, days: i64) {
    let stop = Shutdown::channel().1;
    sync_catalogue(db, source, &after_days(days), 1000, FALLBACK_DAYS, TOOLTIP_DAYS, &stop)
        .await
        .unwrap();
}

fn calls(source: &FakeCatalogue) -> Vec<i32> {
    source.tooltip_calls.lock().unwrap().clone()
}

async fn armor_of(db: &Db, id: i32) -> Option<(String, TooltipSource)> {
    let stored = tooltip(db, rauction_domain::ItemId(id)).await.unwrap()?;
    let tip = stored.tooltip?;
    Some((tip.armor?, tip.source))
}

/// A tooltip with one recognisable line, from the given source.
fn tooltip_of(source: TooltipSource, armor: &str) -> Tooltip {
    let mut tip = Tooltip::empty(source);
    tip.armor = Some(armor.to_owned());
    tip
}

fn source_with_tooltips(total: i32, tips: &[(i32, TooltipSource, &str)]) -> FakeCatalogue {
    let mut source = FakeCatalogue::new(total);
    for (id, kind, armor) in tips {
        source.tooltips.insert(*id, tooltip_of(*kind, armor));
    }
    source
}

#[tokio::test]
async fn the_first_fill_stores_a_tooltip_per_listed_item_and_a_miss_for_the_rest() {
    let (test_db, db) = setup(&[1, 2, 3]).await;
    let source = source_with_tooltips(
        3,
        &[(1, TooltipSource::Forever, "10 Armor"), (2, TooltipSource::Classic, "20 Armor")],
    );

    sync_at(&db, &source, 0).await;

    assert_eq!(calls(&source), vec![1, 2, 3], "one lookup per listed item");
    assert_eq!(armor_of(&db, 1).await, Some(("10 Armor".to_owned(), TooltipSource::Forever)));
    assert_eq!(armor_of(&db, 2).await, Some(("20 Armor".to_owned(), TooltipSource::Classic)));
    let miss = tooltip(&db, rauction_domain::ItemId(3)).await.unwrap().unwrap();
    assert_eq!((miss.tooltip, miss.fetched_at), (None, NOW), "a miss is recorded with its time");

    sync_at(&db, &source, 1).await;
    assert_eq!(calls(&source), vec![1, 2, 3], "nothing is fetched again the next day");
    test_db.teardown().await;
}

#[tokio::test]
async fn a_miss_is_retried_only_after_the_retry_period() {
    let (test_db, db) = setup(&[3]).await;
    let source = FakeCatalogue::new(3);
    sync_at(&db, &source, 0).await;
    assert_eq!(calls(&source), vec![3], "first lookup");

    sync_at(&db, &source, 7).await;
    assert_eq!(calls(&source), vec![3], "day 7: not due");

    let found = source_with_tooltips(3, &[(3, TooltipSource::Forever, "5 Armor")]);
    sync_at(&db, &found, 8).await;
    assert_eq!(calls(&found), vec![3], "day 8: asked again");
    assert_eq!(armor_of(&db, 3).await, Some(("5 Armor".to_owned(), TooltipSource::Forever)));
    test_db.teardown().await;
}

#[tokio::test]
async fn a_classic_body_is_replaced_by_a_forever_one_at_the_fallback_recheck() {
    let (test_db, db) = setup(&[1]).await;
    let classic = source_with_tooltips(1, &[(1, TooltipSource::Classic, "Classic 7")]);
    sync_at(&db, &classic, 0).await;

    let forever = source_with_tooltips(1, &[(1, TooltipSource::Forever, "Forever 9")]);
    sync_at(&db, &forever, 30).await;
    assert!(calls(&forever).is_empty(), "day 30: not due yet");
    sync_at(&db, &forever, 31).await;

    assert_eq!(calls(&forever), vec![1], "re-checked after the fallback period");
    assert_eq!(armor_of(&db, 1).await, Some(("Forever 9".to_owned(), TooltipSource::Forever)));
    test_db.teardown().await;
}

#[tokio::test]
async fn a_forever_body_is_refreshed_only_after_the_tooltip_period() {
    let (test_db, db) = setup(&[1]).await;
    let source = source_with_tooltips(1, &[(1, TooltipSource::Forever, "Old")]);
    sync_at(&db, &source, 0).await;

    let newer = source_with_tooltips(1, &[(1, TooltipSource::Forever, "New")]);
    sync_at(&db, &newer, 31).await;
    assert!(calls(&newer).is_empty(), "past the fallback period, but Forever has its own");
    sync_at(&db, &newer, 90).await;
    assert!(calls(&newer).is_empty(), "day 90: not due");
    sync_at(&db, &newer, 91).await;

    assert_eq!(calls(&newer), vec![1], "day 91");
    assert_eq!(armor_of(&db, 1).await, Some(("New".to_owned(), TooltipSource::Forever)));
    test_db.teardown().await;
}

#[tokio::test]
async fn a_name_lookup_stores_the_tooltip_of_the_same_response() {
    let (test_db, db) = setup(&[1, 60]).await;
    let mut source = source_with_tooltips(1, &[(60, TooltipSource::Classic, "60 Armor")]);
    source.fallback_named.insert(60);

    sync_at(&db, &source, 0).await;

    assert_eq!(source.item_calls.lock().unwrap().clone(), vec![60], "the name lookup ran once");
    assert_eq!(calls(&source), vec![1], "no second request for the item the name pass fetched");
    assert_eq!(armor_of(&db, 60).await, Some(("60 Armor".to_owned(), TooltipSource::Classic)));
    test_db.teardown().await;
}

#[tokio::test]
async fn a_failed_request_stores_nothing_and_is_retried_at_the_next_sync() {
    let (test_db, db) = setup(&[1, 2]).await;
    let mut source = source_with_tooltips(
        2,
        &[(1, TooltipSource::Forever, "1"), (2, TooltipSource::Forever, "2")],
    );
    source.tooltip_failures.insert(1);

    sync_at(&db, &source, 0).await;

    assert_eq!(calls(&source), vec![1, 2], "the failure does not stop the pass or repeat in it");
    assert!(tooltip(&db, rauction_domain::ItemId(1)).await.unwrap().is_none(), "no row");
    assert!(armor_of(&db, 2).await.is_some(), "the next item is stored");

    source.tooltip_failures.clear();
    sync_at(&db, &source, 0).await;
    assert_eq!(armor_of(&db, 1).await, Some(("1".to_owned(), TooltipSource::Forever)), "retried");
    test_db.teardown().await;
}

#[tokio::test]
async fn an_authentication_failure_aborts_the_sync() {
    let (test_db, db) = setup(&[1]).await;
    let mut source = FakeCatalogue::new(1);
    source.tooltip_auth_fails = true;
    let stop = Shutdown::channel().1;

    let result =
        sync_catalogue(&db, &source, &after_days(0), 1000, FALLBACK_DAYS, TOOLTIP_DAYS, &stop)
            .await;

    assert!(matches!(result, Err(ScannerError::Source(SourceError::Auth))), "got {result:?}");
    test_db.teardown().await;
}

#[tokio::test]
async fn a_shutdown_in_the_middle_of_the_pass_stops_it_and_the_next_sync_continues() {
    let (test_db, db) = setup(&[1, 2, 3]).await;
    let (trigger, stop) = Shutdown::channel();
    let mut source = source_with_tooltips(
        3,
        &[
            (1, TooltipSource::Forever, "1"),
            (2, TooltipSource::Forever, "2"),
            (3, TooltipSource::Forever, "3"),
        ],
    );
    source.stop_at_first_tooltip = Some(trigger);

    sync_catalogue(&db, &source, &after_days(0), 1000, FALLBACK_DAYS, TOOLTIP_DAYS, &stop)
        .await
        .unwrap();

    assert_eq!(calls(&source), vec![1], "stopped after the item in flight");
    assert!(armor_of(&db, 1).await.is_some(), "the finished lookup is kept");
    assert!(armor_of(&db, 2).await.is_none(), "the rest waits");

    source.stop_at_first_tooltip = None;
    sync_at(&db, &source, 0).await;
    assert_eq!(calls(&source), vec![1, 2, 3], "the next sync does the remaining items only");
    test_db.teardown().await;
}

#[tokio::test]
async fn the_pass_stops_for_this_sync_after_five_failed_requests_in_a_row() {
    let ids: Vec<i32> = (1..=9).collect();
    let (test_db, db) = setup(&ids).await;
    let mut source = source_with_tooltips(9, &[(9, TooltipSource::Forever, "9")]);
    source.tooltip_failures.extend(1..=8);

    sync_at(&db, &source, 0).await;

    assert_eq!(
        calls(&source),
        vec![1, 2, 3, 4, 5],
        "Blizzard keeps failing: five requests, no more"
    );
    assert!(armor_of(&db, 9).await.is_none(), "the rest waits for the next sync");
    test_db.teardown().await;
}

#[tokio::test]
async fn an_answer_in_between_resets_the_failure_count() {
    let ids: Vec<i32> = (1..=10).collect();
    let (test_db, db) = setup(&ids).await;
    // Four failures, a miss (an answer, not a failure), four failures, a tooltip, a failure.
    let mut source = source_with_tooltips(10, &[(9, TooltipSource::Forever, "9")]);
    source.tooltip_failures.extend([1, 2, 3, 4, 6, 7, 8, 10]);

    sync_at(&db, &source, 0).await;

    assert_eq!(calls(&source), (1..=10).collect::<Vec<i32>>(), "never five in a row");
    assert!(armor_of(&db, 9).await.is_some(), "the found tooltip is stored");
    test_db.teardown().await;
}

#[tokio::test]
async fn an_item_no_namespace_knows_gets_a_recorded_miss_from_the_name_pass() {
    let (test_db, db) = setup(&[1, 52]).await;
    let source = FakeCatalogue::new(1);

    sync_at(&db, &source, 0).await;

    let miss = tooltip(&db, rauction_domain::ItemId(52)).await.unwrap().unwrap();
    assert_eq!((miss.tooltip, miss.fetched_at), (None, NOW), "looked up, nothing there");
    assert_eq!(calls(&source), vec![1], "the placeholder costs no request of the tooltip pass");
    test_db.teardown().await;
}

#[tokio::test]
async fn a_recheck_that_finds_nothing_keeps_the_stored_tooltip_until_it_repeats() {
    let (test_db, db) = setup(&[1, 60]).await;
    let mut had = source_with_tooltips(1, &[(60, TooltipSource::Classic, "60 Armor")]);
    had.fallback_named.insert(60);
    sync_at(&db, &had, 0).await;

    let gone = FakeCatalogue::new(1);
    sync_at(&db, &gone, 31).await;
    assert_eq!(armor_of(&db, 60).await.map(|a| a.0), Some("60 Armor".to_owned()), "kept at first");
    sync_at(&db, &gone, 33).await;
    assert_eq!(
        armor_of(&db, 60).await.map(|a| a.0),
        Some("60 Armor".to_owned()),
        "not before a week"
    );
    sync_at(&db, &gone, 39).await;
    assert_eq!(armor_of(&db, 60).await, None, "replaced when the same result repeats");
    test_db.teardown().await;
}

#[tokio::test]
async fn an_error_of_one_item_is_skipped_without_counting_towards_the_stop() {
    let ids: Vec<i32> = (1..=8).collect();
    let (test_db, db) = setup(&ids).await;
    let mut source = source_with_tooltips(
        8,
        &[(7, TooltipSource::Forever, "7"), (8, TooltipSource::Forever, "8")],
    );
    for id in 1..=6 {
        let error = if id % 2 == 0 {
            SourceError::Status(400)
        } else {
            SourceError::Decode("x".to_owned())
        };
        source.tooltip_errors.insert(id, error);
    }

    sync_at(&db, &source, 0).await;

    assert_eq!(
        calls(&source),
        (1..=8).collect::<Vec<i32>>(),
        "six items that fail alone stop nothing"
    );
    assert!(
        armor_of(&db, 7).await.is_some() && armor_of(&db, 8).await.is_some(),
        "the rest is served"
    );
    test_db.teardown().await;
}

#[tokio::test]
async fn items_that_keep_failing_with_a_500_do_not_keep_the_later_ones_waiting_for_ever() {
    let ids: Vec<i32> = (1..=9).collect();
    let (test_db, db) = setup(&ids).await;
    let mut source = source_with_tooltips(
        9,
        &[
            (6, TooltipSource::Forever, "6"),
            (7, TooltipSource::Forever, "7"),
            (8, TooltipSource::Forever, "8"),
            (9, TooltipSource::Forever, "9"),
        ],
    );
    source.tooltip_errors.extend((1..=5).map(|id| (id, SourceError::Status(500))));

    sync_at(&db, &source, 0).await;
    assert_eq!(calls(&source), vec![1, 2, 3, 4, 5], "five 500s in a row end the first sync's pass");
    assert!(armor_of(&db, 6).await.is_none(), "nothing behind them yet");

    sync_at(&db, &source, 1).await;
    assert_eq!(
        calls(&source)[5..],
        [6, 7, 8, 9, 1, 2, 3, 4, 5],
        "the next sync asks the failed ones last"
    );
    for id in 6..=9 {
        assert!(armor_of(&db, id).await.is_some(), "item {id} is served");
    }
    test_db.teardown().await;
}

#[tokio::test]
async fn an_item_that_answers_again_goes_back_to_its_place() {
    let ids: Vec<i32> = (1..=3).collect();
    let (test_db, db) = setup(&ids).await;
    let mut source = source_with_tooltips(3, &[(1, TooltipSource::Forever, "1")]);
    source.tooltip_errors.insert(1, SourceError::Status(500));
    sync_at(&db, &source, 0).await;
    source.tooltip_errors.clear();

    sync_at(&db, &source, 1).await;
    sync_at(&db, &source, 8).await;

    assert_eq!(armor_of(&db, 1).await.map(|a| a.0), Some("1".to_owned()), "stored once it works");
    let failures =
        sqlx::query_scalar!("SELECT count(*) FROM lookup_failures WHERE kind = 'tooltip'")
            .fetch_one(&test_db.pool)
            .await
            .unwrap();
    assert_eq!(failures, Some(0), "the failure is forgotten after an answer");
    test_db.teardown().await;
}

#[tokio::test]
async fn an_error_of_one_item_leaves_the_count_of_throttling_failures_unchanged() {
    let ids: Vec<i32> = (1..=9).collect();
    let (test_db, db) = setup(&ids).await;
    let mut source = FakeCatalogue::new(9);
    source.tooltip_errors.extend((1..=4).map(|id| (id, SourceError::Status(429))));
    source.tooltip_errors.insert(5, SourceError::Decode("bad".to_owned()));
    source.tooltip_errors.extend((6..=9).map(|id| (id, SourceError::Status(408))));

    sync_at(&db, &source, 0).await;

    assert_eq!(
        calls(&source),
        vec![1, 2, 3, 4, 5, 6],
        "four 429s, an error of one item in between, then the fifth throttling failure stops it"
    );
    test_db.teardown().await;
}

#[tokio::test]
async fn after_a_hundred_errors_of_single_items_in_a_row_the_pass_stops_for_this_sync() {
    let ids: Vec<i32> = (1..=130).collect();
    let (test_db, db) = setup(&ids).await;
    let mut source = FakeCatalogue::new(130);
    source.tooltip_errors.extend(ids.iter().map(|id| (*id, SourceError::Status(403))));

    sync_at(&db, &source, 0).await;

    assert_eq!(calls(&source).len(), 100, "a blanket refusal does not walk through every item");
    let failures =
        sqlx::query_scalar!("SELECT count(*) FROM lookup_failures WHERE kind = 'tooltip'")
            .fetch_one(&test_db.pool)
            .await
            .unwrap();
    assert_eq!(failures, Some(100), "one failure row per attempt, no more");
    test_db.teardown().await;
}

#[tokio::test]
async fn an_answer_starts_the_count_of_single_item_errors_over() {
    let ids: Vec<i32> = (1..=150).collect();
    let (test_db, db) = setup(&ids).await;
    let mut source = FakeCatalogue::new(150);
    // 99 errors, an answer (item 100 is a miss), then 50 more errors: never 100 in a row.
    source
        .tooltip_errors
        .extend((1..=99).chain(101..=150).map(|id| (id, SourceError::Status(403))));

    sync_at(&db, &source, 0).await;

    assert_eq!(calls(&source).len(), 150, "every item is asked");
    test_db.teardown().await;
}

#[tokio::test]
async fn a_name_lookup_that_stores_a_tooltip_clears_the_failed_tooltip_lookup_of_the_item() {
    let (test_db, db) = setup(&[1, 60]).await;
    record_failed(&db, rauction_domain::ItemId(60), LookupKind::Tooltip, NOW).await.unwrap();
    let mut source = source_with_tooltips(1, &[(60, TooltipSource::Classic, "60 Armor")]);
    source.fallback_named.insert(60);

    sync_at(&db, &source, 0).await;

    let failures = sqlx::query_scalar!("SELECT count(*) FROM lookup_failures WHERE item_id = 60")
        .fetch_one(&test_db.pool)
        .await
        .unwrap();
    assert_eq!(failures, Some(0), "the stored tooltip makes the earlier failure obsolete");
    test_db.teardown().await;
}

#[tokio::test]
async fn throttling_errors_in_between_neither_count_as_item_errors_nor_reset_them() {
    let ids: Vec<i32> = (1..=130).collect();
    let (test_db, db) = setup(&ids).await;
    let mut source = FakeCatalogue::new(130);
    source.tooltip_errors.extend(ids.iter().map(|id| (*id, SourceError::Status(403))));
    // Four single 429s among the refusals: far from five in a row.
    for id in [20, 40, 60, 80] {
        source.tooltip_errors.insert(id, SourceError::Status(429));
    }

    sync_at(&db, &source, 0).await;

    // 100 refusals, but the four throttled items are not among them: the pass ends at item 104.
    assert_eq!(calls(&source).len(), 104, "the limit counts the refusals only");
    test_db.teardown().await;
}
