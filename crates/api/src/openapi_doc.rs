//! The `OpenAPI` document of the whole HTTP surface, built from the annotations
//! on the handlers and DTOs. The `rauction-openapi` binary prints it.

use utoipa::OpenApi;

use crate::dto::{
    CategoryDto, DealDto, DealSettingsDto, DealThresholdsDto, FactionDetailDto, FactionDto,
    FactionFiguresDto, HealthDto, HealthStatus, HistoryPointDto, ItemDetailDto, ItemDto,
    ItemTooltipDto, KindStatusDto, ListingDto, MarketDto, RulesetDealDto, RulesetDto,
    RulesetItemDetailDto, RulesetItemDto, RulesetMarketDto, ScanDto, ScanErrorKind, StatDto,
    SubclassDto, TooltipDto, TooltipSetDto, TooltipSourceDto, TooltipStatDto, VariantDto,
    VariantLabelDto,
};
use crate::error::{ErrorBody, ErrorCode, ErrorEnvelope};
use crate::query::{RangeParam, RulesetSortColumn, SortColumn};
use crate::response::PageMeta;
use crate::routes::{
    categories, deals, health, history, items, listings, markets, ruleset_deals, rulesets, scans,
    tooltip,
};

/// Aggregated `OpenAPI` document of the read-only API.
#[derive(Debug, OpenApi)]
#[openapi(
    info(
        title = "rauction API",
        description = "Read-only JSON API over the WoW Forever auction house scans. Prices \
            are integer copper, timestamps RFC 3339 in UTC. Every sold figure is an estimate. \
            Blizzard's numbered auction houses are game rulesets with an Alliance, a Horde and a \
            Blackwater (neutral) house each: pick a ruleset (`/rulesets`) and compare its three \
            factions in the ruleset routes; listings and history stay per market. \
            Every success body is `{ data, meta? }`; every list is paged (`page` from 1, \
            `size` 1 to 100, default 50) and carries `meta.total`; every error is \
            `{ error: { code, message, param? } }`.",
        version = env!("CARGO_PKG_VERSION"),
    ),
    paths(
        health::health,
        markets::list_markets,
        rulesets::list_rulesets,
        rulesets::list_items,
        rulesets::item_detail,
        ruleset_deals::list_ruleset_deals,
        categories::list_categories,
        items::list,
        items::detail,
        listings::list_listings,
        history::item_history,
        deals::list_deals,
        scans::list_scans,
        tooltip::item_tooltip_route,
    ),
    components(schemas(
        ErrorBody, ErrorCode, ErrorEnvelope, PageMeta, RangeParam, SortColumn, RulesetSortColumn,
        FactionDto, RulesetDto, RulesetMarketDto, FactionFiguresDto, RulesetItemDto,
        FactionDetailDto, RulesetItemDetailDto, RulesetDealDto,
        rulesets::RulesetListBody, rulesets::RulesetItemListBody, rulesets::RulesetItemDetailBody,
        ruleset_deals::RulesetDealListBody,
        HealthDto, HealthStatus, MarketDto, KindStatusDto, CategoryDto, SubclassDto, ItemDto, ItemDetailDto,
        VariantDto, VariantLabelDto, StatDto, ListingDto, HistoryPointDto, DealDto, DealSettingsDto, DealThresholdsDto, ScanDto,
        ScanErrorKind,
        health::HealthBody, markets::MarketListBody, categories::CategoryListBody,
        items::ItemListBody, items::ItemDetailBody, listings::ListingListBody,
        history::HistoryBody, deals::DealListBody, scans::ScanListBody,
        ItemTooltipDto, TooltipDto, TooltipSetDto, TooltipSourceDto, TooltipStatDto,
        tooltip::ItemTooltipBody,
    )),
    tags(
        (name = "health", description = "Liveness"),
        (name = "markets", description = "Auction houses and their scan log"),
        (name = "rulesets", description = "Game rulesets with the three factions compared side by side"),
        (name = "categories", description = "Item classes"),
        (name = "items", description = "Items, listings and price history of a market"),
        (name = "deals", description = "Suggested buys of a market or a ruleset"),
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
            "/api/v1/items/{item_id}/tooltip",
            "/api/v1/rulesets",
            "/api/v1/rulesets/{key}/items",
            "/api/v1/rulesets/{key}/items/{item_id}",
            "/api/v1/rulesets/{key}/deals",
        ] {
            assert!(first.contains(&format!("\"{path}\"")), "{path} is documented");
        }
    }

    fn document() -> serde_json::Value {
        serde_json::to_value(ApiDoc::openapi()).unwrap()
    }

    #[test]
    fn the_stats_of_a_variant_label_are_an_enum_of_exactly_the_named_stats() {
        let doc = document();
        let schemas = &doc["components"]["schemas"];
        let named: Vec<&str> = rauction_domain::Stat::ALL.iter().map(|stat| stat.key()).collect();

        let listed: Vec<&str> = schemas["StatDto"]["enum"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap())
            .collect();

        assert_eq!(listed, named, "the enum values are the domain stat names, in id order");
        assert_eq!(
            schemas["VariantLabelDto"]["properties"]["stats"]["items"]["$ref"],
            "#/components/schemas/StatDto",
            "the stats list refers to the enum"
        );
    }

    /// Every `(schema, fields)` pair: the fields are listed as required in the schema.
    fn assert_required(cases: &[(&str, Vec<&str>)]) {
        let doc = document();
        let schemas = &doc["components"]["schemas"];
        for (schema, fields) in cases {
            let required: Vec<&str> = schemas[schema]["required"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap())
                .collect();
            for field in fields {
                assert!(
                    required.contains(field),
                    "{schema}.{field} must be required: {required:?}"
                );
            }
        }
    }

    #[test]
    fn the_tooltip_fields_that_are_always_sent_are_required() {
        assert_required(&[
            (
                "ItemTooltipDto",
                vec![
                    "quality",
                    "icon_url",
                    "class_id",
                    "subclass_id",
                    "tooltip",
                    "source",
                    "fetched_at",
                ],
            ),
            (
                "TooltipDto",
                vec![
                    "binding",
                    "unique",
                    "slot",
                    "item_type",
                    "armor",
                    "block",
                    "damage",
                    "speed",
                    "dps",
                    "stats",
                    "effects",
                    "durability",
                    "requirements",
                    "sell_price",
                    "description",
                    "set",
                    "container",
                    "crafting_reagent",
                    "starts_quest",
                    "name_note",
                    "reagents",
                    "source",
                ],
            ),
            ("TooltipSetDto", vec!["name", "title", "items", "effects"]),
        ]);
    }

    #[test]
    fn nullable_fields_that_are_always_sent_are_required() {
        assert_required(&[
            (
                "ItemDto",
                vec![
                    "quality",
                    "class_id",
                    "subclass_id",
                    "icon_url",
                    "min_price",
                    "cheapest_variant_label",
                ],
            ),
            ("ItemDetailDto", vec!["quality", "class_id", "subclass_id", "icon_url", "min_price"]),
            ("VariantDto", vec!["min_price", "variant_label"]),
            ("ListingDto", vec!["bid"]),
            ("HistoryPointDto", vec!["estimated_sold"]),
            ("HealthDto", vec!["last_check_age_seconds", "last_scan_age_seconds"]),
            ("KindStatusDto", vec!["last_checked_at", "last_modified_at", "next_expected_at"]),
            ("RulesetDto", vec!["last_scan_at", "next_expected_at"]),
            ("DealDto", vec!["quality", "icon_url", "variant_label"]),
            ("VariantLabelDto", vec!["name", "level"]),
            ("ScanDto", vec!["source_modified_at", "error"]),
            ("MarketDto", vec!["ruleset", "faction"]),
            ("FactionFiguresDto", vec!["house_id", "min_price"]),
            ("FactionDetailDto", vec!["house_id", "min_price"]),
            (
                "RulesetItemDto",
                vec![
                    "quality",
                    "class_id",
                    "subclass_id",
                    "icon_url",
                    "lowest_price",
                    "spread",
                    "alliance",
                    "horde",
                    "neutral",
                ],
            ),
            (
                "RulesetItemDetailDto",
                vec!["quality", "lowest_price", "spread", "alliance", "horde", "neutral"],
            ),
        ]);
        let doc = document();
        let schemas = &doc["components"]["schemas"];
        let param = &schemas["ErrorBody"]["required"];
        assert!(
            !param.as_array().unwrap().iter().any(|v| v == "param"),
            "param is omitted when absent"
        );
    }

    fn parameter<'a>(doc: &'a serde_json::Value, path: &str, name: &str) -> &'a serde_json::Value {
        doc["paths"][path]["get"]["parameters"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == name)
            .unwrap_or_else(|| panic!("{path} has no parameter {name}"))
    }

    #[test]
    fn numeric_bounds_are_in_the_schema() {
        let doc = document();
        let items = "/api/v1/markets/{house_id}/items";
        let deals = "/api/v1/markets/{house_id}/deals";
        let ruleset_items = "/api/v1/rulesets/{key}/items";
        let ruleset_deals = "/api/v1/rulesets/{key}/deals";
        let bound =
            |path: &str, name: &str, key: &str| parameter(&doc, path, name)["schema"][key].as_i64();
        for path in [
            items,
            deals,
            ruleset_items,
            ruleset_deals,
            "/api/v1/markets",
            "/api/v1/rulesets",
            "/api/v1/markets/{house_id}/scans",
        ] {
            assert_eq!(bound(path, "page", "minimum"), Some(1), "{path} page");
            assert_eq!(bound(path, "size", "minimum"), Some(1), "{path} size");
            assert_eq!(bound(path, "size", "maximum"), Some(100), "{path} size");
        }
        for path in [deals, ruleset_deals] {
            for name in ["min_discount_bps", "max_share_bps"] {
                assert_eq!(
                    (bound(path, name, "minimum"), bound(path, name, "maximum")),
                    (Some(0), Some(10_000)),
                    "{path} {name}"
                );
            }
        }
        assert_eq!(
            (
                bound(ruleset_deals, "window_days", "minimum"),
                bound(ruleset_deals, "window_days", "maximum")
            ),
            (Some(1), Some(30)),
            "ruleset deals window"
        );
        assert_eq!(bound(ruleset_items, "price_min", "minimum"), Some(0), "ruleset price_min");
        assert_eq!(bound(ruleset_items, "level_min", "minimum"), Some(0), "ruleset level_min");
        assert_eq!(
            (bound(deals, "window_days", "minimum"), bound(deals, "window_days", "maximum")),
            (Some(1), Some(30))
        );
        assert_eq!(bound(deals, "min_days", "minimum"), Some(1), "min_days");
        assert_eq!(
            bound(deals, "min_sold_per_day", "maximum"),
            Some(1_000_000),
            "min_sold_per_day"
        );
        assert_eq!(bound(items, "level_min", "minimum"), Some(0), "level_min");
        assert_eq!(bound(items, "price_min", "minimum"), Some(0), "price_min");
    }

    #[test]
    fn every_operation_documents_its_error_responses_with_the_envelope() {
        let doc = document();
        for (path, item) in doc["paths"].as_object().unwrap() {
            let operation = &item["get"];
            let mut wanted = vec!["500"];
            if path == "/api/v1/health" {
                // The health endpoint answers 200 with the state in the body, never 400 or 503.
                for status in ["400", "503"] {
                    assert!(
                        operation["responses"].get(status).is_none(),
                        "health documents no {status}"
                    );
                }
            } else {
                wanted.extend(["400", "503"]);
            }
            if path.contains("{house_id}") || path.contains("{key}") {
                wanted.push("404");
            }
            for status in wanted {
                let schema =
                    &operation["responses"][status]["content"]["application/json"]["schema"];
                assert_eq!(schema["$ref"], "#/components/schemas/ErrorEnvelope", "{path} {status}");
            }
        }
    }

    #[test]
    fn the_ruleset_sorts_and_factions_are_enumerated() {
        let doc = document();
        let schemas = &doc["components"]["schemas"];
        let names = |schema: &str| -> Vec<String> {
            schemas[schema]["enum"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap().to_owned())
                .collect()
        };
        assert_eq!(names("FactionDto"), ["alliance", "horde", "neutral"], "factions");
        let sorts = names("RulesetSortColumn");
        for wanted in [
            "name",
            "price",
            "price_alliance",
            "price_horde",
            "price_neutral",
            "quantity",
            "sold_per_day",
            "spread",
        ] {
            assert!(sorts.iter().any(|s| s == wanted), "sort {wanted} in {sorts:?}");
        }
    }

    #[test]
    fn health_status_is_an_enum_and_the_request_id_header_is_documented() {
        let doc = document();
        let status = &doc["components"]["schemas"]["HealthStatus"]["enum"];
        assert_eq!(status, &serde_json::json!(["ok", "degraded"]), "status values");
        let header = &doc["paths"]["/api/v1/health"]["get"]["responses"]["200"]["headers"];
        assert!(header["x-request-id"].is_object(), "documented on the health response: {header}");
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
