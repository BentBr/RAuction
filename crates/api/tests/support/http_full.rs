//! Requests to the app that also give the response headers and can send some.
#![expect(
    clippy::future_not_send,
    unreachable_pub,
    reason = "test helper: actix test services are not Send, items are shared as a module"
)]

use actix_web::http::header::HeaderMap;
use actix_web::test::{self, TestRequest};
use rauction_api::{AppState, build_app};
use serde_json::Value;

/// A full answer: status, headers and the JSON body (`Null` when the body is not JSON).
#[derive(Debug)]
pub struct Answer {
    pub status: u16,
    pub headers: HeaderMap,
    pub body: Value,
}

impl Answer {
    /// The value of header `name`, when present and text.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).and_then(|value| value.to_str().ok())
    }
}

/// `GET uri` with the request `headers`.
pub async fn get_with(state: &AppState, uri: &str, request_headers: &[(&str, &str)]) -> Answer {
    let app = test::init_service(build_app(state.clone(), &[])).await;
    let mut request = TestRequest::get().uri(uri);
    for (name, value) in request_headers {
        request = request.insert_header((*name, *value));
    }
    let response = test::call_service(&app, request.to_request()).await;
    let status = response.status().as_u16();
    let headers = response.headers().clone();
    let body = test::read_body(response).await;
    Answer { status, headers, body: serde_json::from_slice(&body).unwrap_or(Value::Null) }
}
