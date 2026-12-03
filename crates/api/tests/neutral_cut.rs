//! Suggested buys subtract the auction house cut of the market's faction: the neutral house
//! takes a higher cut than Alliance and Horde.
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
#[expect(dead_code, reason = "this file uses part of the shared helper")]
#[path = "support/http.rs"]
mod http;
#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
#[path = "../../persistence/tests/common/read_ruleset_fixtures.rs"]
mod ruleset_fixtures;
mod support;

use std::collections::HashMap;

use common::TestDb;
use daily_fixtures::{daily, today};
use fixtures::{snapshot, t0};
use http::ok;
use rauction_api::AppState;
use rauction_config::DealSettings;
use rauction_domain::{HouseSet, SnapshotKind};
use ruleset_fixtures::{PVP, seed_rulesets};
use serde_json::Value;
use support::{app_state, fixed_clock};
use time::Duration;

const ALLIANCE: &str = "/api/v1/markets/110/deals";
const NEUTRAL: &str = "/api/v1/markets/116/deals";
/// Looser than the default 25 % so that the 900 listing of item 2 counts as cheap against the
/// 950 the usual price nets in a faction house, but not against the 850 of the neutral house.
const LOOSE: &str = "min_discount_bps=500";

/// Items 1 and 2 have 14 days at a median of 1000 and 50 sold a day in the Alliance and the
/// neutral house of `PvP`. Item 1 is listed at 600 x10, item 2 at 900 x4; nothing else is
/// listed, so the units are meant to sell at the usual price and only the cut differs.
async fn seeded() -> (TestDb, AppState) {
    let db = TestDb::new().await;
    seed_rulesets(&db).await;
    for house in [PVP[0], PVP[2]] {
        for back in 1..=14 {
            for item in [1, 2] {
                daily(&db, house, item, "", today() - Duration::days(back), 1000, 50).await;
            }
        }
        let rows = [(1, 1, "", 10, 600), (4, 2, "", 4, 900)];
        snapshot(&db, house, SnapshotKind::Items, t0(), &rows).await;
    }
    let sets = vec![HouseSet::new("pvp", 110, 113, 116), HouseSet::new("normal", 111, 114, 117)];
    let state = app_state(&db, &fixed_clock()).with_house_sets(sets);
    (db, state)
}

fn profits(body: &Value) -> Vec<(i64, i64)> {
    body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| (d["item_id"].as_i64().unwrap(), d["expected_profit"].as_i64().unwrap()))
        .collect()
}

#[actix_web::test]
async fn the_neutral_market_nets_less_for_the_same_listing_and_history() {
    let (db, state) = seeded().await;

    let alliance = ok(&state, ALLIANCE).await;
    let neutral = ok(&state, NEUTRAL).await;

    assert_eq!(profits(&alliance), [(1, 3500)], "10 x (1000 - 5 % - 600): {alliance}");
    assert_eq!(profits(&neutral), [(1, 2500)], "10 x (1000 - 15 % - 600): {neutral}");
    db.teardown().await;
}

#[actix_web::test]
async fn a_deal_that_pays_at_5_percent_but_not_at_15_percent_is_only_in_the_faction_market() {
    let (db, state) = seeded().await;

    let alliance = ok(&state, &format!("{ALLIANCE}?{LOOSE}")).await;
    let neutral = ok(&state, &format!("{NEUTRAL}?{LOOSE}")).await;

    assert_eq!(profits(&alliance), [(1, 3500), (2, 200)], "4 x (950 - 900): {alliance}");
    assert_eq!(profits(&neutral), [(1, 2500)], "850 is below the 900 price: {neutral}");
    let strict = ok(&state, ALLIANCE).await;
    assert_eq!(profits(&strict), [(1, 3500)], "at 25 % below 950 the 900 listing is not cheap");
    db.teardown().await;
}

#[actix_web::test]
async fn the_ruleset_route_uses_each_houses_own_cut() {
    let (db, state) = seeded().await;

    let body = ok(&state, &format!("/api/v1/rulesets/pvp/deals?{LOOSE}")).await;

    let rows: Vec<(&str, i64, i64)> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| {
            (
                d["faction"].as_str().unwrap(),
                d["item_id"].as_i64().unwrap(),
                d["expected_profit"].as_i64().unwrap(),
            )
        })
        .collect();
    assert_eq!(rows, [("alliance", 1, 3500), ("neutral", 1, 2500), ("alliance", 2, 200)], "{body}");
    db.teardown().await;
}

#[actix_web::test]
async fn results_of_the_two_cuts_are_cached_apart() {
    let (db, state) = seeded().await;

    let first = ok(&state, ALLIANCE).await;
    let second = ok(&state, NEUTRAL).await;
    let again = ok(&state, ALLIANCE).await;

    assert_eq!((profits(&first), profits(&second)), (vec![(1, 3500)], vec![(1, 2500)]), "cuts");
    assert_eq!(again, first, "the faction market keeps its own entry");
    assert_eq!(state.deal_cache.len(), 2, "one entry per market");
    db.teardown().await;
}

#[actix_web::test]
async fn the_neutral_cut_comes_from_its_own_setting() {
    let (db, mut state) = seeded().await;
    let map = HashMap::from([("AH_CUT_NEUTRAL_BPS".to_owned(), "0".to_owned())]);
    state.deals = DealSettings::from_map(&map).unwrap();

    let neutral = ok(&state, NEUTRAL).await;
    let alliance = ok(&state, ALLIANCE).await;

    assert_eq!(profits(&neutral), [(1, 4000)], "10 x (1000 - 600) without a cut: {neutral}");
    assert_eq!(profits(&alliance), [(1, 3500)], "the standard cut is unchanged: {alliance}");
    db.teardown().await;
}
