//! The item list's query string.

use rauction_domain::views::{ItemFilter, ItemSort, Page};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};

use super::{QueryParams, page, text};
use crate::error::ApiError;

/// Column the item list is sorted by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SortColumn {
    /// Item name, case-insensitive.
    Name,
    /// The item's lowest price over all variants; items without a price come last.
    Price,
    /// Units listed over all variants.
    Quantity,
    /// Estimated units sold per day (slowest sort).
    SoldPerDay,
}

impl SortColumn {
    /// Every column, in the order the document lists them.
    pub const ALL: [Self; 4] = [Self::Name, Self::Price, Self::Quantity, Self::SoldPerDay];
}

/// Query string of `GET /markets/{house_id}/items`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ItemsQuery {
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
    /// Lowest price in copper (inclusive) of the item's cheapest variant.
    #[param(minimum = 0)]
    pub price_min: Option<i64>,
    /// Highest price in copper (inclusive).
    #[param(minimum = 0)]
    pub price_max: Option<i64>,
    /// Only items with an active listing (default `true`); `false` also lists catalogue
    /// items nobody sells, without a price.
    #[param(default = true)]
    pub listed_only: Option<bool>,
    /// Sort column (default `name`).
    pub sort: Option<SortColumn>,
    /// Descending order (default `false`).
    pub desc: Option<bool>,
    /// Page, counting from 1 (default 1).
    #[param(minimum = 1, default = 1)]
    pub page: Option<u32>,
    /// Rows per page, 1 to 100 (default 50).
    #[param(minimum = 1, maximum = 100, default = 50)]
    pub size: Option<u32>,
}

/// The checked item list request.
#[derive(Debug, Clone)]
pub struct ItemsRequest {
    pub filter: ItemFilter,
    pub sort: ItemSort,
    pub desc: bool,
    pub page: Page,
}

const fn sort_of(column: SortColumn) -> ItemSort {
    match column {
        SortColumn::Name => ItemSort::Name,
        SortColumn::Price => ItemSort::Price,
        SortColumn::Quantity => ItemSort::Quantity,
        SortColumn::SoldPerDay => ItemSort::SoldPerDay,
    }
}

fn non_negative<T: PartialOrd + Default>(
    name: &str,
    value: Option<T>,
) -> Result<Option<T>, ApiError> {
    match value {
        Some(v) if v < T::default() => Err(ApiError::invalid(name, "must not be negative")),
        other => Ok(other),
    }
}

fn ordered<T: PartialOrd>(
    min: &str,
    low: Option<&T>,
    max: &str,
    high: Option<&T>,
) -> Result<(), ApiError> {
    match (low, high) {
        (Some(l), Some(h)) if l > h => {
            Err(ApiError::invalid(min, format!("must not be greater than `{max}`")))
        }
        _ => Ok(()),
    }
}

/// The filter fields every item list shares, as the query strings carry them.
#[derive(Debug)]
pub(super) struct FilterInput {
    pub search: Option<String>,
    pub class: Option<i32>,
    pub subclass: Option<i32>,
    pub quality: Option<String>,
    pub level_min: Option<i32>,
    pub level_max: Option<i32>,
    pub price_min: Option<i64>,
    pub price_max: Option<i64>,
    pub listed_only: Option<bool>,
}

/// Check the shared filter fields and turn them into the domain filter.
pub(super) fn item_filter(input: FilterInput) -> Result<ItemFilter, ApiError> {
    let level_min = non_negative("level_min", input.level_min)?;
    let level_max = non_negative("level_max", input.level_max)?;
    let price_min = non_negative("price_min", input.price_min)?;
    let price_max = non_negative("price_max", input.price_max)?;
    ordered("level_min", level_min.as_ref(), "level_max", level_max.as_ref())?;
    ordered("price_min", price_min.as_ref(), "price_max", price_max.as_ref())?;
    Ok(ItemFilter {
        search: text("search", input.search)?,
        class_id: input.class,
        subclass_id: input.subclass,
        quality: text("quality", input.quality)?,
        level_min,
        level_max,
        price_min,
        price_max,
        listed_only: input.listed_only.unwrap_or(true),
    })
}

impl QueryParams for ItemsQuery {
    type Request = ItemsRequest;

    fn validate(self) -> Result<ItemsRequest, ApiError> {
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
        Ok(ItemsRequest {
            filter,
            sort: sort_of(self.sort.unwrap_or(SortColumn::Name)),
            desc: self.desc.unwrap_or(false),
            page: page(self.page, self.size)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(raw: &str) -> Result<ItemsRequest, ApiError> {
        actix_web::web::Query::<ItemsQuery>::from_query(raw)
            .map_err(|e| ApiError::invalid("query", e.to_string()))?
            .into_inner()
            .validate()
    }

    #[test]
    fn defaults_list_sold_items_by_name() {
        let request = query("").unwrap();
        assert!(request.filter.listed_only, "listed only by default");
        assert_eq!((request.sort, request.desc), (ItemSort::Name, false), "name ascending");
    }

    #[test]
    fn every_filter_reaches_the_domain_filter() {
        let request = query(
            "search=iron&class=2&subclass=7&quality=epic&level_min=10&level_max=60&price_min=1&price_max=9&listed_only=false&sort=sold_per_day&desc=true&page=2&size=10",
        )
        .unwrap();
        assert_eq!(request.filter.search.as_deref(), Some("iron"));
        assert_eq!((request.filter.class_id, request.filter.subclass_id), (Some(2), Some(7)));
        assert_eq!((request.filter.level_min, request.filter.level_max), (Some(10), Some(60)));
        assert_eq!((request.filter.price_min, request.filter.price_max), (Some(1), Some(9)));
        assert!(!request.filter.listed_only);
        assert_eq!((request.sort, request.desc), (ItemSort::SoldPerDay, true));
        assert_eq!(request.page, Page { page: 2, size: 10 });
    }

    #[test]
    fn bad_values_are_rejected() {
        for raw in [
            "sort=bogus",
            "page=0",
            "size=101",
            "listed_only=maybe",
            "class=abc",
            "level_min=-1",
            "price_min=5&price_max=4",
            "level_min=9&level_max=3",
        ] {
            assert!(query(raw).is_err(), "{raw}");
        }
        let long = format!("search={}", "x".repeat(201));
        assert!(query(&long).is_err(), "201 character search");
    }
}
