//! Seeding for the read query tests: snapshots of a house.
#![expect(
    clippy::unwrap_used,
    unreachable_pub,
    reason = "test helpers outside #[test] fns: unwrap is the assertion; pub items sit in a private test module"
)]

use rauction_domain::{
    AuctionId, Copper, HouseId, ItemId, Listing, SnapshotKind, TimeLeft, Variant,
};
use rauction_persistence::{Db, store_snapshot};
use time::OffsetDateTime;
use time::macros::datetime;

use crate::common::TestDb;

pub const HOUSE: HouseId = HouseId(1);

pub const fn t0() -> OffsetDateTime {
    datetime!(2026-11-30 10:00 UTC)
}

pub fn handle(db: &TestDb) -> Db {
    Db::from(db.pool.clone())
}

/// `(auction, item, variant key, quantity, unit price)`.
pub type Row = (i64, i32, &'static str, u32, i64);

pub fn listings(rows: &[Row]) -> Vec<Listing> {
    rows.iter()
        .map(|&(auction, item, variant, quantity, price)| Listing {
            auction_id: AuctionId(auction),
            item_id: ItemId(item),
            variant: Variant::from_stored(variant),
            quantity,
            unit_price: Copper(price),
            bid: None,
            time_left: TimeLeft::Long,
        })
        .collect()
}

/// Store a snapshot of `kind` for `house`, started and modified at `at`.
pub async fn snapshot(
    db: &TestDb,
    house: HouseId,
    kind: SnapshotKind,
    at: OffsetDateTime,
    rows: &[Row],
) {
    store_snapshot(&db.pool, house, kind, at, at, &listings(rows), 0).await.unwrap();
}

/// Store an items snapshot of [`HOUSE`] at `at`.
pub async fn items_snapshot(db: &TestDb, at: OffsetDateTime, rows: &[Row]) {
    snapshot(db, HOUSE, SnapshotKind::Items, at, rows).await;
}
