//! The log lines of a request carry its request ID. This test has its own binary: tracing
//! caches which callsites are enabled per process, so other tests' subscribers must not run
//! beside it.

#[path = "../../persistence/tests/common/mod.rs"]
mod common;
#[path = "../../persistence/tests/common/read_fixtures.rs"]
#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
mod fixtures;
#[path = "support/http_full.rs"]
#[expect(dead_code, reason = "this file uses part of the shared helper")]
mod http_full;
mod support;

use std::sync::Arc;

use common::TestDb;
use http_full::get_with;
use support::{app_state, fixed_clock};

/// A log writer that collects what is written.
#[derive(Clone, Default)]
struct Captured(Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Captured {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().map_err(|_| std::io::Error::other("poisoned"))?.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Install a subscriber that collects every line at info level and above for as long as the
/// returned guard lives.
fn capture() -> (Captured, tracing::subscriber::DefaultGuard) {
    let captured = Captured::default();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_ansi(false)
        .with_writer({
            let captured = captured.clone();
            move || captured.clone()
        })
        .finish();
    (captured, tracing::subscriber::set_default(subscriber))
}

#[actix_web::test]
async fn the_log_lines_of_a_request_carry_its_request_id() {
    let db = TestDb::new().await;
    let state = app_state(&db, &fixed_clock());
    let (captured, guard) = capture();
    let sent = "3f2504e0-4f89-41d3-9a0c-0305e82c3301";

    get_with(&state, "/api/v1/nothing-here", &[("x-request-id", sent)]).await;

    drop(guard);
    let logged = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
    assert!(logged.contains(&format!("request_id={sent}")), "the log carries the id: {logged}");
    assert!(logged.contains("request rejected"), "a rejected request is logged: {logged}");
    db.teardown().await;
}

#[actix_web::test]
async fn a_line_logged_inside_the_handler_carries_the_request_id_too() {
    let db = TestDb::new().await;
    let state = app_state(&db, &fixed_clock());
    // The handler fails on a missing table: the error mapping logs the cause from inside the
    // request, before the closing line of the span.
    sqlx::query("DROP TABLE markets CASCADE").execute(&db.pool).await.unwrap();
    let (captured, guard) = capture();
    let sent = "7c9e6679-7425-40de-944b-e07fc1f90ae7";

    let answer = get_with(&state, "/api/v1/markets", &[("x-request-id", sent)]).await;

    drop(guard);
    assert_eq!(answer.status, 500, "the missing table is an internal error: {}", answer.body);
    let logged = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
    let inside = logged
        .lines()
        .find(|line| line.contains("storage query failed"))
        .unwrap_or_else(|| panic!("the handler's error line is logged: {logged}"));
    assert!(
        inside.contains(&format!("request_id={sent}")),
        "the line from inside the handler carries the id: {inside}"
    );
    db.teardown().await;
}
