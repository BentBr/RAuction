//! Daily rows whose listed and sold prices differ, for the read query tests.
#![expect(
    clippy::unwrap_used,
    unreachable_pub,
    reason = "test helpers outside #[test] fns: unwrap is the assertion; pub items sit in a private test module"
)]

use rauction_domain::HouseId;
use time::Date;

use crate::common::TestDb;

/// One `item_daily` row with `listed` as the day's median listed price, `sold_qty` units sold
/// and `sold` as the day's median sold price (`None`: no sold price that day).
pub async fn daily_prices(
    db: &TestDb,
    house: HouseId,
    item: i32,
    day: Date,
    (listed, sold): (i64, Option<i64>),
    sold_qty: i64,
) {
    sqlx::query!(
        "INSERT INTO item_daily (house_id, day, item_id, variant, min_price, median_price, \
         avg_quantity, sold_qty, sold_count, median_sold_price) \
         VALUES ($1, $2, $3, '', $4::int8, $4::int8, 10, $5, CASE WHEN $6::int8 IS NULL THEN 0 ELSE 1 END, $6::int8)",
        house.0,
        day,
        item,
        listed,
        sold_qty,
        sold,
    )
    .execute(&db.pool)
    .await
    .unwrap();
}
