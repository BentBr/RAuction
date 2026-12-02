//! The suggested-buys query string.

use rauction_config::DealSettings;
use rauction_domain::views::Page;
use rauction_domain::{Bps, DealFilter, DealParams, Faction, ah_cut_for};
use serde::Deserialize;
use utoipa::IntoParams;

use super::{QueryParams, page};
use crate::error::ApiError;

/// The longest window (in days) a request may ask for: the query cost grows with it.
const MAX_WINDOW_DAYS: u32 = 30;
/// The largest `min_sold_per_day` a request may ask for (it is part of the cache key).
const MAX_SOLD_PER_DAY: u32 = 1_000_000;

/// Query string of `GET /markets/{house_id}/deals`. Every threshold defaults to
/// the server's `DEALS_*` settings.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct DealsQuery {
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

/// The checked request; thresholds not given are filled from the settings by [`Self::params`].
#[derive(Debug, Clone)]
pub struct DealsRequest {
    min_discount: Option<Bps>,
    min_sold_per_day: Option<u32>,
    max_share: Option<Bps>,
    window_days: Option<u16>,
    min_days: Option<u16>,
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
            page: page(self.page, self.size)?,
        })
    }
}

impl DealsRequest {
    /// The scoring parameters: what the request gave, the settings for the rest. The auction
    /// house cut is not a request parameter: it follows the market's `faction` (the neutral
    /// houses take `AH_CUT_NEUTRAL_BPS`, every other market `AH_CUT_BPS`).
    ///
    /// # Errors
    /// [`ApiError::Misconfigured`] when a configured ratio is above 100 %.
    pub fn params(
        &self,
        defaults: &DealSettings,
        faction: Option<Faction>,
    ) -> Result<DealParams, ApiError> {
        let ratio = |value: u32| Bps::new(value).ok_or(ApiError::Misconfigured);
        Ok(DealParams {
            window_days: self.window_days.unwrap_or(defaults.window_days),
            min_days: self.min_days.unwrap_or(defaults.min_days),
            min_sold_per_day: self.min_sold_per_day.unwrap_or(defaults.min_sold_per_day),
            min_discount: match self.min_discount {
                Some(given) => given,
                None => ratio(defaults.min_discount_bps)?,
            },
            max_share: match self.max_share {
                Some(given) => given,
                None => ratio(defaults.max_share_bps)?,
            },
            filter: DealFilter::default(),
            ah_cut: ah_cut_for(
                faction,
                ratio(defaults.ah_cut_bps)?,
                ratio(defaults.ah_cut_neutral_bps)?,
            ),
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
}
