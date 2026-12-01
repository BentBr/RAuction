//! The times a header needs: when the newest check happened and when Blizzard's next
//! publication is expected, per kind of a house and per ruleset.
#![expect(clippy::unwrap_used, reason = "helper fns outside #[test]: unwrap is the assertion")]

#[path = "../../persistence/tests/common/mod.rs"]
mod common;
#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
#[path = "../../persistence/tests/common/read_fixtures.rs"]
mod fixtures;
#[expect(dead_code, reason = "this file uses part of the shared helpers")]
#[path = "support/http.rs"]
mod http;
#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
#[path = "../../persistence/tests/common/read_ruleset_fixtures.rs"]
mod ruleset_fixtures;
#[expect(dead_code, reason = "this file uses part of the shared helpers")]
mod support;

use common::TestDb;
use http::ok;
use rauction_api::AppState;
use rauction_domain::{FixedClock, HouseId, HouseSet, SnapshotKind};
use rauction_persistence::store_snapshot;
use ruleset_fixtures::{PVP, seed_rulesets};
use serde_json::Value;
use support::app_state;
use time::OffsetDateTime;
use time::macros::datetime;

const NOW: OffsetDateTime = datetime!(2026-12-01 12:00:00 UTC);

/// An empty snapshot of `kind` for `house`, whose scan started at `started` and which Blizzard
/// published at `modified`.
async fn published(
    db: &TestDb,
    house: HouseId,
    kind: SnapshotKind,
    started: OffsetDateTime,
    modified: OffsetDateTime,
) {
    store_snapshot(&db.pool, house, kind, started, modified, &[], 0).await.unwrap();
}

/// `PvP` alliance: items published 11:30 (scanned 11:35), commodities published 08:10 (scanned
/// 08:15, so overdue by several periods); horde: items published 11:45 (scanned 11:50) and no
/// commodities yet; the neutral house and the whole Normal ruleset were never scanned.
async fn seeded() -> (TestDb, AppState) {
    let db = TestDb::new().await;
    seed_rulesets(&db).await;
    let items = SnapshotKind::Items;
    let commodities = SnapshotKind::Commodities;
    published(&db, PVP[0], items, datetime!(2026-12-01 11:35 UTC), datetime!(2026-12-01 11:30 UTC))
        .await;
    published(
        &db,
        PVP[0],
        commodities,
        datetime!(2026-12-01 08:15 UTC),
        datetime!(2026-12-01 08:10 UTC),
    )
    .await;
    published(&db, PVP[1], items, datetime!(2026-12-01 11:50 UTC), datetime!(2026-12-01 11:45 UTC))
        .await;
    let sets = vec![HouseSet::new("pvp", 110, 113, 116), HouseSet::new("normal", 111, 114, 117)];
    let state = app_state(&db, &FixedClock::new(NOW)).with_house_sets(sets);
    (db, state)
}

fn ruleset<'a>(body: &'a Value, key: &str) -> &'a Value {
    body["data"].as_array().unwrap().iter().find(|r| r["key"] == key).unwrap()
}

#[actix_web::test]
async fn each_kind_says_when_the_next_publication_is_expected() {
    let (db, state) = seeded().await;

    let body = ok(&state, "/api/v1/rulesets").await;

    let markets = &ruleset(&body, "pvp")["markets"];
    assert_eq!(markets[0]["items"]["next_expected_at"], "2026-12-01T12:30:00Z", "fresh");
    assert_eq!(
        markets[0]["commodities"]["next_expected_at"], "2026-12-01T12:10:00Z",
        "overdue by several periods: moved forward by whole periods"
    );
    assert_eq!(markets[1]["items"]["next_expected_at"], "2026-12-01T12:45:00Z", "horde items");
    assert!(markets[1]["commodities"]["next_expected_at"].is_null(), "nothing published yet");
    assert!(markets[2]["items"]["next_expected_at"].is_null(), "an unscanned house");
    db.teardown().await;
}

#[actix_web::test]
async fn a_ruleset_gives_its_newest_check_and_its_earliest_expected_publication() {
    let (db, state) = seeded().await;

    let body = ok(&state, "/api/v1/rulesets").await;

    let pvp = ruleset(&body, "pvp");
    assert_eq!(pvp["last_scan_at"], "2026-12-01T11:50:00Z", "the newest of all houses and kinds");
    assert_eq!(pvp["next_expected_at"], "2026-12-01T12:10:00Z", "the earliest expected one");
    let normal = ruleset(&body, "normal");
    assert!(normal["last_scan_at"].is_null(), "never scanned");
    assert!(normal["next_expected_at"].is_null(), "nothing published yet");
    db.teardown().await;
}

#[actix_web::test]
async fn the_market_list_carries_the_same_per_kind_time() {
    let (db, state) = seeded().await;

    let body = ok(&state, "/api/v1/markets").await;

    let alliance = body["data"].as_array().unwrap().iter().find(|m| m["house_id"] == 110).unwrap();
    assert_eq!(alliance["items"]["next_expected_at"], "2026-12-01T12:30:00Z");
    assert_eq!(alliance["commodities"]["next_expected_at"], "2026-12-01T12:10:00Z");
    db.teardown().await;
}

#[actix_web::test]
async fn the_expected_period_is_the_configured_one() {
    let (db, state) = seeded().await;

    let body = ok(&state.with_expected_period_seconds(1800), "/api/v1/markets").await;

    let alliance = body["data"].as_array().unwrap().iter().find(|m| m["house_id"] == 110).unwrap();
    assert_eq!(alliance["items"]["next_expected_at"], "2026-12-01T12:00:00Z", "11:30 plus 30 min");
    db.teardown().await;
}
