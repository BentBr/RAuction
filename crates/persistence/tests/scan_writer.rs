mod common;
#[path = "common/scan.rs"]
mod scan;

use common::TestDb;
use rauction_domain::{
    House, HouseId, Listing, SnapshotKind, TimeLeft, Variant, outcome_for_missing,
};
use rauction_persistence::{PersistenceError, ScanResult, markets, record_failure, store_snapshot};
use scan::{
    HOUSE, active_count, bulk, daily_sold, listing, outcome_of, sales, sales_detail, store,
    store_in, t0, t1,
};
use time::Duration;
use time::macros::datetime;

fn first_three() -> Vec<Listing> {
    vec![
        listing(1, 1, 10, 500, TimeLeft::Long),
        listing(2, 1, 5, 700, TimeLeft::Medium),
        listing(3, 2, 1, 9000, TimeLeft::VeryLong),
    ]
}

#[tokio::test]
async fn first_scan_stores_listings_and_item_stats() {
    let db = TestDb::new().await;
    let result = store(&db, t0(), &first_three()).await;
    assert!(
        matches!(result, ScanResult::Stored { sold_est: 0, unknown: 0, .. }),
        "first scan closes nothing: {result:?}"
    );
    let stats = sqlx::query!(
        "SELECT min_price, median_price, quantity, listing_count, at FROM item_stats \
         WHERE item_id = 1"
    )
    .fetch_one(&db.pool)
    .await
    .unwrap();
    assert_eq!(stats.min_price, 500, "min");
    assert_eq!(stats.median_price, 500, "median of two is the lower (percentile_disc)");
    assert_eq!(stats.quantity, 15, "quantity sum");
    assert_eq!(stats.listing_count, 2, "listing count");
    assert_eq!(stats.at, t0(), "stats carry the snapshot time");
    assert_eq!(active_count(&db).await, 3, "all three active");
    let first =
        sqlx::query!("SELECT first_seen_at, last_seen_at FROM listings WHERE auction_id = 1")
            .fetch_one(&db.pool)
            .await
            .unwrap();
    assert_eq!((first.first_seen_at, first.last_seen_at), (t0(), t0()), "seen at modified_at");
    db.teardown().await;
}

#[tokio::test]
async fn second_scan_estimates_sales_and_closes_missing_listings() {
    let db = TestDb::new().await;
    store(&db, t0(), &first_three()).await;

    let result = store(&db, t1(), &[listing(1, 1, 4, 500, TimeLeft::Long)]).await;
    assert!(
        matches!(result, ScanResult::Stored { sold_est: 1, unknown: 1, .. }),
        "C sold, B unknown: {result:?}"
    );
    assert_eq!(sales(&db).await, vec![(1, 6, 500), (2, 1, 9000)], "decrease plus full C");
    assert_eq!(outcome_of(&db, 2).await, (Some("unknown".to_owned()), Some(t1())), "B unknown");
    assert_eq!(outcome_of(&db, 3).await, (Some("sold_est".to_owned()), Some(t1())), "C sold");
    assert_eq!(outcome_of(&db, 1).await, (None, None), "A stays active");

    let daily = sqlx::query!(
        "SELECT sold_qty, sold_count, median_sold_price, min_price, median_price, avg_quantity \
         FROM item_daily WHERE item_id = 1 AND day = '2026-11-30'"
    )
    .fetch_one(&db.pool)
    .await
    .unwrap();
    assert_eq!(daily.sold_qty, 6, "sold qty");
    assert_eq!(daily.sold_count, 1, "sold count");
    assert_eq!(daily.median_sold_price, Some(500), "median sold price");
    assert_eq!(daily.min_price, 500, "daily min over both scans");
    assert_eq!(daily.avg_quantity, 10, "avg of 15 and 4 listed, rounded");
    assert_eq!(daily.median_price, 500, "median of the two scan medians");

    let gone =
        sqlx::query!("SELECT sold_qty, min_price, avg_quantity FROM item_daily WHERE item_id = 2")
            .fetch_one(&db.pool)
            .await
            .unwrap();
    assert_eq!(gone.sold_qty, 1, "an item that vanished entirely still gets its sale");
    assert_eq!(gone.min_price, 9000, "price from the earlier scan of the day");
    assert_eq!(gone.avg_quantity, 1, "avg quantity from the scan where it was listed");
    db.teardown().await;
}

#[tokio::test]
async fn a_quantity_decrease_of_a_commodity_is_an_estimated_sale() {
    let db = TestDb::new().await;
    let kind = SnapshotKind::Commodities;
    store_in(&db, HOUSE, kind, t0(), &[listing(7, 70, 50, 5, TimeLeft::Long)]).await;
    let result = store_in(&db, HOUSE, kind, t1(), &[listing(7, 70, 20, 4, TimeLeft::Long)]).await;

    assert!(matches!(result, ScanResult::Stored { sold_est: 0, unknown: 0, .. }), "{result:?}");
    assert_eq!(
        sales_detail(&db).await,
        vec![(70, 30, 5, Some(7), "decrease".to_owned())],
        "30 sold at the price the listing had before the scan"
    );
    assert_eq!(daily_sold(&db, 70, "2026-11-30").await, Some((30, 1, Some(5))), "daily row");
    db.teardown().await;
}

#[tokio::test]
async fn quantity_increase_records_nothing_and_updates_the_listing() {
    let db = TestDb::new().await;
    store(&db, t0(), &[listing(1, 1, 5, 500, TimeLeft::Long)]).await;
    let result = store(&db, t1(), &[listing(1, 1, 9, 450, TimeLeft::Medium)]).await;
    assert!(matches!(result, ScanResult::Stored { sold_est: 0, unknown: 0, .. }), "{result:?}");
    assert!(sales(&db).await.is_empty(), "an increase is not a sale");
    let row = sqlx::query!("SELECT quantity, unit_price, time_left FROM listings")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!((row.quantity, row.unit_price, row.time_left.as_str()), (9, 450, "MEDIUM"), "row");
    db.teardown().await;
}

#[tokio::test]
async fn same_snapshot_twice_is_a_duplicate_and_changes_nothing() {
    let db = TestDb::new().await;
    store(&db, t0(), &first_three()).await;
    let second = [listing(1, 1, 4, 500, TimeLeft::Long)];
    store(&db, t1(), &second).await;
    let before = (sales(&db).await, active_count(&db).await);

    assert_eq!(store(&db, t1(), &second).await, ScanResult::Duplicate, "same modified_at");
    assert_eq!(store(&db, t1(), &[]).await, ScanResult::Duplicate, "even with other content");
    assert_eq!((sales(&db).await, active_count(&db).await), before, "no listing changes");
    let scans =
        sqlx::query_scalar!("SELECT count(*) FROM scans").fetch_one(&db.pool).await.unwrap();
    assert_eq!(scans, Some(2), "no scan row for the duplicate");
    db.teardown().await;
}

#[tokio::test]
async fn concurrent_identical_snapshots_store_once() {
    let db = TestDb::new().await;
    let listings = first_three();
    let (a, b) = tokio::join!(
        store_snapshot(&db.pool, HOUSE, SnapshotKind::Items, t0(), t0(), &listings, 0),
        store_snapshot(&db.pool, HOUSE, SnapshotKind::Items, t0(), t0(), &listings, 0),
    );
    let stored =
        [a.unwrap(), b.unwrap()].iter().filter(|r| matches!(r, ScanResult::Stored { .. })).count();
    assert_eq!(stored, 1, "exactly one writer wins, the other sees a duplicate");
    db.teardown().await;
}

#[tokio::test]
async fn a_scan_only_closes_listings_of_its_own_house_and_kind() {
    let db = TestDb::new().await;
    let other_house = HouseId(2);
    store_in(&db, HOUSE, SnapshotKind::Items, t0(), &[listing(1, 1, 1, 100, TimeLeft::Long)]).await;
    store_in(&db, HOUSE, SnapshotKind::Commodities, t0(), &[listing(2, 7, 50, 5, TimeLeft::Long)])
        .await;
    store_in(&db, other_house, SnapshotKind::Items, t0(), &[listing(3, 1, 1, 100, TimeLeft::Long)])
        .await;

    let unrelated = [listing(10, 9, 1, 100, TimeLeft::Long)];
    let result = store_in(&db, HOUSE, SnapshotKind::Items, t1(), &unrelated).await;
    assert!(matches!(result, ScanResult::Stored { sold_est: 1, .. }), "{result:?}");
    assert!(outcome_of(&db, 1).await.1.is_some(), "own item listing ended");
    assert_eq!(outcome_of(&db, 2).await, (None, None), "commodity listing untouched");
    assert_eq!(outcome_of(&db, 3).await, (None, None), "other house untouched");
    db.teardown().await;
}

#[tokio::test]
async fn record_failure_inserts_a_failed_scan_and_ends_nothing() {
    let db = TestDb::new().await;
    store(&db, t0(), &first_three()).await;
    record_failure(&db.pool, HOUSE, SnapshotKind::Items, t1(), "http 500").await.unwrap();

    let row = sqlx::query!(
        "SELECT status, error, source_modified_at, started_at, kind FROM scans \
         ORDER BY id DESC LIMIT 1"
    )
    .fetch_one(&db.pool)
    .await
    .unwrap();
    assert_eq!(row.status, "failed", "status");
    assert_eq!(row.error.as_deref(), Some("http 500"), "error text");
    assert_eq!((row.source_modified_at, row.started_at), (None, t1()), "times");
    assert_eq!(row.kind, "items", "kind");
    assert_eq!(active_count(&db).await, 3, "nothing ended");
    db.teardown().await;
}

#[tokio::test]
async fn duplicate_auction_ids_in_one_snapshot_keep_the_last_occurrence() {
    let db = TestDb::new().await;
    let listings = [
        listing(1, 1, 3, 900, TimeLeft::Long),
        listing(2, 1, 1, 400, TimeLeft::Long),
        listing(1, 1, 8, 600, TimeLeft::Medium),
    ];
    let result = store(&db, t0(), &listings).await;
    assert!(matches!(result, ScanResult::Stored { .. }), "no conflict error: {result:?}");
    let row =
        sqlx::query!("SELECT quantity, unit_price, time_left FROM listings WHERE auction_id = 1")
            .fetch_one(&db.pool)
            .await
            .unwrap();
    assert_eq!((row.quantity, row.unit_price, row.time_left.as_str()), (8, 600, "MEDIUM"), "last");
    let stats = sqlx::query!("SELECT quantity, listing_count FROM item_stats")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!((stats.quantity, stats.listing_count), (9, 2), "stats count the kept rows");
    let scan =
        sqlx::query_scalar!("SELECT listing_count FROM scans").fetch_one(&db.pool).await.unwrap();
    assert_eq!(scan, 2, "scan counts distinct listings");
    db.teardown().await;
}

#[tokio::test]
async fn variants_get_their_own_stats() {
    let db = TestDb::new().await;
    let mut rare = listing(1, 1, 1, 50_000, TimeLeft::Long);
    rare.variant = Variant::from_bonus_lists(&[5, 12_742]);
    store(&db, t0(), &[rare, listing(2, 1, 4, 300, TimeLeft::Long)]).await;
    let rows = sqlx::query!("SELECT variant, min_price FROM item_stats ORDER BY variant")
        .fetch_all(&db.pool)
        .await
        .unwrap();
    let got: Vec<(&str, i64)> = rows.iter().map(|r| (r.variant.as_str(), r.min_price)).collect();
    assert_eq!(got, vec![("", 300), ("b:5,12742", 50_000)], "one stats row per variant");
    db.teardown().await;
}

#[tokio::test]
async fn item_daily_is_recomputed_not_incremented_within_a_day() {
    let db = TestDb::new().await;
    store(&db, t0(), &first_three()).await;
    store(
        &db,
        t1(),
        &[listing(1, 1, 4, 500, TimeLeft::Long), listing(3, 2, 1, 9000, TimeLeft::VeryLong)],
    )
    .await;
    store(&db, t0() + Duration::hours(2), &[listing(1, 1, 1, 500, TimeLeft::Long)]).await;

    let daily = sqlx::query!(
        "SELECT sold_qty, sold_count FROM item_daily WHERE item_id = 1 AND day = '2026-11-30'"
    )
    .fetch_one(&db.pool)
    .await
    .unwrap();
    let from_scratch =
        sqlx::query!("SELECT sum(quantity) AS qty, count(*) AS n FROM sales_est WHERE item_id = 1")
            .fetch_one(&db.pool)
            .await
            .unwrap();
    assert_eq!(daily.sold_qty, 9, "6 then 3");
    assert_eq!(Some(daily.sold_qty), from_scratch.qty, "matches a from-scratch sum");
    assert_eq!(i64::from(daily.sold_count), from_scratch.n.unwrap(), "and count");
    db.teardown().await;
}

#[tokio::test]
async fn item_daily_splits_at_utc_midnight() {
    let db = TestDb::new().await;
    let late = datetime!(2026-11-30 23:30 UTC);
    let early = datetime!(2026-12-01 00:30 UTC);
    store(&db, late, &[listing(1, 1, 5, 500, TimeLeft::VeryLong)]).await;
    store(&db, early, &[listing(1, 1, 2, 500, TimeLeft::VeryLong)]).await;

    let rows = sqlx::query!("SELECT day, sold_qty FROM item_daily ORDER BY day")
        .fetch_all(&db.pool)
        .await
        .unwrap();
    let got: Vec<(String, i64)> = rows.iter().map(|r| (r.day.to_string(), r.sold_qty)).collect();
    assert_eq!(
        got,
        vec![("2026-11-30".to_owned(), 0), ("2026-12-01".to_owned(), 3)],
        "the sale lands on the day of the second snapshot"
    );
    db.teardown().await;
}

#[tokio::test]
async fn store_sets_the_market_times_of_that_kind_only() {
    let db = TestDb::new().await;
    markets::upsert(&db.pool, &[House { id: HOUSE, name: "Alliance".to_owned() }]).await.unwrap();
    store_snapshot(&db.pool, HOUSE, SnapshotKind::Items, t1(), t0(), &first_three(), 2)
        .await
        .unwrap();
    let market = markets::list(&db.pool).await.unwrap().remove(0);
    assert_eq!(market.items_modified_at, Some(t0()), "modified time of the source");
    assert_eq!(market.items_checked_at, Some(t1()), "checked at the scan start");
    assert_eq!(market.commodities_modified_at, None, "other kind untouched");
    let skipped =
        sqlx::query_scalar!("SELECT skipped_count FROM scans").fetch_one(&db.pool).await.unwrap();
    assert_eq!(skipped, 2, "skipped count stored");
    db.teardown().await;
}

#[tokio::test]
async fn sql_outcome_agrees_with_the_domain_rule() {
    let db = TestDb::new().await;
    let buckets = [TimeLeft::Short, TimeLeft::Medium, TimeLeft::Long, TimeLeft::VeryLong];
    // Negative elapsed time cannot reach the close statement any more: an older snapshot is
    // `Stale` (see scan_writer_guards). The statement keeps its `>= 0` clause as a second guard.
    let elapsed = [1_i64, 1799, 1800, 1801, 7199, 7200, 7201, 43_199, 43_200, 43_201, 100_000];
    let mut house = 100;
    for bucket in buckets {
        for secs in elapsed {
            house += 1;
            let h = HouseId(house);
            let seen = [listing(1, 1, 1, 100, bucket)];
            store_in(&db, h, SnapshotKind::Items, t0(), &seen).await;
            // Not empty: an empty snapshot after a non-empty one is held back until confirmed.
            let later = [listing(2, 2, 1, 100, bucket)];
            store_in(&db, h, SnapshotKind::Items, t0() + Duration::seconds(secs), &later).await;

            let row = sqlx::query!(
                "SELECT outcome FROM listings WHERE house_id = $1 AND auction_id = 1",
                h.0
            )
            .fetch_one(&db.pool)
            .await
            .unwrap();
            let expected = outcome_for_missing(secs, bucket).as_str();
            assert_eq!(row.outcome.as_deref(), Some(expected), "{bucket} after {secs}s");
        }
    }
    db.teardown().await;
}

#[tokio::test]
async fn a_quantity_beyond_the_column_is_a_typed_error_and_rolls_back() {
    let db = TestDb::new().await;
    let result = store_snapshot(
        &db.pool,
        HOUSE,
        SnapshotKind::Items,
        t0(),
        t0(),
        &[listing(1, 1, u32::MAX, 1, TimeLeft::Long)],
        0,
    )
    .await;
    assert!(matches!(result, Err(PersistenceError::OutOfRange(_))), "{result:?}");
    let scans =
        sqlx::query_scalar!("SELECT count(*) FROM scans").fetch_one(&db.pool).await.unwrap();
    assert_eq!(scans, Some(0), "the transaction rolled back");
    db.teardown().await;
}

/// Size check: `./scripts/cargo-in-network.sh test -p rauction-persistence --test scan_writer -- --ignored --nocapture`
#[tokio::test]
#[ignore = "size check: 200 000 listings, run on demand"]
async fn two_hundred_thousand_listings_store_in_under_a_minute() {
    let db = TestDb::new().await;
    let first = bulk(200_000);
    let first_started = std::time::Instant::now();
    store(&db, t0(), &first).await;
    let first_took = first_started.elapsed();

    // Second snapshot: every 10th listing gone, every 2nd with a lower quantity.
    let second: Vec<Listing> = first
        .iter()
        .filter(|l| l.auction_id.0 % 10 != 0)
        .map(|l| Listing { quantity: if l.auction_id.0 % 2 == 0 { 2 } else { 3 }, ..l.clone() })
        .collect();
    let second_started = std::time::Instant::now();
    let result = store(&db, t1(), &second).await;
    let second_took = second_started.elapsed();
    println!("200k first scan: {first_took:?}, second scan with closes: {second_took:?}");
    assert!(matches!(result, ScanResult::Stored { sold_est: 20_000, .. }), "{result:?}");
    assert!(first_took.as_secs() < 60 && second_took.as_secs() < 60, "under a minute each");
    db.teardown().await;
}
