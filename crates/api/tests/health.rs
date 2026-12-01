//! Liveness, routing and the documents the API serves about itself.
#![expect(clippy::arithmetic_side_effects, reason = "time arithmetic in fixtures cannot overflow")]

#[path = "../../persistence/tests/common/mod.rs"]
mod common;
#[path = "../../persistence/tests/common/read_fixtures.rs"]
mod fixtures;
#[path = "support/http.rs"]
mod http;
#[path = "support/seed.rs"]
mod seed;
mod support;

use actix_web::http::Method;
use common::TestDb;
use fixtures::{items_snapshot, t0};
use http::{fails, get, ok, send};
use seed::add_markets;
use support::{app_state, fixed_clock};
use time::Duration;

#[actix_web::test]
async fn health_reports_the_version_and_a_reachable_database() {
    let db = TestDb::new().await;
    let clock = fixed_clock();
    let state = app_state(&db, &clock);

    let body = ok(&state, "/api/v1/health").await;

    assert_eq!(body["data"]["version"], env!("CARGO_PKG_VERSION"), "crate version");
    assert_eq!(body["data"]["database"], "ok", "database");
    assert!(body["data"]["last_scan_age_seconds"].is_null(), "no scan yet: {body}");
    db.teardown().await;
}

#[actix_web::test]
async fn health_gives_the_age_of_the_newest_successful_scan() {
    let db = TestDb::new().await;
    add_markets(&db, &[(1, "Alliance")]).await;
    items_snapshot(&db, t0() - Duration::minutes(90), &[(1, 1, "", 1, 10)]).await;
    let clock = fixed_clock();
    let state = app_state(&db, &clock);

    let body = ok(&state, "/api/v1/health").await;

    assert_eq!(body["data"]["last_scan_age_seconds"], 5400, "90 minutes: {body}");

    clock.set(t0() + Duration::minutes(30));
    let later = ok(&state, "/api/v1/health").await;
    assert_eq!(later["data"]["last_scan_age_seconds"], 7200, "the clock moved: {later}");
    db.teardown().await;
}

#[actix_web::test]
async fn health_is_503_without_a_database_and_leaks_nothing() {
    let db = TestDb::new().await;
    let clock = fixed_clock();
    let state = app_state(&db, &clock);
    db.pool.close().await;

    let body = fails(&state, "/api/v1/health", 503, "unavailable").await;

    assert_eq!(body["error"]["message"], "the database is not reachable", "message: {body}");
    // The pool is closed already, so teardown only drops the database.
    db.teardown().await;
}

#[actix_web::test]
async fn an_unknown_route_is_404_in_the_error_shape() {
    let db = TestDb::new().await;
    let clock = fixed_clock();
    let state = app_state(&db, &clock);

    fails(&state, "/api/v1/nothing-here", 404, "not_found").await;
    fails(&state, "/elsewhere", 404, "not_found").await;
    db.teardown().await;
}

#[actix_web::test]
async fn only_get_is_served_on_every_route() {
    let db = TestDb::new().await;
    let clock = fixed_clock();
    let state = app_state(&db, &clock);
    let routes = [
        "/api/v1/health",
        "/api/v1/markets",
        "/api/v1/categories",
        "/api/v1/markets/1/items",
        "/api/v1/markets/1/items/1",
        "/api/v1/markets/1/items/1/listings",
        "/api/v1/markets/1/items/1/history",
        "/api/v1/markets/1/deals",
        "/api/v1/markets/1/scans",
    ];

    for route in routes {
        for method in [Method::POST, Method::PUT, Method::PATCH, Method::DELETE] {
            let (status, _) = send(&state, method.clone(), route).await;
            assert!(status == 404 || status == 405, "{method} {route} gave {status}");
        }
    }
    db.teardown().await;
}

#[actix_web::test]
async fn the_openapi_document_and_the_swagger_ui_are_served() {
    let db = TestDb::new().await;
    let clock = fixed_clock();
    let state = app_state(&db, &clock);

    let doc = ok(&state, "/api/openapi.json").await;
    assert_eq!(doc["info"]["version"], env!("CARGO_PKG_VERSION"), "document version");
    assert!(doc["paths"]["/api/v1/markets"]["get"].is_object(), "markets documented");

    let (redirect, _) = get(&state, "/api/docs").await;
    assert_eq!(redirect, 308, "no trailing slash redirects");
    let (index, _) = get(&state, "/api/docs/").await;
    assert_eq!(index, 200, "the UI answers");
    db.teardown().await;
}
