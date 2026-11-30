//! Phases 7 to 9: per-snapshot statistics, the daily rollup and the market times.

use sqlx::PgConnection;
use time::OffsetDateTime;

use super::Scope;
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

/// Recompute (never increment) the `item_daily` rows of the UTC day of
/// `scope.at` for every item and variant this scan wrote statistics or sales
/// for, from all `item_stats` and `sales_est` rows of that day in this house.
///
/// An item that sold out without being listed in any snapshot of the day has
/// no statistics; its row then takes the sold prices as min and median and 0
/// as average quantity, so its sales still count.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub(crate) async fn recompute_daily(
    conn: &mut PgConnection,
    scope: Scope,
) -> Result<(), PersistenceError> {
    sqlx::query!(
        "WITH utc_day AS ( \
             SELECT d, (d::timestamp AT TIME ZONE 'UTC') AS start \
             FROM (SELECT ($3::timestamptz AT TIME ZONE 'UTC')::date AS d) x \
         ), keys AS ( \
             SELECT item_id, variant FROM item_stats WHERE scan_id = $1 \
             UNION \
             SELECT item_id, variant FROM sales_est WHERE scan_id = $1 \
         ), listed AS ( \
             SELECT s.item_id, s.variant, min(s.min_price) AS min_price, \
                    percentile_disc(0.5) WITHIN GROUP (ORDER BY s.median_price) AS median_price, \
                    round(avg(s.quantity))::int8 AS avg_quantity \
             FROM item_stats s \
             JOIN keys k ON k.item_id = s.item_id AND k.variant = s.variant \
             CROSS JOIN utc_day \
             WHERE s.house_id = $2 AND s.at >= utc_day.start \
               AND s.at < utc_day.start + interval '1 day' \
             GROUP BY s.item_id, s.variant \
         ), sold AS ( \
             SELECT e.item_id, e.variant, sum(e.quantity)::int8 AS qty, count(*)::int4 AS n, \
                    min(e.unit_price) AS min_price, \
                    percentile_disc(0.5) WITHIN GROUP (ORDER BY e.unit_price) AS median_price \
             FROM sales_est e \
             JOIN keys k ON k.item_id = e.item_id AND k.variant = e.variant \
             CROSS JOIN utc_day \
             WHERE e.house_id = $2 AND e.at >= utc_day.start \
               AND e.at < utc_day.start + interval '1 day' \
             GROUP BY e.item_id, e.variant \
         ) \
         INSERT INTO item_daily (house_id, day, item_id, variant, min_price, median_price, \
                                 avg_quantity, sold_qty, sold_count, median_sold_price) \
         SELECT $2, utc_day.d, k.item_id, k.variant, \
                COALESCE(l.min_price, so.min_price), COALESCE(l.median_price, so.median_price), \
                COALESCE(l.avg_quantity, 0), COALESCE(so.qty, 0), COALESCE(so.n, 0), \
                so.median_price \
         FROM keys k \
         CROSS JOIN utc_day \
         LEFT JOIN listed l ON l.item_id = k.item_id AND l.variant = k.variant \
         LEFT JOIN sold so ON so.item_id = k.item_id AND so.variant = k.variant \
         ON CONFLICT (house_id, item_id, variant, day) DO UPDATE SET \
             min_price = EXCLUDED.min_price, median_price = EXCLUDED.median_price, \
             avg_quantity = EXCLUDED.avg_quantity, sold_qty = EXCLUDED.sold_qty, \
             sold_count = EXCLUDED.sold_count, median_sold_price = EXCLUDED.median_sold_price",
        scope.scan_id.0,
        scope.house.0,
        scope.at,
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
