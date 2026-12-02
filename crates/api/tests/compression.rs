//! Response compression: zstd or gzip as the client's `Accept-Encoding` asks, none without it,
//! and `Vary: Accept-Encoding` on every answer.
#![expect(
    clippy::future_not_send,
    clippy::panic,
    clippy::unwrap_used,
    reason = "actix test services are not Send; helper fns outside #[test]: unwrap and panic are the assertion"
)]

#[path = "../../persistence/tests/common/mod.rs"]
mod common;
#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
#[path = "../../persistence/tests/common/read_fixtures.rs"]
mod fixtures;
#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
#[path = "../../persistence/tests/common/read_ruleset_fixtures.rs"]
mod ruleset_fixtures;
mod support;

use std::io::Read as _;

use actix_web::http::header::{self, HeaderMap};
use actix_web::test::{self, TestRequest};
use common::TestDb;
use rauction_api::{AppState, build_app};
use ruleset_fixtures::seed_rulesets;
use serde_json::Value;
use support::{app_state, fixed_clock};

const RULESETS: &str = "/api/v1/rulesets";
const BAD_PAGE: &str = "/api/v1/markets?page=0";

/// An answer as sent: the body is still encoded.
struct Sent {
    status: u16,
    headers: HeaderMap,
    body: Vec<u8>,
}

impl Sent {
    /// The `Content-Encoding` of the answer, when it has one.
    fn encoding(&self) -> Option<&str> {
        self.headers.get(header::CONTENT_ENCODING).and_then(|value| value.to_str().ok())
    }

    /// Every `Vary` value of the answer, lower case and joined.
    fn vary(&self) -> String {
        let values: Vec<String> = self
            .headers
            .get_all(header::VARY)
            .filter_map(|value| value.to_str().ok())
            .map(str::to_ascii_lowercase)
            .collect();
        values.join(", ")
    }

    /// The body read as JSON after undoing the answer's `Content-Encoding`.
    fn json(&self) -> Value {
        let plain = match self.encoding() {
            None => self.body.clone(),
            Some("zstd") => zstd::decode_all(self.body.as_slice()).unwrap(),
            Some("gzip") => {
                let mut plain = Vec::new();
                flate2::read::GzDecoder::new(self.body.as_slice()).read_to_end(&mut plain).unwrap();
                plain
            }
            Some(other) => panic!("unexpected Content-Encoding {other}"),
        };
        serde_json::from_slice(&plain).unwrap()
    }
}

/// `GET uri`, with the `Accept-Encoding` header `accept` when given.
async fn get(state: &AppState, uri: &str, accept: Option<&str>) -> Sent {
    let app = test::init_service(build_app(state.clone(), &[])).await;
    let mut request = TestRequest::get().uri(uri);
    if let Some(accept) = accept {
        request = request.insert_header((header::ACCEPT_ENCODING, accept));
    }
    let response = test::call_service(&app, request.to_request()).await;
    let status = response.status().as_u16();
    let headers = response.headers().clone();
    let body = test::read_body(response).await.to_vec();
    Sent { status, headers, body }
}

/// A database with two rulesets and the state over it.
async fn seeded() -> (TestDb, AppState) {
    let db = TestDb::new().await;
    seed_rulesets(&db).await;
    let state = app_state(&db, &fixed_clock());
    (db, state)
}

#[actix_web::test]
async fn zstd_is_used_when_accepted_and_decodes_to_the_plain_answer() {
    let (db, state) = seeded().await;

    let plain = get(&state, RULESETS, None).await;
    let packed = get(&state, RULESETS, Some("zstd")).await;

    assert_eq!(packed.status, 200, "the compressed answer keeps its status");
    assert_eq!(packed.encoding(), Some("zstd"), "zstd is negotiated");
    assert!(packed.body.len() < plain.body.len(), "the encoded body is smaller");
    assert_eq!(packed.json(), plain.json(), "the decoded body is the plain answer");
    assert_eq!(
        plain.json()["data"].as_array().map(Vec::len),
        Some(2),
        "the answer under test lists the seeded rulesets"
    );
    db.teardown().await;
}

#[actix_web::test]
async fn gzip_is_the_fallback_and_decodes_to_the_plain_answer() {
    let (db, state) = seeded().await;

    let plain = get(&state, RULESETS, None).await;
    // What a client without zstd sends (browsers before zstd support, curl --compressed).
    let packed = get(&state, RULESETS, Some("gzip, deflate")).await;

    assert_eq!(packed.encoding(), Some("gzip"), "gzip is preferred over deflate");
    assert_eq!(packed.json(), plain.json(), "the decoded body is the plain answer");
    db.teardown().await;
}

#[actix_web::test]
async fn the_higher_q_value_wins_and_zstd_wins_a_tie() {
    let (db, state) = seeded().await;

    for accept in ["gzip, zstd", "zstd, gzip", "gzip, deflate, br, zstd", "gzip;q=0.8, zstd;q=0.8"]
    {
        let sent = get(&state, RULESETS, Some(accept)).await;
        assert_eq!(sent.encoding(), Some("zstd"), "equal q-values in {accept:?}: zstd is chosen");
    }
    let weighted = get(&state, RULESETS, Some("zstd;q=0.5, gzip;q=0.9")).await;
    assert_eq!(weighted.encoding(), Some("gzip"), "the client's higher q-value decides");
    let refused = get(&state, RULESETS, Some("gzip;q=0, zstd")).await;
    assert_eq!(refused.encoding(), Some("zstd"), "an encoding with q=0 is never used");
    db.teardown().await;
}

#[actix_web::test]
async fn nothing_is_encoded_unless_the_client_accepts_a_supported_encoding() {
    let (db, state) = seeded().await;

    for accept in [None, Some("identity"), Some("br"), Some("zstd;q=0, gzip;q=0")] {
        let sent = get(&state, RULESETS, accept).await;
        assert_eq!(sent.status, 200, "Accept-Encoding {accept:?} is served");
        assert_eq!(sent.encoding(), None, "Accept-Encoding {accept:?}: no Content-Encoding");
        assert_eq!(
            sent.json()["data"].as_array().map(Vec::len),
            Some(2),
            "Accept-Encoding {accept:?}: the body is plain JSON"
        );
    }
    db.teardown().await;
}

#[actix_web::test]
async fn every_answer_varies_on_accept_encoding() {
    let (db, state) = seeded().await;

    for uri in [RULESETS, BAD_PAGE, "/api/v1/health", "/api/v1/nothing-here"] {
        for accept in [None, Some("identity"), Some("gzip"), Some("zstd")] {
            let sent = get(&state, uri, accept).await;
            assert_eq!(
                sent.vary().matches("accept-encoding").count(),
                1,
                "GET {uri} with Accept-Encoding {accept:?} names it once in Vary: {:?}",
                sent.vary()
            );
        }
    }
    db.teardown().await;
}

#[actix_web::test]
async fn error_answers_are_encoded_like_any_other() {
    let (db, state) = seeded().await;

    for (uri, status, code) in
        [(BAD_PAGE, 400, "invalid_parameter"), ("/api/v1/nothing-here", 404, "not_found")]
    {
        let plain = get(&state, uri, None).await;
        let packed = get(&state, uri, Some("zstd")).await;
        assert_eq!(packed.status, status, "GET {uri} keeps its status when encoded");
        assert_eq!(packed.encoding(), Some("zstd"), "GET {uri}: the error body is encoded");
        assert_eq!(packed.json()["error"]["code"], code, "GET {uri}: the error shape survives");
        assert_eq!(packed.json(), plain.json(), "GET {uri}: same error body as unencoded");
    }
    db.teardown().await;
}

#[actix_web::test]
async fn health_and_the_api_document_are_served_encoded() {
    let (db, state) = seeded().await;

    // No minimum size: the small health answer is encoded too.
    let health = get(&state, "/api/v1/health", Some("zstd")).await;
    assert_eq!((health.status, health.encoding()), (200, Some("zstd")), "health is encoded");
    assert_eq!(health.json()["data"]["db_ok"], true, "the health body decodes");

    let plain = get(&state, "/api/openapi.json", None).await;
    for encoding in ["zstd", "gzip"] {
        let document = get(&state, "/api/openapi.json", Some(encoding)).await;
        assert_eq!(document.encoding(), Some(encoding), "the document is encoded as {encoding}");
        assert_eq!(document.json(), plain.json(), "the {encoding} document decodes to the plain");
    }

    let page = get(&state, "/api/docs/", Some("zstd")).await;
    assert_eq!((page.status, page.encoding()), (200, Some("zstd")), "the Swagger page is encoded");
    let html = zstd::decode_all(page.body.as_slice()).unwrap();
    assert!(String::from_utf8_lossy(&html).contains("swagger-ui"), "the Swagger page decodes");
    db.teardown().await;
}

#[actix_web::test]
async fn a_client_that_refuses_every_offered_encoding_gets_406() {
    let (db, state) = seeded().await;

    let sent = get(&state, RULESETS, Some("br, identity;q=0")).await;

    assert_eq!(sent.status, 406, "no acceptable encoding is left");
    assert_eq!(sent.vary().matches("accept-encoding").count(), 1, "the refusal varies too");
    db.teardown().await;
}
