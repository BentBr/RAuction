//! Sales history per scan and per day.
#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "test helpers outside #[test] fns: unwrap is the assertion, date arithmetic cannot overflow"
)]

mod common;
#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
#[path = "common/read_daily_fixtures.rs"]
mod daily_fixtures;
#[path = "common/read_fixtures.rs"]
mod fixtures;
#[path = "common/read_sales_fixtures.rs"]
mod sales_fixtures;

use common::TestDb;
use daily_fixtures::daily;
use fixtures::{HOUSE, handle, items_snapshot};
use rauction_domain::views::{HistoryRange, SalesPoint};
use rauction_domain::{HouseId, ItemId, Variant};
use rauction_persistence::read::{history, sales};
use sales_fixtures::{now, seed_sales};
use time::macros::{date, datetime};
use time::{Duration, OffsetDateTime};

const ITEM: ItemId = ItemId(1);

async fn seeded() -> TestDb {
    let db = TestDb::new().await;
    seed_sales(&db).await;
    db
}

async fn points(db: &TestDb, variant: &str, range: HistoryRange) -> Vec<SalesPoint> {
    sales(&handle(db), HOUSE, ITEM, &Variant::from_stored(variant), range, now()).await.unwrap()
}

/// `(hours before now, units sold)` of every point.
fn hours_and_units(points: &[SalesPoint]) -> Vec<(i64, i64)> {
    points.iter().map(|p| ((now() - p.at).whole_hours(), p.sold_qty)).collect()
}

fn times(points: &[SalesPoint]) -> Vec<OffsetDateTime> {
    points.iter().map(|p| p.at).collect()
}

#[tokio::test]
async fn day_gives_one_point_per_scan_with_and_without_sales_oldest_first() {
    let db = seeded().await;

    let day = points(&db, "", HistoryRange::Day).await;

    assert_eq!(
        hours_and_units(&day),
        vec![(24, 2), (3, 0), (2, 2), (1, 3)],
        "a quantity drop, a scan that only listed it, another drop and the scan it sold out in"
    );
    db.teardown().await;
}

#[tokio::test]
async fn a_scan_the_item_sold_out_in_has_a_sales_point_but_no_price_point() {
    let db = seeded().await;
    let sold_out_at = now() - Duration::hours(1);

    let sold = points(&db, "", HistoryRange::Day).await;
    let prices = history(&handle(&db), HOUSE, ITEM, &Variant::none(), HistoryRange::Day, now())
        .await
        .unwrap();

    assert_eq!(
        sold.last(),
        Some(&SalesPoint { at: sold_out_at, sold_qty: 3 }),
        "sold out: {sold:?}"
    );
    assert!(prices.iter().all(|p| p.at != sold_out_at), "no statistics for that scan: {prices:?}");
    db.teardown().await;
}

#[tokio::test]
async fn every_price_point_has_a_sales_point_at_the_identical_time() {
    let db = seeded().await;

    for range in [HistoryRange::Day, HistoryRange::Week, HistoryRange::All] {
        for variant in ["", "b:1"] {
            let key = Variant::from_stored(variant);
            let prices = history(&handle(&db), HOUSE, ITEM, &key, range, now()).await.unwrap();
            let sold = times(&points(&db, variant, range).await);
            assert!(!prices.is_empty(), "{range:?} {variant:?} has price points");
            for price in prices {
                assert!(
                    sold.contains(&price.at),
                    "{range:?} {variant:?}: {} in {sold:?}",
                    price.at
                );
            }
        }
    }
    db.teardown().await;
}

#[tokio::test]
async fn the_bounds_of_day_and_week_are_those_of_the_price_history() {
    let db = seeded().await;

    let week = points(&db, "", HistoryRange::Week).await;
    assert_eq!(
        hours_and_units(&week),
        vec![(30, 1), (24, 2), (3, 0), (2, 2), (1, 3)],
        "seven days back: the scan 8 days ago stays out"
    );
    let day = points(&db, "", HistoryRange::Day).await;
    assert_eq!(day[0].at, now() - Duration::hours(24), "a scan exactly 24 hours ago is in the day");

    let later = now() + Duration::seconds(1);
    let moved =
        sales(&handle(&db), HOUSE, ITEM, &Variant::none(), HistoryRange::Day, later).await.unwrap();
    assert_eq!(moved.len(), 3, "one second later it is out: {moved:?}");
    db.teardown().await;
}

#[tokio::test]
async fn a_scan_after_now_is_not_in_any_range() {
    let db = seeded().await;
    // One hour after `now`: the `b:1` auction drops from 2 to 1.
    items_snapshot(&db, now() + Duration::hours(1), &[(2, 1, "b:1", 1, 500)]).await;
    daily(&db, HOUSE, 1, "b:1", date!(2026 - 12 - 01), 500, 9).await;

    assert_eq!(
        hours_and_units(&points(&db, "b:1", HistoryRange::Week).await),
        vec![(3, 0), (2, 0), (1, 1)],
        "per scan"
    );
    let all = points(&db, "b:1", HistoryRange::All).await;
    assert_eq!(times(&all), vec![datetime!(2026-11-30 0:00 UTC)], "per day: {all:?}");
    db.teardown().await;
}

#[tokio::test]
async fn variants_are_separate_series() {
    let db = seeded().await;

    assert_eq!(
        hours_and_units(&points(&db, "b:1", HistoryRange::Day).await),
        vec![(3, 0), (2, 0), (1, 1)],
        "the variant's own scans and sale, none of the plain item's"
    );
    assert!(points(&db, "b:9", HistoryRange::Week).await.is_empty(), "a variant never listed");
    db.teardown().await;
}

#[tokio::test]
async fn all_gives_one_point_per_stored_utc_day_at_midnight() {
    let db = seeded().await;
    daily(&db, HOUSE, 1, "", date!(2026 - 08 - 01), 100, 4).await;

    let all = points(&db, "", HistoryRange::All).await;

    assert_eq!(
        all,
        vec![
            SalesPoint { at: datetime!(2026-08-01 0:00 UTC), sold_qty: 4 },
            SalesPoint { at: datetime!(2026-11-22 0:00 UTC), sold_qty: 0 },
            SalesPoint { at: datetime!(2026-11-29 0:00 UTC), sold_qty: 3 },
            SalesPoint { at: datetime!(2026-11-30 0:00 UTC), sold_qty: 5 },
        ],
        "every stored day, however old, with the units sold that day"
    );
    db.teardown().await;
}

#[tokio::test]
async fn all_ends_with_the_utc_day_of_a_now_with_an_offset() {
    let db = TestDb::new().await;
    // 2026-12-02 00:30 +02:00 is 2026-12-01 22:30 UTC: 12-02 has not begun in UTC.
    let local_now = datetime!(2026-12-02 00:30 +02:00);
    for day in [date!(2026 - 12 - 01), date!(2026 - 12 - 02)] {
        daily(&db, HOUSE, 1, "", day, 100, 5).await;
    }

    let all = sales(&handle(&db), HOUSE, ITEM, &Variant::none(), HistoryRange::All, local_now)
        .await
        .unwrap();

    assert_eq!(times(&all), vec![datetime!(2026-12-01 0:00 UTC)], "the newest UTC day");
    db.teardown().await;
}

#[tokio::test]
async fn another_house_and_another_item_do_not_leak() {
    let db = seeded().await;

    let other_house =
        sales(&handle(&db), HouseId(2), ITEM, &Variant::none(), HistoryRange::Week, now())
            .await
            .unwrap();
    assert_eq!(
        hours_and_units(&other_house),
        vec![(3, 0), (2, 8), (1, 0)],
        "house 2 has its own scans and its own sale"
    );
    let total: i64 = points(&db, "", HistoryRange::Week).await.iter().map(|p| p.sold_qty).sum();
    assert_eq!(total, 8, "house 1 counts none of the 8 units house 2 sold");
    for range in [HistoryRange::Day, HistoryRange::All] {
        let other_item =
            sales(&handle(&db), HOUSE, ItemId(2), &Variant::none(), range, now()).await.unwrap();
        assert!(other_item.is_empty(), "{range:?}: an item without data has no sales history");
    }
    db.teardown().await;
}
