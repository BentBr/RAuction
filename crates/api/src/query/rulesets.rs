//! The query strings of the ruleset item list and the ruleset deals.

use rauction_domain::Faction;
use rauction_domain::views::{ItemFilter, Page, RulesetItemSort};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};

use super::deals::{DealsQuery, DealsRequest};
use super::items::{FilterInput, item_filter};
use super::{QueryParams, page};
use crate::dto::FactionDto;
use crate::error::ApiError;

/// Column the ruleset item list is sorted by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RulesetSortColumn {
    /// Item name, case-insensitive.
    Name,
    /// The lowest price across the three factions.
    Price,
    /// The price in the Alliance house.
    PriceAlliance,
    /// The price in the Horde house.
    PriceHorde,
    /// The price in the Blackwater (neutral) house.
    PriceNeutral,
    /// Units listed over the three factions.
    Quantity,
    /// The sum of the three factions' estimated sold per day (slowest sort).
    SoldPerDay,
    /// The price spread: the highest faction price minus the lowest, over the factions that
    /// list the item. Items listed by fewer than two factions have none and come last.
    Spread,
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
    /// Lowest price in copper (inclusive) of the item's lowest price across the three
    /// factions.
    #[param(minimum = 0)]
    pub price_min: Option<i64>,
    /// Highest price in copper (inclusive) of the item's lowest price across the three
    /// factions.
    #[param(minimum = 0)]
    pub price_max: Option<i64>,
    /// Only items listed by at least one faction (default `true`); `false` also lists
    /// catalogue items nobody sells, without a price.
    #[param(default = true)]
    pub listed_only: Option<bool>,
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
        Ok(RulesetItemsRequest {
            filter,
            sort: sort_of(self.sort.unwrap_or(RulesetSortColumn::Name)),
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
    pub faction: Option<FactionDto>,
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
            page: self.page,
            size: self.size,
        }
        .validate()?;
        Ok(RulesetDealsRequest { faction: self.faction.map(Faction::from), deals })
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
    }
}
