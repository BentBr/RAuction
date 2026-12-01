//! Phases 4 to 6: sales from quantity drops, the listings upsert and closing
//! the listings that vanished.

use rauction_domain::TimeLeft;
use sqlx::PgConnection;
use time::OffsetDateTime;

use super::Scope;
use crate::error::PersistenceError;

/// Every bucket; the close statement joins its thresholds from this list.
const BUCKETS: [TimeLeft; 4] =
    [TimeLeft::Short, TimeLeft::Medium, TimeLeft::Long, TimeLeft::VeryLong];

/// Active listings of this house and kind that are staged with a lower quantity
/// sold the difference at the price they had; a listing priced at 0 or below (stored before
/// such auctions were skipped) is no sale. Must run before [`upsert`].
const DECREASES: &str = "\
INSERT INTO sales_est (scan_id, house_id, item_id, variant, quantity, unit_price, at, auction_id, cause)
SELECT $1::int8, $2::int4, l.item_id, l.variant, l.quantity - s.quantity, l.unit_price,
       $4::timestamptz, l.auction_id, 'decrease'
FROM listings l
JOIN scan_listing s ON s.auction_id = l.auction_id
WHERE l.house_id = $2::int4 AND l.kind = $3::text AND l.ended_at IS NULL
  AND s.quantity < l.quantity AND l.unit_price > 0";

/// Staged listings whose stored row is already ended come back: the sale that
/// was recorded when they vanished was phantom. Its `vanished` rows go (the
/// `decrease` rows are real and stay) and are returned so the daily rows of
/// their days can be recomputed. Must run before [`upsert`] reactivates them.
const RETRACT: &str = "\
DELETE FROM sales_est e
USING listings l, scan_listing s
WHERE s.auction_id = l.auction_id AND l.house_id = $1::int4 AND l.ended_at IS NOT NULL
  AND e.house_id = l.house_id AND e.auction_id = l.auction_id AND e.cause = 'vanished'
RETURNING e.at, e.item_id, e.variant";

const UPSERT: &str = "\
INSERT INTO listings (house_id, auction_id, kind, item_id, variant, quantity, unit_price, bid,
                      time_left, first_seen_at, last_seen_at)
SELECT $1::int4, auction_id, $2::text, item_id, variant, quantity, unit_price, bid, time_left,
       $3::timestamptz, $3::timestamptz
FROM scan_listing
ON CONFLICT (house_id, auction_id) DO UPDATE SET
    kind = EXCLUDED.kind, item_id = EXCLUDED.item_id, variant = EXCLUDED.variant,
    quantity = EXCLUDED.quantity, unit_price = EXCLUDED.unit_price, bid = EXCLUDED.bid,
    time_left = EXCLUDED.time_left, last_seen_at = EXCLUDED.last_seen_at,
    ended_at = NULL, outcome = NULL";

/// Sold when the time since the listing was last seen is non-negative and
/// strictly below its bucket's guaranteed remaining time; this is
/// `rauction_domain::outcome_for_missing`, with the thresholds bound ($4, $5). A listing priced
/// at 0 or below (stored before such auctions were skipped) is never a sale: it ends as unknown.
const CLOSE: &str = "\
WITH closed AS (
    UPDATE listings l SET
        ended_at = $3::timestamptz,
        outcome = CASE
            WHEN l.unit_price > 0
             AND $3::timestamptz >= l.last_seen_at
             AND $3::timestamptz < l.last_seen_at + th.secs * interval '1 second'
            THEN 'sold_est' ELSE 'unknown' END
    FROM UNNEST($4::text[], $5::int8[]) AS th(time_left, secs)
    WHERE th.time_left = l.time_left
      AND l.house_id = $1::int4 AND l.kind = $2::text AND l.ended_at IS NULL
      AND NOT EXISTS (SELECT 1 FROM scan_listing s WHERE s.auction_id = l.auction_id)
    RETURNING l.auction_id, l.item_id, l.variant, l.quantity, l.unit_price, l.outcome
), sold AS (
    INSERT INTO sales_est (scan_id, house_id, item_id, variant, quantity, unit_price, at,
                           auction_id, cause)
    SELECT $6::int8, $1::int4, item_id, variant, quantity, unit_price, $3::timestamptz,
           auction_id, 'vanished'
    FROM closed WHERE outcome = 'sold_est'
)
SELECT count(*) FILTER (WHERE outcome = 'sold_est'),
       count(*) FILTER (WHERE outcome = 'unknown')
FROM closed";

/// How many listings a snapshot closed, by outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Closed {
    pub(crate) sold_est: u32,
    pub(crate) unknown: u32,
}

/// Record the quantity drops of still-present listings as estimated sales.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub(crate) async fn record_decreases(
    conn: &mut PgConnection,
    scope: Scope,
) -> Result<(), PersistenceError> {
    sqlx::query(DECREASES)
        .bind(scope.scan_id.0)
        .bind(scope.house.0)
        .bind(scope.kind.as_str())
        .bind(scope.at)
        .execute(conn)
        .await?;
    Ok(())
}

/// One retracted sale: the (day, item, variant) whose daily row must be recomputed.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub(crate) struct Retracted {
    pub(crate) at: OffsetDateTime,
    pub(crate) item_id: i32,
    pub(crate) variant: String,
}

/// Delete the `vanished` sales of listings that reappear in this snapshot.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub(crate) async fn retract_phantom_sales(
    conn: &mut PgConnection,
    scope: Scope,
) -> Result<Vec<Retracted>, PersistenceError> {
    let rows = sqlx::query_as::<_, Retracted>(RETRACT).bind(scope.house.0).fetch_all(conn).await?;
    Ok(rows)
}

/// Insert new listings and refresh known ones (a returning listing is active again).
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub(crate) async fn upsert(conn: &mut PgConnection, scope: Scope) -> Result<(), PersistenceError> {
    sqlx::query(UPSERT)
        .bind(scope.house.0)
        .bind(scope.kind.as_str())
        .bind(scope.at)
        .execute(conn)
        .await?;
    Ok(())
}

/// End the active listings of this house and kind that are not in the
/// snapshot; the sold ones also get a `sales_est` row with their full quantity.
///
/// # Errors
/// [`PersistenceError::OutOfRange`] if a count does not fit, [`PersistenceError::Sqlx`]
/// on database failure.
pub(crate) async fn close_missing(
    conn: &mut PgConnection,
    scope: Scope,
) -> Result<Closed, PersistenceError> {
    let names: Vec<&str> = BUCKETS.iter().map(|b| b.as_str()).collect();
    let secs: Vec<i64> = BUCKETS.iter().map(|b| b.min_remaining_secs()).collect();
    let (sold, unknown): (i64, i64) = sqlx::query_as(CLOSE)
        .bind(scope.house.0)
        .bind(scope.kind.as_str())
        .bind(scope.at)
        .bind(&names)
        .bind(&secs)
        .bind(scope.scan_id.0)
        .fetch_one(conn)
        .await?;
    Ok(Closed {
        sold_est: u32::try_from(sold).map_err(|_| PersistenceError::OutOfRange("sold count"))?,
        unknown: u32::try_from(unknown)
            .map_err(|_| PersistenceError::OutOfRange("unknown count"))?,
    })
}
