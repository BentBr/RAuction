//! The optional filters of the suggested buys: category, sold per day, price per unit and the
//! most to spend on one deal.
#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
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
#[path = "../../persistence/tests/common/read_reset_fixtures.rs"]
mod reset_fixtures;
#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
#[path = "../../persistence/tests/common/read_ruleset_fixtures.rs"]
mod ruleset_fixtures;
#[path = "support/seed.rs"]
mod seed;
mod support;

use catalogue_fixtures::{catalogue_item, seed_catalogue, seed_classes};
use common::TestDb;
use daily_fixtures::{daily, today};
use fixtures::{HOUSE, items_snapshot, snapshot, t0};
use http::{fails, ok};
use rauction_api::AppState;
use rauction_domain::{FixedClock, HouseSet, SnapshotKind};
use ruleset_fixtures::{PVP, seed_rulesets};
use seed::add_markets;
use serde_json::Value;
use support::{app_state, fixed_clock};
use time::Duration;

const DEALS: &str = "/api/v1/markets/1/deals";

/// Three items with 14 days of history at a reference price of 1000 and a cap of 20 % of the
/// daily sales:
/// - 1 Iron Sword (class 2, subclass 7): 50 a day, 10 at 600, 10 at 700, 5 at 760; buys 10
///   units at 600 for 6000, listed at 699 under the 700 listing that stays, profit 640
/// - 2 Bronze Axe (2, 8): 30 a day, 4 at 700; buys 4 for 2800, profit 1000
/// - 3 Healing Potion (0, 1): 100 a day, 30 at 500; buys 20 for 10000, profit 9000
async fn seeded(clock: &FixedClock) -> (TestDb, AppState) {
    let db = TestDb::new().await;
    add_markets(&db, &[(1, "Alliance")]).await;
    seed_classes(&db).await;
    seed_catalogue(
        &db,
        &[
            catalogue_item(1, "Iron Sword", "EPIC", 2, 7, 20),
            catalogue_item(2, "Bronze Axe", "COMMON", 2, 8, 30),
            catalogue_item(3, "Healing Potion", "COMMON", 0, 1, 1),
        ],
    )
    .await;
    for back in 1..=14 {
        for (item, sold) in [(1, 50), (2, 30), (3, 100)] {
            daily(&db, HOUSE, item, "", today() - Duration::days(back), 1000, sold).await;
        }
    }
    items_snapshot(
        &db,
        t0(),
        &[
            (1, 1, "", 10, 600),
            (2, 1, "", 10, 700),
            (3, 1, "", 5, 760),
            (4, 2, "", 4, 700),
            (5, 3, "", 30, 500),
        ],
    )
    .await;
    let state = app_state(&db, clock);
    (db, state)
}

fn ids(body: &Value) -> Vec<i64> {
    body["data"].as_array().unwrap().iter().map(|r| r["item_id"].as_i64().unwrap()).collect()
}

fn uri(query: &str) -> String {
    format!("{DEALS}?{query}")
}

#[actix_web::test]
async fn without_filters_every_deal_is_listed_and_none_is_capped() {
    let (db, state) = seeded(&fixed_clock()).await;

    let body = ok(&state, DEALS).await;

    assert_eq!(ids(&body), vec![3, 2, 1], "ranked by profit: 9000, 1000, 640");
    assert!(body["data"].as_array().unwrap().iter().all(|r| r["capped_by_cost"] == false));
    db.teardown().await;
}

#[actix_web::test]
async fn a_class_keeps_the_deals_of_its_items_and_a_subclass_narrows_it() {
    let (db, state) = seeded(&fixed_clock()).await;

    assert_eq!(ids(&ok(&state, &uri("class=2")).await), vec![2, 1], "weapons");
    assert_eq!(ids(&ok(&state, &uri("class=0")).await), vec![3], "consumables");
    assert_eq!(ids(&ok(&state, &uri("class=2&subclass=8")).await), vec![2], "axes");
    assert!(
        ids(&ok(&state, &uri("class=2&subclass=1")).await).is_empty(),
        "no such subclass in class 2"
    );
    assert!(ids(&ok(&state, &uri("class=9")).await).is_empty(), "a class without deals");
    db.teardown().await;
}

#[actix_web::test]
async fn max_sold_per_day_is_inclusive_and_works_with_the_minimum() {
    let (db, state) = seeded(&fixed_clock()).await;

    assert_eq!(ids(&ok(&state, &uri("max_sold_per_day=50")).await), vec![2, 1], "100 a day is out");
    assert_eq!(ids(&ok(&state, &uri("max_sold_per_day=49")).await), vec![2]);
    assert_eq!(ids(&ok(&state, &uri("min_sold_per_day=40&max_sold_per_day=50")).await), vec![1]);
    assert_eq!(
        ids(&ok(&state, &uri("min_sold_per_day=50&max_sold_per_day=50")).await),
        vec![1],
        "equal"
    );
    assert_eq!(
        ids(&ok(&state, &uri("max_sold_per_day=20")).await),
        Vec::<i64>::new(),
        "nothing sells 20"
    );
    db.teardown().await;
}

#[actix_web::test]
async fn price_bounds_apply_to_the_price_to_pay_inclusively() {
    let (db, state) = seeded(&fixed_clock()).await;

    assert_eq!(ids(&ok(&state, &uri("price_min=600")).await), vec![2, 1], "buy up to 700 and 600");
    assert_eq!(ids(&ok(&state, &uri("price_max=600")).await), vec![3, 1], "buy up to 500 and 600");
    assert_eq!(ids(&ok(&state, &uri("price_min=600&price_max=600")).await), vec![1]);
    assert_eq!(ids(&ok(&state, &uri("price_min=0&price_max=499")).await), Vec::<i64>::new());
    db.teardown().await;
}

#[actix_web::test]
async fn a_maximum_cost_reduces_the_quantity_and_recomputes_cost_and_profit() {
    let (db, state) = seeded(&fixed_clock()).await;

    let body = ok(&state, &format!("{DEALS}?max_cost=5000")).await;

    let rows = body["data"].as_array().unwrap();
    let figures: Vec<_> = rows
        .iter()
        .map(|r| {
            (
                r["item_id"].as_i64().unwrap(),
                r["quantity"].as_i64().unwrap(),
                r["cost"].as_i64().unwrap(),
                r["expected_profit"].as_i64().unwrap(),
                r["capped_by_cost"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        figures,
        vec![(3, 10, 5000, 4500, true), (2, 4, 2800, 1000, false), (1, 8, 4800, 520, true)],
        "10 x 500, the axes untouched and 8 x 600 listed at 699 (8 x 665 - 4800): {body}"
    );
    assert_eq!(body["meta"]["total"], 3, "total");
    db.teardown().await;
}

#[actix_web::test]
async fn a_cost_cap_drops_deals_of_which_not_one_unit_fits_and_keeps_exact_fits() {
    let (db, state) = seeded(&fixed_clock()).await;

    assert_eq!(ids(&ok(&state, &uri("max_cost=699")).await), vec![3, 1], "no axe at 700");
    assert_eq!(ids(&ok(&state, &uri("max_cost=499")).await), Vec::<i64>::new(), "nothing at 500");
    let exact = ok(&state, &format!("{DEALS}?max_cost=10000&class=0")).await;
    assert_eq!(exact["data"][0]["capped_by_cost"], false, "20 x 500 is exactly 10000: {exact}");
    assert_eq!(exact["data"][0]["quantity"], 20);
    db.teardown().await;
}

#[actix_web::test]
async fn filters_combine_and_the_total_and_paging_count_the_filtered_deals() {
    let (db, state) = seeded(&fixed_clock()).await;

    assert_eq!(ids(&ok(&state, &uri("class=2&max_sold_per_day=40&price_min=700")).await), vec![2]);
    let second = ok(&state, &format!("{DEALS}?class=2&size=1&page=2")).await;
    assert_eq!(ids(&second), vec![1], "the second weapon: {second}");
    assert_eq!(second["meta"]["total"], 2, "the total counts the weapons only");
    let past = ok(&state, &format!("{DEALS}?class=2&size=1&page=3")).await;
    assert!(ids(&past).is_empty());
    assert_eq!(past["meta"]["total"], 2);
    db.teardown().await;
}

#[actix_web::test]
async fn invalid_filters_are_400_naming_the_parameter() {
    let (db, state) = seeded(&fixed_clock()).await;

    for (query, param) in [
        ("subclass=7", "subclass"),
        ("class=abc", "class"),
        ("subclass=x&class=2", "subclass"),
        ("max_sold_per_day=1000001", "max_sold_per_day"),
        ("max_sold_per_day=-1", "max_sold_per_day"),
        ("max_sold_per_day=19", "max_sold_per_day"),
        ("min_sold_per_day=30&max_sold_per_day=29", "max_sold_per_day"),
        ("price_min=-1", "price_min"),
        ("price_max=-1", "price_max"),
        ("price_min=5&price_max=4", "price_max"),
        ("price_min=1.5", "price_min"),
        ("max_cost=0", "max_cost"),
        ("max_cost=-1", "max_cost"),
        ("max_cost=abc", "max_cost"),
    ] {
        let body = fails(&state, &format!("{DEALS}?{query}"), 400, "invalid_parameter").await;
        assert_eq!(body["error"]["param"], param, "{query}: {body}");
    }
    db.teardown().await;
}

#[actix_web::test]
async fn the_post_filters_reuse_the_cached_candidates_and_the_category_does_not() {
    let (db, state) = seeded(&fixed_clock()).await;
    assert_eq!(ids(&ok(&state, DEALS).await), vec![3, 2, 1], "scored on the first request");
    // Without history a fresh candidate query finds nothing, so a result here came from memory.
    reset_fixtures::clear_daily(&db).await;

    for query in [
        "max_cost=5000",
        "max_cost=3000",
        "max_sold_per_day=60",
        "max_sold_per_day=70",
        "price_min=1",
        "price_min=2",
        "price_max=900",
        "price_max=901",
        "max_share_bps=10000",
    ] {
        let body = ok(&state, &uri(query)).await;
        assert!(!ids(&body).is_empty(), "{query}: the candidates are reused: {body}");
        assert_eq!(state.deal_cache.len(), 1, "{query}");
    }
    assert!(ids(&ok(&state, &uri("class=2")).await).is_empty(), "a category queries again");
    assert_eq!(state.deal_cache.len(), 2);
    assert!(ids(&ok(&state, &uri("class=2&subclass=7")).await).is_empty());
    assert_eq!(state.deal_cache.len(), 3, "and so does a subclass");
    db.teardown().await;
}

#[actix_web::test]
async fn the_ruleset_deals_take_the_same_filters_across_its_houses() {
    let db = TestDb::new().await;
    seed_rulesets(&db).await;
    seed_classes(&db).await;
    seed_catalogue(
        &db,
        &[
            catalogue_item(1, "Iron Sword", "EPIC", 2, 7, 20),
            catalogue_item(3, "Healing Potion", "COMMON", 0, 1, 1),
        ],
    )
    .await;
    for back in 1..=14 {
        for (house, item) in [(PVP[0], 1), (PVP[1], 3)] {
            daily(&db, house, item, "", today() - Duration::days(back), 1000, 50).await;
        }
    }
    let items = SnapshotKind::Items;
    snapshot(&db, PVP[0], items, t0(), &[(1, 1, "", 10, 600)]).await;
    snapshot(&db, PVP[1], items, t0(), &[(2, 3, "", 10, 500)]).await;
    let state =
        app_state(&db, &fixed_clock()).with_house_sets(vec![HouseSet::new("pvp", 110, 113, 116)]);
    let uri = |query: &str| format!("/api/v1/rulesets/pvp/deals?{query}");

    assert_eq!(ids(&ok(&state, &uri("")).await), vec![3, 1], "both houses");
    assert_eq!(ids(&ok(&state, &uri("class=2")).await), vec![1], "the sword only");
    assert_eq!(ids(&ok(&state, &uri("class=0&subclass=1")).await), vec![3]);
    assert_eq!(ids(&ok(&state, &uri("price_min=550")).await), vec![1]);
    assert_eq!(ids(&ok(&state, &uri("max_sold_per_day=49")).await), Vec::<i64>::new());
    let capped = ok(&state, &uri("max_cost=3000")).await;
    let figures: Vec<_> = capped["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["item_id"].as_i64().unwrap(),
                r["quantity"].as_i64().unwrap(),
                r["capped_by_cost"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(figures, vec![(3, 6, true), (1, 5, true)], "6 x 500 and 5 x 600: {capped}");
    assert_eq!(capped["meta"]["total"], 2, "total");
    let body = fails(&state, &uri("subclass=7"), 400, "invalid_parameter").await;
    assert_eq!(body["error"]["param"], "subclass");
    db.teardown().await;
}
