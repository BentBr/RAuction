//! Candidates for suggested buys: the market facts per item and variant. The
//! scoring stays in `rauction_domain::deals`.

use rauction_domain::{Copper, DealInput, DealParams, HouseId, ItemId, TOOLTIP_SHAPE, Variant};
use time::Date;

use super::window::complete_days;
use crate::error::PersistenceError;
use crate::pool::Db;

/// The items and variants of `house` worth scoring, each with the active
/// listings at or below the discount threshold.
///
/// The window is the `window_days` complete UTC days before `today`, a UTC
/// date. The reference price comes only from what was estimated as sold: it is the median
/// over the window's days of the day's median estimated sold unit price (weighted by units), and a day without a
/// sale has none and is skipped. Listed prices never enter it, so listings nobody buys cannot
/// move it. `days` counts the days with data (sold or not) and `sold_per_day` is the sold
/// estimate over those days, rounded down. Items with fewer than `min_days`
/// days, a `sold_per_day` below `min_sold_per_day`, no sold price in the window or a
/// reference price of 0 are left out, and so are those with no listing at or below the
/// discount threshold. The discount is measured against what a seller receives: with `net` the
/// reference price minus the auction house cut `params.ah_cut` (the cut rounded down), the
/// threshold is `net - min_discount` (the same rule as `rauction_domain::score`). `cheapest`
/// holds `(unit price, units)` per
/// price, ascending; `next_price` is the lowest active unit price above that threshold in the
/// same house, `None` when nothing is listed there. `vendor_price` is the sell price of the
/// item's stored tooltip (`item_vendor_price`, one primary key probe per returned row): `None`
/// without a usable tooltip, 0 when the tooltip has none. With a `class_id` (and `subclass_id`) in the filter only items of that
/// category in the catalogue are kept; an item the catalogue does not know has none. Sorted by item ID then variant.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn deal_candidates(
    db: &Db,
    house: HouseId,
    params: &DealParams,
    today: Date,
) -> Result<Vec<DealInput>, PersistenceError> {
    let (from, to) = complete_days(today, params.window_days);
    let rows = sqlx::query!(
        "WITH win AS ( \
             SELECT item_id, variant, \
                    percentile_disc(0.5) WITHIN GROUP (ORDER BY median_sold_price) AS reference, \
                    count(*)::int4 AS days, \
                    floor(sum(sold_qty)::numeric / count(*))::int8 AS sold_per_day \
             FROM item_daily \
             WHERE house_id = $1 AND day >= $2 AND day < $3 \
               AND ($7::int4 IS NULL OR EXISTS ( \
                   SELECT 1 FROM items i \
                   WHERE i.id = item_daily.item_id AND i.class_id = $7 \
                     AND ($8::int4 IS NULL OR i.subclass_id = $8))) \
             GROUP BY item_id, variant \
         ), cutoff AS ( \
             SELECT n.*, n.net_reference \
                        - floor(n.net_reference::numeric * $6::int8 / 10000)::int8 AS threshold \
             FROM (SELECT w.*, w.reference \
                              - floor(w.reference::numeric * $9::int8 / 10000)::int8 \
                              AS net_reference \
                   FROM win w \
                   WHERE w.days >= $4::int4 AND w.sold_per_day >= $5::int8 \
                     AND w.reference > 0) n \
         ) \
         SELECT t.item_id AS \"item_id!\", t.variant AS \"variant!\", \
                t.reference AS \"reference!\", t.days AS \"days!\", \
                t.sold_per_day AS \"sold_per_day!\", \
                c.prices AS \"prices!\", c.quantities AS \"quantities!\", \
                (SELECT n.unit_price FROM listings n \
                 WHERE n.house_id = $1 AND n.item_id = t.item_id AND n.variant = t.variant \
                   AND n.ended_at IS NULL AND n.unit_price > t.threshold \
                 ORDER BY n.unit_price LIMIT 1) AS \"next_price?\", \
                (SELECT item_vendor_price(tt, $10) FROM item_tooltips tt \
                 WHERE tt.item_id = t.item_id) AS \"vendor_price?\" \
         FROM cutoff t \
         CROSS JOIN LATERAL ( \
             SELECT array_agg(p.price ORDER BY p.price) AS prices, \
                    array_agg(p.units ORDER BY p.price) AS quantities \
             FROM (SELECT unit_price AS price, sum(quantity)::int8 AS units FROM listings \
                   WHERE house_id = $1 AND item_id = t.item_id AND variant = t.variant \
                     AND ended_at IS NULL AND unit_price <= t.threshold \
                   GROUP BY unit_price) p \
             HAVING count(*) > 0 \
         ) c \
         ORDER BY t.item_id, t.variant",
        house.0,
        from,
        to,
        i32::from(params.min_days),
        i64::from(params.min_sold_per_day),
        i64::from(params.min_discount.get()),
        params.filter.class_id,
        params.filter.subclass_id,
        i64::from(params.ah_cut.get()),
        TOOLTIP_SHAPE,
    )
    .fetch_all(&**db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| DealInput {
            item_id: ItemId(r.item_id),
            variant: Variant::from_stored(&r.variant),
            reference_price: Copper(r.reference),
            days: u16::try_from(r.days).unwrap_or(u16::MAX),
            sold_per_day: u32::try_from(r.sold_per_day).unwrap_or(u32::MAX),
            cheapest: r
                .prices
                .into_iter()
                .zip(r.quantities)
                .map(|(price, units)| (Copper(price), u32::try_from(units).unwrap_or(u32::MAX)))
                .collect(),
            next_price: r.next_price.map(Copper),
            vendor_price: r.vendor_price.map(Copper),
        })
        .collect())
}
