//! Token handling: caching, refresh by expiry and by 401, and secret hygiene.

mod common;

use common::{CLIENT_ID, SECRET, client, config, mount_token};
use rauction_blizzard::BlizzardClient;
use rauction_domain::{AuctionSource, FixedClock, HouseId, SnapshotKind, SourceError};
use time::Duration;
use time::macros::datetime;
use wiremock::matchers::{bearer_token, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const INDEX: &str = include_str!("fixtures/index.json");

async fn mount_index(server: &MockServer, token: &str, status: u16, times: u64) {
    let mut template = ResponseTemplate::new(status);
    if status == 200 {
        template = template.set_body_string(INDEX);
    }
    Mock::given(method("GET"))
        .and(path("/data/wow/ruleset/1/auctions/"))
        .and(query_param("namespace", "dynamic-forever-eu"))
        .and(bearer_token(token))
        .respond_with(template)
        .up_to_n_times(times)
        .mount(server)
        .await;
}

#[tokio::test]
async fn token_is_fetched_once_for_consecutive_requests() {
    let server = MockServer::start().await;
    mount_token(&server, "tok-1", 86_399, 1).await;
    mount_index(&server, "tok-1", 200, 10).await;
    let (client, _clock) = client(&server);

    client.houses().await.unwrap();
    client.houses().await.unwrap();
    // The token mock expects exactly one call and verifies it when the server drops.
}

#[tokio::test]
async fn token_is_refreshed_when_under_five_minutes_remain() {
    let server = MockServer::start().await;
    mount_token(&server, "tok-1", 400, 1).await;
    mount_token(&server, "tok-2", 86_399, 1).await;
    mount_index(&server, "tok-1", 200, 1).await;
    mount_index(&server, "tok-2", 200, 1).await;
    let (client, clock) = client(&server);

    client.houses().await.unwrap();
    clock.set(datetime!(2026-11-30 12:00:00 UTC) + Duration::seconds(150));
    client.houses().await.unwrap();
}

#[tokio::test]
async fn a_401_fetches_a_new_token_and_retries_once() {
    let server = MockServer::start().await;
    mount_token(&server, "tok-1", 86_399, 1).await;
    mount_token(&server, "tok-2", 86_399, 1).await;
    mount_index(&server, "tok-1", 401, 1).await;
    mount_index(&server, "tok-2", 200, 1).await;
    let (client, _clock) = client(&server);

    let houses = client.houses().await.unwrap();
    assert_eq!(houses.len(), 15, "second attempt succeeds");
}

#[tokio::test]
async fn two_401_in_a_row_is_an_auth_error() {
    let server = MockServer::start().await;
    mount_token(&server, "tok-1", 86_399, 1).await;
    mount_token(&server, "tok-2", 86_399, 1).await;
    mount_index(&server, "tok-1", 401, 1).await;
    mount_index(&server, "tok-2", 401, 1).await;
    let (client, _clock) = client(&server);

    assert_eq!(client.houses().await.unwrap_err(), SourceError::Auth, "no third try");
}

#[tokio::test]
async fn a_rejected_token_request_is_an_auth_error() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/token"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&server)
        .await;
    let (client, _clock) = client(&server);

    assert_eq!(client.houses().await.unwrap_err(), SourceError::Auth, "bad credentials");
}

#[tokio::test]
async fn a_malformed_token_response_does_not_echo_the_body() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/token"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_string(r#"{"access_token":"leaky-token-value","expires_in":"soon"}"#),
        )
        .mount(&server)
        .await;
    let (client, _clock) = client(&server);

    let err = client.houses().await.unwrap_err();
    assert!(matches!(err, SourceError::Decode(_)), "decode error: {err:?}");
    assert!(!format!("{err:?}").contains("leaky-token-value"), "token not echoed: {err:?}");
}

#[tokio::test]
async fn no_error_or_debug_output_contains_the_secret_or_the_token() {
    let server = MockServer::start().await;
    mount_token(&server, "tok-visible-check", 86_399, 3).await;
    for (status, house) in [(429_u16, 110), (503, 111)] {
        Mock::given(method("GET"))
            .and(path(format!("/data/wow/ruleset/1/auctions/{house}")))
            .respond_with(ResponseTemplate::new(status))
            .mount(&server)
            .await;
    }
    Mock::given(method("GET"))
        .and(path("/data/wow/ruleset/1/auctions/112"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("last-modified", "Mon, 30 Nov 2026 19:23:05 GMT")
                .set_body_string("{\"auctions\":[{\"id\":"),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/data/wow/ruleset/1/auctions/113"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&server)
        .await;
    let (client, _clock) = client(&server);

    let mut errors = Vec::new();
    for house in [110, 111, 112] {
        errors.push(client.snapshot(HouseId(house), SnapshotKind::Items, None).await.unwrap_err());
    }
    // 401 on both attempts forces a second token fetch.
    errors.push(client.snapshot(HouseId(113), SnapshotKind::Items, None).await.unwrap_err());
    // Transport failure: a client whose API URL is a closed port.
    // The mock servers are pooled, so reserve a port with a listener and close it instead.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let dead_uri = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let mut cfg = config(&server);
    cfg.api_url = dead_uri;
    let broken = BlizzardClient::new(
        cfg,
        std::sync::Arc::new(FixedClock::new(datetime!(2026-11-30 12:00:00 UTC))),
    )
    .unwrap();
    errors.push(broken.snapshot(HouseId(110), SnapshotKind::Items, None).await.unwrap_err());

    assert!(matches!(errors.first(), Some(SourceError::Status(429))), "429: {errors:?}");
    assert!(matches!(errors.get(1), Some(SourceError::Status(503))), "503: {errors:?}");
    assert!(matches!(errors.get(2), Some(SourceError::Decode(_))), "decode: {errors:?}");
    assert!(matches!(errors.get(3), Some(SourceError::Auth)), "auth: {errors:?}");
    assert!(matches!(errors.get(4), Some(SourceError::Http(_))), "http: {errors:?}");
    for err in &errors {
        for text in [format!("{err:?}"), err.to_string()] {
            assert!(!text.contains(SECRET), "secret leaked in {text}");
            assert!(!text.contains("tok-visible-check"), "token leaked in {text}");
        }
    }
    let client_debug = format!("{client:?}");
    assert!(!client_debug.contains(SECRET), "client Debug leaks the secret: {client_debug}");
    assert!(
        !client_debug.contains("tok-visible-check"),
        "client Debug leaks the token: {client_debug}"
    );
}

#[tokio::test]
async fn config_debug_redacts_the_secret() {
    let server = MockServer::start().await;
    let text = format!("{:?}", config(&server));
    assert!(!text.contains(SECRET), "secret printed: {text}");
    assert!(text.contains("\"***\""), "secret shown as ***: {text}");
    assert!(text.contains(CLIENT_ID), "the id is not secret: {text}");
}

#[tokio::test]
async fn an_oauth_url_that_already_ends_in_token_is_used_as_is() {
    let server = MockServer::start().await;
    mount_token(&server, "tok-1", 86_399, 1).await;
    mount_index(&server, "tok-1", 200, 1).await;
    let mut cfg = config(&server);
    cfg.oauth_url = format!("{}/token", server.uri());
    let client = BlizzardClient::new(
        cfg,
        std::sync::Arc::new(FixedClock::new(datetime!(2026-11-30 12:00:00 UTC))),
    )
    .unwrap();

    assert_eq!(client.houses().await.unwrap().len(), 15, "no /token/token request");
}
