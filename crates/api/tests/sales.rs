//! The sales history route.

#[path = "../../persistence/tests/common/mod.rs"]
mod common;
#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
#[path = "../../persistence/tests/common/read_fixtures.rs"]
mod fixtures;
#[path = "support/http.rs"]
mod http;
#[path = "../../persistence/tests/common/read_sales_fixtures.rs"]
mod sales_fixtures;
#[path = "support/seed.rs"]
mod seed;
mod support;

use common::TestDb;
use http::{fails, ok};
use rauction_api::AppState;
use sales_fixtures::{now, seed_sales};
use seed::add_markets;
use serde_json::{Value, json};
use support::{app_state, fixed_clock};

const ITEM: &str = "/api/v1/markets/1/items/1";

/// The sales fixture (see `seed_sales`) in the markets 1 and 2, read at its `now`,
/// 2026-11-30 12:00 UTC.
async fn seeded() -> (TestDb, AppState) {
    let db = TestDb::new().await;
    add_markets(&db, &[(1, "Alliance"), (2, "Horde")]).await;
    seed_sales(&db).await;
    let clock = fixed_clock();
    clock.set(now());
    let state = app_state(&db, &clock);
    (db, state)
}

fn point(at: &str, estimated_sold: i64) -> Value {
    json!({ "at": at, "estimated_sold": estimated_sold })
}

#[actix_web::test]
async fn day_and_week_give_the_units_sold_per_scan_oldest_first() {
    let (db, state) = seeded().await;
    let last_day = [
        point("2026-11-29T12:00:00Z", 2),
        point("2026-11-30T09:00:00Z", 0),
        point("2026-11-30T10:00:00Z", 2),
        point("2026-11-30T11:00:00Z", 3),
    ];

    let day = ok(&state, &format!("{ITEM}/sales?range=day")).await;
    assert_eq!(day, json!({ "data": last_day }), "only the points, in the envelope");

    let mut last_week = vec![point("2026-11-29T06:00:00Z", 1)];
    last_week.extend(last_day);
    let week = ok(&state, &format!("{ITEM}/sales?range=week")).await;
    assert_eq!(week["data"], Value::from(last_week), "the scan 30 hours ago too");
    assert_eq!(ok(&state, &format!("{ITEM}/sales")).await, week, "week is the default range");
    db.teardown().await;
}

#[actix_web::test]
async fn all_gives_the_units_sold_per_utc_day() {
    let (db, state) = seeded().await;

    let all = ok(&state, &format!("{ITEM}/sales?range=all")).await;

    assert_eq!(
        all["data"],
        json!([
            point("2026-11-22T00:00:00Z", 0),
            point("2026-11-29T00:00:00Z", 3),
            point("2026-11-30T00:00:00Z", 5),
        ]),
        "midnight UTC of every stored day"
    );
    db.teardown().await;
}

#[actix_web::test]
async fn sales_and_price_points_of_a_scan_share_their_time_and_a_sold_out_scan_has_only_sales() {
    let (db, state) = seeded().await;
    let times = |body: &Value| -> Vec<String> {
        body["data"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["at"].as_str().unwrap().to_owned())
            .collect()
    };

    for range in ["day", "week", "all"] {
        let sold = times(&ok(&state, &format!("{ITEM}/sales?range={range}")).await);
        let prices = times(&ok(&state, &format!("{ITEM}/history?range={range}")).await);
        assert!(!prices.is_empty(), "{range} has price points");
        for at in &prices {
            assert!(
                sold.contains(at),
                "{range}: the price point at {at} has a sales point: {sold:?}"
            );
        }
    }
    let sold = times(&ok(&state, &format!("{ITEM}/sales?range=day")).await);
    let prices = times(&ok(&state, &format!("{ITEM}/history?range=day")).await);
    let sold_out = "2026-11-30T11:00:00Z".to_owned();
    assert!(sold.contains(&sold_out) && !prices.contains(&sold_out), "{sold:?} {prices:?}");
    db.teardown().await;
}

#[actix_web::test]
async fn the_variant_parameter_selects_the_series_as_in_the_history_route() {
    let (db, state) = seeded().await;
    let of_variant = json!([
        point("2026-11-30T09:00:00Z", 0),
        point("2026-11-30T10:00:00Z", 0),
        point("2026-11-30T11:00:00Z", 1),
    ]);

    let variant = ok(&state, &format!("{ITEM}/sales?variant=b%3A1")).await;
    assert_eq!(variant["data"], of_variant, "the variant's own sales");
    let older = ok(&state, &format!("{ITEM}/sales?variant=b%3A1%3Bm%3A28%3D5238")).await;
    assert_eq!(older["data"], of_variant, "a key with a scaling modifier is read without it");
    let unlisted = ok(&state, &format!("{ITEM}/sales?variant=b%3A9&range=all")).await;
    assert_eq!(unlisted["data"], json!([]), "a known item without points of that variant");

    for bad in [format!("variant={}", "b".repeat(201)), "variant=b%3A1%00".to_owned()] {
        let body = fails(&state, &format!("{ITEM}/sales?{bad}"), 400, "invalid_parameter").await;
        assert_eq!(body["error"]["param"], "variant", "{bad}: {body}");
    }
    db.teardown().await;
}

#[actix_web::test]
async fn an_unknown_range_is_400_naming_the_parameter() {
    let (db, state) = seeded().await;

    for range in ["bogus", "month", "quarter", ""] {
        let url = format!("{ITEM}/sales?range={range}");
        let body = fails(&state, &url, 400, "invalid_parameter").await;
        assert_eq!(body["error"]["param"], "range", "{range:?}: {body}");
    }
    db.teardown().await;
}

#[actix_web::test]
async fn an_unknown_market_or_item_is_404() {
    let (db, state) = seeded().await;

    let market = fails(&state, "/api/v1/markets/99/items/1/sales", 404, "not_found").await;
    assert_eq!(market["error"]["message"], "market not found", "{market}");
    let item = fails(&state, "/api/v1/markets/1/items/999/sales", 404, "not_found").await;
    assert_eq!(item["error"]["message"], "item not found", "{item}");
    fails(&state, "/api/v1/markets/x/items/1/sales", 400, "invalid_parameter").await;
    db.teardown().await;
}
