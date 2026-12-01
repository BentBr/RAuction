//! The markets overview, the newest scan of a house, the scan log pages and the item labels.
#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "test helpers outside #[test] fns: unwrap is the assertion, fixture arithmetic cannot overflow"
)]

#[path = "common/read_catalogue_fixtures.rs"]
mod catalogue_fixtures;
mod common;
#[path = "common/read_fixtures.rs"]
mod fixtures;

use catalogue_fixtures::{catalogue_item, seed_catalogue, seed_classes};
use common::TestDb;
use fixtures::{HOUSE, handle, items_snapshot, snapshot, t0};
use rauction_domain::views::{Page, ScannerActivity};
use rauction_domain::{House, HouseId, ItemId, SnapshotKind};
use rauction_persistence::read::{
    item_labels, markets_overview, newest_ok_scan, ping, scan_log, scanner_activity,
};
use rauction_persistence::{markets, record_failure};
use time::Duration;

async fn houses(db: &TestDb) {
    let all = [(1, "Alliance"), (2, "Horde"), (3, "Quiet")]
        .map(|(id, name)| House { id: HouseId(id), name: name.to_owned() });
    markets::upsert(&db.pool, &all).await.unwrap();
}

#[tokio::test]
async fn the_overview_counts_the_newest_ok_scan_of_each_kind_per_house() {
    let db = TestDb::new().await;
    houses(&db).await;
    items_snapshot(&db, t0(), &[(1, 1, "", 1, 10)]).await;
    items_snapshot(&db, t0() + Duration::hours(1), &[(1, 1, "", 1, 10), (2, 2, "", 1, 20)]).await;
    snapshot(&db, HOUSE, SnapshotKind::Commodities, t0(), &[(5, 5, "", 7, 3)]).await;
    snapshot(&db, HouseId(2), SnapshotKind::Items, t0(), &[(9, 9, "", 1, 1)]).await;
    record_failure(&db.pool, HouseId(2), SnapshotKind::Commodities, t0(), "boom").await.unwrap();

    let overview = markets_overview(&handle(&db)).await.unwrap();

    let summary: Vec<(i32, &str, i32, i32)> = overview
        .iter()
        .map(|m| {
            (m.house_id.0, m.name.as_str(), m.items_listing_count, m.commodities_listing_count)
        })
        .collect();
    assert_eq!(
        summary,
        vec![(1, "Alliance", 2, 1), (2, "Horde", 1, 0), (3, "Quiet", 0, 0)],
        "newest ok scan per kind, 0 without one, ordered by house"
    );
    assert_eq!(
        overview[0].items_modified_at,
        Some(t0() + Duration::hours(1)),
        "the modified time of the newest items scan"
    );
    assert!(overview[2].items_checked_at.is_none(), "a house never scanned has no times");
    db.teardown().await;
}

#[tokio::test]
async fn the_newest_ok_scan_changes_with_each_stored_scan_and_ignores_failures() {
    let db = TestDb::new().await;
    houses(&db).await;
    let none = newest_ok_scan(&handle(&db), HOUSE).await.unwrap();
    assert_eq!(none, None, "no scan yet");

    items_snapshot(&db, t0(), &[(1, 1, "", 1, 10)]).await;
    let first = newest_ok_scan(&handle(&db), HOUSE).await.unwrap();
    record_failure(&db.pool, HOUSE, SnapshotKind::Items, t0() + Duration::hours(1), "boom")
        .await
        .unwrap();
    assert_eq!(newest_ok_scan(&handle(&db), HOUSE).await.unwrap(), first, "a failure is no change");

    items_snapshot(&db, t0() + Duration::hours(2), &[(1, 1, "", 1, 11)]).await;
    let second = newest_ok_scan(&handle(&db), HOUSE).await.unwrap();
    assert!(second > first, "a stored scan is a new newest scan");
    assert_eq!(newest_ok_scan(&handle(&db), HouseId(2)).await.unwrap(), None, "other house");
    db.teardown().await;
}

#[tokio::test]
async fn the_last_scan_time_is_the_newest_ok_start_over_all_houses() {
    let db = TestDb::new().await;
    houses(&db).await;
    assert_eq!(scanner_activity(&handle(&db)).await.unwrap().last_scan_at, None, "no scan");

    items_snapshot(&db, t0(), &[(1, 1, "", 1, 10)]).await;
    snapshot(&db, HouseId(2), SnapshotKind::Items, t0() + Duration::hours(2), &[(1, 1, "", 1, 1)])
        .await;
    record_failure(&db.pool, HOUSE, SnapshotKind::Items, t0() + Duration::hours(5), "boom")
        .await
        .unwrap();

    assert_eq!(
        scanner_activity(&handle(&db)).await.unwrap().last_scan_at,
        Some(t0() + Duration::hours(2)),
        "failed scans do not count"
    );
    db.teardown().await;
}

#[tokio::test]
async fn the_scan_log_pages_newest_first_and_reports_the_total() {
    let db = TestDb::new().await;
    for hours in 0..5 {
        items_snapshot(&db, t0() + Duration::hours(hours), &[(1, 1, "", 1, 10)]).await;
    }
    snapshot(&db, HouseId(2), SnapshotKind::Items, t0(), &[(1, 1, "", 1, 1)]).await;

    let (page, total) = scan_log(&handle(&db), HOUSE, Page { page: 2, size: 2 }).await.unwrap();

    assert_eq!(total, 5, "scans of this house");
    let times: Vec<_> = page.iter().map(|s| s.started_at).collect();
    assert_eq!(times, vec![t0() + Duration::hours(2), t0() + Duration::hours(1)], "second page");
    let (past, past_total) =
        scan_log(&handle(&db), HOUSE, Page { page: 9, size: 2 }).await.unwrap();
    assert!((past.is_empty(), past_total) == (true, 5), "past the end still has the total");
    let (none, zero) = scan_log(&handle(&db), HouseId(7), Page::new(1, 10)).await.unwrap();
    assert!(none.is_empty() && zero == 0, "unknown house");
    db.teardown().await;
}

#[tokio::test]
async fn item_labels_give_name_quality_and_icon_of_the_known_items_only() {
    let db = TestDb::new().await;
    seed_classes(&db).await;
    seed_catalogue(
        &db,
        &[
            catalogue_item(1, "Iron Sword", "EPIC", 2, 7, 1),
            catalogue_item(2, "Linen Cloth", "COMMON", 0, 1, 1),
        ],
    )
    .await;

    let labels = item_labels(&handle(&db), &[ItemId(2), ItemId(1), ItemId(99)]).await.unwrap();

    let summary: Vec<(i32, &str, Option<&str>)> =
        labels.iter().map(|l| (l.item_id.0, l.name.as_str(), l.quality.as_deref())).collect();
    assert_eq!(
        summary,
        vec![(1, "Iron Sword", Some("EPIC")), (2, "Linen Cloth", Some("COMMON"))],
        "ordered by ID, unknown item left out"
    );
    assert!(item_labels(&handle(&db), &[]).await.unwrap().is_empty(), "no IDs");
    db.teardown().await;
}

#[tokio::test]
async fn the_probe_answers_on_a_working_pool_and_fails_on_a_closed_one() {
    let db = TestDb::new().await;
    ping(&handle(&db)).await.unwrap();

    db.pool.close().await;

    assert!(ping(&handle(&db)).await.unwrap_err().is_unavailable(), "a closed pool is unavailable");
    db.teardown().await;
}

#[tokio::test]
async fn the_scanner_activity_is_the_newest_check_and_the_newest_ok_scan() {
    let db = TestDb::new().await;
    assert_eq!(
        scanner_activity(&handle(&db)).await.unwrap(),
        ScannerActivity { last_checked_at: None, last_scan_at: None },
        "nothing stored yet"
    );
    houses(&db).await;
    assert_eq!(
        scanner_activity(&handle(&db)).await.unwrap().last_checked_at,
        None,
        "markets that were never checked"
    );
    items_snapshot(&db, t0(), &[(1, 1, "", 1, 10)]).await;
    markets::touch_checked(
        &db.pool,
        HouseId(2),
        SnapshotKind::Commodities,
        t0() + Duration::minutes(7),
    )
    .await
    .unwrap();
    markets::touch_checked(&db.pool, HouseId(3), SnapshotKind::Items, t0() + Duration::minutes(3))
        .await
        .unwrap();
    record_failure(&db.pool, HouseId(2), SnapshotKind::Items, t0() + Duration::minutes(9), "boom")
        .await
        .unwrap();

    let activity = scanner_activity(&handle(&db)).await.unwrap();

    assert_eq!(
        activity.last_checked_at,
        Some(t0() + Duration::minutes(7)),
        "the newest checked time of any kind and market"
    );
    assert_eq!(activity.last_scan_at, Some(t0()), "a failed scan does not count");
    db.teardown().await;
}
