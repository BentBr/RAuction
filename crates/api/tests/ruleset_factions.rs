//! The `factions` selection of the ruleset item list: what counts across factions and what
//! stays as it is.
#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "helper fns outside #[test]: unwrap is the assertion; date arithmetic in fixtures cannot overflow"
)]

#[path = "../../persistence/tests/common/read_catalogue_fixtures.rs"]
mod catalogue_fixtures;
#[path = "../../persistence/tests/common/mod.rs"]
mod common;
#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
#[path = "../../persistence/tests/common/read_fixtures.rs"]
mod fixtures;
#[path = "support/http.rs"]
mod http;
#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
#[path = "../../persistence/tests/common/read_ruleset_fixtures.rs"]
mod ruleset_fixtures;
mod support;

use catalogue_fixtures::{catalogue_item, seed_catalogue, seed_classes};
use common::TestDb;
use fixtures::{snapshot, t0};
use http::{fails, ok};
use rauction_api::AppState;
use rauction_domain::{FixedClock, HouseSet, SnapshotKind};
use ruleset_fixtures::{PVP, seed_rulesets};
use serde_json::{Value, json};
use support::{app_state, fixed_clock};

/// Linen Cloth (1): alliance 90, horde 120, neutral 95. Iron Sword (2): alliance 5000, horde
/// 4000. Bronze Axe (3): horde 700. Dagger (4) is in the catalogue only.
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
    let items = SnapshotKind::Items;
    snapshot(
        &db,
        PVP[0],
        items,
        t0(),
        &[(1, 1, "", 5, 100), (2, 1, "", 3, 90), (3, 2, "", 1, 5000)],
    )
    .await;
    snapshot(
        &db,
        PVP[1],
        items,
        t0(),
        &[(5, 1, "", 10, 120), (6, 2, "", 1, 4000), (7, 3, "", 2, 700)],
    )
    .await;
    snapshot(&db, PVP[2], SnapshotKind::Commodities, t0(), &[(8, 1, "", 50, 95)]).await;
    let state = app_state(&db, clock).with_house_sets(vec![HouseSet::new("pvp", 110, 113, 116)]);
    (db, state)
}

fn ids(body: &Value) -> Vec<i64> {
    body["data"].as_array().unwrap().iter().map(|r| r["item_id"].as_i64().unwrap()).collect()
}

fn row(body: &Value, item: i64) -> &Value {
    body["data"].as_array().unwrap().iter().find(|r| r["item_id"] == item).unwrap()
}

const BASE: &str = "/api/v1/rulesets/pvp/items";

#[actix_web::test]
async fn one_faction_drops_items_only_others_list_and_has_no_spread() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    let body = ok(&state, &format!("{BASE}?factions=alliance")).await;

    assert_eq!(ids(&body), vec![2, 1], "the horde-only axe disappears: {body}");
    assert_eq!(body["meta"]["total"], 2, "total of the selection");
    let (sword, linen) = (row(&body, 2), row(&body, 1));
    assert_eq!((&sword["lowest_price"], &sword["spread"]), (&json!(5000), &Value::Null));
    assert_eq!(
        (&linen["lowest_price"], &linen["spread"]),
        (&json!(90), &Value::Null),
        "one lister"
    );
    assert_eq!(linen["horde"]["min_price"], 120, "the other factions keep their real figures");
    assert_eq!(linen["neutral"]["quantity"], 50, "also their units");
    let horde = ok(&state, &format!("{BASE}?factions=horde&sort=price")).await;
    assert_eq!(ids(&horde), vec![1, 3, 2], "the horde prices: 120, 700, 4000");
    assert_eq!(row(&horde, 2)["lowest_price"], 4000, "the sword costs 4000 in the horde house");
    db.teardown().await;
}

#[actix_web::test]
async fn two_factions_compare_only_themselves() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    let body = ok(&state, &format!("{BASE}?factions=alliance,neutral&sort=spread")).await;

    assert_eq!(ids(&body), vec![1, 2], "the spread of linen (5) first, then the one without");
    let linen = row(&body, 1);
    assert_eq!((&linen["lowest_price"], &linen["spread"]), (&json!(90), &json!(5)), "A 90, N 95");
    let capped = ok(&state, &format!("{BASE}?factions=alliance,neutral&price_min=100")).await;
    assert_eq!(ids(&capped), vec![2], "the price filter looks at the selected lowest: 90 is out");
    let unlisted = ok(&state, &format!("{BASE}?factions=alliance,neutral&listed_only=false")).await;
    assert_eq!(
        ids(&unlisted),
        vec![3, 4, 2, 1],
        "by name; the axe and the dagger have no price in the selection"
    );
    db.teardown().await;
}

#[actix_web::test]
async fn all_three_equals_the_absent_parameter() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    let absent = ok(&state, &format!("{BASE}?sort=spread&desc=true")).await;
    let all =
        ok(&state, &format!("{BASE}?sort=spread&desc=true&factions=neutral,horde,alliance")).await;

    assert_eq!(all, absent, "the same body");
    assert_eq!(ids(&absent), vec![2, 1, 3], "spread 1000 and 30; the axe has none and is last");
    db.teardown().await;
}

#[actix_web::test]
async fn a_faction_list_that_cannot_be_read_is_a_400_naming_the_parameter() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    for raw in ["", "orc", "horde,horde", "horde,", "alliance,,horde"] {
        let body = fails(&state, &format!("{BASE}?factions={raw}"), 400, "invalid_parameter").await;
        assert_eq!(body["error"]["param"], "factions", "factions={raw}: {body}");
    }
    let body = fails(
        &state,
        &format!("{BASE}?factions=alliance&sort=price_horde"),
        400,
        "invalid_parameter",
    )
    .await;
    assert_eq!(
        body["error"]["param"], "sort",
        "a faction that is not selected cannot be sorted: {body}"
    );
    ok(&state, &format!("{BASE}?factions=horde&sort=price_horde")).await;
    db.teardown().await;
}

#[actix_web::test]
async fn paging_totals_follow_the_selection_also_past_the_end() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    let second = ok(&state, &format!("{BASE}?factions=horde&size=2&page=2")).await;
    let past = ok(&state, &format!("{BASE}?factions=horde&size=2&page=9")).await;

    assert_eq!((ids(&second), &second["meta"]["total"]), (vec![1], &json!(3)), "{second}");
    assert_eq!((ids(&past), &past["meta"]["total"]), (Vec::<i64>::new(), &json!(3)), "{past}");
    db.teardown().await;
}
