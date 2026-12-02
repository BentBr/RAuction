//! Price history of one item and variant: per scan for the short ranges, per
//! day for everything stored.

use rauction_domain::views::{HistoryPoint, HistoryRange};
use rauction_domain::{HouseId, ItemId, Variant};
use time::{Date, Duration, OffsetDateTime, UtcOffset};

use crate::error::PersistenceError;
use crate::pool::Db;

/// What a range reads: the price history and the sales history share it, so
/// both series of a range cover the same time.
pub(super) enum Source {
    /// One point per scan stamped from this time up to `now`, both inclusive.
    PerScan(OffsetDateTime),
    /// One point per stored UTC day up to this one (the UTC day of `now`).
    PerDay(Date),
}

pub(super) fn source(range: HistoryRange, now: OffsetDateTime) -> Source {
    let since = |span: Duration| now.checked_sub(span).unwrap_or(OffsetDateTime::UNIX_EPOCH);
    match range {
        HistoryRange::Day => Source::PerScan(since(Duration::days(1))),
        HistoryRange::Week => Source::PerScan(since(Duration::days(7))),
        HistoryRange::All => Source::PerDay(now.to_offset(UtcOffset::UTC).date()),
    }
}

/// The price history of `item` and `variant` in `house` up to `now`.
///
/// Oldest point first. `Day` (24 hours) and `Week` (7 days) give one point per
/// scan; `All` gives one point per stored UTC day (at midnight) with the day's
/// average quantity. Sales are a series of their own: [`super::sales`].
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn history(
    db: &Db,
    house: HouseId,
    item: ItemId,
    variant: &Variant,
    range: HistoryRange,
    now: OffsetDateTime,
) -> Result<Vec<HistoryPoint>, PersistenceError> {
    match source(range, now) {
        Source::PerScan(since) => per_scan(db, house, item, variant, since, now).await,
        Source::PerDay(today) => per_day(db, house, item, variant, today).await,
    }
}

async fn per_scan(
    db: &Db,
    house: HouseId,
    item: ItemId,
    variant: &Variant,
    since: OffsetDateTime,
    now: OffsetDateTime,
) -> Result<Vec<HistoryPoint>, PersistenceError> {
    let rows = sqlx::query!(
        "SELECT at, min_price, median_price, quantity FROM item_stats \
         WHERE house_id = $1 AND item_id = $2 AND variant = $3 AND at >= $4 AND at <= $5 \
         ORDER BY at",
        house.0,
        item.0,
        variant.as_str(),
        since,
        now,
    )
    .fetch_all(&**db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| HistoryPoint {
            at: r.at,
            min_price: r.min_price,
            median_price: r.median_price,
            quantity: r.quantity,
        })
        .collect())
}

async fn per_day(
    db: &Db,
    house: HouseId,
    item: ItemId,
    variant: &Variant,
    today: Date,
) -> Result<Vec<HistoryPoint>, PersistenceError> {
    let rows = sqlx::query!(
        "SELECT (day::timestamp AT TIME ZONE 'UTC') AS \"at!\", min_price, median_price, \
                avg_quantity \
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
    Ok(rows
        .into_iter()
        .map(|r| HistoryPoint {
            at: r.at,
            min_price: r.min_price,
            median_price: r.median_price,
            quantity: r.avg_quantity,
        })
        .collect())
}
