//! Shared scaffolding of the handler tests: the app over a per-test database and a
//! fixed clock, and request helpers that return the status and the JSON body.
//!
//! The including test file declares the persistence test harness as `common`
//! (the seeding fixtures reach it as `crate::common`).
#![expect(
    clippy::future_not_send,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    unreachable_pub,
    reason = "test scaffolding: actix test services are not Send, setup failures abort the test, items are shared as a module"
)]

use std::sync::Arc;

use actix_web::http::Method;
use actix_web::test::{self, TestRequest};
use rauction_api::{AppState, build_app};
use rauction_config::DealSettings;
use rauction_domain::{FixedClock, House, HouseId};
use rauction_persistence::markets;
use serde_json::Value;

use crate::common::TestDb;

/// The clock every handler reads, at the fixtures' start time.
pub fn fixed_clock() -> FixedClock {
    FixedClock::new(crate::fixtures::t0())
}

/// The settings of a default installation (`DEALS_*` defaults).
pub fn deal_settings() -> DealSettings {
    DealSettings::from_map(&std::collections::HashMap::new()).unwrap()
}

/// The state handlers see over `db`, reading `clock`.
pub fn app_state(db: &TestDb, clock: &FixedClock) -> AppState {
    AppState::new(crate::fixtures::handle(db), Arc::new(clock.clone()), deal_settings())
}

/// Register the markets `(house, name)` the way the scanner does.
pub async fn add_markets(db: &TestDb, houses: &[(i32, &str)]) {
    let houses: Vec<House> =
        houses.iter().map(|&(id, name)| House { id: HouseId(id), name: name.to_owned() }).collect();
    markets::upsert(&db.pool, &houses).await.unwrap();
}

/// Send `method uri` to the app and return the status with the JSON body (`Null` when
/// the body is not JSON).
pub async fn send(state: &AppState, method: Method, uri: &str) -> (u16, Value) {
    let app = test::init_service(build_app(state.clone(), &[])).await;
    let response =
        test::call_service(&app, TestRequest::default().method(method).uri(uri).to_request()).await;
    let status = response.status().as_u16();
    let body = test::read_body(response).await;
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

/// `GET uri`.
pub async fn get(state: &AppState, uri: &str) -> (u16, Value) {
    send(state, Method::GET, uri).await
}

/// `GET uri` expecting 200; returns the body.
pub async fn ok(state: &AppState, uri: &str) -> Value {
    let (status, body) = get(state, uri).await;
    assert_eq!(status, 200, "GET {uri}: {body}");
    body
}

/// `GET uri` expecting an error of `status` with the error shape naming `code`.
pub async fn fails(state: &AppState, uri: &str, status: u16, code: &str) -> Value {
    let (got, body) = get(state, uri).await;
    assert_eq!(got, status, "GET {uri}: {body}");
    assert_eq!(body["error"]["code"], code, "GET {uri}: {body}");
    body
}
