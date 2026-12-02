//! The `settings` block of the suggested-buys responses: the values applied to the request next
//! to the server defaults.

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

use http::{fails, ok};
use rauction_domain::HouseSet;
use ruleset_fixtures::seed_rulesets;
use serde_json::{Value, json};
use support::{app_state, fixed_clock};

const MARKET: &str = "/api/v1/markets/110/deals";
const RULESET: &str = "/api/v1/rulesets/pvp/deals";

/// The `DEALS_*` defaults of a default installation.
fn defaults() -> Value {
    json!({
        "min_discount_bps": 2500,
        "min_sold_per_day": 20,
        "max_share_bps": 2000,
        "window_days": 14,
        "min_days": 5,
        "class": null,
        "subclass": null,
        "max_sold_per_day": null,
        "price_min": null,
        "price_max": null,
        "max_cost": null,
    })
}

async fn state() -> (common::TestDb, rauction_api::AppState) {
    let db = common::TestDb::new().await;
    seed_rulesets(&db).await;
    let clock = fixed_clock();
    let state = app_state(&db, &clock).with_house_sets(vec![HouseSet::new("pvp", 110, 113, 116)]);
    (db, state)
}

#[actix_web::test]
async fn without_parameters_the_applied_values_are_the_defaults() {
    let (db, state) = state().await;

    for uri in [MARKET, RULESET] {
        let body = ok(&state, uri).await;
        assert_eq!(
            body["settings"],
            json!({"applied": defaults(), "defaults": defaults()}),
            "{uri}: {body}"
        );
    }
    db.teardown().await;
}

#[actix_web::test]
async fn overrides_change_the_applied_values_and_never_the_defaults() {
    let (db, state) = state().await;
    let query =
        "?min_discount_bps=4000&min_sold_per_day=3&max_share_bps=500&window_days=30&min_days=2";

    for uri in [MARKET, RULESET] {
        let body = ok(&state, &format!("{uri}{query}")).await;
        assert_eq!(
            body["settings"]["applied"],
            json!({
                "min_discount_bps": 4000,
                "min_sold_per_day": 3,
                "max_share_bps": 500,
                "window_days": 30,
                "min_days": 2,
                "class": null,
                "subclass": null,
                "max_sold_per_day": null,
                "price_min": null,
                "price_max": null,
                "max_cost": null,
            }),
            "{uri}: {body}"
        );
        assert_eq!(body["settings"]["defaults"], defaults(), "{uri}: the defaults stay");
    }
    let partial = ok(&state, &format!("{MARKET}?window_days=7")).await;
    assert_eq!(partial["settings"]["applied"]["window_days"], 7, "one override");
    assert_eq!(partial["settings"]["applied"]["min_days"], 5, "the rest by default");
    db.teardown().await;
}

#[actix_web::test]
async fn the_filters_show_in_the_applied_values_and_never_in_the_defaults() {
    let (db, state) = state().await;
    let query = "?class=2&subclass=7&max_sold_per_day=90&price_min=10&price_max=20&max_cost=500";

    for uri in [MARKET, RULESET] {
        let body = ok(&state, &format!("{uri}{query}")).await;
        let applied = &body["settings"]["applied"];
        assert_eq!(
            (&applied["class"], &applied["subclass"], &applied["max_sold_per_day"]),
            (&json!(2), &json!(7), &json!(90)),
            "{uri}: {body}"
        );
        assert_eq!(
            (&applied["price_min"], &applied["price_max"], &applied["max_cost"]),
            (&json!(10), &json!(20), &json!(500)),
            "{uri}"
        );
        assert_eq!(applied["min_sold_per_day"], 20, "{uri}: thresholds are untouched");
        assert_eq!(body["settings"]["defaults"], defaults(), "{uri}");
    }
    db.teardown().await;
}

#[actix_web::test]
async fn a_rejected_request_has_no_settings() {
    let (db, state) = state().await;

    let body = fails(&state, &format!("{MARKET}?window_days=31"), 400, "invalid_parameter").await;

    assert!(body.get("settings").is_none(), "an error is the error envelope: {body}");
    db.teardown().await;
}
