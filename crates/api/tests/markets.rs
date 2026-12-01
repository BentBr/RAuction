//! The market list, the category tree and the scan log.
#![expect(
    clippy::arithmetic_side_effects,
    reason = "helper fns outside #[test]: unwrap is the assertion; time arithmetic in fixtures cannot overflow"
)]

#[path = "../../persistence/tests/common/read_catalogue_fixtures.rs"]
mod catalogue_fixtures;
#[path = "../../persistence/tests/common/mod.rs"]
mod common;
#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
#[path = "../../persistence/tests/common/read_fixtures.rs"]
mod fixtures;
#[path = "support/http.rs"]
mod http;
#[path = "support/seed.rs"]
mod seed;
mod support;

use catalogue_fixtures::{catalogue_item, seed_catalogue, seed_classes};
use common::TestDb;
use fixtures::{HOUSE, items_snapshot, snapshot, t0};
use http::{fails, ok};
use rauction_domain::{STORAGE_FAILURE_PREFIX, SnapshotKind};
use rauction_persistence::record_failure;
use seed::add_markets;
use support::{app_state, fixed_clock};
use time::Duration;

#[actix_web::test]
async fn markets_show_counts_and_times_per_kind_and_mark_an_empty_house() {
    let db = TestDb::new().await;
    add_markets(&db, &[(1, "Alliance"), (2, "Horde")]).await;
    items_snapshot(&db, t0(), &[(1, 1, "", 1, 10), (2, 2, "", 3, 20)]).await;
    snapshot(
        &db,
        HOUSE,
        SnapshotKind::Commodities,
        t0() + Duration::minutes(5),
        &[(9, 9, "", 50, 1)],
    )
    .await;
    let clock = fixed_clock();
    let state = app_state(&db, &clock);

    let body = ok(&state, "/api/v1/markets").await;

    let alliance = &body["data"][0];
    assert_eq!((&alliance["house_id"], &alliance["name"]), (&1.into(), &"Alliance".into()));
    assert_eq!(alliance["items"]["listing_count"], 2, "item listings: {alliance}");
    assert_eq!(alliance["commodities"]["listing_count"], 1, "commodity listings");
    assert_eq!(alliance["items"]["last_modified_at"], "2026-11-30T10:00:00Z", "RFC 3339 UTC");
    assert_eq!(alliance["commodities"]["last_modified_at"], "2026-11-30T10:05:00Z");
    assert!(alliance["items"]["last_checked_at"].is_string(), "checked time: {alliance}");
    assert_eq!(alliance["empty"], false, "has listings");
    let horde = &body["data"][1];
    assert_eq!(horde["empty"], true, "no listing of either kind: {horde}");
    assert_eq!(horde["items"]["listing_count"], 0, "zero count");
    assert!(horde["items"]["last_checked_at"].is_null(), "never checked");
    assert_eq!(body["meta"], serde_json::json!({"page": 1, "size": 50, "total": 2}), "meta");
    db.teardown().await;
}

#[actix_web::test]
async fn markets_are_paged_and_bad_paging_is_400() {
    let db = TestDb::new().await;
    add_markets(&db, &[(1, "Alliance"), (2, "Horde"), (3, "Blackwater")]).await;
    let clock = fixed_clock();
    let state = app_state(&db, &clock);

    let second = ok(&state, "/api/v1/markets?page=2&size=2").await;
    assert_eq!(second["data"].as_array().unwrap().len(), 1, "the third market: {second}");
    assert_eq!(second["meta"]["total"], 3, "total over all pages");
    let past = ok(&state, "/api/v1/markets?page=5").await;
    assert!(past["data"].as_array().unwrap().is_empty(), "past the end");
    fails(&state, "/api/v1/markets?size=101", 400, "invalid_parameter").await;
    fails(&state, "/api/v1/markets?page=0", 400, "invalid_parameter").await;
    db.teardown().await;
}

#[actix_web::test]
async fn categories_list_classes_with_their_subclasses() {
    let db = TestDb::new().await;
    seed_classes(&db).await;
    seed_catalogue(&db, &[catalogue_item(1, "Iron Sword", "EPIC", 2, 7, 20)]).await;
    let clock = fixed_clock();
    let state = app_state(&db, &clock);

    let body = ok(&state, "/api/v1/categories").await;

    assert_eq!(
        body["data"],
        serde_json::json!([
            {"id": 0, "name": "Consumable", "subclasses": [{"id": 1, "name": "Potion"}]},
            {"id": 2, "name": "Weapon", "subclasses": [{"id": 7, "name": "Sword"}, {"id": 8, "name": "Axe"}]},
            {"id": 9, "name": "Recipe", "subclasses": []},
        ])
    );
    assert_eq!(body["meta"]["total"], 3, "total classes");
    fails(&state, "/api/v1/categories?size=0", 400, "invalid_parameter").await;
    db.teardown().await;
}

#[actix_web::test]
async fn the_scan_log_is_newest_first_with_failures_and_paged() {
    let db = TestDb::new().await;
    add_markets(&db, &[(1, "Alliance")]).await;
    items_snapshot(&db, t0(), &[(1, 1, "", 1, 10)]).await;
    record_failure(
        &db.pool,
        HOUSE,
        SnapshotKind::Items,
        t0() + Duration::hours(1),
        "http error: timed out",
    )
    .await
    .unwrap();
    items_snapshot(&db, t0() + Duration::hours(2), &[(1, 1, "", 1, 11), (2, 2, "", 1, 12)]).await;
    let clock = fixed_clock();
    let state = app_state(&db, &clock);

    let body = ok(&state, "/api/v1/markets/1/scans").await;

    let statuses: Vec<&str> =
        body["data"].as_array().unwrap().iter().map(|s| s["status"].as_str().unwrap()).collect();
    assert_eq!(statuses, vec!["ok", "failed", "ok"], "newest first: {body}");
    let newest = &body["data"][0];
    assert_eq!((&newest["kind"], &newest["listing_count"]), (&"items".into(), &2.into()));
    assert_eq!(newest["started_at"], "2026-11-30T12:00:00Z", "RFC 3339 UTC");
    assert_eq!(newest["source_modified_at"], "2026-11-30T12:00:00Z", "source time");
    let failed = &body["data"][1];
    assert_eq!(failed["error"], "source_unavailable", "the failure category: {failed}");
    assert!(failed["source_modified_at"].is_null(), "a failure has no source time");
    assert_eq!(body["meta"], serde_json::json!({"page": 1, "size": 50, "total": 3}), "meta");

    let paged = ok(&state, "/api/v1/markets/1/scans?page=2&size=2").await;
    assert_eq!(paged["data"].as_array().unwrap().len(), 1, "the last scan: {paged}");
    fails(&state, "/api/v1/markets/1/scans?size=101", 400, "invalid_parameter").await;
    fails(&state, "/api/v1/markets/7/scans", 404, "not_found").await;
    db.teardown().await;
}

#[actix_web::test]
async fn stored_error_text_is_never_returned_only_its_category() {
    let db = TestDb::new().await;
    add_markets(&db, &[(1, "Alliance")]).await;
    let storage = format!(
        "{STORAGE_FAILURE_PREFIX} duplicate key value violates unique constraint \"scans_ok_unique\" (house_id)=(1)"
    );
    let stored = [
        ("authentication failed", "source_auth"),
        ("unexpected status 502", "source_status"),
        ("decode error: expected value at line 1, header x-secret: abc", "source_decode"),
        (storage.as_str(), "storage"),
        ("nothing we know", "unknown"),
    ];
    for (minutes, (text, _)) in (1_i64..).zip(stored) {
        record_failure(
            &db.pool,
            HOUSE,
            SnapshotKind::Items,
            t0() + Duration::minutes(minutes),
            text,
        )
        .await
        .unwrap();
    }
    items_snapshot(&db, t0() + Duration::hours(1), &[(1, 1, "", 1, 10)]).await;
    let clock = fixed_clock();
    let state = app_state(&db, &clock);

    let body = ok(&state, "/api/v1/markets/1/scans").await;

    let kinds: Vec<&str> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["error"].as_str().unwrap_or("null"))
        .collect();
    assert_eq!(
        kinds,
        vec!["null", "unknown", "storage", "source_decode", "source_status", "source_auth"],
        "newest first, null for the scan that did not fail: {body}"
    );
    let text = body.to_string();
    for leaked in ["scans_ok_unique", "house_id", "x-secret", "expected value", "duplicate key"] {
        assert!(!text.contains(leaked), "{leaked} leaked: {text}");
    }
    db.teardown().await;
}
