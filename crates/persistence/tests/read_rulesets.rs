//! The rulesets with their markets and the houses of one ruleset.

mod common;
#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
#[path = "common/read_fixtures.rs"]
mod fixtures;
#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
#[path = "common/read_ruleset_fixtures.rs"]
mod ruleset_fixtures;

use common::TestDb;
use fixtures::{handle, snapshot, t0};
use rauction_domain::{Faction, HouseId, HouseSet, SnapshotKind};
use rauction_persistence::markets;
use rauction_persistence::read::{markets_overview, ruleset_houses, rulesets};
use ruleset_fixtures::{PVP, seed_rulesets, seed_sets};
use time::Duration;

#[tokio::test]
async fn each_ruleset_has_its_markets_in_faction_order_with_counts_and_times() {
    let db = TestDb::new().await;
    seed_rulesets(&db).await;
    snapshot(&db, PVP[1], SnapshotKind::Items, t0(), &[(1, 1, "", 1, 10), (2, 2, "", 1, 20)]).await;
    snapshot(
        &db,
        PVP[1],
        SnapshotKind::Commodities,
        t0() + Duration::minutes(5),
        &[(9, 9, "", 50, 1)],
    )
    .await;
    markets::touch_checked(&db.pool, PVP[1], SnapshotKind::Items, t0() + Duration::hours(1))
        .await
        .unwrap();

    let all = rulesets(&handle(&db)).await.unwrap();

    let keys: Vec<&str> = all.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(keys, vec!["normal", "pvp"], "ordered by key; the API restores configuration order");
    let pvp = all.iter().find(|r| r.key == "pvp").unwrap();
    let factions: Vec<(i32, Option<Faction>, &str)> =
        pvp.markets.iter().map(|m| (m.house_id.0, m.faction, m.name.as_str())).collect();
    assert_eq!(
        factions,
        vec![
            (110, Some(Faction::Alliance), "Alliance Auction House"),
            (113, Some(Faction::Horde), "Horde Auction House"),
            (116, Some(Faction::Neutral), "Blackwater Auction House"),
        ],
        "alliance, horde, neutral"
    );
    let horde = &pvp.markets[1];
    assert_eq!(
        (horde.items_listing_count, horde.commodities_listing_count),
        (2, 1),
        "counts per kind"
    );
    assert_eq!(horde.items_modified_at, Some(t0()), "modified time of the newest items scan");
    assert_eq!(horde.items_checked_at, Some(t0() + Duration::hours(1)), "checked time");
    assert_eq!(horde.ruleset.as_deref(), Some("pvp"), "the market names its ruleset");
    db.teardown().await;
}

#[tokio::test]
async fn houses_that_no_set_names_are_not_in_a_ruleset_but_stay_in_the_overview() {
    let db = TestDb::new().await;
    seed_rulesets(&db).await;
    markets::upsert(
        &db.pool,
        &[rauction_domain::House { id: HouseId(112), name: "Empty".to_owned() }],
    )
    .await
    .unwrap();

    let all = rulesets(&handle(&db)).await.unwrap();
    let overview = markets_overview(&handle(&db)).await.unwrap();

    let in_sets: usize = all.iter().map(|r| r.markets.len()).sum();
    assert_eq!(in_sets, 6, "only the six configured houses");
    let empty = overview.iter().find(|m| m.house_id == HouseId(112)).unwrap();
    assert_eq!((empty.ruleset.as_deref(), empty.faction), (None, None), "neither");
    db.teardown().await;
}

#[tokio::test]
async fn a_ruleset_with_a_missing_house_lists_the_markets_it_has() {
    let db = TestDb::new().await;
    seed_sets(&db, &[HouseSet::new("pvp", 110, 113, 116)]).await;
    sqlx::query("DELETE FROM markets WHERE house_id = 113").execute(&db.pool).await.unwrap();

    let all = rulesets(&handle(&db)).await.unwrap();
    let houses = ruleset_houses(&handle(&db), "pvp").await.unwrap().unwrap();

    assert_eq!(all[0].markets.len(), 2, "two markets are stored");
    assert_eq!(
        (houses.alliance, houses.horde, houses.neutral),
        (Some(HouseId(110)), None, Some(HouseId(116))),
        "the missing faction has no house"
    );
    db.teardown().await;
}

#[tokio::test]
async fn the_houses_of_an_unknown_ruleset_are_none_and_no_rulesets_is_an_empty_list() {
    let db = TestDb::new().await;
    assert!(rulesets(&handle(&db)).await.unwrap().is_empty(), "nothing assigned yet");
    seed_rulesets(&db).await;

    assert!(ruleset_houses(&handle(&db), "nope").await.unwrap().is_none(), "unknown key");
    let normal = ruleset_houses(&handle(&db), "normal").await.unwrap().unwrap();
    assert_eq!(normal.horde, Some(HouseId(114)), "a known key");
    db.teardown().await;
}
