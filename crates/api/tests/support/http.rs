//! Requests to the app: status and JSON body.
#![expect(
    clippy::future_not_send,
    clippy::indexing_slicing,
    unreachable_pub,
    reason = "test helpers: actix test services are not Send, bodies are indexed by their known shape, items are shared as a module"
)]

use actix_web::http::Method;
use actix_web::test::{self, TestRequest};
use rauction_api::{AppState, build_app};
use serde_json::Value;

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
