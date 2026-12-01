//! Guards of the scan writer: rejected, stale and duplicate snapshots, and the
//! retraction of sales that turn out to be phantom.

#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "test helpers outside #[test] fns: unwrap is the assertion, fixture arithmetic cannot overflow"
)]

mod common;
#[path = "common/scan.rs"]
mod scan;

use common::TestDb;
use rauction_domain::{House, Listing, SnapshotKind, TimeLeft};
use rauction_persistence::{ScanResult, StoreOptions, markets, store_snapshot_with};
use scan::{
    HOUSE, active_count, bulk, daily_sold, listing, outcome_of, sales, sales_detail, store,
    store_in, t0, t1,
};
use time::macros::datetime;
use time::{Duration, OffsetDateTime};

const DAY: &str = "2026-11-30";

fn hours(h: i64) -> OffsetDateTime {
    t0() + Duration::hours(h)
}

fn vanished(
    item: i32,
    quantity: i32,
    price: i64,
    auction: i64,
) -> (i32, i32, i64, Option<i64>, String) {
    (item, quantity, price, Some(auction), "vanished".to_owned())
}

async fn seed_market(db: &TestDb) {
    markets::upsert(&db.pool, &[House { id: HOUSE, name: "Alliance".to_owned() }]).await.unwrap();
}

/// `(min_price, median_price)` of the daily row, if there is one.
async fn daily_prices(db: &TestDb, item: i32, day: &str) -> Option<(i64, i64)> {
    let day =
        time::Date::parse(day, time::macros::format_description!("[year]-[month]-[day]")).unwrap();
    sqlx::query!(
        "SELECT min_price, median_price FROM item_daily WHERE item_id = $1 AND day = $2",
        item,
        day
    )
    .fetch_optional(&db.pool)
    .await
    .unwrap()
    .map(|r| (r.min_price, r.median_price))
}

async fn scan_count(db: &TestDb, status: &str) -> i64 {
    sqlx::query_scalar!("SELECT count(*) FROM scans WHERE status = $1", status)
        .fetch_one(&db.pool)
        .await
        .unwrap()
        .unwrap()
}

/// A listing present in every snapshot of the phantom-sale tests, so no snapshot is empty
/// (an empty snapshot after a non-empty one is held back until confirmed).
const fn keeper() -> Listing {
    listing(900, 99, 1, 1, TimeLeft::VeryLong)
}

async fn store_k(db: &TestDb, at: OffsetDateTime, listings: &[Listing]) -> ScanResult {
    let mut all = listings.to_vec();
    all.push(keeper());
    store(db, at, &all).await
}

// --- phantom sales -------------------------------------------------------

#[tokio::test]
async fn a_sale_is_retracted_when_its_listing_reappears_and_counted_once_when_it_really_goes() {
    let db = TestDb::new().await;
    let c = [listing(3, 2, 1, 9000, TimeLeft::VeryLong)];
    store_k(&db, t0(), &c).await;

    let gone = store_k(&db, hours(1), &[]).await;
    assert!(matches!(gone, ScanResult::Stored { sold_est: 1, .. }), "{gone:?}");
    assert_eq!(sales_detail(&db).await, vec![vanished(2, 1, 9000, 3)], "sale recorded");
    assert_eq!(daily_sold(&db, 2, DAY).await, Some((1, 1, Some(9000))), "daily counts it");

    store_k(&db, hours(2), &c).await;
    assert!(sales_detail(&db).await.is_empty(), "the phantom sale is retracted");
    assert_eq!(daily_sold(&db, 2, DAY).await, Some((0, 0, None)), "and the daily row follows");
    assert_eq!(outcome_of(&db, 3).await, (None, None), "listing is active again");

    store_k(&db, hours(3), &[]).await;
    assert_eq!(sales_detail(&db).await, vec![vanished(2, 1, 9000, 3)], "exactly one sale");
    assert_eq!(daily_sold(&db, 2, DAY).await, Some((1, 1, Some(9000))), "sold_qty is 1, not 2");
    db.teardown().await;
}

#[tokio::test]
async fn a_retraction_fixes_the_daily_row_of_the_earlier_day() {
    let db = TestDb::new().await;
    let c = [listing(3, 2, 1, 9000, TimeLeft::VeryLong)];
    store_k(&db, datetime!(2026-11-30 23:00 UTC), &c).await;
    store_k(&db, datetime!(2026-12-01 00:30 UTC), &[]).await;
    assert_eq!(daily_sold(&db, 2, "2026-12-01").await, Some((1, 1, Some(9000))), "sale on day 2");

    store_k(&db, datetime!(2026-12-02 01:00 UTC), &c).await;
    assert!(sales_detail(&db).await.is_empty(), "retracted");
    assert_eq!(daily_sold(&db, 2, "2026-12-01").await, None, "day 2 had only the phantom: no row");
    assert_eq!(daily_sold(&db, 2, "2026-12-02").await, Some((0, 0, None)), "day 3 has none yet");

    store_k(&db, datetime!(2026-12-02 02:00 UTC), &[]).await;
    assert_eq!(sales_detail(&db).await, vec![vanished(2, 1, 9000, 3)], "one sale");
    assert_eq!(daily_sold(&db, 2, "2026-12-02").await, Some((1, 1, Some(9000))), "on day 3");
    assert_eq!(daily_sold(&db, 2, "2026-12-01").await, None, "day 2 stays without a row");
    assert_eq!(daily_sold(&db, 2, DAY).await, Some((0, 0, None)), "day 1 untouched");
    db.teardown().await;
}

#[tokio::test]
async fn a_day_that_only_the_phantom_sale_priced_loses_its_row_when_it_is_retracted() {
    let db = TestDb::new().await;
    let c = [listing(3, 2, 1, 9000, TimeLeft::VeryLong)];
    store_k(&db, datetime!(2026-11-30 23:00 UTC), &c).await;
    store_k(&db, datetime!(2026-12-01 00:30 UTC), &[]).await;
    assert_eq!(
        daily_prices(&db, 2, "2026-12-01").await,
        Some((9000, 9000)),
        "no snapshot of day 2 lists the item: the sold price stands in"
    );

    store_k(&db, datetime!(2026-12-02 01:00 UTC), &c).await;

    assert_eq!(daily_prices(&db, 2, "2026-12-01").await, None, "no statistics, no sales: no row");
    assert_eq!(
        daily_prices(&db, 2, "2026-11-30").await,
        Some((9000, 9000)),
        "the day with statistics keeps its row"
    );
    db.teardown().await;
}

/// A retraction at `retract_at` with the statistics bound `since`, after a sale on 2026-12-01
/// whose day has no statistics (the sold price stands in for them).
async fn retraction_with_bound(db: &TestDb, since: Option<OffsetDateTime>) {
    let c = [listing(3, 2, 1, 9000, TimeLeft::VeryLong)];
    store_k(db, datetime!(2026-11-30 23:00 UTC), &c).await;
    store_k(db, datetime!(2026-12-01 00:30 UTC), &[]).await;
    let retract_at = datetime!(2026-12-10 01:00 UTC);
    let mut all = c.to_vec();
    all.push(keeper());
    let options = StoreOptions { skipped: 0, stats_since: since, ..StoreOptions::default() };
    store_snapshot_with(
        &db.pool,
        HOUSE,
        SnapshotKind::Items,
        retract_at,
        retract_at,
        &all,
        &options,
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn a_retracted_day_inside_the_statistics_retention_is_still_rebuilt() {
    let db = TestDb::new().await;

    retraction_with_bound(&db, Some(datetime!(2026-11-30 01:00 UTC))).await;

    assert!(sales_detail(&db).await.is_empty(), "the phantom sale is gone");
    assert_eq!(daily_prices(&db, 2, "2026-12-01").await, None, "day 12-01 is after 11-30: removed");
    db.teardown().await;
}

#[tokio::test]
async fn a_retracted_day_at_or_past_the_statistics_retention_keeps_its_row() {
    let db = TestDb::new().await;

    // The statistics are kept from 2026-12-01 10:00 on: the day 12-01 may already have lost some.
    retraction_with_bound(&db, Some(datetime!(2026-12-01 10:00 UTC))).await;

    assert!(sales_detail(&db).await.is_empty(), "the phantom sale itself is still removed");
    assert_eq!(
        daily_prices(&db, 2, "2026-12-01").await,
        Some((9000, 9000)),
        "the daily row of a day that may have lost its statistics is left as it was"
    );
    assert_eq!(daily_sold(&db, 2, "2026-12-01").await, Some((1, 1, Some(9000))), "untouched");
    db.teardown().await;
}

#[tokio::test]
async fn a_retraction_recomputes_the_day_from_the_sales_that_remain() {
    let db = TestDb::new().await;
    let both =
        [listing(3, 2, 1, 5000, TimeLeft::VeryLong), listing(4, 2, 1, 9000, TimeLeft::VeryLong)];
    store_k(&db, datetime!(2026-11-30 23:00 UTC), &both).await;
    store_k(&db, datetime!(2026-12-01 00:30 UTC), &[]).await;
    assert_eq!(daily_prices(&db, 2, "2026-12-01").await, Some((5000, 5000)), "both sales");
    assert_eq!(daily_sold(&db, 2, "2026-12-01").await, Some((2, 2, Some(5000))), "two sold");

    // The cheap listing is back (its sale was a phantom); the dear one really sold.
    store_k(&db, datetime!(2026-12-02 01:00 UTC), &both[..1]).await;

    assert_eq!(daily_prices(&db, 2, "2026-12-01").await, Some((9000, 9000)), "the remaining sale");
    assert_eq!(daily_sold(&db, 2, "2026-12-01").await, Some((1, 1, Some(9000))), "one sold");
    db.teardown().await;
}

#[tokio::test]
async fn a_retraction_keeps_the_decrease_sales_of_that_auction() {
    let db = TestDb::new().await;
    store_k(&db, t0(), &[listing(1, 1, 10, 500, TimeLeft::Long)]).await;
    store_k(&db, t1(), &[listing(1, 1, 4, 500, TimeLeft::Long)]).await;
    store_k(&db, hours(2), &[]).await;
    assert_eq!(sales(&db).await, vec![(1, 6, 500), (1, 4, 500)], "decrease 6, then vanished 4");

    store_k(&db, hours(3), &[listing(1, 1, 4, 500, TimeLeft::Long)]).await;
    assert_eq!(
        sales_detail(&db).await,
        vec![(1, 6, 500, Some(1), "decrease".to_owned())],
        "only the vanished sale is retracted"
    );
    assert_eq!(daily_sold(&db, 1, DAY).await, Some((6, 1, Some(500))), "daily keeps the 6");
    db.teardown().await;
}

// --- stale and duplicate snapshots ----------------------------------------

#[tokio::test]
async fn a_snapshot_older_than_the_newest_stored_one_is_stale_and_writes_nothing() {
    let db = TestDb::new().await;
    seed_market(&db).await;
    store(&db, t0(), &[listing(1, 1, 10, 500, TimeLeft::Long)]).await;
    store(&db, hours(2), &[listing(1, 1, 4, 500, TimeLeft::Long)]).await;
    assert_eq!(sales(&db).await, vec![(1, 6, 500)], "decrease recorded once");

    let stale = store(&db, t1(), &[listing(1, 1, 10, 500, TimeLeft::Long)]).await;
    assert_eq!(stale, ScanResult::Stale, "t1 is older than the stored t2");
    assert_eq!(scan_count(&db, "ok").await, 2, "no scan row for the stale snapshot");
    let row = sqlx::query!("SELECT quantity, last_seen_at FROM listings WHERE auction_id = 1")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!((row.quantity, row.last_seen_at), (4, hours(2)), "listing not moved backwards");
    let market = markets::list(&db.pool).await.unwrap().remove(0);
    assert_eq!(market.items_modified_at, Some(hours(2)), "market time not moved backwards");

    let other_kind = store_in(
        &db,
        HOUSE,
        SnapshotKind::Commodities,
        t1(),
        &[listing(9, 9, 1, 1, TimeLeft::Long)],
    )
    .await;
    assert!(matches!(other_kind, ScanResult::Stored { .. }), "stale is per kind: {other_kind:?}");

    let next = store(&db, hours(3), &[listing(1, 1, 4, 500, TimeLeft::Long)]).await;
    assert!(matches!(next, ScanResult::Stored { .. }), "{next:?}");
    assert_eq!(sales(&db).await, vec![(1, 6, 500)], "still one sale, not two");
    db.teardown().await;
}

// --- rejected snapshots ---------------------------------------------------

#[tokio::test]
async fn a_snapshot_under_half_of_a_large_previous_one_is_rejected_and_writes_nothing_else() {
    let db = TestDb::new().await;
    seed_market(&db).await;
    store(&db, t0(), &bulk(1200)).await;

    let result = store(&db, t1(), &bulk(599)).await;
    assert_eq!(result, ScanResult::Rejected { previous: 1200, got: 599 }, "599 * 2 < 1200");
    assert_eq!(active_count(&db).await, 1200, "no listing ended");
    assert!(sales(&db).await.is_empty(), "no sale recorded");
    let row =
        sqlx::query!("SELECT status, listing_count, error FROM scans ORDER BY id DESC LIMIT 1")
            .fetch_one(&db.pool)
            .await
            .unwrap();
    assert_eq!((row.status.as_str(), row.listing_count), ("rejected", 599), "rejected row");
    assert!(row.error.is_some(), "the reason is stored");
    let stats = sqlx::query_scalar!("SELECT count(*) FROM item_stats WHERE at = $1", t1())
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(stats, Some(0), "a rejected scan writes no statistics");
    let market = markets::list(&db.pool).await.unwrap().remove(0);
    assert_eq!(
        (market.items_modified_at, market.items_checked_at),
        (Some(t0()), Some(t0())),
        "market times untouched"
    );
    db.teardown().await;
}

#[tokio::test]
async fn a_shrink_to_exactly_half_is_accepted_and_a_small_house_may_shrink_freely() {
    let db = TestDb::new().await;
    store(&db, t0(), &bulk(1200)).await;
    let at_half = store(&db, t1(), &bulk(600)).await;
    assert!(matches!(at_half, ScanResult::Stored { .. }), "600 * 2 == 1200 is accepted");

    let small = TestDb::new().await;
    store(&small, t0(), &bulk(999)).await;
    let shrunk = store(&small, t1(), &bulk(1)).await;
    assert!(matches!(shrunk, ScanResult::Stored { .. }), "previous 999 is below the guard");
    assert_eq!(active_count(&small).await, 1, "everything missing was closed");
    small.teardown().await;
    db.teardown().await;
}

#[tokio::test]
async fn the_same_glitched_snapshot_offered_again_leaves_one_rejected_row() {
    let db = TestDb::new().await;
    store(&db, t0(), &bulk(1200)).await;
    for _ in 0..3 {
        let result = store(&db, t1(), &bulk(500)).await;
        assert_eq!(result, ScanResult::Rejected { previous: 1200, got: 500 }, "still rejected");
    }
    assert_eq!(scan_count(&db, "rejected").await, 1, "one row, not three");
    assert_eq!(active_count(&db).await, 1200, "nothing closed");
    db.teardown().await;
}

#[tokio::test]
async fn a_newer_snapshot_confirms_a_shrink_and_is_stored_normally() {
    let db = TestDb::new().await;
    store(&db, t0(), &bulk(1200)).await;
    assert_eq!(
        store(&db, t1(), &bulk(500)).await,
        ScanResult::Rejected { previous: 1200, got: 500 },
        "first low snapshot"
    );

    let confirmed = store(&db, t0() + Duration::minutes(90), &bulk(510)).await;
    assert!(
        matches!(confirmed, ScanResult::Stored { sold_est: 690, unknown: 0, .. }),
        "the 690 missing LONG listings close as sold after 90 min: {confirmed:?}"
    );
    assert_eq!(active_count(&db).await, 510, "510 stay active");
    assert_eq!(sales(&db).await.len(), 690, "one sale per closed listing");
    db.teardown().await;
}

#[tokio::test]
async fn a_newer_normal_snapshot_after_a_rejection_closes_only_what_is_missing() {
    let db = TestDb::new().await;
    store(&db, t0(), &bulk(1200)).await;
    store(&db, t1(), &bulk(500)).await;

    let back = store(&db, t0() + Duration::minutes(90), &bulk(1190)).await;
    assert!(matches!(back, ScanResult::Stored { sold_est: 10, unknown: 0, .. }), "{back:?}");
    assert_eq!(active_count(&db).await, 1190, "only the 10 really missing ones closed");
    assert_eq!(sales(&db).await.len(), 10, "and only they produced sales");
    db.teardown().await;
}

// --- empty snapshots -----------------------------------------------------

#[tokio::test]
async fn an_empty_snapshot_replacing_a_small_non_empty_one_is_rejected_and_closes_nothing() {
    let db = TestDb::new().await;
    store(&db, t0(), &bulk(600)).await;

    let result = store(&db, hours(1), &[]).await;

    assert!(matches!(result, ScanResult::Rejected { previous: 600, got: 0 }), "{result:?}");
    assert_eq!(active_count(&db).await, 600, "nothing is closed");
    assert_eq!(sales(&db).await, vec![], "no sale is estimated");
    assert_eq!(scan_count(&db, "rejected").await, 1, "one rejected scan row");
    db.teardown().await;
}

#[tokio::test]
async fn a_second_newer_empty_snapshot_confirms_the_house_is_empty() {
    let db = TestDb::new().await;
    store(&db, t0(), &bulk(600)).await;
    store(&db, hours(1), &[]).await;

    let confirmed = store(&db, hours(2), &[]).await;

    assert!(matches!(confirmed, ScanResult::Stored { .. }), "{confirmed:?}");
    assert_eq!(active_count(&db).await, 0, "everything is closed by the normal rule");
    db.teardown().await;
}

#[tokio::test]
async fn the_same_empty_snapshot_offered_again_stays_rejected_without_a_second_row() {
    let db = TestDb::new().await;
    store(&db, t0(), &bulk(600)).await;
    store(&db, hours(1), &[]).await;

    let again = store(&db, hours(1), &[]).await;

    assert!(matches!(again, ScanResult::Rejected { .. }), "{again:?}");
    assert_eq!(scan_count(&db, "rejected").await, 1, "no second rejected row");
    db.teardown().await;
}

#[tokio::test]
async fn a_house_that_was_already_empty_stores_empty_snapshots() {
    let db = TestDb::new().await;
    let first = store(&db, t0(), &[]).await;
    let second = store(&db, hours(1), &[]).await;

    assert!(matches!(first, ScanResult::Stored { .. }), "{first:?}");
    assert!(matches!(second, ScanResult::Stored { .. }), "{second:?}");
    assert_eq!(scan_count(&db, "ok").await, 2, "both stored");
    db.teardown().await;
}

#[tokio::test]
async fn a_non_empty_snapshot_after_a_rejected_empty_one_is_stored_normally() {
    let db = TestDb::new().await;
    store(&db, t0(), &bulk(600)).await;
    store(&db, hours(1), &[]).await;

    let back = store(&db, hours(2), &bulk(600)).await;

    assert!(matches!(back, ScanResult::Stored { sold_est: 0, unknown: 0, .. }), "{back:?}");
    assert_eq!(active_count(&db).await, 600, "still 600 active");
    db.teardown().await;
}
