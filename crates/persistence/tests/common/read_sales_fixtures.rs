//! Snapshots with estimated sales for the sales history tests.
#![expect(
    clippy::arithmetic_side_effects,
    unreachable_pub,
    reason = "test helpers outside #[test] fns: date arithmetic cannot overflow; pub items sit in a private test module"
)]

use rauction_domain::{HouseId, SnapshotKind};
use time::{Duration, OffsetDateTime};

use crate::common::TestDb;
use crate::fixtures::{HOUSE, Row, snapshot, t0};

/// Two hours after the fixtures' start time: 2026-11-30 12:00 UTC.
pub fn now() -> OffsetDateTime {
    t0() + Duration::hours(2)
}

/// Item 1 of [`HOUSE`] over six snapshots, by time before [`now`]:
///
/// | Before | Plain item | Variant `b:1` |
/// |---|---|---|
/// | 8 days | listed, 9 units | |
/// | 30 hours | 8 left: 1 sold | |
/// | 24 hours | 6 left: 2 sold | |
/// | 3 hours | another auction, 5 units (the old one ran out: no sale) | listed, 3 units |
/// | 2 hours | 3 left: 2 sold | unchanged |
/// | 1 hour | gone within its time left: 3 sold, no longer listed | 2 left: 1 sold |
///
/// House 2 lists item 1 in the last three and sells 8 units two hours before `now`.
pub async fn seed_sales(db: &TestDb) {
    let plan: [(Duration, &[Row]); 6] = [
        (Duration::days(8), &[(10, 1, "", 9, 100)]),
        (Duration::hours(30), &[(10, 1, "", 8, 100)]),
        (Duration::hours(24), &[(10, 1, "", 6, 100)]),
        (Duration::hours(3), &[(1, 1, "", 5, 100), (2, 1, "b:1", 3, 500)]),
        (Duration::hours(2), &[(1, 1, "", 3, 100), (2, 1, "b:1", 3, 500)]),
        (Duration::hours(1), &[(2, 1, "b:1", 2, 500)]),
    ];
    for (ago, rows) in plan {
        snapshot(db, HOUSE, SnapshotKind::Items, now() - ago, rows).await;
    }
    let other: [(Duration, &[Row]); 3] = [
        (Duration::hours(3), &[(50, 1, "", 9, 100)]),
        (Duration::hours(2), &[(50, 1, "", 1, 100)]),
        (Duration::hours(1), &[(50, 1, "", 1, 100)]),
    ];
    for (ago, rows) in other {
        snapshot(db, HouseId(2), SnapshotKind::Items, now() - ago, rows).await;
    }
}
