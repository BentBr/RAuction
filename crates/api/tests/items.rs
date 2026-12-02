//! The item routes: list, detail, listings and history.
#![expect(
    clippy::arithmetic_side_effects,
    clippy::unwrap_used,
    reason = "helper fns outside #[test]: unwrap is the assertion; date arithmetic in fixtures cannot overflow"
)]

#[path = "../../persistence/tests/common/read_catalogue_fixtures.rs"]
mod catalogue_fixtures;
#[path = "../../persistence/tests/common/mod.rs"]
mod common;
#[path = "../../persistence/tests/common/read_daily_fixtures.rs"]
mod daily_fixtures;
#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
#[path = "../../persistence/tests/common/read_fixtures.rs"]
mod fixtures;
#[path = "support/http.rs"]
mod http;
#[path = "support/seed.rs"]
mod seed;
mod support;

use catalogue_fixtures::{catalogue_item, seed_catalogue, seed_classes};
use common::TestDb;
use daily_fixtures::{daily, today};
use fixtures::{HOUSE, items_snapshot};
use http::{fails, ok};
use rauction_api::AppState;
use rauction_domain::FixedClock;
use seed::add_markets;
use serde_json::Value;
use support::{app_state, fixed_clock};
use time::Duration;

const ITEMS: &str = "/api/v1/markets/1/items";

/// House 1 with: Iron Sword (1, EPIC weapon) in a plain variant at 5000 and variant `b:5`
/// at 9000, Healing Potion (2, COMMON consumable) at 100, item 3 with no catalogue entry
/// at 777, and Steel Axe (4) in the catalogue only.
async fn seeded(clock: &FixedClock) -> (TestDb, AppState) {
    let db = TestDb::new().await;
    add_markets(&db, &[(1, "Alliance"), (2, "Horde")]).await;
    seed_classes(&db).await;
    seed_catalogue(
        &db,
        &[
            catalogue_item(1, "Iron Sword", "EPIC", 2, 7, 20),
            catalogue_item(2, "Healing Potion", "COMMON", 0, 1, 5),
            catalogue_item(4, "Steel Axe", "RARE", 2, 8, 30),
        ],
    )
    .await;
    items_snapshot(
        &db,
        fixtures::t0(),
        &[(1, 1, "", 1, 5000), (2, 1, "b:5", 2, 9000), (3, 2, "", 10, 100), (4, 3, "", 1, 777)],
    )
    .await;
    let state = app_state(&db, clock);
    (db, state)
}

fn ids(body: &Value) -> Vec<i64> {
    body["data"].as_array().unwrap().iter().map(|row| row["item_id"].as_i64().unwrap()).collect()
}

#[actix_web::test]
async fn the_list_is_one_row_per_item_by_name_with_totals_over_all_variants() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    let body = ok(&state, ITEMS).await;

    assert_eq!(ids(&body), vec![2, 1, 3], "Healing Potion, Iron Sword, Item #3");
    let sword = &body["data"][1];
    assert_eq!(sword["name"], "Iron Sword");
    assert_eq!(sword["quality"], "EPIC");
    assert_eq!((&sword["class_id"], &sword["subclass_id"]), (&Value::from(2), &Value::from(7)));
    assert_eq!(sword["min_price"], 5000, "lowest price of the cheapest variant");
    assert_eq!(sword["quantity"], 3, "units over all variants");
    assert_eq!(sword["cheapest_variant"], "", "the plain variant is the cheapest");
    assert_eq!(sword["estimated_sold_per_day"], 0, "no complete day of data");
    assert_eq!(body["meta"], serde_json::json!({"page": 1, "size": 50, "total": 3}), "meta");
    db.teardown().await;
}

#[actix_web::test]
async fn an_item_without_a_catalogue_name_is_called_item_hash_id() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    let by_price = ok(&state, &format!("{ITEMS}?search=777&sort=price")).await;
    assert!(by_price["data"].as_array().unwrap().is_empty(), "search by price is not a thing");

    let by_name = ok(&state, &format!("{ITEMS}?search=Item%20%233")).await;
    let row = &by_name["data"][0];
    assert_eq!(row["name"], "Item #3", "placeholder name: {by_name}");
    assert!(row["quality"].is_null() && row["class_id"].is_null(), "no category: {row}");
    db.teardown().await;
}

#[actix_web::test]
async fn the_class_filter_returns_only_that_class() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    assert_eq!(ids(&ok(&state, &format!("{ITEMS}?class=2")).await), vec![1], "weapons");
    assert_eq!(ids(&ok(&state, &format!("{ITEMS}?class=0")).await), vec![2], "consumables");
    assert_eq!(
        ids(&ok(&state, &format!("{ITEMS}?class=2&subclass=8")).await),
        Vec::<i64>::new(),
        "the axe is unsold and listed_only is the default"
    );
    db.teardown().await;
}

#[actix_web::test]
async fn filters_and_sorting_reach_the_query() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    let all = format!("{ITEMS}?listed_only=false");
    assert_eq!(ids(&ok(&state, &all).await), vec![2, 1, 3, 4], "unsold items too");
    let axe = ok(&state, &format!("{all}&class=2&subclass=8")).await;
    assert!(axe["data"][0]["min_price"].is_null(), "unsold has no price: {axe}");
    assert_eq!(axe["data"][0]["quantity"], 0, "unsold has no quantity");
    assert_eq!(ids(&ok(&state, &format!("{ITEMS}?quality=epic")).await), vec![1], "quality");
    assert_eq!(
        ids(&ok(&state, &format!("{ITEMS}?level_min=10&level_max=25")).await),
        vec![1],
        "required level"
    );
    assert_eq!(
        ids(&ok(&state, &format!("{ITEMS}?price_min=200&price_max=6000")).await),
        vec![1, 3],
        "price in copper: Iron Sword at 5000 and item 3 at 777"
    );
    assert_eq!(
        ids(&ok(&state, &format!("{ITEMS}?sort=price&desc=true")).await),
        vec![1, 3, 2],
        "most expensive first"
    );
    assert_eq!(ids(&ok(&state, &format!("{ITEMS}?search=sword")).await), vec![1], "search");
    db.teardown().await;
}

#[actix_web::test]
async fn paging_reports_the_total_and_past_the_end_is_empty() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    let second = ok(&state, &format!("{ITEMS}?page=2&size=1")).await;
    assert_eq!(ids(&second), vec![1], "second row");
    assert_eq!(second["meta"], serde_json::json!({"page": 2, "size": 1, "total": 3}));
    let past = ok(&state, &format!("{ITEMS}?page=9&size=50")).await;
    assert!(past["data"].as_array().unwrap().is_empty(), "nothing there");
    assert_eq!(past["meta"]["total"], 3, "the total is still known");
    let widest = ok(&state, &format!("{ITEMS}?size=100")).await;
    assert_eq!(widest["meta"]["size"], 100, "100 is the largest size");
    db.teardown().await;
}

#[actix_web::test]
async fn invalid_query_values_are_400_with_the_error_shape() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    for (query, param) in [
        ("size=101", "size"),
        ("size=0", "size"),
        ("page=0", "page"),
        ("sort=bogus", "sort"),
        ("listed_only=maybe", "listed_only"),
        ("class=two", "class"),
        ("level_min=-1", "level_min"),
        ("price_min=9&price_max=1", "price_min"),
    ] {
        let body = fails(&state, &format!("{ITEMS}?{query}"), 400, "invalid_parameter").await;
        assert_eq!(body["error"]["param"], param, "{query}: {body}");
    }
    let long = format!("{ITEMS}?search={}", "x".repeat(201));
    let body = fails(&state, &long, 400, "invalid_parameter").await;
    assert_eq!(body["error"]["param"], "search", "a 201 character term: {body}");
    let huge = format!("{ITEMS}?search={}", "x".repeat(5000));
    fails(&state, &huge, 400, "invalid_parameter").await;
    ok(&state, &format!("{ITEMS}?search={}", "x".repeat(200))).await;
    fails(&state, "/api/v1/markets/one/items", 400, "invalid_parameter").await;
    db.teardown().await;
}

#[actix_web::test]
async fn an_unknown_market_is_404_on_every_market_route() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    for route in [
        "items",
        "items/1",
        "items/1/listings",
        "items/1/history",
        "items/1/sales",
        "deals",
        "scans",
    ] {
        let body = fails(&state, &format!("/api/v1/markets/99/{route}"), 404, "not_found").await;
        assert_eq!(body["error"]["message"], "market not found", "{route}");
    }
    db.teardown().await;
}

#[actix_web::test]
async fn the_detail_lists_the_variants_cheapest_first() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    let body = ok(&state, &format!("{ITEMS}/1")).await;

    let item = &body["data"];
    assert_eq!(
        (&item["name"], &item["quality"]),
        (&Value::from("Iron Sword"), &Value::from("EPIC"))
    );
    assert_eq!((&item["min_price"], &item["quantity"]), (&Value::from(5000), &Value::from(3)));
    let variants = item["variants"].as_array().unwrap();
    let summary: Vec<(&str, i64, i64)> = variants
        .iter()
        .map(|v| {
            (
                v["variant"].as_str().unwrap(),
                v["min_price"].as_i64().unwrap(),
                v["quantity"].as_i64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![("", 5000, 1), ("b:5", 9000, 2)],
        "cheapest first with their own figures"
    );
    db.teardown().await;
}

#[actix_web::test]
async fn the_detail_of_an_unknown_item_is_404_and_an_unsold_one_has_a_priceless_variant() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    let body = fails(&state, &format!("{ITEMS}/999"), 404, "not_found").await;
    assert_eq!(body["error"]["message"], "item not found");
    let axe = ok(&state, &format!("{ITEMS}/4")).await;
    assert_eq!(axe["data"]["name"], "Steel Axe");
    assert!(axe["data"]["min_price"].is_null(), "no price: {axe}");
    assert_eq!(axe["data"]["variants"].as_array().unwrap().len(), 1, "one priceless variant");
    let placeholder = ok(&state, &format!("{ITEMS}/3")).await;
    assert_eq!(placeholder["data"]["name"], "Item #3", "placeholder");
    db.teardown().await;
}

#[actix_web::test]
async fn detail_listings_and_history_agree_on_which_items_are_known() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;
    daily(&db, HOUSE, 7, "", today() - Duration::days(1), 100, 5).await;

    let detail = ok(&state, &format!("{ITEMS}/7")).await;
    assert_eq!(detail["data"]["name"], "Item #7", "known from a daily row: {detail}");
    assert_eq!(detail["data"]["estimated_sold_per_day"], 5, "item level figure");
    assert_eq!(detail["data"]["variants"][0]["estimated_sold_per_day"], 5, "variant figure");
    ok(&state, &format!("{ITEMS}/7/listings")).await;
    ok(&state, &format!("{ITEMS}/7/history")).await;
    for route in ["", "/listings", "/history"] {
        fails(&state, &format!("{ITEMS}/998{route}"), 404, "not_found").await;
    }
    db.teardown().await;
}

#[actix_web::test]
async fn sold_per_day_is_an_estimate_over_complete_days_for_the_item_and_per_variant() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;
    for back in 1..=4 {
        let day = today() - Duration::days(back);
        daily(&db, HOUSE, 1, "", day, 5000, 10).await;
        daily(&db, HOUSE, 1, "b:5", day, 9000, 4).await;
    }

    let list = ok(&state, &format!("{ITEMS}?class=2")).await;
    assert_eq!(list["data"][0]["estimated_sold_per_day"], 14, "(10 + 4) per day over the item");
    let detail = ok(&state, &format!("{ITEMS}/1")).await;
    assert_eq!(
        detail["data"]["estimated_sold_per_day"], 14,
        "the item-level figure of the list row"
    );
    let per_variant: Vec<i64> = detail["data"]["variants"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["estimated_sold_per_day"].as_i64().unwrap())
        .collect();
    assert_eq!(per_variant, vec![10, 4], "each variant on its own");
    db.teardown().await;
}

#[actix_web::test]
async fn listings_are_paged_by_variant_cheapest_first() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;
    let url = format!("{ITEMS}/1/listings");

    let plain = ok(&state, &url).await;
    assert_eq!(plain["data"][0]["unit_price"], 5000, "plain variant by default: {plain}");
    assert_eq!(plain["meta"]["total"], 1, "one plain listing");
    assert!(plain["data"][0]["bid"].is_null(), "no bid");
    assert_eq!(plain["data"][0]["time_left"], "LONG", "time left");
    assert_eq!(plain["data"][0]["first_seen_at"], "2026-11-30T10:00:00Z", "RFC 3339 UTC");

    let variant = ok(&state, &format!("{url}?variant=b%3A5&size=1")).await;
    assert_eq!(
        (&variant["data"][0]["unit_price"], &variant["data"][0]["quantity"]),
        (&Value::from(9000), &Value::from(2))
    );

    let none = ok(&state, &format!("{ITEMS}/4/listings")).await;
    assert_eq!(none["meta"]["total"], 0, "an item nobody lists: {none}");
    fails(&state, &format!("{url}?size=101"), 400, "invalid_parameter").await;
    fails(&state, &format!("{url}?variant={}", "b".repeat(201)), 400, "invalid_parameter").await;
    db.teardown().await;
}

#[actix_web::test]
async fn history_gives_points_per_scan_or_per_day_and_rejects_a_bad_range() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;
    items_snapshot(&db, fixtures::t0() + Duration::hours(1), &[(10, 1, "", 1, 4000)]).await;
    clock.set(fixtures::t0() + Duration::hours(2));
    let url = format!("{ITEMS}/1/history");

    let week = ok(&state, &url).await;
    let prices: Vec<i64> =
        week["data"].as_array().unwrap().iter().map(|p| p["min_price"].as_i64().unwrap()).collect();
    assert_eq!(prices, vec![5000, 4000], "oldest first, one point per scan: {week}");
    assert_eq!(week["data"][0]["at"], "2026-11-30T10:00:00Z", "the time of the scan");
    assert_eq!(
        week["data"][0],
        serde_json::json!({
            "at": "2026-11-30T10:00:00Z", "min_price": 5000, "median_price": 5000, "quantity": 1
        }),
        "a price point carries no sold figure"
    );
    assert_eq!(ok(&state, &format!("{url}?range=day")).await["data"], week["data"], "day");

    let all = ok(&state, &format!("{url}?range=all")).await;
    assert_eq!(all["data"].as_array().unwrap().len(), 1, "one point per day: {all}");
    assert_eq!(all["data"][0]["at"], "2026-11-30T00:00:00Z", "midnight UTC");
    let variant = ok(&state, &format!("{url}?variant=b%3A5")).await;
    assert_eq!(variant["data"][0]["min_price"], 9000, "variant history: {variant}");
    for range in ["bogus", "month", "quarter"] {
        let body = fails(&state, &format!("{url}?range={range}"), 400, "invalid_parameter").await;
        assert_eq!(body["error"]["param"], "range", "{range}: {body}");
    }
    db.teardown().await;
}

#[actix_web::test]
async fn control_characters_in_a_text_parameter_are_400_naming_it() {
    let (db, state) = seeded(&fixed_clock()).await;

    for (route, param) in [
        (format!("{ITEMS}?search=%00"), "search"),
        (format!("{ITEMS}?search=iron%0Asword"), "search"),
        (format!("{ITEMS}?quality=%00"), "quality"),
        (format!("{ITEMS}?quality=EP%09IC"), "quality"),
        (format!("{ITEMS}/1/listings?variant=%00"), "variant"),
        (format!("{ITEMS}/1/history?variant=b%3A5%00"), "variant"),
    ] {
        let body = fails(&state, &route, 400, "invalid_parameter").await;
        assert_eq!(body["error"]["param"], param, "{route}: {body}");
    }
    db.teardown().await;
}

#[actix_web::test]
async fn listings_and_history_of_an_unknown_item_are_404_but_an_empty_variant_or_range_is_200() {
    let (db, state) = seeded(&fixed_clock()).await;

    for route in ["listings", "history"] {
        let body = fails(&state, &format!("{ITEMS}/999/{route}"), 404, "not_found").await;
        assert_eq!(body["error"]["message"], "item not found", "{route}");
    }
    // Item 4 is in the catalogue only, item 1 has no `b:9` variant: both exist.
    let unsold = ok(&state, &format!("{ITEMS}/4/listings")).await;
    assert_eq!(
        (unsold["data"].as_array().unwrap().len(), &unsold["meta"]["total"]),
        (0, &0.into())
    );
    let no_variant = ok(&state, &format!("{ITEMS}/1/listings?variant=b%3A9")).await;
    assert_eq!(no_variant["meta"]["total"], 0, "no listing of that variant: {no_variant}");
    let history = ok(&state, &format!("{ITEMS}/1/history?variant=b%3A9&range=all")).await;
    assert_eq!(history["data"], serde_json::json!([]), "no points for that variant");
    db.teardown().await;
}
