//! One item of a ruleset with its faction figures and variants per faction.
#![expect(
    clippy::arithmetic_side_effects,
    reason = "test helpers outside #[test] fns: unwrap is the assertion, date arithmetic cannot overflow"
)]

#[path = "common/read_catalogue_fixtures.rs"]
mod catalogue_fixtures;
mod common;
#[path = "common/read_daily_fixtures.rs"]
mod daily_fixtures;
#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
#[path = "common/read_fixtures.rs"]
mod fixtures;
#[path = "common/read_ruleset_fixtures.rs"]
mod ruleset_fixtures;

use catalogue_fixtures::{catalogue_item, seed_catalogue, seed_classes};
use common::TestDb;
use daily_fixtures::{daily, today};
use fixtures::{handle, snapshot, t0};
use rauction_domain::{HouseId, ItemId, SnapshotKind};
use rauction_persistence::read::ruleset_item;
use ruleset_fixtures::{NORMAL, PVP, seed_rulesets};
use time::Duration;

/// Item 1 Linen Cloth is listed in the `PvP` alliance house in two variants (5 at 100 plain, 1 at
/// 400 as `b:5`) and in the horde house (10 at 120); item 4 is in the catalogue only; the Normal
/// alliance house lists item 1 too.
async fn seeded() -> TestDb {
    let db = TestDb::new().await;
    seed_rulesets(&db).await;
    seed_classes(&db).await;
    seed_catalogue(
        &db,
        &[
            catalogue_item(1, "Linen Cloth", "COMMON", 0, 1, 1),
            catalogue_item(4, "Dagger", "RARE", 2, 7, 5),
        ],
    )
    .await;
    snapshot(&db, PVP[0], SnapshotKind::Items, t0(), &[(1, 1, "", 5, 100), (2, 1, "b:5", 1, 400)])
        .await;
    snapshot(&db, PVP[1], SnapshotKind::Items, t0(), &[(3, 1, "", 10, 120)]).await;
    snapshot(&db, NORMAL[0], SnapshotKind::Items, t0(), &[(4, 1, "", 1, 1), (5, 888, "", 1, 9)])
        .await;
    for back in [1, 2] {
        daily(&db, PVP[0], 1, "", today() - Duration::days(back), 100, 8).await;
    }
    db
}

#[tokio::test]
async fn an_item_has_its_figures_and_its_variants_per_faction() {
    let db = seeded().await;

    let detail = ruleset_item(&handle(&db), "pvp", ItemId(1), today()).await.unwrap().unwrap();

    let row = &detail.row;
    assert_eq!(
        (row.name.as_str(), row.lowest_price, row.spread),
        ("Linen Cloth", Some(100), Some(20))
    );
    assert_eq!(
        (row.factions.alliance.min_price, row.factions.alliance.quantity),
        (Some(100), 6),
        "over both variants"
    );
    assert_eq!(row.factions.alliance.sold_per_day, 8, "the alliance estimate");
    assert_eq!(row.factions.horde.min_price, Some(120), "horde");
    assert_eq!(row.factions.neutral.min_price, None, "neutral does not list it");
    let keys = |variants: &[rauction_domain::views::ItemRow]| -> Vec<(String, Option<i64>)> {
        variants.iter().map(|v| (v.variant.as_str().to_owned(), v.min_price)).collect()
    };
    assert_eq!(
        keys(&detail.variants.alliance),
        vec![(String::new(), Some(100)), ("b:5".to_owned(), Some(400))],
        "alliance variants, cheapest first"
    );
    assert_eq!(keys(&detail.variants.horde), vec![(String::new(), Some(120))], "horde variants");
    assert_eq!(
        keys(&detail.variants.neutral),
        vec![(String::new(), None)],
        "a catalogue item nobody lists there has one priceless variant"
    );
    db.teardown().await;
}

#[tokio::test]
async fn the_same_item_in_another_ruleset_shows_that_rulesets_houses() {
    let db = seeded().await;

    let detail = ruleset_item(&handle(&db), "normal", ItemId(1), today()).await.unwrap().unwrap();

    assert_eq!(
        detail.row.factions.alliance.house_id,
        Some(HouseId(111)),
        "the Normal alliance house"
    );
    assert_eq!(detail.row.factions.alliance.min_price, Some(1), "its price");
    assert_eq!(detail.row.factions.horde.min_price, None, "nothing in the Normal horde house");
    db.teardown().await;
}

#[tokio::test]
async fn an_item_known_in_one_faction_only_is_known_for_the_ruleset() {
    let db = seeded().await;

    let detail = ruleset_item(&handle(&db), "normal", ItemId(888), today()).await.unwrap().unwrap();

    assert_eq!(detail.row.name, "Item #888", "listed, not in the catalogue");
    assert_eq!(detail.variants.alliance.len(), 1, "its variant in the house that lists it");
    assert!(detail.variants.horde.is_empty(), "the other houses do not know it");
    db.teardown().await;
}

#[tokio::test]
async fn an_unsold_catalogue_item_is_known_everywhere_and_unknown_items_and_rulesets_are_none() {
    let db = seeded().await;
    let conn = handle(&db);

    let dagger = ruleset_item(&conn, "pvp", ItemId(4), today()).await.unwrap().unwrap();
    assert_eq!((dagger.row.lowest_price, dagger.row.spread), (None, None), "nobody sells it");
    assert!(dagger.row.factions.values().iter().all(|f| f.quantity == 0), "no units");
    assert!(
        ruleset_item(&conn, "pvp", ItemId(999), today()).await.unwrap().is_none(),
        "unknown item"
    );
    assert!(
        ruleset_item(&conn, "nope", ItemId(1), today()).await.unwrap().is_none(),
        "unknown ruleset"
    );
    db.teardown().await;
}
