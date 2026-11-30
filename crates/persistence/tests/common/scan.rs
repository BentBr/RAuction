//! Fixtures and queries shared by the scan writer tests.
#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    unreachable_pub,
    reason = "test helpers outside #[test] fns: unwrap is the assertion, fixture arithmetic cannot overflow"
)]

use rauction_domain::{
    AuctionId, Copper, HouseId, ItemId, Listing, SnapshotKind, TimeLeft, Variant,
};
use rauction_persistence::{ScanResult, store_snapshot};
use time::macros::datetime;
use time::{Duration, OffsetDateTime};

use crate::common::TestDb;

pub const HOUSE: HouseId = HouseId(1);

pub const fn t0() -> OffsetDateTime {
    datetime!(2026-11-30 10:00 UTC)
}

/// One hour after [`t0`].
pub fn t1() -> OffsetDateTime {
    t0() + Duration::hours(1)
}

pub const fn listing(
    id: i64,
    item: i32,
    quantity: u32,
    price: i64,
    time_left: TimeLeft,
) -> Listing {
    Listing {
        auction_id: AuctionId(id),
        item_id: ItemId(item),
        variant: Variant::none(),
        quantity,
        unit_price: Copper(price),
        bid: None,
        time_left,
    }
}

/// `n` listings with IDs 1..=n spread over 50 items, all LONG.
pub fn bulk(n: i64) -> Vec<Listing> {
    (1..=n)
        .map(|id| {
            let item = i32::try_from(id % 50).unwrap();
            listing(id, item, 3, 1000 + id, TimeLeft::Long)
        })
        .collect()
}

pub async fn store_in(
    db: &TestDb,
    house: HouseId,
    kind: SnapshotKind,
    at: OffsetDateTime,
    listings: &[Listing],
) -> ScanResult {
    store_snapshot(&db.pool, house, kind, at, at, listings, 0).await.unwrap()
}

/// Store an items snapshot of [`HOUSE`]; `at` is both start and modified time.
pub async fn store(db: &TestDb, at: OffsetDateTime, listings: &[Listing]) -> ScanResult {
    store_in(db, HOUSE, SnapshotKind::Items, at, listings).await
}

/// `(item, quantity, unit price)` of every sale, in insertion order per item.
pub async fn sales(db: &TestDb) -> Vec<(i32, i32, i64)> {
    sqlx::query!("SELECT item_id, quantity, unit_price FROM sales_est ORDER BY item_id, id")
        .fetch_all(&db.pool)
        .await
        .unwrap()
        .into_iter()
        .map(|r| (r.item_id, r.quantity, r.unit_price))
        .collect()
}

/// `(item, quantity, unit price, auction, cause)` of every sale.
pub async fn sales_detail(db: &TestDb) -> Vec<(i32, i32, i64, Option<i64>, String)> {
    sqlx::query!(
        "SELECT item_id, quantity, unit_price, auction_id, cause FROM sales_est \
         ORDER BY item_id, id"
    )
    .fetch_all(&db.pool)
    .await
    .unwrap()
    .into_iter()
    .map(|r| (r.item_id, r.quantity, r.unit_price, r.auction_id, r.cause))
    .collect()
}

pub async fn active_count(db: &TestDb) -> i64 {
    sqlx::query_scalar!("SELECT count(*) FROM listings WHERE ended_at IS NULL")
        .fetch_one(&db.pool)
        .await
        .unwrap()
        .unwrap()
}

pub async fn outcome_of(db: &TestDb, auction: i64) -> (Option<String>, Option<OffsetDateTime>) {
    let row = sqlx::query!("SELECT outcome, ended_at FROM listings WHERE auction_id = $1", auction)
        .fetch_one(&db.pool)
        .await
        .unwrap();
    (row.outcome, row.ended_at)
}

/// `(sold_qty, sold_count, median_sold_price)` of the daily row, if there is one.
pub async fn daily_sold(db: &TestDb, item: i32, day: &str) -> Option<(i64, i32, Option<i64>)> {
    let day =
        time::Date::parse(day, time::macros::format_description!("[year]-[month]-[day]")).unwrap();
    sqlx::query!(
        "SELECT sold_qty, sold_count, median_sold_price FROM item_daily \
         WHERE item_id = $1 AND day = $2",
        item,
        day
    )
    .fetch_optional(&db.pool)
    .await
    .unwrap()
    .map(|r| (r.sold_qty, r.sold_count, r.median_sold_price))
}
