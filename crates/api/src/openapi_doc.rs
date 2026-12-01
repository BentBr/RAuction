//! The `OpenAPI` document of the whole HTTP surface, built from the annotations
//! on the handlers and DTOs. The `rauction-openapi` binary prints it.

use utoipa::OpenApi;

use crate::dto::{
    CategoryDto, DealDto, HealthDto, HistoryPointDto, ItemDetailDto, ItemDto, KindStatusDto,
    ListingDto, MarketDto, ScanDto, ScanErrorKind, SubclassDto, VariantDto,
};
use crate::error::{ErrorBody, ErrorCode, ErrorEnvelope};
use crate::query::{RangeParam, SortColumn};
use crate::response::PageMeta;
use crate::routes::{categories, deals, health, history, items, listings, markets, scans};

/// Aggregated `OpenAPI` document of the read-only API.
#[derive(Debug, OpenApi)]
#[openapi(
    info(
        title = "rauction API",
        description = "Read-only JSON API over the WoW Forever auction house scans. Prices \
            are integer copper, timestamps RFC 3339 in UTC. Every sold figure is an estimate. \
            Every success body is `{ data, meta? }`; every list is paged (`page` from 1, \
            `size` 1 to 100, default 50) and carries `meta.total`; every error is \
            `{ error: { code, message, param? } }`.",
        version = env!("CARGO_PKG_VERSION"),
    ),
    paths(
        health::health,
        markets::list_markets,
        categories::list_categories,
        items::list,
        items::detail,
        listings::list_listings,
        history::item_history,
        deals::list_deals,
        scans::list_scans,
    ),
    components(schemas(
        ErrorBody, ErrorCode, ErrorEnvelope, PageMeta, RangeParam, SortColumn,
        HealthDto, MarketDto, KindStatusDto, CategoryDto, SubclassDto, ItemDto, ItemDetailDto,
        VariantDto, ListingDto, HistoryPointDto, DealDto, ScanDto,
        ScanErrorKind,
        health::HealthBody, markets::MarketListBody, categories::CategoryListBody,
        items::ItemListBody, items::ItemDetailBody, listings::ListingListBody,
        history::HistoryBody, deals::DealListBody, scans::ScanListBody,
    )),
    tags(
        (name = "health", description = "Liveness"),
        (name = "markets", description = "Auction houses and their scan log"),
        (name = "categories", description = "Item classes"),
        (name = "items", description = "Items, listings and price history of a market"),
        (name = "deals", description = "Suggested buys"),
    )
)]
pub struct ApiDoc;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_document_lists_every_route_and_is_deterministic() {
        let first = ApiDoc::openapi().to_pretty_json().unwrap();
        let second = ApiDoc::openapi().to_pretty_json().unwrap();
        assert_eq!(first, second, "same text every time");
        for path in [
            "/api/v1/health",
            "/api/v1/markets",
            "/api/v1/categories",
            "/api/v1/markets/{house_id}/items",
            "/api/v1/markets/{house_id}/items/{item_id}",
            "/api/v1/markets/{house_id}/items/{item_id}/listings",
            "/api/v1/markets/{house_id}/items/{item_id}/history",
            "/api/v1/markets/{house_id}/deals",
            "/api/v1/markets/{house_id}/scans",
        ] {
            assert!(first.contains(&format!("\"{path}\"")), "{path} is documented");
        }
    }

    #[test]
    fn only_get_operations_are_documented() {
        let doc = serde_json::to_value(ApiDoc::openapi()).unwrap();
        let paths = doc["paths"].as_object().unwrap();
        for (path, item) in paths {
            let methods: Vec<&String> = item.as_object().unwrap().keys().collect();
            assert_eq!(methods, vec!["get"], "{path}");
        }
    }
}
