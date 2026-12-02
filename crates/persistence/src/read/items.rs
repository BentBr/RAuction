//! The item list and an item's variants: one query over the newest statistics
//! of a house, joined with the catalogue and the sold estimate.

use rauction_domain::views::{ItemFilter, ItemRow, ItemSort, Page};
use rauction_domain::{HouseId, ItemId, Variant};
use time::Date;

use super::search;
use super::sold::{self, SoldPerDay};
use crate::error::PersistenceError;
use crate::pool::Db;

/// What the shared query was asked for.
struct Request<'a> {
    house: HouseId,
    today: Date,
    /// One item's variants instead of the item list.
    variants_of: Option<ItemId>,
    /// Only this item, as the one row the list would show for it.
    only_item: Option<ItemId>,
    filter: &'a ItemFilter,
    sort: ItemSort,
    desc: bool,
    offset: i64,
    limit: i64,
}

/// The items of `house` that match `filter`, one row per item, one page of
/// them, and the number of matching items.
///
/// The prices and quantities are those of the newest stored `ok` scan of each
/// kind. An item that is listed but has no catalogue row (or only a
/// placeholder) is `Item #<id>` without category. With `listed_only` off,
/// catalogue items that nobody sells are included without a price; unresolved
/// placeholders are not. Sorting is by the chosen column then item ID; items
/// without a price come last in either direction. `today`, a UTC date, ends the 14 complete
/// days of the sold estimate (today itself is not in it).
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn list_items(
    db: &Db,
    house: HouseId,
    filter: &ItemFilter,
    sort: ItemSort,
    desc: bool,
    page: Page,
    today: Date,
) -> Result<(Vec<ItemRow>, i64), PersistenceError> {
    let request = Request {
        house,
        today,
        variants_of: None,
        only_item: None,
        filter,
        sort,
        desc,
        offset: page.offset(),
        limit: page.limit(),
    };
    let (rows, total) = run(db, &request).await?;
    if rows.is_empty() && request.offset > 0 {
        // A page past the end: the total still comes from the first row of the list.
        let first = Request { offset: 0, limit: 1, ..request };
        return Ok((rows, run(db, &first).await?.1));
    }
    Ok((rows, total))
}

/// The listed variants of one item, cheapest first.
///
/// Ties are ordered by variant; each row has its own price, quantity and sold
/// estimate. A known item ([`item_exists`](super::item_exists)) that is not
/// listed gives one row without a price; an unknown item gives none.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn item_variants(
    db: &Db,
    house: HouseId,
    item: ItemId,
    today: Date,
) -> Result<Vec<ItemRow>, PersistenceError> {
    let filter = ItemFilter::default();
    let request = Request {
        house,
        today,
        variants_of: Some(item),
        only_item: None,
        filter: &filter,
        sort: ItemSort::Price,
        desc: false,
        offset: 0,
        limit: i64::MAX,
    };
    Ok(run(db, &request).await?.0)
}

/// The row the item list would show for `item`.
///
/// Price, quantity and sold per day span all its variants, also when nobody
/// sells it; `None` for an item that [`item_exists`](super::item_exists) does
/// not know.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn item_row(
    db: &Db,
    house: HouseId,
    item: ItemId,
    today: Date,
) -> Result<Option<ItemRow>, PersistenceError> {
    let filter = ItemFilter { listed_only: false, ..ItemFilter::default() };
    let request = Request {
        house,
        today,
        variants_of: None,
        only_item: Some(item),
        filter: &filter,
        sort: ItemSort::Name,
        desc: false,
        offset: 0,
        limit: 1,
    };
    Ok(run(db, &request).await?.0.into_iter().next())
}

/// The codes the ranking statement compares its sort parameter with; the statement spells
/// the same numbers.
mod sort_code {
    pub(super) const NAME: i32 = 0;
    pub(super) const PRICE: i32 = 1;
    pub(super) const QUANTITY: i32 = 2;
    pub(super) const SOLD_PER_DAY: i32 = 3;
}

const fn sort_code(sort: ItemSort) -> i32 {
    match sort {
        ItemSort::Name => sort_code::NAME,
        ItemSort::Price => sort_code::PRICE,
        ItemSort::Quantity => sort_code::QUANTITY,
        ItemSort::SoldPerDay => sort_code::SOLD_PER_DAY,
    }
}

async fn run(db: &Db, request: &Request<'_>) -> Result<(Vec<ItemRow>, i64), PersistenceError> {
    let by_sold = request.sort == ItemSort::SoldPerDay && request.variants_of.is_none();
    // Ranking by the sold estimate needs it for every item; otherwise it is
    // loaded for the rows of the page only.
    let everything = if by_sold {
        Some(sold::load(db, request.house, request.today, None, false).await?)
    } else {
        None
    };
    let (ranking_items, ranking_sold): (Vec<i32>, Vec<i64>) =
        everything.as_ref().map(SoldPerDay::per_item).unwrap_or_default().into_iter().unzip();
    let (records, total) = rank(db, request, &ranking_items, &ranking_sold).await?;
    let sold = if let Some(all) = everything {
        all
    } else {
        let page_items: Vec<i32> = records.iter().map(|r| r.item_id).collect();
        sold::load(
            db,
            request.house,
            request.today,
            Some(&page_items),
            request.variants_of.is_some(),
        )
        .await?
    };
    let rows = records
        .into_iter()
        .map(|r| {
            let sold_per_day = if request.variants_of.is_some() {
                sold.of_variant(r.item_id, &r.variant)
            } else {
                sold.of_item(r.item_id)
            };
            ItemRow {
                item_id: ItemId(r.item_id),
                variant: Variant::from_stored(&r.variant),
                name: r.name,
                quality: r.quality,
                class_id: r.class_id,
                subclass_id: r.subclass_id,
                icon_url: r.icon_url,
                min_price: r.min_price,
                quantity: r.quantity,
                sold_per_day,
            }
        })
        .collect();
    Ok((rows, total))
}

/// One ranked row of the shared query, before the sold estimate is added.
struct Record {
    item_id: i32,
    variant: String,
    name: String,
    quality: Option<String>,
    class_id: Option<i32>,
    subclass_id: Option<i32>,
    icon_url: Option<String>,
    min_price: Option<i64>,
    quantity: i64,
}

/// Filter, rank and cut out the requested page.
///
/// `ranking_items` and `ranking_sold` carry the sold estimate for ranking by it
/// (empty otherwise).
#[expect(clippy::too_many_lines, reason = "one SQL statement; splitting it would copy its CTEs")]
async fn rank(
    db: &Db,
    request: &Request<'_>,
    ranking_items: &[i32],
    ranking_sold: &[i64],
) -> Result<(Vec<Record>, i64), PersistenceError> {
    let filter = request.filter;
    let search = filter.search.as_deref().and_then(search::parse);
    let records = sqlx::query!(
        "WITH latest AS ( \
             SELECT DISTINCT ON (kind) id FROM scans \
             WHERE house_id = $1 AND status = 'ok' \
             ORDER BY kind, source_modified_at DESC NULLS LAST \
         ), cur AS ( \
             SELECT item_id, variant, min_price, quantity FROM item_stats \
             WHERE scan_id = ANY(ARRAY(SELECT id FROM latest)) \
               AND (COALESCE($2::int4, $19::int4) IS NULL \
                    OR item_id = COALESCE($2::int4, $19::int4)) \
         ), totals AS ( \
             SELECT item_id, min(min_price) AS min_price, sum(quantity)::int8 AS quantity \
             FROM cur GROUP BY item_id \
         ), agg AS ( \
             SELECT t.item_id, t.min_price, t.quantity, min(c.variant) AS variant \
             FROM totals t JOIN cur c ON c.item_id = t.item_id AND c.min_price = t.min_price \
             GROUP BY t.item_id, t.min_price, t.quantity \
         ), base AS ( \
             SELECT item_id, variant, min_price, quantity FROM agg WHERE $2::int4 IS NULL \
             UNION ALL \
             SELECT item_id, variant, min_price, quantity FROM cur WHERE $2::int4 IS NOT NULL \
             UNION ALL \
             SELECT i.id, ''::text, NULL::int8, 0::int8 FROM items i \
             WHERE $2::int4 IS NULL AND NOT $3::bool AND i.name <> '' \
               AND ($19::int4 IS NULL OR i.id = $19::int4) \
               AND NOT EXISTS (SELECT 1 FROM agg WHERE agg.item_id = i.id) \
             UNION ALL \
             SELECT $2::int4, ''::text, NULL::int8, 0::int8 \
             WHERE $2::int4 IS NOT NULL AND NOT EXISTS (SELECT 1 FROM cur) \
               AND (EXISTS (SELECT 1 FROM items WHERE id = $2) \
                    OR EXISTS (SELECT 1 FROM listings WHERE house_id = $1 AND item_id = $2) \
                    OR EXISTS (SELECT 1 FROM item_daily WHERE house_id = $1 AND item_id = $2)) \
             UNION ALL \
             SELECT $19::int4, ''::text, NULL::int8, 0::int8 \
             WHERE $19::int4 IS NOT NULL AND NOT EXISTS (SELECT 1 FROM agg) \
               AND NOT EXISTS (SELECT 1 FROM items WHERE id = $19 AND name <> '') \
               AND (EXISTS (SELECT 1 FROM items WHERE id = $19) \
                    OR EXISTS (SELECT 1 FROM listings WHERE house_id = $1 AND item_id = $19) \
                    OR EXISTS (SELECT 1 FROM item_daily WHERE house_id = $1 AND item_id = $19)) \
         ), detail AS ( \
             SELECT b.item_id, b.variant, \
                    COALESCE(NULLIF(i.name, ''), 'Item #' || b.item_id::text) AS name, \
                    NULLIF(i.quality, '') AS quality, \
                    CASE WHEN i.name <> '' THEN c.id END AS class_id, \
                    CASE WHEN i.name <> '' THEN sc.id END AS subclass_id, \
                    NULLIF(i.icon_url, '') AS icon_url, \
                    b.min_price, b.quantity, COALESCE(ss.per_day, 0) AS sold_per_day, \
                    i.required_level \
             FROM base b \
             LEFT JOIN items i ON i.id = b.item_id \
             LEFT JOIN item_classes c ON c.id = i.class_id \
             LEFT JOIN item_subclasses sc ON sc.class_id = i.class_id AND sc.id = i.subclass_id \
             LEFT JOIN UNNEST($16::int4[], $17::int8[]) AS ss(item_id, per_day) \
                    ON ss.item_id = b.item_id \
         ), ranked AS ( \
             SELECT d.*, count(*) OVER () AS total, \
                    row_number() OVER (ORDER BY \
                        CASE WHEN $13::int4 = 0 AND NOT $14::bool THEN lower(d.name) END ASC NULLS LAST, \
                        CASE WHEN $13::int4 = 0 AND $14::bool THEN lower(d.name) END DESC NULLS LAST, \
                        CASE WHEN $13::int4 = 1 AND NOT $14::bool THEN d.min_price END ASC NULLS LAST, \
                        CASE WHEN $13::int4 = 1 AND $14::bool THEN d.min_price END DESC NULLS LAST, \
                        CASE WHEN $13::int4 = 2 AND NOT $14::bool THEN d.quantity END ASC NULLS LAST, \
                        CASE WHEN $13::int4 = 2 AND $14::bool THEN d.quantity END DESC NULLS LAST, \
                        CASE WHEN $13::int4 = 3 AND NOT $14::bool THEN d.sold_per_day END ASC NULLS LAST, \
                        CASE WHEN $13::int4 = 3 AND $14::bool THEN d.sold_per_day END DESC NULLS LAST, \
                        d.item_id, d.variant) AS rn \
             FROM detail d \
             WHERE ($4::text IS NULL OR d.name ILIKE $4 OR d.item_id = $5) \
               AND ($6::int4 IS NULL OR d.class_id = $6) \
               AND ($7::int4 IS NULL OR d.subclass_id = $7) \
               AND ($8::text IS NULL OR upper(d.quality) = upper($8)) \
               AND ($9::int4 IS NULL OR d.required_level >= $9) \
               AND ($10::int4 IS NULL OR d.required_level <= $10) \
               AND ($11::int8 IS NULL OR d.min_price >= $11) \
               AND ($12::int8 IS NULL OR d.min_price <= $12) \
         ) \
         SELECT item_id AS \"item_id!\", variant AS \"variant!\", name AS \"name!\", \
                quality, class_id, subclass_id, icon_url, min_price, \
                quantity AS \"quantity!\", total AS \"total!\" \
         FROM ranked \
         WHERE rn > $15 AND rn - $15 <= $18 \
         ORDER BY rn",
        request.house.0,
        request.variants_of.map(|id| id.0),
        filter.listed_only,
        search.as_ref().map(|s| s.pattern.as_str()),
        search.as_ref().and_then(|s| s.item_id),
        filter.class_id,
        filter.subclass_id,
        filter.quality.as_deref(),
        filter.level_min,
        filter.level_max,
        filter.price_min,
        filter.price_max,
        sort_code(request.sort),
        request.desc,
        request.offset,
        ranking_items,
        ranking_sold,
        request.limit,
        request.only_item.map(|id| id.0),
    )
    .fetch_all(&**db)
    .await?;
    let total = records.first().map_or(0, |r| r.total);
    let records = records
        .into_iter()
        .map(|r| Record {
            item_id: r.item_id,
            variant: r.variant,
            name: r.name,
            quality: r.quality,
            class_id: r.class_id,
            subclass_id: r.subclass_id,
            icon_url: r.icon_url,
            min_price: r.min_price,
            quantity: r.quantity,
        })
        .collect();
    Ok((records, total))
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn every_sort_column_has_its_own_code() {
        let codes: HashSet<i32> = ItemSort::ALL.into_iter().map(sort_code).collect();
        assert_eq!(codes.len(), ItemSort::ALL.len(), "two sort columns share a code");
        assert_eq!(codes, (0..4).collect(), "the codes the statement spells");
    }
}
