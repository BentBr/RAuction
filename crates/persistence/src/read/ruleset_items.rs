//! The item list of a ruleset: one query over the newest statistics of its three houses,
//! joined with the catalogue, with the sold estimate of each house added afterwards.

use std::collections::HashMap;

use rauction_domain::views::{
    FactionFigures, FactionSelection, ItemFilter, Page, PerFaction, RulesetHouses,
    RulesetItemQuery, RulesetItemRow, RulesetItemSort,
};
use rauction_domain::{Faction, HouseId, ItemId};
use time::Date;

use super::search;
use super::sold::{self, SoldPerDay};
use crate::error::PersistenceError;
use crate::pool::Db;

/// What the shared query was asked for.
struct Request<'a> {
    houses: &'a RulesetHouses,
    today: Date,
    filter: &'a ItemFilter,
    factions: FactionSelection,
    sort: RulesetItemSort,
    desc: bool,
    offset: i64,
    limit: i64,
}

/// One page of the items of the ruleset with the given `houses`, and the matching total.
///
/// Each row is one item matching the query's filter with the figures of its three factions;
/// the total counts the matching items, also for a page past the end (from the same ranking).
///
/// Per faction the price, quantity and sold per day are those of that faction's house, defined
/// as [`list_items`](super::list_items) defines its row (the newest stored `ok` scan of each
/// kind; the cheapest variant's price over all variants and kinds; the item-level sold
/// estimate over the 14 complete days before `today`, a UTC date). An item nobody lists in a
/// faction has no price and quantity 0 there. The price filter and the price sort look at the
/// lowest price across the factions; `listed_only` means listed by at least one faction, off
/// it also lists named catalogue items nobody sells. Sorting is by the chosen column then item
/// ID; prices, the spread and missing values come last in either direction. Sorting by sold
/// per day uses the sum of the selected factions' estimates.
///
/// `query.factions` narrows everything derived across factions to the selected ones: the lowest
/// price, the spread (only with two selected factions listing the item), `listed_only`, the
/// price filter and the price, quantity, sold per day and spread sorts. The faction figures of
/// every row stay those of the real houses, selected or not.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn list_ruleset_items(
    db: &Db,
    houses: &RulesetHouses,
    query: &RulesetItemQuery,
    page: Page,
    today: Date,
) -> Result<(Vec<RulesetItemRow>, i64), PersistenceError> {
    let request = Request {
        houses,
        today,
        filter: &query.filter,
        factions: query.factions.clone(),
        sort: query.sort,
        desc: query.desc,
        offset: page.offset(),
        limit: page.limit(),
    };
    run(db, &request).await
}

/// The codes the ranking statement compares its sort parameter with; the statement spells
/// the same numbers.
mod sort_code {
    pub(super) const NAME: i32 = 0;
    pub(super) const LOWEST_PRICE: i32 = 1;
    pub(super) const PRICE_ALLIANCE: i32 = 2;
    pub(super) const PRICE_HORDE: i32 = 3;
    pub(super) const PRICE_NEUTRAL: i32 = 4;
    pub(super) const QUANTITY: i32 = 5;
    pub(super) const SOLD_PER_DAY: i32 = 6;
    pub(super) const SPREAD: i32 = 7;
}

const fn sort_code(sort: RulesetItemSort) -> i32 {
    match sort {
        RulesetItemSort::Name => sort_code::NAME,
        RulesetItemSort::LowestPrice => sort_code::LOWEST_PRICE,
        RulesetItemSort::Price(Faction::Alliance) => sort_code::PRICE_ALLIANCE,
        RulesetItemSort::Price(Faction::Horde) => sort_code::PRICE_HORDE,
        RulesetItemSort::Price(Faction::Neutral) => sort_code::PRICE_NEUTRAL,
        RulesetItemSort::Quantity => sort_code::QUANTITY,
        RulesetItemSort::SoldPerDay => sort_code::SOLD_PER_DAY,
        RulesetItemSort::Spread => sort_code::SPREAD,
    }
}

/// The estimate of each faction's house for `items`, or for every item when `None`.
async fn sold_of(
    db: &Db,
    houses: &RulesetHouses,
    today: Date,
    items: Option<&[i32]>,
) -> Result<PerFaction<SoldPerDay>, PersistenceError> {
    let load = |house: Option<HouseId>| async move {
        match house {
            Some(house) => sold::load(db, house, today, items, false).await,
            None => Ok(SoldPerDay::default()),
        }
    };
    Ok(PerFaction {
        alliance: load(houses.alliance).await?,
        horde: load(houses.horde).await?,
        neutral: load(houses.neutral).await?,
    })
}

/// The sum of the selected factions' estimates per item, for ranking by sold per day.
fn totals(sold: &PerFaction<SoldPerDay>, factions: &FactionSelection) -> (Vec<i32>, Vec<i64>) {
    let mut sums: HashMap<i32, i64> = HashMap::new();
    for faction in Faction::ALL.into_iter().filter(|f| factions.selects(*f)) {
        for (item, per_day) in sold.get(faction).per_item() {
            let sum = sums.entry(item).or_insert(0);
            *sum = sum.saturating_add(per_day);
        }
    }
    sums.into_iter().unzip()
}

async fn run(
    db: &Db,
    request: &Request<'_>,
) -> Result<(Vec<RulesetItemRow>, i64), PersistenceError> {
    let by_sold = request.sort == RulesetItemSort::SoldPerDay;
    // Ranking by the sold estimate needs it for every item; otherwise it is loaded for the
    // rows of the page only.
    let everything =
        if by_sold { Some(sold_of(db, request.houses, request.today, None).await?) } else { None };
    let (ranking_items, ranking_sold) =
        everything.as_ref().map(|all| totals(all, &request.factions)).unwrap_or_default();
    let (records, total) = rank(db, request, &ranking_items, &ranking_sold).await?;
    let sold = if let Some(all) = everything {
        all
    } else {
        let page_items: Vec<i32> = records.iter().map(|r| r.item_id).collect();
        sold_of(db, request.houses, request.today, Some(&page_items)).await?
    };
    let rows = records
        .into_iter()
        .map(|r| {
            let figures = |faction: Faction, price: Option<i64>, quantity: i64| FactionFigures {
                house_id: *request.houses.get(faction),
                min_price: price,
                quantity,
                sold_per_day: sold.get(faction).of_item(r.item_id),
            };
            RulesetItemRow {
                item_id: ItemId(r.item_id),
                name: r.name,
                quality: r.quality,
                class_id: r.class_id,
                subclass_id: r.subclass_id,
                icon_url: r.icon_url,
                lowest_price: r.lowest_price,
                spread: r.spread,
                factions: PerFaction {
                    alliance: figures(Faction::Alliance, r.alliance_price, r.alliance_quantity),
                    horde: figures(Faction::Horde, r.horde_price, r.horde_quantity),
                    neutral: figures(Faction::Neutral, r.neutral_price, r.neutral_quantity),
                },
            }
        })
        .collect();
    Ok((rows, total))
}

/// One ranked row of the shared query, before the sold estimate is added.
struct Record {
    item_id: i32,
    name: String,
    quality: Option<String>,
    class_id: Option<i32>,
    subclass_id: Option<i32>,
    icon_url: Option<String>,
    alliance_price: Option<i64>,
    alliance_quantity: i64,
    horde_price: Option<i64>,
    horde_quantity: i64,
    neutral_price: Option<i64>,
    neutral_quantity: i64,
    lowest_price: Option<i64>,
    spread: Option<i64>,
}

/// Filter, rank and cut out the requested page.
///
/// `ranking_items` and `ranking_sold` carry the summed sold estimate for ranking by it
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
             SELECT DISTINCT ON (house_id, kind) id FROM scans \
             WHERE house_id IN ($1, $2, $3) AND status = 'ok' \
             ORDER BY house_id, kind, source_modified_at DESC NULLS LAST \
         ), cur AS ( \
             SELECT s.house_id, s.item_id, min(s.min_price) AS min_price, \
                    sum(s.quantity)::int8 AS quantity \
             FROM item_stats s WHERE s.scan_id = ANY(ARRAY(SELECT id FROM latest)) \
             GROUP BY s.house_id, s.item_id \
         ), agg AS ( \
             SELECT item_id, \
                    min(min_price) FILTER (WHERE house_id = $1) AS pa, \
                    COALESCE(sum(quantity) FILTER (WHERE house_id = $1), 0)::int8 AS qa, \
                    min(min_price) FILTER (WHERE house_id = $2) AS ph, \
                    COALESCE(sum(quantity) FILTER (WHERE house_id = $2), 0)::int8 AS qh, \
                    min(min_price) FILTER (WHERE house_id = $3) AS pn, \
                    COALESCE(sum(quantity) FILTER (WHERE house_id = $3), 0)::int8 AS qn \
             FROM cur GROUP BY item_id \
         ), base AS ( \
             SELECT item_id, pa, qa, ph, qh, pn, qn FROM agg \
             UNION ALL \
             SELECT i.id, NULL::int8, 0::int8, NULL::int8, 0::int8, NULL::int8, 0::int8 \
             FROM items i \
             WHERE NOT $4::bool AND i.name <> '' \
               AND NOT EXISTS (SELECT 1 FROM agg WHERE agg.item_id = i.id) \
         ), detail AS ( \
             SELECT b.item_id, b.pa, b.qa, b.ph, b.qh, b.pn, b.qn, \
                    LEAST(sel.pa, sel.ph, sel.pn) AS lowest, \
                    CASE WHEN (sel.pa IS NOT NULL)::int + (sel.ph IS NOT NULL)::int \
                              + (sel.pn IS NOT NULL)::int >= 2 \
                         THEN GREATEST(sel.pa, sel.ph, sel.pn) \
                              - LEAST(sel.pa, sel.ph, sel.pn) END AS spread, \
                    COALESCE(i.name <> '', false) AS named, \
                    COALESCE(NULLIF(i.name, ''), 'Item #' || b.item_id::text) AS name, \
                    NULLIF(i.quality, '') AS quality, \
                    CASE WHEN i.name <> '' THEN c.id END AS class_id, \
                    CASE WHEN i.name <> '' THEN sc.id END AS subclass_id, \
                    NULLIF(i.icon_url, '') AS icon_url, \
                    sel.qa + sel.qh + sel.qn AS quantity, COALESCE(ss.per_day, 0) AS sold_per_day, \
                    i.required_level \
             FROM base b \
             CROSS JOIN LATERAL ( \
                 SELECT CASE WHEN $20::bool THEN b.pa END AS pa, \
                        CASE WHEN $21::bool THEN b.ph END AS ph, \
                        CASE WHEN $22::bool THEN b.pn END AS pn, \
                        CASE WHEN $20::bool THEN b.qa ELSE 0::int8 END AS qa, \
                        CASE WHEN $21::bool THEN b.qh ELSE 0::int8 END AS qh, \
                        CASE WHEN $22::bool THEN b.qn ELSE 0::int8 END AS qn \
             ) sel \
             LEFT JOIN items i ON i.id = b.item_id \
             LEFT JOIN item_classes c ON c.id = i.class_id \
             LEFT JOIN item_subclasses sc ON sc.class_id = i.class_id AND sc.id = i.subclass_id \
             LEFT JOIN UNNEST($18::int4[], $19::int8[]) AS ss(item_id, per_day) \
                    ON ss.item_id = b.item_id \
         ), ranked AS ( \
             SELECT d.*, \
                    row_number() OVER (ORDER BY \
                        CASE WHEN $14::int4 = 0 AND NOT $15::bool THEN lower(d.name) END ASC NULLS LAST, \
                        CASE WHEN $14::int4 = 0 AND $15::bool THEN lower(d.name) END DESC NULLS LAST, \
                        CASE WHEN $14::int4 = 1 AND NOT $15::bool THEN d.lowest END ASC NULLS LAST, \
                        CASE WHEN $14::int4 = 1 AND $15::bool THEN d.lowest END DESC NULLS LAST, \
                        CASE WHEN $14::int4 = 2 AND NOT $15::bool THEN d.pa END ASC NULLS LAST, \
                        CASE WHEN $14::int4 = 2 AND $15::bool THEN d.pa END DESC NULLS LAST, \
                        CASE WHEN $14::int4 = 3 AND NOT $15::bool THEN d.ph END ASC NULLS LAST, \
                        CASE WHEN $14::int4 = 3 AND $15::bool THEN d.ph END DESC NULLS LAST, \
                        CASE WHEN $14::int4 = 4 AND NOT $15::bool THEN d.pn END ASC NULLS LAST, \
                        CASE WHEN $14::int4 = 4 AND $15::bool THEN d.pn END DESC NULLS LAST, \
                        CASE WHEN $14::int4 = 5 AND NOT $15::bool THEN d.quantity END ASC NULLS LAST, \
                        CASE WHEN $14::int4 = 5 AND $15::bool THEN d.quantity END DESC NULLS LAST, \
                        CASE WHEN $14::int4 = 6 AND NOT $15::bool THEN d.sold_per_day END ASC NULLS LAST, \
                        CASE WHEN $14::int4 = 6 AND $15::bool THEN d.sold_per_day END DESC NULLS LAST, \
                        CASE WHEN $14::int4 = 7 AND NOT $15::bool THEN d.spread END ASC NULLS LAST, \
                        CASE WHEN $14::int4 = 7 AND $15::bool THEN d.spread END DESC NULLS LAST, \
                        d.item_id) AS rn \
             FROM detail d \
             WHERE (d.lowest IS NOT NULL OR (NOT $4::bool AND d.named)) \
               AND ($5::text IS NULL OR d.name ILIKE $5 OR d.item_id = $6) \
               AND ($7::int4 IS NULL OR d.class_id = $7) \
               AND ($8::int4 IS NULL OR d.subclass_id = $8) \
               AND ($9::text IS NULL OR upper(d.quality) = upper($9)) \
               AND ($10::int4 IS NULL OR d.required_level >= $10) \
               AND ($11::int4 IS NULL OR d.required_level <= $11) \
               AND ($12::int8 IS NULL OR d.lowest >= $12) \
               AND ($13::int8 IS NULL OR d.lowest <= $13) \
         ), page AS ( \
             SELECT * FROM ranked WHERE rn > $16 AND rn - $16 <= $17 \
         ) \
         SELECT p.item_id AS \"item_id?\", p.name AS \"name?\", p.quality, p.class_id, \
                p.subclass_id, p.icon_url, p.pa, p.qa AS \"qa?\", p.ph, p.qh AS \"qh?\", p.pn, \
                p.qn AS \"qn?\", p.lowest, p.spread, t.total AS \"total!\" \
         FROM (SELECT count(*)::int8 AS total FROM ranked) t \
         LEFT JOIN page p ON true \
         ORDER BY p.rn",
        request.houses.alliance.map(|h| h.0),
        request.houses.horde.map(|h| h.0),
        request.houses.neutral.map(|h| h.0),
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
        request.limit,
        ranking_items,
        ranking_sold,
        request.factions.alliance,
        request.factions.horde,
        request.factions.neutral,
    )
    .fetch_all(&**db)
    .await?;
    // The total is on every row; a page past the end is the one row of the count with no item.
    let total = records.first().map_or(0, |r| r.total);
    let records = records
        .into_iter()
        .filter_map(|r| {
            Some(Record {
                item_id: r.item_id?,
                name: r.name?,
                quality: r.quality,
                class_id: r.class_id,
                subclass_id: r.subclass_id,
                icon_url: r.icon_url,
                alliance_price: r.pa,
                alliance_quantity: r.qa.unwrap_or_default(),
                horde_price: r.ph,
                horde_quantity: r.qh.unwrap_or_default(),
                neutral_price: r.pn,
                neutral_quantity: r.qn.unwrap_or_default(),
                lowest_price: r.lowest,
                spread: r.spread,
            })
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
        let codes: HashSet<i32> = RulesetItemSort::ALL.into_iter().map(sort_code).collect();
        assert_eq!(codes.len(), RulesetItemSort::ALL.len(), "two sort columns share a code");
        assert_eq!(codes, (0..8).collect(), "the codes the statement spells");
    }
}
