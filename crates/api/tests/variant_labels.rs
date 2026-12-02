//! Variant labels on every route that returns a variant key: the item detail of a market and of
//! a ruleset, and the suggested buys of a market and of a ruleset.
#![expect(
    clippy::arithmetic_side_effects,
    clippy::panic,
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
#[expect(dead_code, reason = "this file uses part of the shared helpers")]
#[path = "support/http.rs"]
mod http;
#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
#[path = "../../persistence/tests/common/read_ruleset_fixtures.rs"]
mod ruleset_fixtures;
mod support;

use common::TestDb;
use daily_fixtures::{daily, today};
use fixtures::{snapshot, t0};
use http::ok;
use rauction_api::AppState;
use rauction_domain::{FixedClock, SnapshotKind};
use ruleset_fixtures::{PVP, seed_rulesets};
use serde_json::{Value, json};
use support::{app_state, fixed_clock};
use time::Duration;

const LABELLED: &str = "b:12721";
const UNKNOWN: &str = "b:1";

/// Item 1 in the alliance `PvP` house with three variants: a labelled one, the plain item and
/// one the table does not know. Each has 14 complete days at median 1000 and 50 sold a day and
/// is listed at 600 x10, so each is a suggested buy.
async fn seeded(clock: &FixedClock) -> (TestDb, AppState) {
    let db = TestDb::new().await;
    seed_rulesets(&db).await;
    let variants = [(1, LABELLED), (2, ""), (3, UNKNOWN)];
    for back in 1..=14 {
        for (_, variant) in variants {
            daily(&db, PVP[0], 1, variant, today() - Duration::days(back), 1000, 50).await;
        }
    }
    let rows: Vec<_> =
        variants.iter().map(|&(auction, variant)| (auction, 1, variant, 10, 600)).collect();
    snapshot(&db, PVP[0], SnapshotKind::Items, t0(), &rows).await;
    let state = app_state(&db, clock);
    (db, state)
}

/// The label of the row of `rows` whose `variant` is `key`.
fn label_of<'a>(rows: &'a Value, key: &str) -> &'a Value {
    let row = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["variant"] == key)
        .unwrap_or_else(|| panic!("a row for {key:?} in {rows}"));
    assert!(row.get("variant_label").is_some(), "the field is always sent: {row}");
    &row["variant_label"]
}

fn assert_labels(rows: &Value) {
    assert_eq!(
        label_of(rows, LABELLED),
        &json!({"name": "of the Monkey", "stats": ["agility", "stamina"]}),
        "name and stats of the labelled variant, no level"
    );
    assert!(label_of(rows, "").is_null(), "the plain item has no label");
    assert!(label_of(rows, UNKNOWN).is_null(), "an unknown key has no label");
    assert_eq!(rows.as_array().unwrap().len(), 3, "every variant is a row: {rows}");
}

#[actix_web::test]
async fn the_market_item_detail_labels_its_variants() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    let body = ok(&state, "/api/v1/markets/110/items/1").await;

    assert_labels(&body["data"]["variants"]);
    db.teardown().await;
}

#[actix_web::test]
async fn the_ruleset_item_detail_labels_the_variants_of_each_faction() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    let body = ok(&state, "/api/v1/rulesets/pvp/items/1").await;

    assert_labels(&body["data"]["alliance"]["variants"]);
    assert_eq!(
        body["data"]["horde"]["variants"],
        json!([]),
        "a house without listings has no variants to label: {body}"
    );
    db.teardown().await;
}

#[actix_web::test]
async fn the_market_deals_label_their_variants() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    let body = ok(&state, "/api/v1/markets/110/deals").await;

    assert_labels(&body["data"]);
    db.teardown().await;
}

#[actix_web::test]
async fn the_ruleset_deals_label_their_variants() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    let body = ok(&state, "/api/v1/rulesets/pvp/deals").await;

    assert_labels(&body["data"]);
    db.teardown().await;
}

#[actix_web::test]
async fn raw_keys_stay_unchanged_and_filter_the_listings() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;

    let rows = ok(&state, "/api/v1/markets/110/items/1/listings?variant=b%3A12721").await;

    assert_eq!(rows["meta"]["total"], 1, "the raw key selects the variant: {rows}");
    db.teardown().await;
}

#[actix_web::test]
async fn a_key_in_the_older_form_with_the_scaling_modifier_selects_its_suffix() {
    let clock = fixed_clock();
    let (db, state) = seeded(&clock).await;
    let base = "/api/v1/markets/110/items/1";

    let suffix = ok(&state, &format!("{base}/listings?variant=b%3A12721%3Bm%3A28%3D5240")).await;
    let plain = ok(&state, &format!("{base}/listings?variant=m%3A28%3D7566")).await;
    let history = ok(&state, &format!("{base}/history?variant=m%3A28%3D7566&range=month")).await;

    assert_eq!(suffix["meta"]["total"], 1, "the old key names the suffix: {suffix}");
    assert_eq!(plain["meta"]["total"], 1, "a scaling-only key is the plain item: {plain}");
    assert_eq!(history["data"].as_array().map(Vec::len), Some(15), "14 days and today: {history}");
    db.teardown().await;
}

/// Three items in the alliance `PvP` house, each listed in one variant only: item 1 labelled,
/// item 2 plain, item 3 unknown to the table.
#[actix_web::test]
async fn the_cheapest_variant_of_a_list_row_is_labelled_too() {
    let clock = fixed_clock();
    let db = TestDb::new().await;
    seed_rulesets(&db).await;
    let rows = [(1, 1, LABELLED, 1, 600), (2, 2, "", 1, 600), (3, 3, UNKNOWN, 1, 600)];
    snapshot(&db, PVP[0], SnapshotKind::Items, t0(), &rows).await;
    let state = app_state(&db, &clock);

    let body = ok(&state, "/api/v1/markets/110/items").await;

    let find = |item: i64| {
        body["data"].as_array().unwrap().iter().find(|row| row["item_id"] == item).unwrap()
    };
    assert_eq!(find(1)["cheapest_variant"], LABELLED, "raw key unchanged");
    assert_eq!(
        find(1)["cheapest_variant_label"],
        json!({"name": "of the Monkey", "stats": ["agility", "stamina"]}),
        "labelled variant"
    );
    assert!(find(2)["cheapest_variant_label"].is_null(), "plain item: {body}");
    assert!(find(3)["cheapest_variant_label"].is_null(), "unknown key: {body}");
    db.teardown().await;
}
