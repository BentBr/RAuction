//! The auction house fees in the API: the cut, net price, discount and deposit of a
//! suggested buy, and the fees of selling one unit on the item page.
#![expect(
    clippy::arithmetic_side_effects,
    clippy::unwrap_used,
    reason = "helper fns outside #[test]: unwrap is the assertion; date arithmetic in fixtures cannot overflow"
)]

#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
#[path = "../../persistence/tests/common/read_catalogue_fixtures.rs"]
mod catalogue_fixtures;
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
#[path = "../../persistence/tests/common/vendor_price_fixtures.rs"]
mod vendor_price_fixtures;

use std::collections::HashMap;

use catalogue_fixtures::{catalogue_item, seed_catalogue};
use common::TestDb;
use daily_fixtures::{daily, today};
use fixtures::{snapshot, t0};
use http::ok;
use rauction_api::AppState;
use rauction_config::DealSettings;
use rauction_domain::{HouseSet, SnapshotKind};
use ruleset_fixtures::{PVP, seed_rulesets};
use serde_json::{Value, json};
use support::{app_state, fixed_clock};
use time::Duration;
use vendor_price_fixtures::tooltip_with_sell_price;

const ALLIANCE: &str = "/api/v1/markets/110/deals";
const NEUTRAL: &str = "/api/v1/markets/116/deals";

/// Items 1 to 3 sold at 1000, 50 a day, for 14 days in the Alliance and the neutral house of
/// `PvP`. Each house lists 10 units of each at 600 and one unit of item 1 at 800, so item 1
/// is meant to be listed at 799 and the others at the usual 1000. A vendor pays 25 for item
/// 1 and nothing for item 2; item 3 has no tooltip. The Alliance house also lists item 4 at
/// 714 and item 5 at 638, the Horde house lists nothing.
async fn seeded() -> (TestDb, AppState) {
    let db = TestDb::new().await;
    seed_rulesets(&db).await;
    let items: Vec<_> = (1..=5).map(|id| catalogue_item(id, "Item", "COMMON", 0, 1, 1)).collect();
    seed_catalogue(&db, &items).await;
    tooltip_with_sell_price(&db, 1, Some(25)).await;
    tooltip_with_sell_price(&db, 2, None).await;
    for house in [PVP[0], PVP[2]] {
        for back in 1..=14 {
            for item in 1..=5 {
                daily(&db, house, item, "", today() - Duration::days(back), 1000, 50).await;
            }
        }
    }
    let shared =
        [(1, 1, "", 10, 600), (2, 1, "", 1, 800), (3, 2, "", 10, 600), (4, 3, "", 10, 600)];
    let mut alliance = shared.to_vec();
    alliance.extend([(5, 4, "", 10, 714), (6, 5, "", 10, 638)]);
    snapshot(&db, PVP[0], SnapshotKind::Items, t0(), &alliance).await;
    let mut neutral = shared.to_vec();
    neutral.extend([(5, 4, "", 10, 639), (6, 5, "", 10, 638)]);
    snapshot(&db, PVP[2], SnapshotKind::Items, t0(), &neutral).await;
    let sets = vec![HouseSet::new("pvp", 110, 113, 116)];
    let state = app_state(&db, &fixed_clock()).with_house_sets(sets);
    (db, state)
}

/// The deal of `item`, `null` when it has none.
fn deal_of(body: &Value, item: i64) -> &Value {
    body["data"]
        .as_array()
        .and_then(|rows| rows.iter().find(|d| d["item_id"] == item))
        .unwrap_or(&Value::Null)
}

/// `(suggested_price, net_price, cut, discount_bps, deposit, expected_profit)`.
fn fees_of(body: &Value, item: i64) -> Value {
    let d = deal_of(body, item);
    json!([
        d["suggested_price"],
        d["net_price"],
        d["cut"],
        d["discount_bps"],
        d["deposit"],
        d["expected_profit"]
    ])
}

#[actix_web::test]
async fn a_deal_reports_its_net_price_cut_discount_and_deposit() {
    let (db, state) = seeded().await;

    let body = ok(&state, ALLIANCE).await;

    assert_eq!(
        fees_of(&body, 1),
        json!([799, 760, 390, 3684, 50, 1600]),
        "799 keeps floor(39.95) a unit: net 760, 390 for 10; 600 is 36.84 % below the net 950; \
         the deposit is 20 % of 10 x 25 and is not subtracted: 10 x 760 - 6000: {body}"
    );
    assert_eq!(
        fees_of(&body, 2),
        json!([1000, 950, 500, 3684, 1, 3500]),
        "vendors do not buy item 2: the deposit is the minimum of one copper"
    );
    assert_eq!(
        fees_of(&body, 3),
        json!([1000, 950, 500, 3684, null, 3500]),
        "no tooltip: the deposit is not known and sent as null"
    );
    db.teardown().await;
}

#[actix_web::test]
async fn the_neutral_house_has_its_own_cut_deposit_rate_and_threshold() {
    let (db, state) = seeded().await;

    let body = ok(&state, NEUTRAL).await;

    assert_eq!(
        fees_of(&body, 1),
        json!([799, 680, 1190, 2941, 250, 800]),
        "799 keeps floor(119.85) a unit; 600 is 29.41 % below the net 850; 100 % of 10 x 25"
    );
    db.teardown().await;
}

fn items_with_a_deal(body: &Value) -> Vec<i64> {
    let mut items: Vec<i64> =
        body["data"].as_array().unwrap().iter().map(|d| d["item_id"].as_i64().unwrap()).collect();
    items.sort_unstable();
    items
}

#[actix_web::test]
async fn a_listing_is_cheap_against_the_usual_price_after_the_houses_cut() {
    let (db, state) = seeded().await;

    let alliance = ok(&state, ALLIANCE).await;
    let neutral = ok(&state, NEUTRAL).await;
    let ruleset = ok(&state, "/api/v1/rulesets/pvp/deals").await;

    assert_eq!(
        items_with_a_deal(&alliance),
        [1, 2, 3, 5],
        "5 %: the threshold is 713, so 638 is cheap and 714 is not: {alliance}"
    );
    assert_eq!(
        items_with_a_deal(&neutral),
        [1, 2, 3, 5],
        "15 %: the threshold is 638, so 638 is cheap and 639 is not: {neutral}"
    );
    let rows: Vec<(&str, i64, i64)> = ruleset["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["item_id"] == 5)
        .map(|d| {
            (
                d["faction"].as_str().unwrap(),
                d["discount_bps"].as_i64().unwrap(),
                d["net_price"].as_i64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [("alliance", 3284, 950), ("neutral", 2494, 850)],
        "the ruleset route scores each house with its own cut: {ruleset}"
    );
    db.teardown().await;
}

#[actix_web::test]
async fn the_deposit_rates_come_from_their_own_settings() {
    let (db, mut state) = seeded().await;
    let map = HashMap::from([
        ("AH_DEPOSIT_BPS".to_owned(), "6000".to_owned()),
        ("AH_DEPOSIT_NEUTRAL_BPS".to_owned(), "30000".to_owned()),
    ]);
    state.deals = DealSettings::from_map(&map).unwrap();

    let alliance = ok(&state, ALLIANCE).await;
    let neutral = ok(&state, NEUTRAL).await;

    assert_eq!(deal_of(&alliance, 1)["deposit"], 150, "60 % of 10 x 25: {alliance}");
    assert_eq!(deal_of(&neutral, 1)["deposit"], 750, "300 % of 10 x 25: {neutral}");
    assert_eq!(deal_of(&neutral, 2)["deposit"], 1, "the minimum at any rate");
    db.teardown().await;
}

#[actix_web::test]
async fn the_item_page_has_the_fees_of_selling_one_unit_per_faction() {
    let (db, state) = seeded().await;

    let body = ok(&state, "/api/v1/rulesets/pvp/items/1").await;

    let data = &body["data"];
    assert_eq!(data["alliance"]["min_price"], 600, "{body}");
    assert_eq!(
        data["alliance"]["fees"],
        json!({"cut_bps": 500, "cut": 30, "net_price": 570, "deposit_bps": 2000, "deposit": 5}),
        "5 % of 600 and 20 % of the vendor price of 25"
    );
    assert_eq!(
        data["neutral"]["fees"],
        json!({"cut_bps": 1500, "cut": 90, "net_price": 510, "deposit_bps": 10000, "deposit": 25}),
        "15 % of 600 and 100 % of 25"
    );
    assert_eq!(
        data["horde"]["fees"],
        json!({"cut_bps": 500, "cut": null, "net_price": null, "deposit_bps": 2000, "deposit": 5}),
        "not listed by the Horde: no price to take a cut of, the rates and the deposit stay"
    );
    db.teardown().await;
}

#[actix_web::test]
async fn the_item_page_deposit_is_the_minimum_or_null_without_a_vendor_price() {
    let (db, state) = seeded().await;

    let unsellable = ok(&state, "/api/v1/rulesets/pvp/items/2").await;
    let unknown = ok(&state, "/api/v1/rulesets/pvp/items/3").await;

    for faction in ["alliance", "horde", "neutral"] {
        assert_eq!(
            unsellable["data"][faction]["fees"]["deposit"], 1,
            "{faction}: vendors do not buy it: {unsellable}"
        );
        assert_eq!(
            unknown["data"][faction]["fees"]["deposit"],
            Value::Null,
            "{faction}: no tooltip stored: {unknown}"
        );
    }
    assert_eq!(
        unknown["data"]["alliance"]["fees"],
        json!({"cut_bps": 500, "cut": 30, "net_price": 570, "deposit_bps": 2000, "deposit": null}),
        "the cut does not need the vendor price"
    );
    db.teardown().await;
}

#[actix_web::test]
async fn a_small_price_keeps_no_cut() {
    let (db, state) = seeded().await;
    snapshot(&db, PVP[1], SnapshotKind::Items, t0(), &[(9, 1, "", 1, 19)]).await;

    let body = ok(&state, "/api/v1/rulesets/pvp/items/1").await;

    let fees = &body["data"]["horde"]["fees"];
    assert_eq!((&fees["cut"], &fees["net_price"]), (&json!(0), &json!(19)), "5 % of 19: {body}");
    db.teardown().await;
}
