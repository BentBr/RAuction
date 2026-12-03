//! Suggested buys: the suggested price next to the usual price, and the deals of one item on
//! the market and the ruleset route.
#![expect(
    clippy::arithmetic_side_effects,
    clippy::unwrap_used,
    reason = "helper fns outside #[test]: unwrap is the assertion; date arithmetic in fixtures cannot overflow"
)]

#[path = "../../persistence/tests/common/mod.rs"]
mod common;
#[path = "../../persistence/tests/common/read_daily_fixtures.rs"]
mod daily_fixtures;
#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
#[path = "../../persistence/tests/common/read_fixtures.rs"]
mod fixtures;
#[path = "support/http.rs"]
mod http;
#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
#[path = "../../persistence/tests/common/read_ruleset_fixtures.rs"]
mod ruleset_fixtures;
mod support;

use common::TestDb;
use daily_fixtures::{daily, today};
use fixtures::{snapshot, t0};
use http::{fails, ok};
use rauction_api::AppState;
use rauction_domain::{HouseSet, SnapshotKind};
use ruleset_fixtures::{PVP, seed_rulesets};
use serde_json::{Value, json};
use support::{app_state, fixed_clock};
use time::Duration;

const MARKET: &str = "/api/v1/markets/110/deals";
const RULESET: &str = "/api/v1/rulesets/pvp/deals";

/// Every item and variant below has 14 days sold at a median of 1000, 50 units a day.
/// Alliance house: item 1 plain listed at 600 x10 and 900 x3 (the 900 listing stays, so the
/// units go for 899), item 1 "b:5" at 500 x10, item 2 at 600 x10, item 3 only at 990 (no
/// deal). Horde house: item 1 plain at 700 x10. The neutral house lists nothing.
async fn seeded() -> (TestDb, AppState) {
    let db = TestDb::new().await;
    seed_rulesets(&db).await;
    let history = [(PVP[0], 1, ""), (PVP[0], 1, "b:5"), (PVP[0], 2, ""), (PVP[0], 3, "")];
    for (house, item, variant) in history.into_iter().chain([(PVP[1], 1, "")]) {
        for back in 1..=14 {
            daily(&db, house, item, variant, today() - Duration::days(back), 1000, 50).await;
        }
    }
    let alliance = [
        (1, 1, "", 10, 600),
        (2, 1, "", 3, 900),
        (3, 1, "b:5", 10, 500),
        (4, 2, "", 10, 600),
        (5, 3, "", 10, 990),
    ];
    snapshot(&db, PVP[0], SnapshotKind::Items, t0(), &alliance).await;
    snapshot(&db, PVP[1], SnapshotKind::Items, t0(), &[(1, 1, "", 10, 700)]).await;
    let sets = vec![HouseSet::new("pvp", 110, 113, 116), HouseSet::new("normal", 111, 114, 117)];
    let state = app_state(&db, &fixed_clock()).with_house_sets(sets);
    (db, state)
}

/// `(house, item, variant, suggested price, expected profit)` per row; the house is 0 on the
/// market route, whose rows carry none.
fn rows(body: &Value) -> Vec<(i64, i64, &str, i64, i64)> {
    body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| {
            (
                d["house_id"].as_i64().unwrap_or(0),
                d["item_id"].as_i64().unwrap(),
                d["variant"].as_str().unwrap(),
                d["suggested_price"].as_i64().unwrap(),
                d["expected_profit"].as_i64().unwrap(),
            )
        })
        .collect()
}

#[actix_web::test]
async fn a_deal_carries_the_usual_price_and_the_suggested_price() {
    let (db, state) = seeded().await;

    let body = ok(&state, MARKET).await;

    assert_eq!(
        rows(&body),
        [(0, 1, "b:5", 1000, 4500), (0, 2, "", 1000, 3500), (0, 1, "", 899, 2550)],
        "10 x 950 - 5000; 10 x 950 - 6000; under the 900 listing 10 x 855 - 6000: {body}"
    );
    let capped = &body["data"][2];
    assert_eq!(
        (&capped["reference_price"], &capped["suggested_price"], &capped["buy_up_to"]),
        (&json!(1000), &json!(899), &json!(600)),
        "the usual price stays 1000"
    );
    db.teardown().await;
}

#[actix_web::test]
async fn item_id_keeps_the_deals_of_that_item_in_every_variant() {
    let (db, state) = seeded().await;

    let one = ok(&state, &format!("{MARKET}?item_id=1")).await;
    assert_eq!(
        rows(&one),
        [(0, 1, "b:5", 1000, 4500), (0, 1, "", 899, 2550)],
        "both variants: {one}"
    );
    assert_eq!(one["meta"], json!({"page": 1, "size": 50, "total": 2}), "the total is the item's");
    let two = ok(&state, &format!("{MARKET}?item_id=2")).await;
    assert_eq!(rows(&two), [(0, 2, "", 1000, 3500)], "{two}");
    let paged = ok(&state, &format!("{MARKET}?item_id=1&size=1&page=2")).await;
    assert_eq!(rows(&paged), [(0, 1, "", 899, 2550)], "the second variant: {paged}");
    assert_eq!(paged["meta"], json!({"page": 2, "size": 1, "total": 2}), "paging");
    assert!(one["settings"]["applied"].get("item_id").is_none(), "not a setting: {one}");
    db.teardown().await;
}

#[actix_web::test]
async fn an_item_without_a_deal_gives_an_empty_list() {
    let (db, state) = seeded().await;

    for (route, item) in [(MARKET, 3), (MARKET, 99_999), (RULESET, 3), (RULESET, 99_999)] {
        let body = ok(&state, &format!("{route}?item_id={item}")).await;
        assert_eq!(body["data"], json!([]), "{route} item {item}: {body}");
        assert_eq!(body["meta"]["total"], 0, "{route} item {item}");
    }
    db.teardown().await;
}

#[actix_web::test]
async fn the_ruleset_route_finds_the_item_in_every_requested_house() {
    let (db, state) = seeded().await;

    let all = ok(&state, &format!("{RULESET}?item_id=1")).await;
    assert_eq!(
        rows(&all),
        [(110, 1, "b:5", 1000, 4500), (110, 1, "", 899, 2550), (113, 1, "", 1000, 2500)],
        "the Alliance variants and the Horde listing (10 x 950 - 7000): {all}"
    );
    assert_eq!(all["meta"]["total"], 3, "total");
    let horde = ok(&state, &format!("{RULESET}?item_id=1&faction=horde")).await;
    assert_eq!(rows(&horde), [(113, 1, "", 1000, 2500)], "one house: {horde}");
    let other = ok(&state, &format!("{RULESET}?item_id=2")).await;
    assert_eq!(rows(&other), [(110, 2, "", 1000, 3500)], "item 2 is a deal in one house: {other}");
    let unfiltered = ok(&state, RULESET).await;
    assert_eq!(unfiltered["meta"]["total"], 4, "without the item every deal is listed");
    db.teardown().await;
}

#[actix_web::test]
async fn a_bad_item_id_is_a_400_naming_the_parameter_on_both_routes() {
    let (db, state) = seeded().await;

    for route in [MARKET, RULESET] {
        for value in ["0", "-1", "abc", "1.5", "2147483648"] {
            let uri = format!("{route}?item_id={value}");
            let body = fails(&state, &uri, 400, "invalid_parameter").await;
            assert_eq!(body["error"]["param"], "item_id", "{uri}: {body}");
        }
    }
    db.teardown().await;
}

#[actix_web::test]
async fn looking_an_item_up_reuses_the_cached_candidates_of_the_market() {
    let (db, state) = seeded().await;
    assert_eq!(ok(&state, MARKET).await["meta"]["total"], 3, "scored on the first request");

    for item in [1, 2, 3] {
        ok(&state, &format!("{MARKET}?item_id={item}")).await;
        assert_eq!(state.deal_cache.len(), 1, "item {item} adds no entry");
    }
    db.teardown().await;
}
