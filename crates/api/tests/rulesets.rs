//! The ruleset routes: the rulesets, their item lists with the three factions side by side,
//! one item, and the merged suggested buys.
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
#[path = "../../persistence/tests/common/read_ruleset_fixtures.rs"]
mod ruleset_fixtures;
mod support;

use catalogue_fixtures::{catalogue_item, seed_catalogue, seed_classes};
use common::TestDb;
use daily_fixtures::{daily, today};
use fixtures::{snapshot, t0};
use http::{fails, ok};
use rauction_api::AppState;
use rauction_domain::{FixedClock, HouseId, HouseSet, SnapshotKind};
use ruleset_fixtures::{NORMAL, PVP, seed_rulesets, seed_sets};
use serde_json::{Value, json};
use support::{app_state, fixed_clock};
use time::Duration;

/// The configuration of the tests: Normal first, then `PvP`, then a ruleset without markets.
fn sets() -> Vec<HouseSet> {
    vec![
        HouseSet::new("normal", 111, 114, 117),
        HouseSet::new("pvp", 110, 113, 116),
        HouseSet::new("roleplay", 119, 120, 121),
    ]
}

async fn items_of(db: &TestDb, house: HouseId, rows: &[fixtures::Row]) {
    snapshot(db, house, SnapshotKind::Items, t0(), rows).await;
}

/// Linen Cloth (1) is listed by all three `PvP` factions, Iron Sword (2) by alliance and horde,
/// Bronze Axe (3) by horde only; Dagger (4) is in the catalogue only. Item 1 has two alliance
/// variants. The Normal alliance house lists item 1 at 1.
async fn seeded(clock: &FixedClock) -> (TestDb, AppState) {
    let db = TestDb::new().await;
    seed_rulesets(&db).await;
    seed_classes(&db).await;
    seed_catalogue(
        &db,
        &[
            catalogue_item(1, "Linen Cloth", "COMMON", 0, 1, 1),
            catalogue_item(2, "Iron Sword", "EPIC", 2, 7, 20),
            catalogue_item(3, "Bronze Axe", "COMMON", 2, 8, 30),
            catalogue_item(4, "Dagger", "RARE", 2, 7, 5),
        ],
    )
    .await;
    items_of(
        &db,
        PVP[0],
        &[(1, 1, "", 5, 100), (2, 1, "", 3, 90), (3, 2, "", 1, 5000), (4, 1, "b:5", 1, 400)],
    )
    .await;
    items_of(&db, PVP[1], &[(5, 1, "", 10, 120), (6, 2, "", 1, 4000), (7, 3, "", 2, 700)]).await;
    snapshot(&db, PVP[2], SnapshotKind::Commodities, t0(), &[(8, 1, "", 50, 95)]).await;
    items_of(&db, NORMAL[0], &[(10, 1, "", 1, 1)]).await;
    let state = app_state(&db, clock).with_house_sets(sets());
    (db, state)
}

#[actix_web::test]
async fn rulesets_come_in_configuration_order_with_their_markets_by_faction() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    let body = ok(&state, "/api/v1/rulesets").await;

    let keys: Vec<&str> =
        body["data"].as_array().unwrap().iter().map(|r| r["key"].as_str().unwrap()).collect();
    assert_eq!(keys, vec!["normal", "pvp"], "configuration order; roleplay has no markets");
    assert_eq!(body["meta"]["total"], 2, "paged like every list");
    let pvp = &body["data"][1];
    assert_eq!(pvp["name"], "PvP", "display name");
    let markets = pvp["markets"].as_array().unwrap();
    let placed: Vec<(i64, &str, &str)> = markets
        .iter()
        .map(|m| {
            (
                m["house_id"].as_i64().unwrap(),
                m["faction"].as_str().unwrap(),
                m["name"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        placed,
        vec![
            (110, "alliance", "Alliance Auction House"),
            (113, "horde", "Horde Auction House"),
            (116, "neutral", "Blackwater Auction House"),
        ],
        "alliance, horde, neutral"
    );
    assert_eq!(markets[0]["items"]["listing_count"], 4, "item auctions of the alliance house");
    assert_eq!(
        markets[2]["commodities"]["listing_count"], 1,
        "commodity auctions of the neutral house"
    );
    assert_eq!(markets[0]["items"]["last_modified_at"], "2026-11-30T10:00:00Z", "RFC 3339");
    assert!(markets[0]["commodities"]["last_checked_at"].is_null(), "never checked");
    assert_eq!(markets[0]["empty"], false, "has listings");
    assert_eq!(body["data"][0]["markets"][1]["empty"], true, "the Normal horde house is empty");
    db.teardown().await;
}

#[actix_web::test]
async fn the_database_decides_which_rulesets_exist_and_the_configuration_only_names_and_orders_them()
 {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;
    // A set the scanner knows but this API's configuration does not.
    let mut all: Vec<HouseSet> = sets().into_iter().take(2).collect();
    all.extend([HouseSet::new("exotic", 130, 131, 132), HouseSet::new("alpha", 140, 141, 142)]);
    seed_sets(&db, &all).await;
    snapshot(&db, HouseId(130), SnapshotKind::Items, t0(), &[(50, 1, "", 2, 77)]).await;

    let body = ok(&state, "/api/v1/rulesets").await;

    let listed: Vec<(&str, &str)> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| (r["key"].as_str().unwrap(), r["name"].as_str().unwrap()))
        .collect();
    assert_eq!(
        listed,
        vec![("normal", "Normal"), ("pvp", "PvP"), ("alpha", "alpha"), ("exotic", "exotic")],
        "configured keys first in configuration order, unknown keys after them by key, shown as given"
    );
    let items = ok(&state, "/api/v1/rulesets/exotic/items?listed_only=false").await;
    assert_eq!(items["data"][0]["alliance"]["house_id"], 130, "served from the markets: {items}");
    ok(&state, "/api/v1/rulesets/exotic/deals").await;
    fails(&state, "/api/v1/rulesets/roleplay/items", 404, "not_found").await;
    db.teardown().await;
}

#[actix_web::test]
async fn the_market_list_names_the_ruleset_and_faction_of_each_market() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;
    sqlx::query("INSERT INTO markets (house_id, name) VALUES (112, 'Unnamed')")
        .execute(&db.pool)
        .await
        .unwrap();

    let body = ok(&state, "/api/v1/markets?size=100").await;

    let rows = body["data"].as_array().unwrap();
    let pvp_horde = rows.iter().find(|m| m["house_id"] == 113).unwrap();
    assert_eq!((&pvp_horde["ruleset"], &pvp_horde["faction"]), (&json!("pvp"), &json!("horde")));
    let unnamed = rows.iter().find(|m| m["house_id"] == 112).unwrap();
    assert!(unnamed["ruleset"].is_null() && unnamed["faction"].is_null(), "neither: {unnamed}");
    db.teardown().await;
}

#[actix_web::test]
async fn an_item_row_has_all_three_faction_objects_and_the_comparison() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    let body = ok(&state, "/api/v1/rulesets/pvp/items").await;

    assert_eq!(body["meta"]["total"], 3, "linen, sword, axe are listed: {body}");
    let linen = body["data"].as_array().unwrap().iter().find(|r| r["item_id"] == 1).unwrap();
    assert_eq!(linen["name"], "Linen Cloth", "catalogue fields");
    assert_eq!((&linen["quality"], &linen["class_id"]), (&json!("COMMON"), &json!(0)));
    assert_eq!(
        linen["alliance"],
        json!({"house_id": 110, "min_price": 90, "quantity": 9, "estimated_sold_per_day": 0}),
        "lowest price and units over all variants of that house"
    );
    assert_eq!(linen["horde"]["min_price"], 120, "horde");
    assert_eq!(linen["neutral"]["min_price"], 95, "neutral lists it as a commodity");
    assert_eq!((&linen["lowest_price"], &linen["spread"]), (&json!(90), &json!(30)));
    let sword = body["data"].as_array().unwrap().iter().find(|r| r["item_id"] == 2).unwrap();
    assert_eq!(
        sword["neutral"],
        json!({"house_id": 116, "min_price": null, "quantity": 0, "estimated_sold_per_day": 0}),
        "always present, no price where it is not listed"
    );
    let axe = body["data"].as_array().unwrap().iter().find(|r| r["item_id"] == 3).unwrap();
    assert_eq!(
        (&axe["lowest_price"], &axe["spread"]),
        (&json!(700), &Value::Null),
        "one lister: no spread"
    );
    db.teardown().await;
}

#[actix_web::test]
async fn sorting_filtering_and_paging_work_across_the_factions() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;
    let ids = |body: &Value| -> Vec<i64> {
        body["data"].as_array().unwrap().iter().map(|r| r["item_id"].as_i64().unwrap()).collect()
    };
    let base = "/api/v1/rulesets/pvp/items";

    assert_eq!(ids(&ok(&state, &format!("{base}?sort=spread&desc=true")).await), vec![2, 1, 3]);
    assert_eq!(ids(&ok(&state, &format!("{base}?sort=price_horde")).await), vec![1, 3, 2]);
    assert_eq!(
        ids(&ok(&state, &format!("{base}?sort=price_alliance&desc=true")).await),
        vec![2, 1, 3]
    );
    assert_eq!(ids(&ok(&state, &format!("{base}?sort=price_neutral")).await), vec![1, 2, 3]);
    assert_eq!(ids(&ok(&state, &format!("{base}?sort=price")).await), vec![1, 3, 2], "lowest");
    assert_eq!(ids(&ok(&state, &format!("{base}?sort=quantity&desc=true")).await), vec![1, 2, 3]);
    assert_eq!(
        ids(&ok(&state, &format!("{base}?sort=sold_per_day&desc=true")).await),
        vec![1, 2, 3]
    );
    assert_eq!(
        ids(&ok(&state, &format!("{base}?price_min=100")).await),
        vec![3, 2],
        "lowest price"
    );
    assert_eq!(ids(&ok(&state, &format!("{base}?search=iron")).await), vec![2]);
    assert_eq!(ids(&ok(&state, &format!("{base}?class=2&listed_only=false")).await), vec![3, 4, 2]);
    let second = ok(&state, &format!("{base}?sort=spread&size=2&page=2")).await;
    assert_eq!(
        (ids(&second), &second["meta"]),
        (vec![3], &json!({"page": 2, "size": 2, "total": 3}))
    );
    db.teardown().await;
}

#[actix_web::test]
async fn invalid_parameters_are_400_and_an_unknown_ruleset_is_404_on_every_ruleset_route() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    for (query, param) in [
        ("sort=bogus", "sort"),
        ("sort=price_orc", "sort"),
        ("page=0", "page"),
        ("size=101", "size"),
        ("price_min=-1", "price_min"),
        ("price_min=5&price_max=4", "price_min"),
        ("listed_only=maybe", "listed_only"),
    ] {
        let body =
            fails(&state, &format!("/api/v1/rulesets/pvp/items?{query}"), 400, "invalid_parameter")
                .await;
        assert_eq!(body["error"]["param"], param, "{query}: {body}");
    }
    for (query, param) in
        [("faction=orc", "faction"), ("window_days=31", "window_days"), ("size=0", "size")]
    {
        let body =
            fails(&state, &format!("/api/v1/rulesets/pvp/deals?{query}"), 400, "invalid_parameter")
                .await;
        assert_eq!(body["error"]["param"], param, "{query}: {body}");
    }
    for route in ["items", "items/1", "deals"] {
        for key in ["nope", "roleplay", "PVP"] {
            let body =
                fails(&state, &format!("/api/v1/rulesets/{key}/{route}"), 404, "not_found").await;
            assert_eq!(body["error"]["message"], "ruleset not found", "{key}/{route}");
        }
    }
    db.teardown().await;
}

#[actix_web::test]
async fn one_item_has_its_figures_and_its_variants_per_faction() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;
    for back in [1, 2] {
        daily(&db, PVP[0], 1, "", today() - Duration::days(back), 100, 8).await;
    }

    let body = ok(&state, "/api/v1/rulesets/pvp/items/1").await;

    let item = &body["data"];
    assert_eq!(
        (&item["name"], &item["lowest_price"], &item["spread"]),
        (&json!("Linen Cloth"), &json!(90), &json!(30))
    );
    assert_eq!(item["alliance"]["estimated_sold_per_day"], 8, "item-level estimate of that house");
    assert_eq!(item["alliance"]["house_id"], 110, "house");
    let alliance: Vec<(&str, i64)> = item["alliance"]["variants"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| (v["variant"].as_str().unwrap(), v["min_price"].as_i64().unwrap()))
        .collect();
    assert_eq!(alliance, vec![("", 90), ("b:5", 400)], "alliance variants, cheapest first");
    assert_eq!(item["horde"]["variants"].as_array().unwrap().len(), 1, "horde variants");
    assert_eq!(item["neutral"]["variants"][0]["min_price"], 95, "neutral variants");
    db.teardown().await;
}

#[actix_web::test]
async fn an_unknown_item_is_404_and_an_unsold_catalogue_item_is_200() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    let body = fails(&state, "/api/v1/rulesets/pvp/items/999", 404, "not_found").await;
    assert_eq!(body["error"]["message"], "item not found", "{body}");
    let dagger = ok(&state, "/api/v1/rulesets/pvp/items/4").await;
    assert_eq!(dagger["data"]["name"], "Dagger", "{dagger}");
    assert!(dagger["data"]["lowest_price"].is_null(), "nobody sells it");
    assert_eq!(dagger["data"]["horde"]["quantity"], 0, "no units");
    fails(&state, "/api/v1/rulesets/pvp/items/abc", 400, "invalid_parameter").await;
    db.teardown().await;
}

/// Item 1 has 14 complete days at median 1000 and 50 sold a day in the alliance and horde
/// houses, item 2 in the neutral house. Listed at 600 x10 (alliance, item 1), 700 x10 (horde,
/// item 1) and 630 x10 (neutral, item 2): profits 3500, 2500 and 2200. The neutral house takes
/// a 15 % cut instead of 5 %, so 1000 nets 850 there and a listing is cheap up to 638.
async fn with_deals(clock: &FixedClock) -> (TestDb, AppState) {
    let (db, state) = seeded(clock).await;
    for back in 1..=14 {
        let day = today() - Duration::days(back);
        daily(&db, PVP[0], 1, "", day, 1000, 50).await;
        daily(&db, PVP[1], 1, "", day, 1000, 50).await;
        daily(&db, PVP[2], 2, "", day, 1000, 50).await;
    }
    let later = t0() + Duration::minutes(1);
    for (house, row) in [(PVP[0], (21, 1, 600)), (PVP[1], (22, 1, 700)), (PVP[2], (23, 2, 630))] {
        let (auction, item, price) = row;
        snapshot(&db, house, SnapshotKind::Items, later, &[(auction, item, "", 10, price)]).await;
    }
    (db, state)
}

#[actix_web::test]
async fn deals_of_the_three_markets_are_merged_and_ranked_with_their_faction() {
    let clock = fixed_clock();
    let (db, state) = with_deals(&clock).await;

    let body = ok(&state, "/api/v1/rulesets/pvp/deals").await;

    let rows: Vec<(i64, &str, i64, i64)> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| {
            (
                d["house_id"].as_i64().unwrap(),
                d["faction"].as_str().unwrap(),
                d["item_id"].as_i64().unwrap(),
                d["expected_profit"].as_i64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        vec![(110, "alliance", 1, 3500), (113, "horde", 1, 2500), (116, "neutral", 2, 2200)],
        "most profitable first across the factions: {body}"
    );
    assert_eq!(body["meta"]["total"], 3, "total over the three markets");
    assert_eq!(
        body["data"][0]["name"], "Linen Cloth",
        "the deal fields are the market deals' fields"
    );
    assert_eq!(body["data"][0]["buy_up_to"], 600, "buy limit");
    let horde = ok(&state, "/api/v1/rulesets/pvp/deals?faction=horde").await;
    assert_eq!(
        (horde["meta"]["total"].clone(), horde["data"][0]["faction"].clone()),
        (json!(1), json!("horde"))
    );
    let paged = ok(&state, "/api/v1/rulesets/pvp/deals?size=1&page=2").await;
    assert_eq!((&paged["data"][0]["house_id"], &paged["meta"]["total"]), (&json!(113), &json!(3)));
    assert_eq!(state.deal_cache.len(), 3, "the per-market cache holds one entry per house");
    db.teardown().await;
}

#[actix_web::test]
async fn a_ruleset_without_history_has_no_deals_and_normal_has_its_own() {
    let clock = fixed_clock();
    let (db, state) = with_deals(&clock).await;

    let normal = ok(&state, "/api/v1/rulesets/normal/deals").await;

    assert_eq!(normal["data"], json!([]), "no history in the Normal houses");
    assert_eq!(normal["meta"]["total"], 0, "total");
    db.teardown().await;
}

#[actix_web::test]
async fn a_ruleset_whose_houses_are_all_empty_is_listed_as_empty_and_turns_up_with_its_first_listing()
 {
    let clock = fixed_clock();
    let (db, _) = seeded(&clock).await;
    let mut all = sets();
    all.push(HouseSet::new("hardcore", 112, 115, 118));
    seed_sets(&db, &all).await;
    let state = app_state(&db, &clock).with_house_sets(all);

    let body = ok(&state, "/api/v1/rulesets").await;

    let hardcore = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "hardcore")
        .unwrap_or_else(|| panic!("a stored ruleset is listed: {body}"));
    assert_eq!(hardcore["name"], "Hardcore", "display name");
    let markets = hardcore["markets"].as_array().unwrap();
    assert_eq!(markets.len(), 3, "its three houses");
    assert!(
        markets.iter().all(|m| m["empty"] == true),
        "every house is flagged empty, which is what keeps the picker from offering it: {body}"
    );
    let items = ok(&state, "/api/v1/rulesets/hardcore/items").await;
    assert_eq!(items["meta"]["total"], 0, "no items, no error: {items}");
    ok(&state, "/api/v1/rulesets/hardcore/deals").await;

    items_of(&db, HouseId(115), &[(60, 1, "", 3, 250)]).await;
    let offered = ok(&state, "/api/v1/rulesets").await;
    let populated =
        offered["data"].as_array().unwrap().iter().find(|r| r["key"] == "hardcore").unwrap();
    let flags: Vec<(i64, bool)> = populated["markets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| (m["house_id"].as_i64().unwrap(), m["empty"].as_bool().unwrap()))
        .collect();
    assert_eq!(
        flags,
        vec![(112, true), (115, false), (118, true)],
        "one house with listings makes the ruleset offered"
    );
    db.teardown().await;
}
