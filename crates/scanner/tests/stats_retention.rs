//! The scanner hands the statistics retention to the snapshot write: a retracted sale only
//! rebuilds the daily rows of days the per-scan statistics still cover.

#![expect(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] fns: unwrap is the assertion"
)]

#[path = "../../persistence/tests/common/mod.rs"]
mod db;
#[path = "common/fake_source.rs"]
#[expect(dead_code, reason = "this test never requests shutdown")]
mod fake_source;
#[path = "common/fixtures.rs"]
#[expect(dead_code, reason = "this test needs only the listing fixture")]
mod fixtures;

use db::TestDb;
use fake_source::FakeSource;
use fixtures::{ITEMS, listing};
use rauction_domain::{FixedClock, House, HouseId, Snapshot};
use rauction_persistence::{Db, markets};
use rauction_scanner::{Endpoint, StoreSetup, check_endpoint};
use time::OffsetDateTime;
use time::macros::datetime;

const HOUSE: i32 = 110;

fn fresh_of(modified_at: OffsetDateTime, auctions: &[i64]) -> Snapshot {
    let listings = auctions.iter().map(|id| listing(*id, i32::try_from(*id).unwrap())).collect();
    Snapshot::Fresh { modified_at, listings, skipped: 0 }
}

/// Auction 1 (item 1) is sold on 2026-12-01 (no snapshot of that day lists it) and comes back on
/// 2026-12-10, which retracts the sale. Returns the number of daily rows of item 1 on 12-01.
async fn daily_rows_after_the_retraction(stats_days: Option<u16>) -> i64 {
    let test_db = TestDb::new().await;
    let db = Db::from(test_db.pool.clone());
    markets::upsert(&db, &[House { id: HouseId(HOUSE), name: "House".to_owned() }]).await.unwrap();
    let source = FakeSource::new(&[HOUSE]);
    let steps = [
        (datetime!(2026-11-30 23:00 UTC), vec![1, 2]),
        (datetime!(2026-12-01 00:30 UTC), vec![2]),
        (datetime!(2026-12-10 01:00 UTC), vec![1, 2]),
    ];
    let mut since = None;
    let store = StoreSetup { stats_days, ..StoreSetup::default() };
    for (at, auctions) in steps {
        source.script(HOUSE, ITEMS, Ok(fresh_of(at, &auctions)));
        let clock = FixedClock::new(at);
        let endpoint = Endpoint { house: HouseId(HOUSE), kind: ITEMS };
        since = check_endpoint(&db, &source, &clock, endpoint, since, &store).await.seen;
    }
    let rows = sqlx::query_scalar(
        "SELECT count(*) FROM item_daily WHERE item_id = 1 AND day = DATE '2026-12-01'",
    )
    .fetch_one(&test_db.pool)
    .await
    .unwrap();
    test_db.teardown().await;
    rows
}

#[tokio::test]
async fn without_a_retention_the_phantom_day_is_removed() {
    assert_eq!(daily_rows_after_the_retraction(None).await, 0, "the sale-only day loses its row");
}

#[tokio::test]
async fn a_day_older_than_the_statistics_retention_keeps_its_row() {
    assert_eq!(
        daily_rows_after_the_retraction(Some(3)).await,
        1,
        "12-01 is past the 3 days of statistics at 12-10: its row is left as it was"
    );
}

#[tokio::test]
async fn a_day_inside_the_statistics_retention_is_rebuilt() {
    assert_eq!(
        daily_rows_after_the_retraction(Some(30)).await,
        0,
        "12-01 is within 30 days of 12-10"
    );
}
