//! A shutdown request that arrives while the scanner is still starting up ends it cleanly.
//!
//! The database here is a socket that accepts connections and never answers, so start-up
//! hangs in the handshake until the request comes. Which signals set the request off is the
//! job of `run`, which installs the handlers before it connects; that wiring needs a real
//! signal and is not driven from a test.

#![expect(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] fns: unwrap is the assertion"
)]

use std::collections::HashMap;
use std::time::{Duration, Instant};

use rauction_config::{BlizzardSettings, DatabaseSettings, InstallationSettings, ScanSettings};
use rauction_scanner::{ScannerError, Settings, Shutdown, serve};
use tokio::net::TcpListener;

fn settings_for(database_url: &str) -> Settings {
    let map: HashMap<String, String> = [
        ("DATABASE_URL", database_url),
        ("BNET_CLIENT_ID", "placeholder-id"),
        ("BNET_CLIENT_SECRET", "placeholder-secret"),
    ]
    .into_iter()
    .map(|(key, value)| (key.to_owned(), value.to_owned()))
    .collect();
    Settings {
        database: DatabaseSettings::from_map(&map).unwrap(),
        blizzard: BlizzardSettings::from_map(&map).unwrap(),
        installation: InstallationSettings::from_map(&map).unwrap(),
        scan: ScanSettings::from_map(&map).unwrap(),
    }
}

/// A local port that accepts connections and keeps them open without ever replying.
async fn silent_server() -> (String, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let keeper = tokio::spawn(async move {
        while let Ok((connection, _)) = listener.accept().await {
            tokio::spawn(async move {
                let _open = connection;
                std::future::pending::<()>().await;
            });
        }
    });
    (format!("postgres://user:placeholder@{address}/rauction"), keeper)
}

#[tokio::test]
async fn a_request_during_startup_stops_the_scanner_with_success() {
    let (url, keeper) = silent_server().await;
    let (trigger, stop) = Shutdown::channel();
    let scanner = tokio::spawn(serve(settings_for(&url), stop));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!scanner.is_finished(), "start-up is still waiting for the database");

    let requested = Instant::now();
    trigger.trigger();
    let outcome = tokio::time::timeout(Duration::from_secs(2), scanner)
        .await
        .expect("the scanner stops promptly, long before the pool timeout")
        .unwrap();

    assert!(outcome.is_ok(), "a clean stop, not a startup failure: {outcome:?}");
    assert!(requested.elapsed() < Duration::from_secs(2), "stopped at once");
    keeper.abort();
}

#[tokio::test]
async fn without_a_request_a_database_that_never_answers_is_a_startup_error() {
    let (url, keeper) = silent_server().await;
    let (_trigger, stop) = Shutdown::channel();

    let outcome = serve(settings_for(&url), stop).await;

    assert!(
        matches!(outcome, Err(ScannerError::Persistence(_))),
        "the startup failure still surfaces: {outcome:?}"
    );
    keeper.abort();
}
