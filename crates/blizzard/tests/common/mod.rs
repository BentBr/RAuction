//! Shared wiremock helpers for the blizzard integration tests.
#![expect(
    clippy::redundant_pub_crate,
    clippy::unwrap_used,
    reason = "shared helpers: pub would trip unreachable_pub, and helpers outside #[test] may unwrap"
)]

use std::sync::Arc;

use rauction_blizzard::{BlizzardClient, BlizzardConfig};
use rauction_domain::FixedClock;
use time::macros::datetime;
use wiremock::matchers::{basic_auth, body_string_contains, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

pub(crate) const SECRET: &str = "s3cret-value-for-tests";
pub(crate) const CLIENT_ID: &str = "test-client-id";

/// Config pointing both the OAuth and the API URL at the mock server.
pub(crate) fn config(server: &MockServer) -> BlizzardConfig {
    BlizzardConfig {
        client_id: CLIENT_ID.to_owned(),
        client_secret: SECRET.to_owned(),
        oauth_url: server.uri(),
        api_url: server.uri(),
        namespace_dynamic: "dynamic-forever-eu".to_owned(),
        namespace_static: "static-forever-eu".to_owned(),
        namespace_item_fallback: "static-classic1x-eu".to_owned(),
        locale: "en_US".to_owned(),
        ruleset_id: 1,
    }
}

/// A client on a clock fixed at 2026-11-30 12:00 UTC; the clock is returned for advancing.
pub(crate) fn client(server: &MockServer) -> (BlizzardClient, FixedClock) {
    let clock = FixedClock::new(datetime!(2026-11-30 12:00:00 UTC));
    let client = BlizzardClient::new(config(server), Arc::new(clock.clone())).unwrap();
    (client, clock)
}

/// Mount a token endpoint that hands out `token` for `expires_in` seconds, at most `times` times.
pub(crate) async fn mount_token(server: &MockServer, token: &str, expires_in: i64, times: u64) {
    Mock::given(method("POST"))
        .and(path("/token"))
        .and(basic_auth(CLIENT_ID, SECRET))
        .and(body_string_contains("grant_type=client_credentials"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "access_token": token,
            "token_type": "bearer",
            "expires_in": expires_in,
        })))
        .up_to_n_times(times)
        .expect(times)
        .mount(server)
        .await;
}
