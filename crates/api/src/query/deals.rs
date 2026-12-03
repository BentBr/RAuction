//! The suggested-buys query string.

use rauction_config::DealSettings;
use rauction_domain::views::Page;
use rauction_domain::{Bps, Copper, DealFilter, DealParams, Faction, ItemId};
use serde::Deserialize;
use utoipa::IntoParams;

use super::{QueryParams, page};
use crate::error::ApiError;
use crate::fee_rates::fee_rates;

/// The longest window (in days) a request may ask for: the query cost grows with it.
const MAX_WINDOW_DAYS: u32 = 30;
/// The largest `min_sold_per_day` a request may ask for (it is part of the cache key).
const MAX_SOLD_PER_DAY: u32 = 1_000_000;

/// Query string of `GET /markets/{house_id}/deals`. Every threshold defaults to
/// the server's `DEALS_*` settings.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct DealsQuery {
    /// Cheap listings are at or below the reference price after the auction house cut minus
    /// this share, in basis points (0 to 10000).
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

/// The checked request; thresholds not given are filled from the settings by [`Self::params`].
#[derive(Debug, Clone)]
pub struct DealsRequest {
    min_discount: Option<Bps>,
    min_sold_per_day: Option<u32>,
    max_share: Option<Bps>,
    window_days: Option<u16>,
    min_days: Option<u16>,
    filter: DealFilter,
    pub page: Page,
}

fn bps(name: &str, value: Option<u32>) -> Result<Option<Bps>, ApiError> {
    value
        .map(|v| Bps::new(v).ok_or_else(|| ApiError::invalid(name, "must be between 0 and 10000")))
        .transpose()
}

fn sold_per_day(value: Option<u32>) -> Result<Option<u32>, ApiError> {
    match value {
        Some(v) if v > MAX_SOLD_PER_DAY => Err(ApiError::invalid(
            "min_sold_per_day",
            format!("must be between 0 and {MAX_SOLD_PER_DAY}"),
        )),
        other => Ok(other),
    }
}

/// A price in copper: 0 or more.
fn price(name: &str, value: Option<i64>) -> Result<Option<Copper>, ApiError> {
    match value {
        Some(v) if v < 0 => Err(ApiError::invalid(name, "must be 0 or more")),
        other => Ok(other.map(Copper)),
    }
}

fn max_sold_per_day(value: Option<u32>) -> Result<Option<u32>, ApiError> {
    match value {
        Some(v) if v > MAX_SOLD_PER_DAY => Err(ApiError::invalid(
            "max_sold_per_day",
            format!("must be between 0 and {MAX_SOLD_PER_DAY}"),
        )),
        other => Ok(other),
    }
}

/// The filters of a request, as far as they can be checked without the server defaults.
fn filter(query: &DealsQuery) -> Result<DealFilter, ApiError> {
    if query.subclass.is_some() && query.class.is_none() {
        return Err(ApiError::invalid("subclass", "needs class"));
    }
    let price_min = price("price_min", query.price_min)?;
    let price_max = price("price_max", query.price_max)?;
    if price_min.zip(price_max).is_some_and(|(min, max)| max < min) {
        return Err(ApiError::invalid("price_max", "must not be below price_min"));
    }
    let max_cost = match query.max_cost {
        Some(v) if v < 1 => return Err(ApiError::invalid("max_cost", "must be at least 1")),
        other => other.map(Copper),
    };
    let item_id = match query.item_id {
        Some(v) if v < 1 => return Err(ApiError::invalid("item_id", "must be at least 1")),
        other => other.map(ItemId),
    };
    Ok(DealFilter {
        class_id: query.class,
        subclass_id: query.subclass,
        max_sold_per_day: max_sold_per_day(query.max_sold_per_day)?,
        price_min,
        price_max,
        max_cost,
        item_id,
    })
}

fn days(name: &str, value: Option<u32>) -> Result<Option<u16>, ApiError> {
    value
        .map(|v| {
            if (1..=MAX_WINDOW_DAYS).contains(&v) {
                u16::try_from(v).map_err(|_| ApiError::invalid(name, "is out of range"))
            } else {
                Err(ApiError::invalid(name, format!("must be between 1 and {MAX_WINDOW_DAYS}")))
            }
        })
        .transpose()
}

impl QueryParams for DealsQuery {
    type Request = DealsRequest;

    fn validate(self) -> Result<DealsRequest, ApiError> {
        Ok(DealsRequest {
            min_discount: bps("min_discount_bps", self.min_discount_bps)?,
            min_sold_per_day: sold_per_day(self.min_sold_per_day)?,
            max_share: bps("max_share_bps", self.max_share_bps)?,
            window_days: days("window_days", self.window_days)?,
            min_days: days("min_days", self.min_days)?,
            filter: filter(&self)?,
            page: page(self.page, self.size)?,
        })
    }
}

impl DealsRequest {
    /// The scoring parameters: what the request gave, the settings for the rest. The auction
    /// house cut and deposit rate are not request parameters: they follow the market's
    /// `faction` ([`fee_rates`]).
    ///
    /// # Errors
    /// [`ApiError::Misconfigured`] when a configured ratio is above 100 % or a deposit rate
    /// above 300 %;
    /// [`ApiError::Invalid`] when `max_sold_per_day` is below the minimum in effect, the
    /// request's or the default one.
    pub fn params(
        &self,
        defaults: &DealSettings,
        faction: Option<Faction>,
    ) -> Result<DealParams, ApiError> {
        let ratio = |value: u32| Bps::new(value).ok_or(ApiError::Misconfigured);
        let fees = fee_rates(defaults, faction)?;
        let min_sold_per_day = self.min_sold_per_day.unwrap_or(defaults.min_sold_per_day);
        if self.filter.max_sold_per_day.is_some_and(|max| max < min_sold_per_day) {
            return Err(ApiError::invalid(
                "max_sold_per_day",
                format!("must not be below min_sold_per_day ({min_sold_per_day})"),
            ));
        }
        Ok(DealParams {
            window_days: self.window_days.unwrap_or(defaults.window_days),
            min_days: self.min_days.unwrap_or(defaults.min_days),
            min_sold_per_day,
            min_discount: match self.min_discount {
                Some(given) => given,
                None => ratio(defaults.min_discount_bps)?,
            },
            max_share: match self.max_share {
                Some(given) => given,
                None => ratio(defaults.max_share_bps)?,
            },
            filter: self.filter,
            ah_cut: fees.cut,
            deposit_rate: fees.deposit,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn query(raw: &str) -> Result<DealsRequest, ApiError> {
        actix_web::web::Query::<DealsQuery>::from_query(raw)
            .map_err(|e| ApiError::invalid("query", e.to_string()))?
            .into_inner()
            .validate()
    }

    fn defaults() -> DealSettings {
        DealSettings::from_map(&HashMap::new()).unwrap()
    }

    #[test]
    fn missing_thresholds_come_from_the_settings() {
        let params = query("").unwrap().params(&defaults(), None).unwrap();
        assert_eq!((params.window_days, params.min_days, params.min_sold_per_day), (14, 5, 20));
        assert_eq!(
            (params.min_discount.get(), params.max_share.get(), params.ah_cut.get()),
            (2500, 2000, 500)
        );
    }

    #[test]
    fn given_thresholds_override_the_settings() {
        let request = query(
            "min_discount_bps=0&min_sold_per_day=1&max_share_bps=10000&window_days=30&min_days=2",
        )
        .unwrap();
        let params = request.params(&defaults(), None).unwrap();
        assert_eq!((params.window_days, params.min_days, params.min_sold_per_day), (30, 2, 1));
        assert_eq!((params.min_discount.get(), params.max_share.get()), (0, 10_000));
    }

    #[test]
    fn out_of_range_values_are_rejected() {
        for raw in [
            "min_discount_bps=10001",
            "max_share_bps=10001",
            "window_days=31",
            "window_days=0",
            "min_days=0",
            "min_days=31",
            "min_sold_per_day=-1",
            "min_sold_per_day=1000001",
            "item_id=abc",
            "item_id=2147483648",
            "item_id=1.5",
            "page=0",
            "size=101",
        ] {
            assert!(query(raw).is_err(), "{raw}");
        }
    }

    #[test]
    fn the_cut_follows_the_market_faction() {
        let request = query("").unwrap();
        let cut = |faction| request.params(&defaults(), faction).unwrap().ah_cut.get();
        assert_eq!(cut(Some(Faction::Neutral)), 1500, "neutral");
        assert_eq!(cut(Some(Faction::Alliance)), 500, "alliance");
        assert_eq!(cut(Some(Faction::Horde)), 500, "horde");
        assert_eq!(cut(None), 500, "no faction");
        let deposit = |faction| request.params(&defaults(), faction).unwrap().deposit_rate.get();
        assert_eq!(deposit(Some(Faction::Neutral)), 10_000, "neutral deposit");
        assert_eq!(deposit(Some(Faction::Horde)), 2000, "horde deposit");
        assert_eq!(deposit(None), 2000, "no faction, deposit");
    }

    #[test]
    fn a_deposit_rate_above_300_percent_in_the_settings_is_a_server_fault() {
        let broken = DealSettings { ah_deposit_neutral_bps: 30_001, ..defaults() };
        assert!(matches!(query("").unwrap().params(&broken, None), Err(ApiError::Misconfigured)));
    }

    #[test]
    fn a_neutral_cut_above_100_percent_is_a_server_fault_for_any_market() {
        let broken = DealSettings { ah_cut_neutral_bps: 10_001, ..defaults() };
        assert!(matches!(query("").unwrap().params(&broken, None), Err(ApiError::Misconfigured)));
    }

    #[test]
    fn a_ratio_above_100_percent_in_the_settings_is_a_server_fault() {
        let broken = DealSettings { ah_cut_bps: 10_001, ..defaults() };
        assert!(matches!(query("").unwrap().params(&broken, None), Err(ApiError::Misconfigured)));
    }

    #[test]
    fn filters_default_to_none_and_are_read_from_the_query() {
        let none = query("").unwrap().params(&defaults(), None).unwrap().filter;
        assert_eq!(none, DealFilter::default());
        let all = query(
            "class=2&subclass=7&max_sold_per_day=80&price_min=100&price_max=900&max_cost=5000\
             &item_id=19019",
        )
        .unwrap()
        .params(&defaults(), None)
        .unwrap()
        .filter;
        assert_eq!(
            all,
            DealFilter {
                class_id: Some(2),
                subclass_id: Some(7),
                max_sold_per_day: Some(80),
                price_min: Some(Copper(100)),
                price_max: Some(Copper(900)),
                max_cost: Some(Copper(5000)),
                item_id: Some(ItemId(19019)),
            }
        );
    }

    #[test]
    fn boundary_values_of_the_filters_are_accepted() {
        for raw in [
            "class=0&subclass=0",
            "max_sold_per_day=1000000",
            "max_sold_per_day=20",
            "price_min=0&price_max=0",
            "price_min=5&price_max=5",
            "max_cost=1",
            "max_cost=9223372036854775807",
            "item_id=1",
            "item_id=2147483647",
        ] {
            assert!(query(raw).unwrap().params(&defaults(), None).is_ok(), "{raw}");
        }
    }

    #[test]
    fn invalid_filters_are_rejected_and_name_their_parameter() {
        for (raw, param) in [
            ("subclass=7", "subclass"),
            ("max_sold_per_day=1000001", "max_sold_per_day"),
            ("price_min=-1", "price_min"),
            ("price_max=-1", "price_max"),
            ("price_min=2&price_max=1", "price_max"),
            ("max_cost=0", "max_cost"),
            ("max_cost=-3", "max_cost"),
            ("item_id=0", "item_id"),
            ("item_id=-7", "item_id"),
        ] {
            let Err(ApiError::Invalid { param: named, .. }) = query(raw) else {
                panic!("{raw} should be rejected");
            };
            assert_eq!(named, param, "{raw}");
        }
    }

    #[test]
    fn the_maximum_sold_must_reach_the_minimum_in_effect() {
        let check = |raw: &str| query(raw).unwrap().params(&defaults(), None);
        assert!(check("max_sold_per_day=19").is_err(), "below the default minimum of 20");
        assert!(check("max_sold_per_day=20").is_ok(), "equal to the default minimum");
        assert!(check("min_sold_per_day=5&max_sold_per_day=19").is_ok(), "the given minimum");
        assert!(check("min_sold_per_day=30&max_sold_per_day=29").is_err(), "below the given one");
    }
}
