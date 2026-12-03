//! Suggested buys: scoring, parameters, paging and the cache.
#![expect(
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
#[path = "support/seed.rs"]
mod seed;
mod support;

use catalogue_fixtures::{catalogue_item, seed_catalogue, seed_classes};
use common::TestDb;
use daily_fixtures::{daily, today};
use fixtures::{HOUSE, items_snapshot, t0};
use http::{fails, ok};
use rauction_api::AppState;
use rauction_domain::FixedClock;
use reset_fixtures::clear_daily;
use seed::add_markets;
use support::{app_state, fixed_clock};
use time::Duration;

const DEALS: &str = "/api/v1/markets/1/deals";

/// Item 1 (Iron Sword): 14 complete days sold at a median of 1000, 50 a day, listed at
/// 600 x10, 700 x10 and 760 x5: its 10 units are meant to be listed at 699, under the 700
/// listing that stays. Item 2 (no catalogue name): the same history, listed at 700 x4 and
/// nowhere else, so its units sell at the usual 1000 for the larger profit.
async fn seeded(clock: &FixedClock) -> (TestDb, AppState) {
    let db = TestDb::new().await;
    add_markets(&db, &[(1, "Alliance")]).await;
    seed_classes(&db).await;
    seed_catalogue(&db, &[catalogue_item(1, "Iron Sword", "EPIC", 2, 7, 20)]).await;
    for back in 1..=14 {
        daily(&db, HOUSE, 1, "", today() - Duration::days(back), 1000, 50).await;
        daily(&db, HOUSE, 2, "", today() - Duration::days(back), 1000, 50).await;
    }
    items_snapshot(
        &db,
        t0(),
        &[(1, 1, "", 10, 600), (2, 1, "", 10, 700), (3, 1, "", 5, 760), (4, 2, "", 4, 700)],
    )
    .await;
    let state = app_state(&db, clock);
    (db, state)
}

#[actix_web::test]
async fn the_example_market_suggests_ten_units_listed_under_the_listing_that_stays() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    let body = ok(&state, &format!("{DEALS}?size=1&page=2")).await;

    let deal = &body["data"][0];
    assert_eq!(deal["item_id"], 1, "{body}");
    assert_eq!(deal["name"], "Iron Sword");
    assert_eq!(deal["quality"], "EPIC");
    assert_eq!(deal["variant"], "", "plain item");
    assert_eq!(deal["quantity"], 10, "capped at 20 % of 50 a day");
    assert_eq!(deal["suggested_price"], 699, "one copper under the 700 listing");
    assert_eq!(deal["expected_profit"], 650, "10 x (699 - 34 - 600) = 10 x 665 - 6000");
    assert_eq!(
        (&deal["net_price"], &deal["cut"], &deal["discount_bps"], &deal["deposit"]),
        (&665.into(), &340.into(), &3684.into(), &serde_json::Value::Null),
        "the cut of 699 is floor(34.95) a unit; 600 is 36.84 % below 950; no tooltip stored"
    );
    assert_eq!((&deal["buy_up_to"], &deal["cost"]), (&600.into(), &6000.into()));
    assert_eq!(
        (&deal["reference_price"], &deal["estimated_sold_per_day"]),
        (&1000.into(), &50.into())
    );
    assert_eq!(deal["days"], 14, "days of data");
    assert_eq!(body["meta"], serde_json::json!({"page": 2, "size": 1, "total": 2}), "meta");
    db.teardown().await;
}

#[actix_web::test]
async fn deals_are_ranked_by_profit_and_an_unknown_item_is_called_item_hash_id() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    let body = ok(&state, DEALS).await;

    let rows = body["data"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "both items: {body}");
    assert_eq!(
        (&rows[0]["item_id"], &rows[1]["item_id"]),
        (&2.into(), &1.into()),
        "most profitable first"
    );
    assert_eq!(rows[0]["name"], "Item #2", "no catalogue entry");
    assert_eq!(rows[0]["expected_profit"], 1000, "4 x (950 - 700)");
    assert_eq!(
        (&rows[0]["suggested_price"], &rows[0]["reference_price"]),
        (&1000.into(), &1000.into()),
        "nothing else is listed: the usual price"
    );
    let second_page = ok(&state, &format!("{DEALS}?page=2&size=1")).await;
    assert_eq!(second_page["data"][0]["item_id"], 1, "paging: {second_page}");
    let past = ok(&state, &format!("{DEALS}?page=3&size=1")).await;
    assert!(past["data"].as_array().unwrap().is_empty(), "past the end");
    assert_eq!(past["meta"]["total"], 2, "total");
    db.teardown().await;
}

#[actix_web::test]
async fn the_thresholds_can_be_overridden_per_request() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    let stricter = ok(&state, &format!("{DEALS}?min_discount_bps=5000")).await;
    assert_eq!(stricter["meta"]["total"], 0, "nothing is 50 % under the reference: {stricter}");
    let busier = ok(&state, &format!("{DEALS}?min_sold_per_day=60")).await;
    assert_eq!(busier["meta"]["total"], 0, "50 a day is below 60");
    ok(&state, &format!("{DEALS}?min_sold_per_day=1000000")).await;
    let wider = ok(&state, &format!("{DEALS}?max_share_bps=10000&min_days=1&window_days=30")).await;
    let top = &wider["data"][0];
    assert_eq!(
        (&top["quantity"], &top["suggested_price"], &top["expected_profit"]),
        (&20.into(), &759.into(), &1440.into()),
        "20 units up to 700, listed under the 760 listing: 20 x 722 - 13000: {wider}"
    );
    assert_eq!(top["days"], 14, "30 day window, 14 days of data");
    db.teardown().await;
}

#[actix_web::test]
async fn invalid_parameters_are_400_and_an_unknown_market_is_404() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    for (query, param) in [
        ("min_discount_bps=10001", "min_discount_bps"),
        ("max_share_bps=10001", "max_share_bps"),
        ("window_days=31", "window_days"),
        ("window_days=0", "window_days"),
        ("min_days=0", "min_days"),
        ("min_sold_per_day=-1", "min_sold_per_day"),
        ("min_sold_per_day=1000001", "min_sold_per_day"),
        ("window_days=abc", "window_days"),
        ("page=0", "page"),
        ("size=101", "size"),
    ] {
        let body = fails(&state, &format!("{DEALS}?{query}"), 400, "invalid_parameter").await;
        assert_eq!(body["error"]["param"], param, "{query}: {body}");
    }
    fails(&state, "/api/v1/markets/99/deals", 404, "not_found").await;
    db.teardown().await;
}

#[actix_web::test]
async fn too_little_history_gives_an_empty_list() {
    let db = TestDb::new().await;
    add_markets(&db, &[(1, "Alliance")]).await;
    items_snapshot(&db, t0(), &[(1, 1, "", 10, 600)]).await;
    let state = app_state(&db, &fixed_clock());

    let body = ok(&state, DEALS).await;

    assert_eq!(body["data"], serde_json::json!([]), "no history yet");
    assert_eq!(body["meta"]["total"], 0, "total");
    db.teardown().await;
}

#[actix_web::test]
async fn an_identical_request_is_served_from_the_cache_until_a_new_scan_arrives() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;
    let first = ok(&state, DEALS).await;
    assert_eq!(first["meta"]["total"], 2, "scored on the first request");

    // Without history a fresh query would find nothing, so a result here came from memory.
    clear_daily(&db).await;
    let second = ok(&state, DEALS).await;
    assert_eq!(second, first, "the second identical request does not query again");
    assert_eq!(state.deal_cache.len(), 1, "one entry");
    let other = ok(&state, &format!("{DEALS}?min_discount_bps=0")).await;
    assert_eq!(other["meta"]["total"], 0, "another query is a separate entry");
    assert_eq!(state.deal_cache.len(), 2, "two entries");

    items_snapshot(&db, t0() + Duration::minutes(30), &[(1, 1, "", 10, 600)]).await;
    let after_scan = ok(&state, DEALS).await;
    assert_eq!(after_scan["meta"]["total"], 0, "a new scan invalidates the entry: {after_scan}");
    db.teardown().await;
}

#[actix_web::test]
async fn a_cached_entry_expires_after_five_minutes() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;
    assert_eq!(ok(&state, DEALS).await["meta"]["total"], 2, "scored");
    clear_daily(&db).await;

    clock.set(t0() + Duration::seconds(299));
    assert_eq!(ok(&state, DEALS).await["meta"]["total"], 2, "still cached after 299 seconds");
    clock.set(t0() + Duration::minutes(5));
    assert_eq!(ok(&state, DEALS).await["meta"]["total"], 0, "scored again after 5 minutes");
    db.teardown().await;
}
