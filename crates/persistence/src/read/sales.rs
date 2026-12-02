//! Sales history of one item and variant: the estimated units sold per scan
//! for the short ranges, per day for everything stored.

use rauction_domain::views::{HistoryRange, SalesPoint};
use rauction_domain::{HouseId, ItemId, Variant};
use time::{Date, OffsetDateTime};

use super::history::{Source, source};
use crate::error::PersistenceError;
use crate::pool::Db;

/// The estimated sales of `item` and `variant` in `house` up to `now`, over
/// the same time as [`super::history`] of the same range.
///
/// Oldest point first. `Day` and `Week` give one point per scan in which the
/// item and variant had statistics or estimated sales: the units sold in that
/// scan (0 when it was listed and nothing sold), also for a scan in which it
/// sold out and is no longer listed. A scan that has a price point carries the
/// time of that point. `All` gives one point per stored UTC day (at midnight)
/// with the units sold that day.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn sales(
    db: &Db,
    house: HouseId,
    item: ItemId,
    variant: &Variant,
    range: HistoryRange,
    now: OffsetDateTime,
) -> Result<Vec<SalesPoint>, PersistenceError> {
    match source(range, now) {
        Source::PerScan(since) => per_scan(db, house, item, variant, since, now).await,
        Source::PerDay(today) => per_day(db, house, item, variant, today).await,
    }
}

/// Statistics and sales are matched by scan, never by their times; the point's
/// time is the statistics row's, and the sales rows' own only for a scan
/// without statistics. Both sides are read by key and time
/// (`item_stats_key`, `sales_est_key`).
async fn per_scan(
    db: &Db,
    house: HouseId,
    item: ItemId,
    variant: &Variant,
    since: OffsetDateTime,
    now: OffsetDateTime,
) -> Result<Vec<SalesPoint>, PersistenceError> {
    let rows = sqlx::query!(
        "WITH listed AS ( \
             SELECT scan_id, at FROM item_stats \
             WHERE house_id = $1 AND item_id = $2 AND variant = $3 AND at >= $4 AND at <= $5 \
         ), sold AS ( \
             SELECT scan_id, min(at) AS at, sum(quantity)::int8 AS quantity FROM sales_est \
             WHERE house_id = $1 AND item_id = $2 AND variant = $3 AND at >= $4 AND at <= $5 \
             GROUP BY scan_id \
         ) \
         SELECT COALESCE(listed.at, sold.at) AS \"at!\", \
                COALESCE(sold.quantity, 0)::int8 AS \"sold_qty!\" \
         FROM listed FULL JOIN sold ON sold.scan_id = listed.scan_id \
         ORDER BY 1, COALESCE(listed.scan_id, sold.scan_id)",
        house.0,
        item.0,
        variant.as_str(),
        since,
        now,
    )
    .fetch_all(&**db)
    .await?;
    Ok(rows.into_iter().map(|r| SalesPoint { at: r.at, sold_qty: r.sold_qty }).collect())
}

async fn per_day(
    db: &Db,
    house: HouseId,
    item: ItemId,
    variant: &Variant,
    today: Date,
) -> Result<Vec<SalesPoint>, PersistenceError> {
    let rows = sqlx::query!(
        "SELECT (day::timestamp AT TIME ZONE 'UTC') AS \"at!\", sold_qty \
         FROM item_daily \
         WHERE house_id = $1 AND item_id = $2 AND variant = $3 AND day <= $4 \
         ORDER BY day",
        house.0,
        item.0,
        variant.as_str(),
        today,
    )
    .fetch_all(&**db)
    .await?;
    Ok(rows.into_iter().map(|r| SalesPoint { at: r.at, sold_qty: r.sold_qty }).collect())
}
