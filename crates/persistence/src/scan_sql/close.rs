//! Phases 4 to 6: sales from quantity drops, writing the changed and new listings and closing
//! the listings that vanished.

use rauction_domain::{ListingOutcome, TimeLeft};
use sqlx::PgConnection;
use time::OffsetDateTime;

use super::Scope;
use crate::error::PersistenceError;
use crate::sales_cause::SalesCause;

/// Active listings of this house and kind that are staged with a lower quantity
/// sold the difference at the price they had; a listing priced at 0 or below (stored before
/// such auctions were skipped) is no sale. The cause is bound ($5). Must run before
/// [`update_changed`] writes the new quantities.
const DECREASES: &str = "\
INSERT INTO sales_est (scan_id, house_id, item_id, variant, quantity, unit_price, at, auction_id, cause)
SELECT $1::int8, $2::int4, l.item_id, l.variant, l.quantity - s.quantity, l.unit_price,
       $4::timestamptz, l.auction_id, $5::text
FROM listings l
JOIN scan_listing s ON s.auction_id = l.auction_id
WHERE l.house_id = $2::int4 AND l.kind = $3::text AND l.ended_at IS NULL
  AND s.quantity < l.quantity AND l.unit_price > 0";

/// Staged listings whose stored row is already ended come back: the sale that
/// was recorded when they vanished was phantom. Its `vanished` rows go (the
/// `decrease` rows are real and stay) and are returned so the daily rows of
/// their days can be recomputed. The cause is bound ($2). Must run before [`update_changed`]
/// reactivates them.
const RETRACT: &str = "\
DELETE FROM sales_est e
USING listings l, scan_listing s
WHERE s.auction_id = l.auction_id AND l.house_id = $1::int4 AND l.ended_at IS NOT NULL
  AND e.house_id = l.house_id AND e.auction_id = l.auction_id AND e.cause = $2::text
RETURNING e.at, e.item_id, e.variant";

/// Known listings of this house that the snapshot lists with other values, and ended ones that
/// come back (active again). A listing staged with exactly its stored values is not written:
/// its row keeps its version and its `last_seen_at` stays at the snapshot that last changed it.
const UPDATE_CHANGED: &str = "\
UPDATE listings l SET
    kind = $2::text, item_id = s.item_id, variant = s.variant, quantity = s.quantity,
    unit_price = s.unit_price, bid = s.bid, time_left = s.time_left,
    last_seen_at = $3::timestamptz, ended_at = NULL, outcome = NULL
FROM scan_listing s
WHERE l.house_id = $1::int4 AND l.auction_id = s.auction_id
  AND (l.ended_at IS NOT NULL
       OR (l.kind, l.item_id, l.variant, l.quantity, l.unit_price, l.bid, l.time_left)
          IS DISTINCT FROM ($2::text, s.item_id, s.variant, s.quantity, s.unit_price, s.bid,
                            s.time_left))";

/// Staged listings the house has no row for. The conflict clause only matters when a writer of
/// the other kind of this house inserted the same auction ID meanwhile; it then takes the row
/// over like the update above.
const INSERT_NEW: &str = "\
INSERT INTO listings (house_id, auction_id, kind, item_id, variant, quantity, unit_price, bid,
                      time_left, first_seen_at, last_seen_at)
SELECT $1::int4, s.auction_id, $2::text, s.item_id, s.variant, s.quantity, s.unit_price, s.bid,
       s.time_left, $3::timestamptz, $3::timestamptz
FROM scan_listing s
WHERE NOT EXISTS (SELECT 1 FROM listings l
                  WHERE l.house_id = $1::int4 AND l.auction_id = s.auction_id)
ON CONFLICT (house_id, auction_id) DO UPDATE SET
    kind = EXCLUDED.kind, item_id = EXCLUDED.item_id, variant = EXCLUDED.variant,
    quantity = EXCLUDED.quantity, unit_price = EXCLUDED.unit_price, bid = EXCLUDED.bid,
    time_left = EXCLUDED.time_left, last_seen_at = EXCLUDED.last_seen_at,
    ended_at = NULL, outcome = NULL";

/// Sold when the time since the listing was last seen is non-negative and
/// strictly below its bucket's guaranteed remaining time; this is
/// `rauction_domain::outcome_for_missing`, with the thresholds bound ($4, $5). A listing priced
/// at 0 or below (stored before such auctions were skipped) is never a sale: it ends as unknown.
/// The outcome texts ($8 sold, $9 unknown) and the cause of the sale ($10) are bound too.
///
/// Last seen is the later of the row's `last_seen_at` and the previous stored snapshot of this
/// house and kind ($7). Every snapshot ends the active listings it does not list, so an active
/// listing was listed by that previous snapshot, also when it was unchanged and its row not
/// written; the ended row keeps that time as its `last_seen_at`. Without a previous snapshot
/// ($7 null) the row's own time counts.
const CLOSE: &str = "\
WITH closed AS (
    UPDATE listings l SET
        ended_at = $3::timestamptz,
        last_seen_at = GREATEST(l.last_seen_at, $7::timestamptz),
        outcome = CASE
            WHEN l.unit_price > 0
             AND $3::timestamptz >= GREATEST(l.last_seen_at, $7::timestamptz)
             AND $3::timestamptz < GREATEST(l.last_seen_at, $7::timestamptz)
                                   + th.secs * interval '1 second'
            THEN $8::text ELSE $9::text END
    FROM UNNEST($4::text[], $5::int8[]) AS th(time_left, secs)
    WHERE th.time_left = l.time_left
      AND l.house_id = $1::int4 AND l.kind = $2::text AND l.ended_at IS NULL
      AND NOT EXISTS (SELECT 1 FROM scan_listing s WHERE s.auction_id = l.auction_id)
    RETURNING l.auction_id, l.item_id, l.variant, l.quantity, l.unit_price, l.outcome
), sold AS (
    INSERT INTO sales_est (scan_id, house_id, item_id, variant, quantity, unit_price, at,
                           auction_id, cause)
    SELECT $6::int8, $1::int4, item_id, variant, quantity, unit_price, $3::timestamptz,
           auction_id, $10::text
    FROM closed WHERE outcome = $8::text
)
SELECT count(*) FILTER (WHERE outcome = $8::text),
       count(*) FILTER (WHERE outcome = $9::text)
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
        .bind(SalesCause::Decrease.as_str())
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
    let rows = sqlx::query_as::<_, Retracted>(RETRACT)
        .bind(scope.house.0)
        .bind(SalesCause::Vanished.as_str())
        .fetch_all(conn)
        .await?;
    Ok(rows)
}

/// Rewrite the known listings that changed or come back (active again).
///
/// # Errors
/// [`PersistenceError::OutOfRange`] if the count does not fit, [`PersistenceError::Sqlx`] on
/// database failure.
pub(crate) async fn update_changed(
    conn: &mut PgConnection,
    scope: Scope,
) -> Result<u32, PersistenceError> {
    let done = sqlx::query(UPDATE_CHANGED)
        .bind(scope.house.0)
        .bind(scope.kind.as_str())
        .bind(scope.at)
        .execute(conn)
        .await?;
    u32::try_from(done.rows_affected()).map_err(|_| PersistenceError::OutOfRange("updated count"))
}

/// Insert the listings the house has no row for.
///
/// # Errors
/// [`PersistenceError::OutOfRange`] if the count does not fit, [`PersistenceError::Sqlx`] on
/// database failure.
pub(crate) async fn insert_new(
    conn: &mut PgConnection,
    scope: Scope,
) -> Result<u32, PersistenceError> {
    let done = sqlx::query(INSERT_NEW)
        .bind(scope.house.0)
        .bind(scope.kind.as_str())
        .bind(scope.at)
        .execute(conn)
        .await?;
    u32::try_from(done.rows_affected()).map_err(|_| PersistenceError::OutOfRange("inserted count"))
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
    let names: Vec<&str> = TimeLeft::ALL.iter().map(|b| b.as_str()).collect();
    let secs: Vec<i64> = TimeLeft::ALL.iter().map(|b| b.min_remaining_secs()).collect();
    let (sold, unknown): (i64, i64) = sqlx::query_as(CLOSE)
        .bind(scope.house.0)
        .bind(scope.kind.as_str())
        .bind(scope.at)
        .bind(&names)
        .bind(&secs)
        .bind(scope.scan_id.0)
        .bind(scope.previous)
        .bind(ListingOutcome::SoldEst.as_str())
        .bind(ListingOutcome::Unknown.as_str())
        .bind(SalesCause::Vanished.as_str())
        .fetch_one(conn)
        .await?;
    Ok(Closed {
        sold_est: u32::try_from(sold).map_err(|_| PersistenceError::OutOfRange("sold count"))?,
        unknown: u32::try_from(unknown)
            .map_err(|_| PersistenceError::OutOfRange("unknown count"))?,
    })
}
