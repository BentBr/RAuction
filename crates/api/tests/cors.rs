//! Cross-origin handling: none unless origins are configured, then exactly those.
#![expect(
    clippy::future_not_send,
    clippy::unwrap_used,
    reason = "actix test services are not Send; setup failures abort the test"
)]

#[path = "../../persistence/tests/common/mod.rs"]
mod common;

use std::sync::Arc;

use actix_web::http::{Method, header};
use actix_web::test::{self, TestRequest};
use common::TestDb;
use rauction_api::{AppState, build_app};
use rauction_config::DealSettings;
use rauction_domain::FixedClock;
use rauction_persistence::Db;
use time::macros::datetime;

const ORIGIN: &str = "http://rauction.docker";

/// The status and the `Access-Control-Allow-Origin` header of `method /api/v1/health` sent
/// from `origin`, to an app configured with `allowed`.
async fn call(
    db: &TestDb,
    allowed: &[String],
    method: Method,
    origin: &str,
) -> (u16, Option<String>) {
    let clock = FixedClock::new(datetime!(2026-11-30 10:00 UTC));
    let deals = DealSettings::from_map(&std::collections::HashMap::new()).unwrap();
    let state = AppState::new(Db::from(db.pool.clone()), Arc::new(clock), deals);
    let app = test::init_service(build_app(state, allowed)).await;
    let mut request = TestRequest::default()
        .method(method.clone())
        .uri("/api/v1/health")
        .insert_header((header::ORIGIN, origin));
    if method == Method::OPTIONS {
        request = request.insert_header((header::ACCESS_CONTROL_REQUEST_METHOD, "GET"));
    }
    let response = test::call_service(&app, request.to_request()).await;
    let allow = response
        .headers()
        .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    (response.status().as_u16(), allow)
}

#[actix_web::test]
async fn without_configured_origins_no_cors_header_is_ever_sent() {
    let db = TestDb::new().await;

    let (status, allow) = call(&db, &[], Method::GET, ORIGIN).await;
    assert_eq!((status, allow), (200, None), "a cross-origin GET is served without CORS headers");
    let (_, preflight) = call(&db, &[], Method::OPTIONS, ORIGIN).await;
    assert_eq!(preflight, None, "a preflight is not answered with permission");
    db.teardown().await;
}

#[actix_web::test]
async fn a_configured_origin_gets_its_preflight_and_its_header_others_do_not() {
    let db = TestDb::new().await;
    let allowed = [ORIGIN.to_owned()];

    let (preflight, preflight_allow) = call(&db, &allowed, Method::OPTIONS, ORIGIN).await;
    assert!(preflight == 200 || preflight == 204, "preflight status {preflight}");
    assert_eq!(preflight_allow.as_deref(), Some(ORIGIN), "the preflight allows the origin");
    let (status, allow) = call(&db, &allowed, Method::GET, ORIGIN).await;
    assert_eq!((status, allow.as_deref()), (200, Some(ORIGIN)), "the response allows the origin");
    let (_, other) = call(&db, &allowed, Method::OPTIONS, "http://evil.example").await;
    assert_eq!(other, None, "another origin is not allowed");
    db.teardown().await;
}

#[actix_web::test]
async fn the_request_id_header_may_be_sent_and_read_cross_origin() {
    let db = TestDb::new().await;
    let clock = FixedClock::new(datetime!(2026-11-30 10:00 UTC));
    let deals = DealSettings::from_map(&std::collections::HashMap::new()).unwrap();
    let state = AppState::new(Db::from(db.pool.clone()), Arc::new(clock), deals);
    let app = test::init_service(build_app(state, &[ORIGIN.to_owned()])).await;

    let preflight = test::call_service(
        &app,
        TestRequest::default()
            .method(Method::OPTIONS)
            .uri("/api/v1/health")
            .insert_header((header::ORIGIN, ORIGIN))
            .insert_header((header::ACCESS_CONTROL_REQUEST_METHOD, "GET"))
            .insert_header((header::ACCESS_CONTROL_REQUEST_HEADERS, "x-request-id"))
            .to_request(),
    )
    .await;
    let allowed = preflight
        .headers()
        .get(header::ACCESS_CONTROL_ALLOW_HEADERS)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_lowercase();
    assert!(allowed.contains("x-request-id"), "the preflight allows the header: {allowed:?}");

    let response = test::call_service(
        &app,
        TestRequest::get()
            .uri("/api/v1/health")
            .insert_header((header::ORIGIN, ORIGIN))
            .to_request(),
    )
    .await;
    let exposed = response
        .headers()
        .get(header::ACCESS_CONTROL_EXPOSE_HEADERS)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_lowercase();
    assert!(exposed.contains("x-request-id"), "scripts may read the header: {exposed:?}");
    assert!(response.headers().contains_key("x-request-id"), "and it is sent");
    db.teardown().await;
}
