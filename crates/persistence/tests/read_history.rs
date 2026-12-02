//! Price history per scan and per day.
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

use common::TestDb;
use daily_fixtures::daily;
use fixtures::{HOUSE, handle, items_snapshot, snapshot, t0};
use rauction_domain::views::{HistoryPoint, HistoryRange};
use rauction_domain::{HouseId, ItemId, SnapshotKind, Variant};
use rauction_persistence::read::history;
use time::macros::{date, datetime};
use time::{Duration, OffsetDateTime};

/// Two hours after the fixtures' start time: 2026-11-30 12:00 UTC.
fn now() -> OffsetDateTime {
    t0() + Duration::hours(2)
}

const ITEM: ItemId = ItemId(1);

/// Item 1 priced 50, 60, 70, 80, 90, 100, 110 in snapshots 100 days, 31 days,
/// 8 days, 30 hours, 20 hours, 3 hours and 1 hour before `now()`. The last one also
/// lists variant `b:1` at 777. Gaps are long enough that nothing counts as sold.
async fn seeded() -> TestDb {
    let db = TestDb::new().await;
    let history = [
        (Duration::days(100), 50),
        (Duration::days(31), 60),
        (Duration::days(8), 70),
        (Duration::hours(30), 80),
        (Duration::hours(20), 90),
        (Duration::hours(3), 100),
        (Duration::hours(1), 110),
    ];
    for (auction, (ago, price)) in (1_i64..).zip(history) {
        let mut rows = vec![(auction, 1, "", 1, price)];
        if ago == Duration::hours(1) {
            rows.push((99, 1, "b:1", 1, 777));
        }
        items_snapshot(&db, now() - ago, &rows).await;
    }
    db
}

async fn points(db: &TestDb, variant: &str, range: HistoryRange) -> Vec<HistoryPoint> {
    history(&handle(db), HOUSE, ITEM, &Variant::from_stored(variant), range, now()).await.unwrap()
}

fn prices(points: &[HistoryPoint]) -> Vec<i64> {
    points.iter().map(|p| p.min_price).collect()
}

#[tokio::test]
async fn day_gives_one_point_per_scan_of_the_last_24_hours_in_time_order() {
    let db = seeded().await;

    let day = points(&db, "", HistoryRange::Day).await;

    assert_eq!(prices(&day), vec![90, 100, 110], "scans 20, 3 and 1 hours ago");
    assert_eq!(day[0].at, now() - Duration::hours(20), "time of the scan");
    assert_eq!((day[0].median_price, day[0].quantity), (90, 1), "median and units of the scan");
    db.teardown().await;
}

#[tokio::test]
async fn week_reaches_back_seven_days() {
    let db = seeded().await;

    assert_eq!(prices(&points(&db, "", HistoryRange::Week).await), vec![80, 90, 100, 110]);
    db.teardown().await;
}

#[tokio::test]
async fn all_gives_one_point_per_stored_day_at_midnight() {
    let db = seeded().await;

    let all = points(&db, "", HistoryRange::All).await;

    assert_eq!(
        all.iter().map(|p| p.median_price).collect::<Vec<_>>(),
        vec![50, 60, 70, 80, 100],
        "every stored day, also the one 100 days ago; a day with two scans has one point"
    );
    assert_eq!(
        all.iter().map(|p| p.at).collect::<Vec<_>>(),
        vec![
            datetime!(2026-08-22 0:00 UTC),
            datetime!(2026-10-30 0:00 UTC),
            datetime!(2026-11-22 0:00 UTC),
            datetime!(2026-11-29 0:00 UTC),
            datetime!(2026-11-30 0:00 UTC)
        ],
        "midnight UTC, oldest first"
    );
    assert_eq!(all[3].quantity, 1, "average quantity of the day");
    db.teardown().await;
}

#[tokio::test]
async fn a_scan_after_now_is_not_history() {
    let db = seeded().await;
    items_snapshot(&db, now() + Duration::hours(30), &[(500, 1, "", 1, 5)]).await;

    assert_eq!(prices(&points(&db, "", HistoryRange::Day).await), vec![90, 100, 110], "per scan");
    assert_eq!(
        prices(&points(&db, "", HistoryRange::All).await),
        vec![50, 60, 70, 80, 100],
        "per day"
    );
    db.teardown().await;
}

#[tokio::test]
async fn history_is_scoped_to_item_variant_and_house() {
    let db = seeded().await;
    snapshot(&db, HouseId(2), SnapshotKind::Items, now() - Duration::hours(2), &[(1, 1, "", 1, 5)])
        .await;

    assert_eq!(prices(&points(&db, "b:1", HistoryRange::Week).await), vec![777], "other variant");
    assert_eq!(
        prices(&points(&db, "", HistoryRange::Day).await),
        vec![90, 100, 110],
        "house 2 stays out"
    );
    let other_item =
        history(&handle(&db), HOUSE, ItemId(2), &Variant::none(), HistoryRange::All, now())
            .await
            .unwrap();
    assert!(other_item.is_empty(), "an item without data has no history");
    db.teardown().await;
}

#[tokio::test]
async fn all_ends_with_the_utc_day_of_a_now_with_an_offset() {
    let db = TestDb::new().await;
    // 2026-12-02 00:30 +02:00 is 2026-12-01 22:30 UTC: the newest UTC day is 12-01.
    let local_now = datetime!(2026-12-02 00:30 +02:00);
    for day in [date!(2026 - 11 - 01), date!(2026 - 12 - 01), date!(2026 - 12 - 02)] {
        daily(&db, HOUSE, 1, "", day, 100, 5).await;
    }

    let all = history(&handle(&db), HOUSE, ITEM, &Variant::none(), HistoryRange::All, local_now)
        .await
        .unwrap();

    assert_eq!(
        all.iter().map(|p| p.at).collect::<Vec<_>>(),
        vec![datetime!(2026-11-01 0:00 UTC), datetime!(2026-12-01 0:00 UTC)],
        "every stored day up to the newest UTC day; 12-02 has not begun in UTC"
    );
    db.teardown().await;
}
