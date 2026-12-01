//! A database that cannot answer is 503, a slow query is cut off by the statement
//! timeout and answers 503 too, never 500.

#[path = "../../persistence/tests/common/mod.rs"]
mod common;
#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
#[path = "../../persistence/tests/common/read_fixtures.rs"]
mod fixtures;
#[path = "support/http.rs"]
mod http;
#[path = "../../persistence/tests/common/lock_fixtures.rs"]
mod lock_fixtures;
#[path = "support/seed.rs"]
mod seed;
mod support;

use std::sync::Arc;

use common::TestDb;
use fixtures::{items_snapshot, t0};
use http::{fails, ok};
use lock_fixtures::{lock_markets, with_statement_timeout};
use rauction_api::AppState;
use seed::add_markets;
use support::{app_state, fixed_clock};

#[actix_web::test]
async fn a_closed_pool_is_503_on_every_database_route() {
    let db = TestDb::new().await;
    let clock = fixed_clock();
    let state = app_state(&db, &clock);
    state.db.close().await;

    for route in [
        "/api/v1/markets",
        "/api/v1/categories",
        "/api/v1/markets/1/items",
        "/api/v1/markets/1/scans",
    ] {
        let body = fails(&state, route, 503, "unavailable").await;
        assert_eq!(body["error"]["message"], "the database is not reachable", "{route}");
    }
    db.teardown().await;
}

#[actix_web::test]
async fn a_query_cut_off_by_the_statement_timeout_is_503_unavailable() {
    let db = TestDb::new().await;
    add_markets(&db, &[(1, "Alliance")]).await;
    items_snapshot(&db, t0(), &[(1, 1, "", 1, 10)]).await;
    let clock = fixed_clock();
    let slow = with_statement_timeout(&db, 300).await;
    let state = AppState::new(slow, Arc::new(clock.clone()), support::deal_settings());
    ok(&state, "/api/v1/markets/1/items").await;
    // The test's own connection holds the markets table, so the API's lookup of the market waits.
    let held = lock_markets(&db).await;

    let body = fails(&state, "/api/v1/markets/1/items", 503, "unavailable").await;

    assert!(!body.to_string().contains("57014"), "no database detail: {body}");
    assert_eq!(
        body["error"]["message"], "the database did not answer in time",
        "a timeout is not reported as unreachable: {body}"
    );
    held.rollback().await.unwrap();
    db.teardown().await;
}
