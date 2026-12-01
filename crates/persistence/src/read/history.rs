//! Price history of one item and variant: per scan for the short ranges, per
//! day for the long ones.

use rauction_domain::views::{HistoryPoint, HistoryRange};
use rauction_domain::{HouseId, ItemId, Variant};
use time::{Date, Duration, OffsetDateTime, UtcOffset};

use crate::error::PersistenceError;
use crate::pool::Db;

/// What a range reads and how far back it reaches.
enum Source {
    /// `item_stats` rows since this time.
    PerScan(Duration),
    /// `item_daily` rows of the last this many days (including today's), or all of them.
    PerDay(Option<i64>),
}

const fn source(range: HistoryRange) -> Source {
    match range {
        HistoryRange::Day => Source::PerScan(Duration::days(1)),
        HistoryRange::Week => Source::PerScan(Duration::days(7)),
        HistoryRange::Month => Source::PerDay(Some(30)),
        HistoryRange::Quarter => Source::PerDay(Some(90)),
        HistoryRange::All => Source::PerDay(None),
    }
}

/// The price history of `item` and `variant` in `house` up to `now`.
///
/// Oldest point first. `Day` and `Week` give one point per scan (no `sold_qty`);
/// `Month`, `Quarter` and `All` give one point per UTC day (at midnight) with
/// the estimated units sold that day and the day's average quantity. `Month` is
/// the last 30 days and `Quarter` the last 90, today included.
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
    match source(range) {
        Source::PerScan(span) => per_scan(db, house, item, variant, span, now).await,
        Source::PerDay(days) => per_day(db, house, item, variant, days, now).await,
    }
}

async fn per_scan(
    db: &Db,
    house: HouseId,
    item: ItemId,
    variant: &Variant,
    span: Duration,
    now: OffsetDateTime,
) -> Result<Vec<HistoryPoint>, PersistenceError> {
    let since = now.checked_sub(span).unwrap_or(OffsetDateTime::UNIX_EPOCH);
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
            sold_qty: None,
        })
        .collect())
}

async fn per_day(
    db: &Db,
    house: HouseId,
    item: ItemId,
    variant: &Variant,
    days: Option<i64>,
    now: OffsetDateTime,
) -> Result<Vec<HistoryPoint>, PersistenceError> {
    let first: Option<Date> = days.and_then(|n| {
        let back = Duration::days(n.saturating_sub(1));
        now.to_offset(UtcOffset::UTC).date().checked_sub(back)
    });
    let rows = sqlx::query!(
        "SELECT (day::timestamp AT TIME ZONE 'UTC') AS \"at!\", min_price, median_price, \
                avg_quantity, sold_qty \
         FROM item_daily \
         WHERE house_id = $1 AND item_id = $2 AND variant = $3 \
           AND ($4::date IS NULL OR day >= $4) AND day <= $5 \
         ORDER BY day",
        house.0,
        item.0,
        variant.as_str(),
        first,
        now.to_offset(UtcOffset::UTC).date(),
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
            sold_qty: Some(r.sold_qty),
        })
        .collect())
}
