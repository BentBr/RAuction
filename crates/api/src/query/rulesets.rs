//! The query strings of the ruleset item list and the ruleset deals.

use rauction_domain::Faction;
use rauction_domain::views::{FactionSelection, ItemFilter, Page, RulesetItemSort};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};

use super::deals::{DealsQuery, DealsRequest};
use super::items::{FilterInput, item_filter};
use super::{QueryParams, page};
use crate::error::ApiError;

/// Column the ruleset item list is sorted by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RulesetSortColumn {
    /// Item name, case-insensitive.
    Name,
    /// The lowest price across the selected factions.
    Price,
    /// The price in the Alliance house (that faction must be selected).
    PriceAlliance,
    /// The price in the Horde house (that faction must be selected).
    PriceHorde,
    /// The price in the neutral (Blackwater) house (that faction must be selected).
    PriceNeutral,
    /// Units listed over the selected factions.
    Quantity,
    /// The sum of the selected factions' estimated sold per day (slowest sort).
    SoldPerDay,
    /// The price spread: the highest faction price minus the lowest, over the selected
    /// factions that list the item. Items listed by fewer than two factions have none and come last.
    Spread,
}

impl RulesetSortColumn {
    /// Every column, in the order the document lists them.
    pub const ALL: [Self; 8] = [
        Self::Name,
        Self::Price,
        Self::PriceAlliance,
        Self::PriceHorde,
        Self::PriceNeutral,
        Self::Quantity,
        Self::SoldPerDay,
        Self::Spread,
    ];
}

/// Query string of `GET /rulesets/{key}/items`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct RulesetItemsQuery {
    /// Case-insensitive part of the item name. At most 200 characters are accepted (more is
    /// a 400) and the first 100 characters of the trimmed term are matched; control
    /// characters are rejected. A bare number or `Item #<number>` also matches that item ID.
    pub search: Option<String>,
    /// Item class ID (see `/categories`).
    pub class: Option<i32>,
    /// Item subclass ID.
    pub subclass: Option<i32>,
    /// Quality such as `COMMON` or `EPIC`, case-insensitive.
    pub quality: Option<String>,
    /// Lowest required level (inclusive).
    #[param(minimum = 0)]
    pub level_min: Option<i32>,
    /// Highest required level (inclusive).
    #[param(minimum = 0)]
    pub level_max: Option<i32>,
    /// Lowest price in copper (inclusive) of the item's lowest price across the selected
    /// factions.
    #[param(minimum = 0)]
    pub price_min: Option<i64>,
    /// Highest price in copper (inclusive) of the item's lowest price across the selected
    /// factions.
    #[param(minimum = 0)]
    pub price_max: Option<i64>,
    /// Only items listed by at least one selected faction (default `true`); `false` also
    /// lists catalogue items nobody sells, without a price.
    #[param(default = true)]
    pub listed_only: Option<bool>,
    /// Comma-separated subset of `alliance`, `horde` and `neutral` (default: all three).
    /// Everything derived across factions counts only the selected ones: `lowest_price`,
    /// `spread` (`null` unless two selected factions list the item), `listed_only`, the
    /// price filters and the `price`, `quantity`, `sold_per_day` and `spread` sorts. The
    /// three faction objects of a row always carry their real figures. An empty list, an
    /// unknown or a repeated name, or a sort on the price of a faction that is not selected
    /// is a 400.
    pub factions: Option<String>,
    /// Sort column (default `name`).
    pub sort: Option<RulesetSortColumn>,
    /// Descending order (default `false`).
    pub desc: Option<bool>,
    /// Page, counting from 1 (default 1).
    #[param(minimum = 1, default = 1)]
    pub page: Option<u32>,
    /// Rows per page, 1 to 100 (default 50).
    #[param(minimum = 1, maximum = 100, default = 50)]
    pub size: Option<u32>,
}

/// The checked ruleset item list request.
#[derive(Debug, Clone)]
pub struct RulesetItemsRequest {
    pub filter: ItemFilter,
    pub factions: FactionSelection,
    pub sort: RulesetItemSort,
    pub desc: bool,
    pub page: Page,
}

const fn sort_of(column: RulesetSortColumn) -> RulesetItemSort {
    match column {
        RulesetSortColumn::Name => RulesetItemSort::Name,
        RulesetSortColumn::Price => RulesetItemSort::LowestPrice,
        RulesetSortColumn::PriceAlliance => RulesetItemSort::Price(Faction::Alliance),
        RulesetSortColumn::PriceHorde => RulesetItemSort::Price(Faction::Horde),
        RulesetSortColumn::PriceNeutral => RulesetItemSort::Price(Faction::Neutral),
        RulesetSortColumn::Quantity => RulesetItemSort::Quantity,
        RulesetSortColumn::SoldPerDay => RulesetItemSort::SoldPerDay,
        RulesetSortColumn::Spread => RulesetItemSort::Spread,
    }
}

/// The selected factions of `factions=a,b`; every name must be known and appear once.
fn selection(raw: Option<&str>) -> Result<FactionSelection, ApiError> {
    let Some(raw) = raw else { return Ok(FactionSelection::all()) };
    let mut chosen = Vec::new();
    for name in raw.split(',') {
        let faction = name.parse::<Faction>().map_err(|_| {
            ApiError::invalid(
                "factions",
                "must be a comma-separated list of alliance, horde, neutral",
            )
        })?;
        if chosen.contains(&faction) {
            return Err(ApiError::invalid("factions", format!("{faction} is listed twice")));
        }
        chosen.push(faction);
    }
    Ok(FactionSelection::of(&chosen))
}

/// A sort on one faction's price needs that faction to be selected.
fn check_sort(sort: RulesetItemSort, factions: &FactionSelection) -> Result<(), ApiError> {
    match sort {
        RulesetItemSort::Price(faction) if !factions.selects(faction) => {
            Err(ApiError::invalid("sort", format!("price_{faction} needs {faction} in factions")))
        }
        _ => Ok(()),
    }
}

impl QueryParams for RulesetItemsQuery {
    type Request = RulesetItemsRequest;

    fn validate(self) -> Result<RulesetItemsRequest, ApiError> {
        let filter = item_filter(FilterInput {
            search: self.search,
            class: self.class,
            subclass: self.subclass,
            quality: self.quality,
            level_min: self.level_min,
            level_max: self.level_max,
            price_min: self.price_min,
            price_max: self.price_max,
            listed_only: self.listed_only,
        })?;
        let factions = selection(self.factions.as_deref())?;
        let sort = sort_of(self.sort.unwrap_or(RulesetSortColumn::Name));
        check_sort(sort, &factions)?;
        Ok(RulesetItemsRequest {
            filter,
            factions,
            sort,
            desc: self.desc.unwrap_or(false),
            page: page(self.page, self.size)?,
        })
    }
}

/// Query string of `GET /rulesets/{key}/deals`: the thresholds of the market deals plus an
/// optional faction.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct RulesetDealsQuery {
    /// Only the suggested buys of this faction's house (default: all three).
    pub faction: Option<Faction>,
    /// Cheap listings are at or below the reference price minus this share, in basis
    /// points (0 to 10000).
    #[param(minimum = 0, maximum = 10000)]
    pub min_discount_bps: Option<u32>,
    /// Minimum estimated units sold per day (0 to 1000000).
    #[param(minimum = 0, maximum = 1_000_000)]
    pub min_sold_per_day: Option<u32>,
    /// The quantity to buy is capped at this share of the estimated sold per day, in basis
    /// points (0 to 10000).
    #[param(minimum = 0, maximum = 10000)]
    pub max_share_bps: Option<u32>,
    /// Complete UTC days the reference price and the sold estimate look back (1 to 30).
    #[param(minimum = 1, maximum = 30)]
    pub window_days: Option<u32>,
    /// Days of history an item needs (1 to 30).
    #[param(minimum = 1, maximum = 30)]
    pub min_days: Option<u32>,
    /// Only deals of items of this item class (see `/categories`).
    pub class: Option<i32>,
    /// Only deals of items of this subclass; needs `class`.
    pub subclass: Option<i32>,
    /// Maximum estimated units sold per day (0 to 1000000), not below the minimum in effect.
    #[param(minimum = 0, maximum = 1_000_000)]
    pub max_sold_per_day: Option<u32>,
    /// Lowest unit price to pay (`buy_up_to`) in copper, inclusive. It applies to the price
    /// actually paid, after `max_cost` has cut the quantity.
    #[param(minimum = 0)]
    pub price_min: Option<i64>,
    /// Highest unit price to pay (`buy_up_to`) in copper, inclusive; not below `price_min`. It
    /// applies to the price actually paid, after `max_cost` has cut the quantity.
    #[param(minimum = 0)]
    pub price_max: Option<i64>,
    /// The most one deal may cost in copper (at least 1). A deal that costs more is reduced to
    /// the cheapest units that fit (`capped_by_cost`). A deal of which not even one unit fits the budget is left out.
    #[param(minimum = 1)]
    pub max_cost: Option<i64>,
    /// Only the deals of this item (a positive Blizzard item ID): every variant of it. An item
    /// without a deal gives an empty list.
    #[param(minimum = 1)]
    pub item_id: Option<i32>,
    /// Page, counting from 1 (default 1).
    #[param(minimum = 1, default = 1)]
    pub page: Option<u32>,
    /// Rows per page, 1 to 100 (default 50).
    #[param(minimum = 1, maximum = 100, default = 50)]
    pub size: Option<u32>,
}

/// The checked ruleset deals request.
#[derive(Debug, Clone)]
pub struct RulesetDealsRequest {
    pub faction: Option<Faction>,
    /// The thresholds and paging, checked like the market deals'.
    pub deals: DealsRequest,
}

impl QueryParams for RulesetDealsQuery {
    type Request = RulesetDealsRequest;

    fn validate(self) -> Result<RulesetDealsRequest, ApiError> {
        let deals = DealsQuery {
            min_discount_bps: self.min_discount_bps,
            min_sold_per_day: self.min_sold_per_day,
            max_share_bps: self.max_share_bps,
            window_days: self.window_days,
            min_days: self.min_days,
            class: self.class,
            subclass: self.subclass,
            max_sold_per_day: self.max_sold_per_day,
            price_min: self.price_min,
            price_max: self.price_max,
            max_cost: self.max_cost,
            item_id: self.item_id,
            page: self.page,
            size: self.size,
        }
        .validate()?;
        Ok(RulesetDealsRequest { faction: self.faction, deals })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(raw: &str) -> Result<RulesetItemsRequest, ApiError> {
        actix_web::web::Query::<RulesetItemsQuery>::from_query(raw)
            .map_err(|e| ApiError::invalid("query", e.to_string()))?
            .into_inner()
            .validate()
    }

    #[test]
    fn defaults_list_listed_items_by_name() {
        let request = items("").unwrap();
        assert!(request.filter.listed_only, "listed only by default");
        assert_eq!((request.sort, request.desc), (RulesetItemSort::Name, false), "name ascending");
    }

    #[test]
    fn every_sort_column_maps_to_its_domain_sort() {
        for (raw, sort) in [
            ("name", RulesetItemSort::Name),
            ("price", RulesetItemSort::LowestPrice),
            ("price_alliance", RulesetItemSort::Price(Faction::Alliance)),
            ("price_horde", RulesetItemSort::Price(Faction::Horde)),
            ("price_neutral", RulesetItemSort::Price(Faction::Neutral)),
            ("quantity", RulesetItemSort::Quantity),
            ("sold_per_day", RulesetItemSort::SoldPerDay),
            ("spread", RulesetItemSort::Spread),
        ] {
            assert_eq!(items(&format!("sort={raw}&desc=true")).unwrap().sort, sort, "{raw}");
        }
    }

    #[test]
    fn the_shared_filter_rules_apply() {
        for raw in ["sort=bogus", "page=0", "size=101", "price_min=5&price_max=4", "level_min=-1"] {
            assert!(items(raw).is_err(), "{raw}");
        }
        let request =
            items("search=iron&class=2&price_min=1&price_max=9&listed_only=false&page=2&size=10")
                .unwrap();
        assert_eq!(request.filter.search.as_deref(), Some("iron"), "search");
        assert_eq!((request.filter.price_min, request.filter.price_max), (Some(1), Some(9)));
        assert!(!request.filter.listed_only, "listed_only");
        assert_eq!(request.page, Page { page: 2, size: 10 }, "page");
    }

    fn failed_param(raw: &str) -> String {
        match items(raw) {
            Err(ApiError::Invalid { param, .. }) => param,
            other => panic!("{raw}: expected a 400, got {other:?}"),
        }
    }

    #[test]
    fn factions_are_a_comma_separated_subset_and_default_to_all() {
        assert_eq!(items("").unwrap().factions, FactionSelection::all(), "absent is all three");
        assert_eq!(
            items("factions=neutral,alliance").unwrap().factions,
            FactionSelection::of(&[Faction::Alliance, Faction::Neutral]),
            "order does not matter"
        );
        assert_eq!(
            items("factions=horde").unwrap().factions,
            FactionSelection::of(&[Faction::Horde]),
            "one"
        );
    }

    #[test]
    fn a_bad_faction_list_is_a_400_naming_the_parameter() {
        for raw in [
            "factions=",
            "factions=orc",
            "factions=horde,horde",
            "factions=horde,",
            "factions=alliance,,horde",
            "factions=Horde",
        ] {
            assert_eq!(failed_param(raw), "factions", "{raw}");
        }
    }

    #[test]
    fn a_price_sort_of_an_unselected_faction_is_a_400_naming_the_sort() {
        assert_eq!(
            failed_param("factions=horde&sort=price_alliance"),
            "sort",
            "alliance is not selected"
        );
        let ok = items("factions=horde&sort=price_horde").unwrap();
        assert_eq!(ok.sort, RulesetItemSort::Price(Faction::Horde), "a selected faction is fine");
        assert!(items("factions=horde&sort=price").is_ok(), "the lowest-price sort is always fine");
    }

    fn deals(raw: &str) -> Result<RulesetDealsRequest, ApiError> {
        actix_web::web::Query::<RulesetDealsQuery>::from_query(raw)
            .map_err(|e| ApiError::invalid("query", e.to_string()))?
            .into_inner()
            .validate()
    }

    #[test]
    fn deals_take_a_faction_and_the_market_thresholds() {
        assert_eq!(deals("").unwrap().faction, None, "all factions by default");
        assert_eq!(deals("faction=horde").unwrap().faction, Some(Faction::Horde), "horde");
        assert!(deals("faction=orc").is_err(), "unknown faction");
        assert!(deals("window_days=31").is_err(), "thresholds are checked as for a market");
        assert_eq!(deals("size=5").unwrap().deals.page, Page { page: 1, size: 5 }, "paging");
        assert!(deals("item_id=0").is_err(), "the item is checked as for a market");
        assert!(deals("item_id=7&faction=horde").is_ok(), "an item of one faction");
    }
}
