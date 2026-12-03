//! Daily rows for the read query tests.
#![expect(
    clippy::unwrap_used,
    unreachable_pub,
    reason = "test helpers outside #[test] fns: unwrap is the assertion; pub items sit in a private test module"
)]

use rauction_domain::HouseId;
use time::Date;
use time::macros::datetime;

use crate::common::TestDb;

/// The UTC day of 2026-11-30 10:00, the time the other read fixtures start at.
pub const fn today() -> Date {
    datetime!(2026-11-30 10:00 UTC).date()
}

/// One `item_daily` row (replaces the one a snapshot of that day wrote). A day with sold units
/// has `median_price` as its median sold price too; a day without has none.
pub async fn daily(
    db: &TestDb,
    house: HouseId,
    item: i32,
    variant: &str,
    day: Date,
    median_price: i64,
    sold_qty: i64,
) {
    sqlx::query!(
        "INSERT INTO item_daily (house_id, day, item_id, variant, min_price, median_price, \
         avg_quantity, sold_qty, sold_count, median_sold_price) \
         VALUES ($1, $2, $3, $4, $5, $6::int8, 10, $7::int8, \
                 CASE WHEN $7::int8 > 0 THEN 1 ELSE 0 END, \
                 CASE WHEN $7::int8 > 0 THEN $6::int8 END) \
         ON CONFLICT (house_id, item_id, variant, day) DO UPDATE SET \
             min_price = EXCLUDED.min_price, median_price = EXCLUDED.median_price, \
             sold_qty = EXCLUDED.sold_qty, sold_count = EXCLUDED.sold_count, \
             median_sold_price = EXCLUDED.median_sold_price",
        house.0,
        day,
        item,
        variant,
        median_price / 2,
        median_price,
        sold_qty,
    )
    .execute(&db.pool)
    .await
    .unwrap();
}
