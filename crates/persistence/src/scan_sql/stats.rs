//! Phases 7 to 9: per-snapshot statistics, the daily rollup and the market times.

use sqlx::PgConnection;
use time::OffsetDateTime;

use super::Scope;
use super::close::Retracted;
use crate::error::PersistenceError;

/// One row per item and variant of the snapshot. The median is over listings
/// (not weighted by quantity).
const ITEM_STATS: &str = "\
INSERT INTO item_stats (scan_id, house_id, item_id, variant, min_price, median_price, quantity,
                        listing_count, at)
SELECT $1::int8, $2::int4, item_id, variant, min(unit_price),
       percentile_disc(0.5) WITHIN GROUP (ORDER BY unit_price),
       sum(quantity)::int8, count(*)::int4, $3::timestamptz
FROM scan_listing
GROUP BY item_id, variant";

/// Write `item_stats` for the staged snapshot.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub(crate) async fn write_item_stats(
    conn: &mut PgConnection,
    scope: Scope,
) -> Result<(), PersistenceError> {
    sqlx::query(ITEM_STATS)
        .bind(scope.scan_id.0)
        .bind(scope.house.0)
        .bind(scope.at)
        .execute(conn)
        .await?;
    Ok(())
}

/// Recompute (never increment) the `item_daily` rows of every (day, item,
/// variant) this scan touches: the UTC day of `scope.at` for each item and
/// variant it wrote statistics or sales for, plus the days of the sales it
/// `retracted`. Each row is rebuilt from all `item_stats` and `sales_est` rows
/// of its day in this house.
///
/// A retracted day is only touched while its statistics can still exist: when the scope has a
/// `stats_since`, days up to and including its UTC day keep their row as it is (their
/// statistics may be pruned, so recomputing or removing would lose history).
///
/// A key with statistics or sales that day takes them. An item that sold out
/// without being listed in any snapshot of the day has no statistics; its row
/// then takes the sold prices as min and median and 0 as average quantity, so
/// its sales still count. A key that has neither statistics nor sales left on
/// its day (its only sales were retracted) loses its row, so a phantom price
/// never stays behind as the day's minimum and median.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub(crate) async fn recompute_daily(
    conn: &mut PgConnection,
    scope: Scope,
    retracted: &[Retracted],
) -> Result<(), PersistenceError> {
    let ats: Vec<OffsetDateTime> = retracted.iter().map(|r| r.at).collect();
    let items: Vec<i32> = retracted.iter().map(|r| r.item_id).collect();
    let variants: Vec<String> = retracted.iter().map(|r| r.variant.clone()).collect();
    sqlx::query!(
        "WITH targets AS ( \
             SELECT ($3::timestamptz AT TIME ZONE 'UTC')::date AS d, item_id, variant \
             FROM item_stats WHERE scan_id = $1 \
             UNION \
             SELECT ($3::timestamptz AT TIME ZONE 'UTC')::date, item_id, variant \
             FROM sales_est WHERE scan_id = $1 \
             UNION \
             SELECT (r.at AT TIME ZONE 'UTC')::date, r.item_id, r.variant \
             FROM UNNEST($4::timestamptz[], $5::int4[], $6::text[]) AS r(at, item_id, variant) \
             WHERE $7::timestamptz IS NULL \
                OR (r.at AT TIME ZONE 'UTC')::date > ($7::timestamptz AT TIME ZONE 'UTC')::date \
         ), spans AS ( \
             SELECT d, item_id, variant, (d::timestamp AT TIME ZONE 'UTC') AS start, \
                    ((d + 1)::timestamp AT TIME ZONE 'UTC') AS stop \
             FROM targets \
         ), listed AS ( \
             SELECT t.d, t.item_id, t.variant, min(s.min_price) AS min_price, \
                    percentile_disc(0.5) WITHIN GROUP (ORDER BY s.median_price) AS median_price, \
                    round(avg(s.quantity))::int8 AS avg_quantity \
             FROM spans t \
             JOIN item_stats s ON s.item_id = t.item_id AND s.variant = t.variant \
              AND s.house_id = $2 AND s.at >= t.start AND s.at < t.stop \
             GROUP BY t.d, t.item_id, t.variant \
         ), sold AS ( \
             SELECT t.d, t.item_id, t.variant, sum(e.quantity)::int8 AS qty, count(*)::int4 AS n, \
                    min(e.unit_price) AS min_price, \
                    percentile_disc(0.5) WITHIN GROUP (ORDER BY e.unit_price) AS median_price \
             FROM spans t \
             JOIN sales_est e ON e.item_id = t.item_id AND e.variant = t.variant \
              AND e.house_id = $2 AND e.at >= t.start AND e.at < t.stop \
             GROUP BY t.d, t.item_id, t.variant \
         ), emptied AS ( \
             DELETE FROM item_daily x USING targets t \
             WHERE x.house_id = $2 AND x.day = t.d AND x.item_id = t.item_id \
               AND x.variant = t.variant \
               AND NOT EXISTS (SELECT 1 FROM listed l \
                               WHERE (l.d, l.item_id, l.variant) = (t.d, t.item_id, t.variant)) \
               AND NOT EXISTS (SELECT 1 FROM sold so \
                               WHERE (so.d, so.item_id, so.variant) = (t.d, t.item_id, t.variant)) \
         ) \
         INSERT INTO item_daily (house_id, day, item_id, variant, min_price, median_price, \
                                 avg_quantity, sold_qty, sold_count, median_sold_price) \
         SELECT $2, t.d, t.item_id, t.variant, \
                COALESCE(l.min_price, so.min_price, ex.min_price), \
                COALESCE(l.median_price, so.median_price, ex.median_price), \
                COALESCE(l.avg_quantity, ex.avg_quantity, 0), \
                COALESCE(so.qty, 0), COALESCE(so.n, 0), so.median_price \
         FROM targets t \
         LEFT JOIN listed l ON (l.d, l.item_id, l.variant) = (t.d, t.item_id, t.variant) \
         LEFT JOIN sold so ON (so.d, so.item_id, so.variant) = (t.d, t.item_id, t.variant) \
         LEFT JOIN item_daily ex ON ex.house_id = $2 AND ex.day = t.d \
              AND ex.item_id = t.item_id AND ex.variant = t.variant \
         WHERE (l.d IS NOT NULL OR so.d IS NOT NULL) \
         ON CONFLICT (house_id, item_id, variant, day) DO UPDATE SET \
             min_price = EXCLUDED.min_price, median_price = EXCLUDED.median_price, \
             avg_quantity = EXCLUDED.avg_quantity, sold_qty = EXCLUDED.sold_qty, \
             sold_count = EXCLUDED.sold_count, median_sold_price = EXCLUDED.median_sold_price",
        scope.scan_id.0,
        scope.house.0,
        scope.at,
        &ats,
        &items,
        &variants,
        scope.stats_since,
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Set the market's modified and checked time of the scan's kind.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub(crate) async fn touch_market(
    conn: &mut PgConnection,
    scope: Scope,
    checked_at: OffsetDateTime,
) -> Result<(), PersistenceError> {
    sqlx::query!(
        "UPDATE markets SET \
             items_modified_at = CASE WHEN $2::text = 'items' THEN $3 ELSE items_modified_at END, \
             items_checked_at = CASE WHEN $2::text = 'items' THEN $4 ELSE items_checked_at END, \
             commodities_modified_at = CASE WHEN $2::text = 'commodities' THEN $3 \
                                            ELSE commodities_modified_at END, \
             commodities_checked_at = CASE WHEN $2::text = 'commodities' THEN $4 \
                                           ELSE commodities_checked_at END \
         WHERE house_id = $1",
        scope.house.0,
        scope.kind.as_str(),
        scope.at,
        checked_at,
    )
    .execute(conn)
    .await?;
    Ok(())
}
