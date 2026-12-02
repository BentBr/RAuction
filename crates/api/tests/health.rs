//! Liveness, routing and the documents the API serves about itself.
#![expect(
    clippy::arithmetic_side_effects,
    clippy::future_not_send,
    reason = "time arithmetic in fixtures cannot overflow; actix test services are not Send"
)]

#[path = "../../persistence/tests/common/mod.rs"]
mod common;
#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
#[path = "../../persistence/tests/common/read_fixtures.rs"]
mod fixtures;
#[path = "support/http.rs"]
mod http;
#[path = "support/http_full.rs"]
mod http_full;
#[path = "../../persistence/tests/common/lock_fixtures.rs"]
#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
mod lock_fixtures;
#[path = "support/seed.rs"]
mod seed;
mod support;

use std::sync::Arc;
use std::time::Duration as StdDuration;

use actix_web::http::Method;
use common::TestDb;
use fixtures::{items_snapshot, t0};
use http::{fails, get, ok, send};
use http_full::{Answer, get_with};
use lock_fixtures::lock_markets;
use rauction_api::AppState;
use rauction_domain::{FixedClock, HouseId, SnapshotKind, StepMonotonic};
use rauction_persistence::markets;
use seed::add_markets;
use support::{app_state, fixed_clock};
use time::Duration;

const HEALTH: &str = "/api/v1/health";

/// The state with a clock that advances 250 microseconds per reading and a 600 second
/// scan interval.
fn timed(db: &TestDb, clock: &FixedClock) -> AppState {
    app_state(db, clock)
        .with_monotonic(Arc::new(StepMonotonic::new(StdDuration::from_micros(250))))
        .with_scan_interval_seconds(600)
}

async fn health_of(state: &AppState) -> Answer {
    let answer = get_with(state, HEALTH, &[]).await;
    assert_eq!(answer.status, 200, "health always answers 200: {}", answer.body);
    answer
}

#[actix_web::test]
async fn a_healthy_installation_reports_its_timings_and_a_fresh_scanner() {
    let db = TestDb::new().await;
    add_markets(&db, &[(1, "Alliance")]).await;
    items_snapshot(&db, t0() - Duration::minutes(5), &[(1, 1, "", 1, 10)]).await;
    let state = timed(&db, &fixed_clock());

    let answer = health_of(&state).await;

    let data = &answer.body["data"];
    assert_eq!(data["status"], "ok", "{data}");
    assert_eq!(data["version"], env!("CARGO_PKG_VERSION"), "crate version");
    assert_eq!((&data["db_ok"], &data["scanner_ok"]), (&true.into(), &true.into()), "{data}");
    assert_eq!(data["db_latency_us"], 250, "the probe took one step");
    assert_eq!(data["server_duration_us"], 750, "the whole handler took three steps");
    assert_eq!(data["last_check_age_seconds"], 300, "checked five minutes ago");
    assert_eq!(data["last_scan_age_seconds"], 300, "scanned five minutes ago");
    assert_eq!(
        data["request_id"],
        answer.header("x-request-id").unwrap(),
        "the header is repeated"
    );
    assert!(data.get("database").is_none(), "the old database field is gone: {data}");
    db.teardown().await;
}

#[actix_web::test]
async fn without_a_database_health_is_still_200_but_degraded() {
    let db = TestDb::new().await;
    let state = timed(&db, &fixed_clock());
    state.db.close().await;

    let answer = health_of(&state).await;

    let data = &answer.body["data"];
    assert_eq!((&data["status"], &data["db_ok"]), (&"degraded".into(), &false.into()), "{data}");
    assert_eq!(data["scanner_ok"], false, "nothing is known about the scanner");
    assert!(data["last_check_age_seconds"].is_null(), "no check age: {data}");
    assert!(data["last_scan_age_seconds"].is_null(), "no scan age: {data}");
    assert_eq!(data["db_latency_us"], 250, "the failed probe is timed too");
    assert!(!answer.body.to_string().contains("pool"), "no internal text: {}", answer.body);
    // The pool is closed already, so teardown only drops the database.
    db.teardown().await;
}

#[actix_web::test]
async fn a_pool_with_no_free_connection_does_not_hold_health_up() {
    let db = TestDb::new().await;
    // The real timer: the reported latency is what the probe waited, not a scripted step.
    let state = app_state(&db, &fixed_clock()).with_scan_interval_seconds(600);
    // Every pooled connection is in use, so the probe would wait for the 5 s pool timeout.
    let mut held = Vec::new();
    for _ in 0..state.db.options().get_max_connections() {
        held.push(state.db.acquire().await.unwrap());
    }

    let started = std::time::Instant::now();
    let answer = health_of(&state).await;
    let took = started.elapsed();

    let data = &answer.body["data"];
    assert_eq!((&data["status"], &data["db_ok"]), (&"degraded".into(), &false.into()), "{data}");
    assert!(took < StdDuration::from_secs(4), "answered in {took:?}, below the 5 s pool timeout");
    let latency = data["db_latency_us"].as_i64().unwrap();
    assert!(
        (900_000..4_000_000).contains(&latency),
        "the probe is reported at about its one second timeout, not as zero: {latency} us"
    );
    assert!(
        data["server_duration_us"].as_i64().unwrap() >= latency,
        "the whole handler took at least as long as the probe: {data}"
    );
    drop(held);
    db.teardown().await;
}

#[actix_web::test]
async fn a_failing_scanner_read_leaves_db_ok_true_and_degrades_the_status() {
    let db = TestDb::new().await;
    add_markets(&db, &[(1, "Alliance")]).await;
    items_snapshot(&db, t0() - Duration::minutes(5), &[(1, 1, "", 1, 10)]).await;
    let state = timed(&db, &fixed_clock());
    // The probe does not touch `markets`, the scanner read does and waits for the lock.
    let held = lock_markets(&db).await;

    let started = std::time::Instant::now();
    let answer = health_of(&state).await;
    let took = started.elapsed();

    let data = &answer.body["data"];
    assert_eq!(data["db_ok"], true, "the probe alone decides: {data}");
    assert_eq!(
        (&data["scanner_ok"], &data["status"]),
        (&false.into(), &"degraded".into()),
        "{data}"
    );
    assert!(
        data["last_check_age_seconds"].is_null() && data["last_scan_age_seconds"].is_null(),
        "{data}"
    );
    assert!(took < StdDuration::from_secs(3), "answered in {took:?}");
    held.rollback().await.unwrap();
    db.teardown().await;
}

#[actix_web::test]
async fn before_the_first_scan_there_are_no_ages_and_the_scanner_counts_as_down() {
    let db = TestDb::new().await;
    add_markets(&db, &[(1, "Alliance")]).await;
    let state = timed(&db, &fixed_clock());

    let data = health_of(&state).await.body["data"].clone();

    assert_eq!((&data["status"], &data["db_ok"]), (&"degraded".into(), &true.into()), "{data}");
    assert_eq!(data["scanner_ok"], false, "no data yet");
    assert!(data["last_check_age_seconds"].is_null(), "{data}");
    assert!(data["last_scan_age_seconds"].is_null(), "{data}");
    db.teardown().await;
}

#[actix_web::test]
async fn the_scanner_is_alive_while_the_newest_check_is_younger_than_twice_the_interval() {
    let db = TestDb::new().await;
    add_markets(&db, &[(1, "Alliance")]).await;
    items_snapshot(&db, t0() - Duration::minutes(90), &[(1, 1, "", 1, 10)]).await;
    let clock = fixed_clock();
    let state = timed(&db, &clock);
    // A 304 moves only the checked time: the scan is old, the check recent.
    markets::touch_checked(
        &db.pool,
        HouseId(1),
        SnapshotKind::Items,
        t0() - Duration::seconds(1199),
    )
    .await
    .unwrap();

    let alive = health_of(&state).await.body["data"].clone();

    assert_eq!(alive["scanner_ok"], true, "1199 s is under 1200 s: {alive}");
    assert_eq!(alive["status"], "ok", "{alive}");
    assert_eq!(alive["last_check_age_seconds"], 1199, "check age");
    assert_eq!(alive["last_scan_age_seconds"], 5400, "scan age, 90 minutes");

    clock.set(t0() + Duration::seconds(1));
    let stale = health_of(&state).await.body["data"].clone();
    assert_eq!(stale["scanner_ok"], false, "exactly twice the interval is stale: {stale}");
    assert_eq!(stale["status"], "degraded", "{stale}");
    assert_eq!(stale["last_check_age_seconds"], 1200, "check age");
    db.teardown().await;
}

#[actix_web::test]
async fn a_valid_request_id_is_kept_and_anything_else_is_replaced() {
    let db = TestDb::new().await;
    let state = timed(&db, &fixed_clock());
    let sent = "3F2504E0-4F89-41D3-9A0C-0305E82C3301";

    let kept = get_with(&state, HEALTH, &[("x-request-id", sent)]).await;
    let invalid = get_with(&state, HEALTH, &[("x-request-id", "not a uuid; drop table")]).await;
    let fresh = get_with(&state, HEALTH, &[]).await;
    let again = get_with(&state, HEALTH, &[]).await;

    let canonical = sent.to_lowercase();
    assert_eq!(kept.header("x-request-id"), Some(canonical.as_str()), "echoed, canonical form");
    assert_eq!(kept.body["data"]["request_id"], canonical, "and repeated in the body");
    for answer in [&invalid, &fresh, &again] {
        let id = answer.header("x-request-id").unwrap();
        assert!(uuid::Uuid::parse_str(id).is_ok(), "a generated id is a UUID: {id}");
        assert_eq!(answer.body["data"]["request_id"], id, "header and body agree");
    }
    assert_ne!(invalid.header("x-request-id"), Some("not a uuid; drop table"), "not echoed");
    assert_ne!(fresh.header("x-request-id"), again.header("x-request-id"), "one per request");
    db.teardown().await;
}

#[actix_web::test]
async fn every_response_carries_a_request_id_errors_and_unknown_routes_too() {
    let db = TestDb::new().await;
    let state = timed(&db, &fixed_clock());

    for (uri, status) in [
        ("/api/v1/markets/99/scans", 404),
        ("/api/v1/nothing-here", 404),
        ("/api/v1/markets?size=0", 400),
        ("/api/v1/categories", 200),
    ] {
        let answer = get_with(&state, uri, &[]).await;
        assert_eq!(answer.status, status, "{uri}");
        let id = answer.header("x-request-id").unwrap_or_else(|| panic!("{uri} has no id"));
        assert!(uuid::Uuid::parse_str(id).is_ok(), "{uri}: {id}");
    }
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
        "/api/v1/markets/1/items/1/sales",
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
