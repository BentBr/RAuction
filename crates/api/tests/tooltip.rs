//! `GET /items/{item_id}/tooltip`.
#![expect(
    clippy::arithmetic_side_effects,
    clippy::unwrap_used,
    reason = "helper fns outside #[test]: unwrap is the assertion; the shared catalogue fixture adds to a level"
)]

#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
#[path = "../../persistence/tests/common/read_catalogue_fixtures.rs"]
mod catalogue_fixtures;
#[path = "../../persistence/tests/common/mod.rs"]
mod common;
#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
#[path = "../../persistence/tests/common/read_fixtures.rs"]
mod fixtures;
#[path = "support/http.rs"]
mod http;
#[path = "support/http_full.rs"]
mod http_full;
#[path = "../../persistence/tests/common/tooltip_fixtures.rs"]
mod stored;
mod support;

use catalogue_fixtures::{catalogue_item, seed_catalogue};
use common::TestDb;
use http::{fails, ok};
use http_full::get_with;
use rauction_api::AppState;
use rauction_domain::{
    Copper, FixedClock, ItemId, Tooltip, TooltipSet, TooltipSource, TooltipStat,
};
use rauction_persistence::catalogue::{record_lookup_failed, set_icon};
use rauction_persistence::tooltips::upsert_tooltip;
use stored::raw_tooltip_row;
use support::{app_state, fixed_clock};

const HELM: &str = "/api/v1/items/1/tooltip";

fn helm() -> Tooltip {
    let mut tip = Tooltip::empty(TooltipSource::Classic);
    tip.binding = Some("Binds when equipped".to_owned());
    tip.slot = Some("Head".to_owned());
    tip.armor = Some("376 Armor".to_owned());
    tip.stats = vec![
        TooltipStat { text: "+14 Strength".to_owned(), equip_bonus: false },
        TooltipStat { text: "+15 Spell Power".to_owned(), equip_bonus: true },
    ];
    tip.requirements = vec!["Requires Level 43".to_owned()];
    tip.sell_price = Some(Copper(10_255));
    tip.set = Some(TooltipSet {
        name: "Devout".to_owned(),
        title: Some("Devout (0/2)".to_owned()),
        items: vec!["Belt".to_owned(), "Bracers".to_owned()],
        effects: vec!["(2) Set: +200 Armor.".to_owned()],
    });
    tip
}

async fn seeded(clock: &FixedClock) -> (TestDb, AppState) {
    let db = TestDb::new().await;
    seed_catalogue(
        &db,
        &[
            catalogue_item(1, "Shining Mithril Helm", "UNCOMMON", 4, 4, 43),
            catalogue_item(2, "Plain Thing", "COMMON", 0, 1, 1),
            catalogue_item(3, "Looked Up, Nothing", "COMMON", 0, 1, 1),
        ],
    )
    .await;
    set_icon(&db.pool, ItemId(1), Some("https://render.example.test/1.jpg")).await.unwrap();
    upsert_tooltip(&db.pool, ItemId(1), Some(&helm()), fixtures::t0()).await.unwrap();
    upsert_tooltip(&db.pool, ItemId(3), None, fixtures::t0()).await.unwrap();
    let state = app_state(&db, clock);
    (db, state)
}

#[actix_web::test]
async fn a_stored_tooltip_is_served_with_the_item_and_a_cache_header() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    let answer = get_with(&state, HELM, &[]).await;

    assert_eq!(answer.status, 200, "body {}", answer.body);
    assert_eq!(answer.header("cache-control"), Some("public, max-age=3600"), "cacheable");
    let data = &answer.body["data"];
    assert_eq!(data["item_id"], 1);
    assert_eq!(data["name"], "Shining Mithril Helm");
    assert_eq!(data["quality"], "UNCOMMON");
    assert_eq!((&data["level"], &data["required_level"]), (&53.into(), &43.into()));
    assert_eq!(data["icon_url"], "https://render.example.test/1.jpg");
    assert_eq!((&data["class_id"], &data["subclass_id"]), (&4.into(), &4.into()));
    assert_eq!(data["source"], "classic");
    assert_eq!(data["fetched_at"], "2026-11-30T10:00:00Z");
    let tip = &data["tooltip"];
    assert_eq!(tip["armor"], "376 Armor");
    assert_eq!(tip["binding"], "Binds when equipped");
    assert_eq!(tip["sell_price"], 10_255);
    assert_eq!(
        tip["stats"][1],
        serde_json::json!({ "text": "+15 Spell Power", "equip_bonus": true })
    );
    assert_eq!(tip["requirements"][0], "Requires Level 43");
    assert_eq!(tip["set"]["name"], "Devout");
    assert_eq!(tip["set"]["items"].as_array().unwrap().len(), 2);
    assert_eq!(tip["source"], "classic");
    db.teardown().await;
}

#[actix_web::test]
async fn every_part_of_the_tooltip_is_always_present() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;
    upsert_tooltip(
        &db.pool,
        ItemId(2),
        Some(&Tooltip::empty(TooltipSource::Forever)),
        fixtures::t0(),
    )
    .await
    .unwrap();

    let body = ok(&state, "/api/v1/items/2/tooltip").await;

    let tip = body["data"]["tooltip"].as_object().unwrap();
    for text in [
        "binding",
        "unique",
        "slot",
        "item_type",
        "armor",
        "block",
        "damage",
        "speed",
        "dps",
        "durability",
        "sell_price",
        "description",
        "set",
        "container",
        "crafting_reagent",
        "starts_quest",
        "name_note",
    ] {
        assert!(tip.get(text).is_some_and(serde_json::Value::is_null), "{text} is null: {tip:?}");
    }
    for list in ["stats", "effects", "requirements", "reagents"] {
        assert_eq!(tip.get(list), Some(&serde_json::json!([])), "{list} is an empty array");
    }
    assert_eq!(tip["source"], "forever");
    assert_eq!(body["data"]["source"], "forever");
    assert!(tip.get("max_stack").is_none(), "there is no stack size");
    db.teardown().await;
}

#[actix_web::test]
async fn a_known_item_without_a_stored_tooltip_has_a_null_tooltip() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    let body = ok(&state, "/api/v1/items/2/tooltip").await;

    let data = &body["data"];
    assert_eq!(data["name"], "Plain Thing", "the item is still described");
    assert!(data["tooltip"].is_null(), "no tooltip");
    assert!(data["source"].is_null(), "no source");
    assert!(data["fetched_at"].is_null(), "never looked up");
    db.teardown().await;
}

#[actix_web::test]
async fn an_item_looked_up_without_a_result_has_a_null_tooltip_and_a_fetch_time() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    let data = &ok(&state, "/api/v1/items/3/tooltip").await["data"];

    assert!(data["tooltip"].is_null() && data["source"].is_null(), "a miss shows nothing");
    assert_eq!(data["fetched_at"], "2026-11-30T10:00:00Z", "but says when it was looked up");
    db.teardown().await;
}

#[actix_web::test]
async fn an_item_without_a_name_is_called_item_number_and_has_no_category() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;
    record_lookup_failed(&db.pool, ItemId(7), fixtures::t0()).await.unwrap();

    let data = &ok(&state, "/api/v1/items/7/tooltip").await["data"];

    assert_eq!(data["name"], "Item #7");
    assert!(data["quality"].is_null() && data["class_id"].is_null(), "no catalogue data");
    assert_eq!((&data["level"], &data["required_level"]), (&0.into(), &0.into()));
    db.teardown().await;
}

#[actix_web::test]
async fn an_unknown_item_is_404_and_a_bad_id_is_400_and_neither_is_cached() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    let missing = get_with(&state, "/api/v1/items/999/tooltip", &[]).await;
    assert_eq!((missing.status, &missing.body["error"]["code"]), (404, &"not_found".into()));
    assert_eq!(missing.header("cache-control"), None, "an error is not cached");

    for bad in ["abc", "0x10", "99999999999", "-"] {
        fails(&state, &format!("/api/v1/items/{bad}/tooltip"), 400, "invalid_parameter").await;
    }
    db.teardown().await;
}

#[actix_web::test]
async fn a_stored_body_that_no_longer_decodes_is_served_as_no_tooltip_not_as_an_error() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;
    raw_tooltip_row(
        &db,
        2,
        "forever",
        r#"{"source":"forever","stats":5}"#,
        rauction_domain::TOOLTIP_SHAPE,
        fixtures::t0(),
    )
    .await;

    let data = &ok(&state, "/api/v1/items/2/tooltip").await["data"];

    assert!(data["tooltip"].is_null() && data["source"].is_null(), "no tooltip");
    assert!(
        data["fetched_at"].is_null(),
        "reads as not fetched (it is fetched again at its normal re-check)"
    );
    assert_eq!(data["name"], "Plain Thing", "the item is still described");
    db.teardown().await;
}
