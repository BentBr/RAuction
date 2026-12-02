//! An item whose auctions differ only in their scaling modifier is one variant, as in the game's
//! auction house: also for data stored under the older key form before the key migration.

#[path = "../../persistence/tests/common/mod.rs"]
mod common;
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
use fixtures::{snapshot, t0};
use http::ok;
use rauction_domain::SnapshotKind;
use ruleset_fixtures::{PVP, seed_rulesets};
use serde_json::json;
use support::{app_state, fixed_clock};

/// The amulet in the Horde house of `PvP`: seven auctions under five old keys that differ only
/// in the scaling modifier, plus one auction of a suffix with its scaled form.
const OLD_ROWS: [fixtures::Row; 8] = [
    (1, 1443, "", 1, 5000),
    (2, 1443, "m:28=7566", 2, 4200),
    (3, 1443, "m:28=5248", 1, 6100),
    (4, 1443, "m:28=5251", 3, 3900),
    (5, 1443, "m:28=7569", 1, 4800),
    (6, 1443, "m:28=7566", 1, 4500),
    (7, 1443, "b:12719;m:28=5249", 1, 9000),
    (8, 1443, "b:12719", 1, 9500),
];

#[actix_web::test]
async fn the_item_detail_has_one_variant_per_suffix_after_the_key_migration() {
    let clock = fixed_clock();
    let db = TestDb::migrated_to(Some(20)).await;
    seed_rulesets(&db).await;
    snapshot(&db, PVP[1], SnapshotKind::Items, t0(), &OLD_ROWS).await;
    sqlx::migrate!("../../migrations").run(&db.pool).await.expect("apply the key migration");
    let state = app_state(&db, &clock);

    let body = ok(&state, "/api/v1/rulesets/pvp/items/1443").await;

    let variants = &body["data"]["horde"]["variants"];
    let summary: Vec<_> = variants
        .as_array()
        .expect("variants")
        .iter()
        .map(|v| json!([v["variant"], v["min_price"], v["quantity"]]))
        .collect();
    assert_eq!(
        summary,
        vec![json!(["", 3900, 9]), json!(["b:12719", 9000, 2])],
        "the plain amulet with all its units and the lowest price, and the suffix: {body}"
    );
    assert_eq!(
        variants[1]["variant_label"],
        json!({"name": "of the Whale", "stats": ["spirit", "stamina"]}),
        "the suffix label has no level"
    );
    let listings =
        ok(&state, "/api/v1/markets/113/items/1443/listings?variant=m%3A28%3D7566").await;
    assert_eq!(listings["meta"]["total"], 6, "an old key in a request names the plain amulet");
    db.teardown().await;
}

#[actix_web::test]
async fn an_item_without_suffixes_has_exactly_the_plain_variant() {
    let clock = fixed_clock();
    let db = TestDb::new().await;
    seed_rulesets(&db).await;
    // What the scanner stores now for auctions that differ only in their scaling modifier.
    let rows = [(1, 1443, "", 2, 4200), (2, 1443, "", 3, 3900), (3, 1443, "", 1, 6100)];
    snapshot(&db, PVP[1], SnapshotKind::Items, t0(), &rows).await;
    let state = app_state(&db, &clock);

    let body = ok(&state, "/api/v1/markets/113/items/1443").await;

    let variants = &body["data"]["variants"];
    assert_eq!(variants.as_array().map(Vec::len), Some(1), "one variant: {body}");
    assert_eq!(
        json!([variants[0]["variant"], variants[0]["min_price"], variants[0]["quantity"]]),
        json!(["", 3900, 6]),
        "the plain variant with every unit and the lowest price"
    );
    db.teardown().await;
}
