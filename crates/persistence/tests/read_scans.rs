//! The scan log.

mod common;
#[path = "common/read_fixtures.rs"]
mod fixtures;

use common::TestDb;
use fixtures::{HOUSE, handle, items_snapshot, snapshot, t0};
use rauction_domain::{HouseId, SnapshotKind};
use rauction_persistence::read::recent_scans;
use rauction_persistence::record_failure;
use time::Duration;

#[tokio::test]
async fn recent_scans_are_newest_first_with_every_status() {
    let db = TestDb::new().await;
    items_snapshot(&db, t0(), &[(1, 1, "", 1, 10)]).await;
    snapshot(
        &db,
        HOUSE,
        SnapshotKind::Commodities,
        t0() + Duration::minutes(1),
        &[(2, 2, "", 5, 3)],
    )
    .await;
    record_failure(&db.pool, HOUSE, SnapshotKind::Items, t0() + Duration::hours(1), "boom")
        .await
        .unwrap();
    snapshot(&db, HouseId(2), SnapshotKind::Items, t0() + Duration::hours(2), &[(1, 1, "", 1, 1)])
        .await;

    let scans = recent_scans(&handle(&db), HOUSE, 10).await.unwrap();

    let summary: Vec<(&str, &str)> =
        scans.iter().map(|s| (s.kind.as_str(), s.status.as_str())).collect();
    assert_eq!(
        summary,
        vec![("items", "failed"), ("commodities", "ok"), ("items", "ok")],
        "newest first"
    );
    assert_eq!(scans[0].error.as_deref(), Some("boom"), "the failure text");
    assert_eq!(scans[0].source_modified_at, None, "a failure has no source time");
    assert_eq!((scans[2].listing_count, scans[2].skipped_count), (1, 0), "counts");
    assert_eq!(scans[2].source_modified_at, Some(t0()), "source time");
    assert_eq!(scans[2].started_at, t0(), "start time");

    assert_eq!(recent_scans(&handle(&db), HOUSE, 2).await.unwrap().len(), 2, "limit");
    assert!(recent_scans(&handle(&db), HOUSE, 0).await.unwrap().is_empty(), "zero");
    assert!(recent_scans(&handle(&db), HOUSE, -5).await.unwrap().is_empty(), "negative");
    db.teardown().await;
}
