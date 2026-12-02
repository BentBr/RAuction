//! Query strings of one item's listings and price history.

use rauction_domain::Variant;
use rauction_domain::views::{HistoryRange, Page};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};

use super::{QueryParams, page, text};
use crate::error::ApiError;

/// How far back the price history reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RangeParam {
    /// The last 24 hours, one point per scan.
    Day,
    /// The last 7 days, one point per scan.
    Week,
    /// The last 30 days, one point per day.
    Month,
    /// The last 90 days, one point per day.
    Quarter,
    /// Every stored day: at most the daily retention (`RETENTION_ITEM_DAILY_DAYS`).
    All,
}

const fn range_of(range: RangeParam) -> HistoryRange {
    match range {
        RangeParam::Day => HistoryRange::Day,
        RangeParam::Week => HistoryRange::Week,
        RangeParam::Month => HistoryRange::Month,
        RangeParam::Quarter => HistoryRange::Quarter,
        RangeParam::All => HistoryRange::All,
    }
}

/// The variant key; absent or empty is the plain item. A key in an older form (with the
/// scaling modifier, from a bookmark) is read as its current form.
fn variant(value: Option<String>) -> Result<Variant, ApiError> {
    Ok(text("variant", value)?.map_or_else(Variant::none, |v| Variant::normalized(&v)))
}

/// Query string of `GET /markets/{house_id}/items/{item_id}/listings`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListingsQuery {
    /// Variant key: the sorted bonus list ids of the suffix (`b:5,12742`); empty or absent is
    /// the plain item. Keys are the `variant` values of the item's `variants`. A key in the
    /// older form with a scaling modifier (`b:5;m:28=5238`, `m:28=5238`) is read without it.
    pub variant: Option<String>,
    /// Page, counting from 1 (default 1).
    #[param(minimum = 1, default = 1)]
    pub page: Option<u32>,
    /// Rows per page, 1 to 100 (default 50).
    #[param(minimum = 1, maximum = 100, default = 50)]
    pub size: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct ListingsRequest {
    pub variant: Variant,
    pub page: Page,
}

impl QueryParams for ListingsQuery {
    type Request = ListingsRequest;

    fn validate(self) -> Result<ListingsRequest, ApiError> {
        Ok(ListingsRequest { variant: variant(self.variant)?, page: page(self.page, self.size)? })
    }
}

/// Query string of `GET /markets/{house_id}/items/{item_id}/history`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct HistoryQuery {
    /// Variant key as in the listings; empty or absent is the plain item, a key in the older
    /// form with a scaling modifier is read without it.
    pub variant: Option<String>,
    /// How far back to look (default `week`).
    pub range: Option<RangeParam>,
}

#[derive(Debug, Clone)]
pub struct HistoryRequest {
    pub variant: Variant,
    pub range: HistoryRange,
}

impl QueryParams for HistoryQuery {
    type Request = HistoryRequest;

    fn validate(self) -> Result<HistoryRequest, ApiError> {
        Ok(HistoryRequest {
            variant: variant(self.variant)?,
            range: range_of(self.range.unwrap_or(RangeParam::Week)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn history(raw: &str) -> Result<HistoryRequest, ApiError> {
        actix_web::web::Query::<HistoryQuery>::from_query(raw)
            .map_err(|e| ApiError::invalid("query", e.to_string()))?
            .into_inner()
            .validate()
    }

    #[test]
    fn history_defaults_to_the_plain_item_over_a_week() {
        let request = history("").unwrap();
        assert_eq!((request.variant, request.range), (Variant::none(), HistoryRange::Week));
    }

    #[test]
    fn every_range_and_a_variant_are_understood() {
        for (name, range) in [
            ("day", HistoryRange::Day),
            ("week", HistoryRange::Week),
            ("month", HistoryRange::Month),
            ("quarter", HistoryRange::Quarter),
            ("all", HistoryRange::All),
        ] {
            assert_eq!(history(&format!("range={name}")).unwrap().range, range, "{name}");
        }
        assert_eq!(history("variant=b%3A5%2C12742").unwrap().variant.as_str(), "b:5,12742");
    }

    #[test]
    fn an_older_key_is_read_in_its_current_form() {
        let cases =
            [("b%3A5%3Bm%3A28%3D5238", "b:5"), ("m%3A28%3D5238", ""), ("garbage", "garbage")];
        for (raw, key) in cases {
            let request = history(&format!("variant={raw}")).unwrap();
            assert_eq!(request.variant.as_str(), key, "{raw}");
        }
    }

    #[test]
    fn a_bad_range_or_a_long_variant_is_rejected() {
        assert!(history("range=bogus").is_err(), "range");
        assert!(history(&format!("variant={}", "b".repeat(201))).is_err(), "variant");
    }
}
