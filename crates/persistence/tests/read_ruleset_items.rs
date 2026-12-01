//! The item list of a ruleset: one row per item with the figures of its three factions.
#![expect(
    clippy::unwrap_used,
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
use rauction_domain::views::{
    FactionSelection, ItemFilter, Page, RulesetHouses, RulesetItemQuery, RulesetItemRow,
    RulesetItemSort,
};
use rauction_domain::{Faction, HouseId, ItemId, SnapshotKind};
use rauction_persistence::catalogue::record_lookup_failed;
use rauction_persistence::read::{list_ruleset_items, ruleset_houses};
use ruleset_fixtures::{NORMAL, PVP, seed_rulesets};
use time::Duration;

async fn items_snapshot_of(db: &TestDb, house: HouseId, rows: &[fixtures::Row]) {
    snapshot(db, house, SnapshotKind::Items, t0(), rows).await;
}

/// Catalogue: 1 Linen Cloth (consumable), 2 Iron Sword (weapon sword, epic, level 20),
/// 3 Bronze Axe (weapon axe), 4 Unsold Dagger. Listings in the `PvP` houses:
/// item 1 in alliance (3 at 90 plain and 5 at 100 plain, 1 at 400 as `b:5`), in horde 10 at 120
/// and as a commodity in neutral 50 at 95; item 2 alliance 1 at 5000 and horde 1 at 4000;
/// item 3 horde 2 at 700; an item 999999 the catalogue lacks in neutral at 42. The Normal
/// alliance house lists item 1 at 1, which must not show in the `PvP` list.
async fn seeded() -> TestDb {
    let db = TestDb::new().await;
    seed_rulesets(&db).await;
    seed_classes(&db).await;
    seed_catalogue(
        &db,
        &[
            catalogue_item(1, "Linen Cloth", "COMMON", 0, 1, 1),
            catalogue_item(2, "Iron Sword", "EPIC", 2, 7, 20),
            catalogue_item(3, "Bronze Axe", "COMMON", 2, 8, 30),
            catalogue_item(4, "Unsold Dagger", "RARE", 2, 7, 40),
        ],
    )
    .await;
    items_snapshot_of(
        &db,
        PVP[0],
        &[(1, 1, "", 5, 100), (2, 1, "", 3, 90), (3, 2, "", 1, 5000), (4, 1, "b:5", 1, 400)],
    )
    .await;
    items_snapshot_of(&db, PVP[1], &[(5, 1, "", 10, 120), (6, 2, "", 1, 4000), (7, 3, "", 2, 700)])
        .await;
    snapshot(&db, PVP[2], SnapshotKind::Commodities, t0(), &[(8, 1, "", 50, 95)]).await;
    items_snapshot_of(&db, PVP[2], &[(9, 999_999, "", 1, 42)]).await;
    items_snapshot_of(&db, NORMAL[0], &[(10, 1, "", 1, 1)]).await;
    db
}

/// The houses of the stored ruleset `key`, resolved once like the API does.
async fn houses_of(db: &TestDb, key: &str) -> RulesetHouses {
    ruleset_houses(&handle(db), key).await.unwrap().unwrap()
}

async fn list(
    db: &TestDb,
    filter: &ItemFilter,
    sort: RulesetItemSort,
    desc: bool,
) -> Vec<RulesetItemRow> {
    let houses = houses_of(db, "pvp").await;
    list_ruleset_items(&handle(db), &houses, &query(filter, sort, desc), Page::new(1, 100), today())
        .await
        .unwrap()
        .0
}

fn query(filter: &ItemFilter, sort: RulesetItemSort, desc: bool) -> RulesetItemQuery {
    RulesetItemQuery { filter: filter.clone(), factions: FactionSelection::all(), sort, desc }
}

async fn list_of(
    db: &TestDb,
    factions: &[Faction],
    filter: &ItemFilter,
    sort: RulesetItemSort,
) -> (Vec<RulesetItemRow>, i64) {
    let query = RulesetItemQuery {
        filter: filter.clone(),
        factions: FactionSelection::of(factions),
        sort,
        desc: false,
    };
    let houses = houses_of(db, "pvp").await;
    list_ruleset_items(&handle(db), &houses, &query, Page::new(1, 100), today()).await.unwrap()
}

fn listed() -> ItemFilter {
    ItemFilter { listed_only: true, ..ItemFilter::default() }
}

fn ids(rows: &[RulesetItemRow]) -> Vec<i32> {
    rows.iter().map(|r| r.item_id.0).collect()
}

#[tokio::test]
async fn a_row_has_the_figures_of_all_three_factions_and_the_comparison() {
    let db = seeded().await;

    let rows = list(&db, &listed(), RulesetItemSort::Name, false).await;

    assert_eq!(ids(&rows), vec![3, 2, 999_999, 1], "Bronze Axe, Iron Sword, Item #999999, Linen");
    let linen = rows.iter().find(|r| r.item_id == ItemId(1)).unwrap();
    let figures = linen.factions.map(|_, f| (f.house_id, f.min_price, f.quantity));
    assert_eq!(
        (figures.alliance, figures.horde, figures.neutral),
        (
            (Some(HouseId(110)), Some(90), 9),
            (Some(HouseId(113)), Some(120), 10),
            (Some(HouseId(116)), Some(95), 50),
        ),
        "lowest price and units over all variants and both kinds, per faction"
    );
    assert_eq!((linen.lowest_price, linen.spread), (Some(90), Some(30)), "lowest, spread");
    assert_eq!((linen.name.as_str(), linen.quality.as_deref()), ("Linen Cloth", Some("COMMON")));
    assert_eq!((linen.class_id, linen.subclass_id), (Some(0), Some(1)), "catalogue category");
    db.teardown().await;
}

#[tokio::test]
async fn an_item_missing_in_a_faction_has_no_price_there_and_few_listers_have_no_spread() {
    let db = seeded().await;

    let rows = list(&db, &listed(), RulesetItemSort::Name, false).await;

    let sword = rows.iter().find(|r| r.item_id == ItemId(2)).unwrap();
    assert_eq!(sword.factions.neutral.min_price, None, "not listed in neutral");
    assert_eq!(sword.factions.neutral.quantity, 0, "no units");
    assert_eq!(sword.factions.neutral.house_id, Some(HouseId(116)), "the house is still named");
    assert_eq!(
        (sword.lowest_price, sword.spread),
        (Some(4000), Some(1000)),
        "two factions list it"
    );
    let axe = rows.iter().find(|r| r.item_id == ItemId(3)).unwrap();
    assert_eq!((axe.lowest_price, axe.spread), (Some(700), None), "one faction: no spread");
    let unknown = rows.iter().find(|r| r.item_id == ItemId(999_999)).unwrap();
    assert_eq!(unknown.name, "Item #999999", "unnamed item");
    assert_eq!((unknown.class_id, unknown.quality.as_deref()), (None, None), "no category");
    db.teardown().await;
}

#[tokio::test]
async fn listed_only_off_adds_unsold_catalogue_items_but_not_placeholders() {
    let db = seeded().await;
    record_lookup_failed(&db.pool, ItemId(77), t0()).await.unwrap();

    let rows = list(&db, &ItemFilter::default(), RulesetItemSort::Name, false).await;

    assert_eq!(ids(&rows), vec![3, 2, 999_999, 1, 4], "the dagger last: it has no price");
    let dagger = rows.last().unwrap();
    assert_eq!((dagger.lowest_price, dagger.spread), (None, None), "nobody sells it");
    assert!(dagger.factions.values().iter().all(|f| f.quantity == 0), "no units");
    db.teardown().await;
}

#[tokio::test]
async fn another_ruleset_has_its_own_rows() {
    let db = seeded().await;

    let normal = houses_of(&db, "normal").await;
    let (rows, total) = list_ruleset_items(
        &handle(&db),
        &normal,
        &query(&listed(), RulesetItemSort::Name, false),
        Page::new(1, 10),
        today(),
    )
    .await
    .unwrap();

    assert_eq!((ids(&rows), total), (vec![1], 1), "only what the Normal houses list");
    assert_eq!(rows[0].factions.alliance.min_price, Some(1), "its alliance price");
    assert_eq!(rows[0].factions.horde.min_price, None, "nothing in the Normal horde house");
    assert!(
        ruleset_houses(&handle(&db), "nope").await.unwrap().is_none(),
        "an unknown ruleset has no houses to list"
    );
    db.teardown().await;
}

#[tokio::test]
async fn sorting_by_name_lowest_price_a_faction_price_and_quantity() {
    let db = seeded().await;
    let by = |sort, desc| {
        let db = &db;
        async move { ids(&list(db, &listed(), sort, desc).await) }
    };

    assert_eq!(by(RulesetItemSort::Name, true).await, vec![1, 999_999, 2, 3], "name desc");
    assert_eq!(by(RulesetItemSort::LowestPrice, false).await, vec![999_999, 1, 3, 2], "lowest asc");
    assert_eq!(by(RulesetItemSort::LowestPrice, true).await, vec![2, 3, 1, 999_999], "lowest desc");
    assert_eq!(
        by(RulesetItemSort::Price(Faction::Alliance), false).await,
        vec![1, 2, 3, 999_999],
        "alliance asc: the items it does not list come last, by id"
    );
    assert_eq!(
        by(RulesetItemSort::Price(Faction::Alliance), true).await,
        vec![2, 1, 3, 999_999],
        "alliance desc: missing prices still last"
    );
    assert_eq!(by(RulesetItemSort::Price(Faction::Horde), false).await, vec![1, 3, 2, 999_999]);
    assert_eq!(by(RulesetItemSort::Price(Faction::Neutral), false).await, vec![999_999, 1, 2, 3]);
    assert_eq!(by(RulesetItemSort::Quantity, true).await, vec![1, 2, 3, 999_999], "units desc");
    assert_eq!(by(RulesetItemSort::Quantity, false).await, vec![999_999, 2, 3, 1], "units asc");
    db.teardown().await;
}

#[tokio::test]
async fn sorting_by_spread_puts_the_items_without_one_last_either_way() {
    let db = seeded().await;
    let by = |desc| {
        let db = &db;
        async move { ids(&list(db, &listed(), RulesetItemSort::Spread, desc).await) }
    };

    assert_eq!(by(false).await, vec![1, 2, 3, 999_999], "30, 1000, then none by id");
    assert_eq!(by(true).await, vec![2, 1, 3, 999_999], "1000, 30, then none by id");
    db.teardown().await;
}

#[tokio::test]
async fn sold_per_day_is_per_faction_and_the_sort_uses_their_sum() {
    let db = seeded().await;
    for back in [1, 2] {
        let day = today() - Duration::days(back);
        daily(&db, PVP[0], 1, "", day, 100, 7).await;
        daily(&db, PVP[1], 1, "", day, 120, 3).await;
        daily(&db, PVP[0], 2, "", day, 5000, 6).await;
        daily(&db, NORMAL[0], 3, "", day, 5000, 99).await;
    }
    daily(&db, PVP[0], 2, "", today() - Duration::days(3), 5000, 6).await;
    // The alliance house has data on 3 days, the horde house on 2. Item 2 in alliance: 18 units
    // over 3 days is 6 a day; item 1: 14 over 3 days is 4 and 6 over 2 days is 3, 7 a day in total.

    let rows = list(&db, &listed(), RulesetItemSort::SoldPerDay, true).await;

    assert_eq!(ids(&rows), vec![1, 2, 3, 999_999], "7 a day, 6, then 0 by id");
    let linen = &rows[0];
    let sold = linen.factions.map(|_, f| f.sold_per_day);
    assert_eq!((sold.alliance, sold.horde, sold.neutral), (4, 3, 0), "per faction");
    assert_eq!(rows[2].factions.alliance.sold_per_day, 0, "another ruleset's sales do not count");
    let by_name = list(&db, &listed(), RulesetItemSort::Name, false).await;
    assert_eq!(by_name[1].factions.alliance.sold_per_day, 6, "also loaded when not sorting by it");
    let ascending = list(&db, &listed(), RulesetItemSort::SoldPerDay, false).await;
    assert_eq!(ids(&ascending), vec![3, 999_999, 2, 1], "0 by id, then 6, 7");

    let query = RulesetItemQuery {
        filter: listed(),
        factions: FactionSelection::of(&[Faction::Alliance]),
        sort: RulesetItemSort::SoldPerDay,
        desc: true,
    };
    let (alliance, _) = list_ruleset_items(
        &handle(&db),
        &houses_of(&db, "pvp").await,
        &query,
        Page::new(1, 100),
        today(),
    )
    .await
    .unwrap();
    assert_eq!(
        ids(&alliance),
        vec![2, 1],
        "6 a day beats the alliance's 4 when the horde's 3 does not count"
    );
    db.teardown().await;
}

#[tokio::test]
async fn the_price_filter_applies_to_the_lowest_price_across_the_factions() {
    let db = seeded().await;
    let priced = |min, max| ItemFilter { price_min: min, price_max: max, ..listed() };

    let at_least = list(&db, &priced(Some(100), None), RulesetItemSort::Name, false).await;
    let at_most = list(&db, &priced(None, Some(90)), RulesetItemSort::Name, false).await;
    let band = list(&db, &priced(Some(42), Some(700)), RulesetItemSort::Name, false).await;

    assert_eq!(ids(&at_least), vec![3, 2], "item 1 has 90 in alliance, so its lowest is under 100");
    assert_eq!(ids(&at_most), vec![999_999, 1], "inclusive bound");
    assert_eq!(ids(&band), vec![3, 999_999, 1], "both bounds inclusive");
    db.teardown().await;
}

#[tokio::test]
async fn search_class_quality_and_level_filters_narrow_the_list() {
    let db = seeded().await;
    let conn = &db;
    let with = |filter: ItemFilter| async move {
        ids(&list(conn, &ItemFilter { listed_only: true, ..filter }, RulesetItemSort::Name, false)
            .await)
    };

    assert_eq!(
        with(ItemFilter { search: Some("iron".into()), ..ItemFilter::default() }).await,
        vec![2]
    );
    assert_eq!(
        with(ItemFilter { search: Some("999999".into()), ..ItemFilter::default() }).await,
        vec![999_999]
    );
    assert_eq!(with(ItemFilter { class_id: Some(2), ..ItemFilter::default() }).await, vec![3, 2]);
    assert_eq!(with(ItemFilter { subclass_id: Some(7), ..ItemFilter::default() }).await, vec![2]);
    assert_eq!(
        with(ItemFilter { quality: Some("epic".into()), ..ItemFilter::default() }).await,
        vec![2]
    );
    assert_eq!(with(ItemFilter { level_min: Some(25), ..ItemFilter::default() }).await, vec![3]);
    db.teardown().await;
}

#[tokio::test]
async fn pages_report_the_total_also_past_the_end_and_ties_do_not_repeat_rows() {
    let db = seeded().await;
    let houses = houses_of(&db, "pvp").await;
    let page = |number, size| {
        let (db, houses) = (&db, &houses);
        async move {
            list_ruleset_items(
                &handle(db),
                houses,
                &query(&listed(), RulesetItemSort::Spread, false),
                Page::new(number, size),
                today(),
            )
            .await
            .unwrap()
        }
    };

    let (first, total) = page(1, 3).await;
    let (second, _) = page(2, 3).await;
    let (past, past_total) = page(9, 3).await;

    assert_eq!((ids(&first), total), (vec![1, 2, 3], 4), "first page and total");
    assert_eq!(ids(&second), vec![999_999], "the rest, the tie broken by id");
    assert_eq!((past.len(), past_total), (0, 4), "a page past the end still has the total");
    db.teardown().await;
}

#[tokio::test]
async fn only_the_newest_scan_of_each_kind_counts_for_a_faction() {
    let db = seeded().await;
    items_snapshot_of(&db, PVP[1], &[(5, 1, "", 4, 150)]).await;
    snapshot(&db, PVP[1], SnapshotKind::Items, t0() + Duration::hours(1), &[(5, 1, "", 2, 130)])
        .await;

    let rows = list(&db, &listed(), RulesetItemSort::Name, false).await;

    let linen = rows.iter().find(|r| r.item_id == ItemId(1)).unwrap();
    assert_eq!(
        (linen.factions.horde.min_price, linen.factions.horde.quantity),
        (Some(130), 2),
        "the newest horde snapshot replaces the older"
    );
    db.teardown().await;
}

#[tokio::test]
async fn one_selected_faction_decides_the_lowest_price_the_spread_and_who_is_listed() {
    let db = seeded().await;

    let (rows, total) =
        list_of(&db, &[Faction::Horde], &listed(), RulesetItemSort::LowestPrice).await;

    assert_eq!(
        (ids(&rows), total),
        (vec![1, 3, 2], 3),
        "only what the horde lists, cheapest horde price first; 999999 is neutral only"
    );
    let prices: Vec<(Option<i64>, Option<i64>)> =
        rows.iter().map(|r| (r.lowest_price, r.spread)).collect();
    assert_eq!(
        prices,
        vec![(Some(120), None), (Some(700), None), (Some(4000), None)],
        "the horde price, never a spread with one faction"
    );
    let linen = rows.iter().find(|r| r.item_id == ItemId(1)).unwrap();
    assert_eq!(linen.factions.alliance.min_price, Some(90), "other factions keep their figures");
    assert_eq!(linen.factions.neutral.quantity, 50, "also the unselected units");
    db.teardown().await;
}

#[tokio::test]
async fn two_selected_factions_leave_the_third_out_of_every_derived_figure() {
    let db = seeded().await;
    let both = [Faction::Alliance, Faction::Neutral];

    let (rows, total) = list_of(&db, &both, &listed(), RulesetItemSort::Name).await;

    assert_eq!((ids(&rows), total), (vec![2, 999_999, 1], 3), "item 3 is horde only");
    let figures: Vec<(i32, Option<i64>, Option<i64>)> =
        rows.iter().map(|r| (r.item_id.0, r.lowest_price, r.spread)).collect();
    assert_eq!(
        figures,
        vec![(2, Some(5000), None), (999_999, Some(42), None), (1, Some(90), Some(5))],
        "linen: alliance 90, neutral 95, the horde 120 does not count"
    );
    let by_spread = list_of(&db, &both, &listed(), RulesetItemSort::Spread).await.0;
    assert_eq!(ids(&by_spread), vec![1, 2, 999_999], "spread sort over the two, rest by id");
    let capped = ItemFilter { price_max: Some(100), ..listed() };
    assert_eq!(
        ids(&list_of(&db, &both, &capped, RulesetItemSort::Name).await.0),
        vec![999_999, 1],
        "the price filter looks at the selected lowest"
    );
    db.teardown().await;
}

#[tokio::test]
async fn selecting_all_three_equals_the_whole_list_and_quantity_counts_the_selected() {
    let db = seeded().await;

    let all = list_of(&db, &Faction::ALL, &listed(), RulesetItemSort::Quantity).await;
    let plain = list(&db, &listed(), RulesetItemSort::Quantity, false).await;
    assert_eq!(all.0, plain, "the same rows");

    let two = [Faction::Horde, Faction::Neutral];
    let (rows, _) = list_of(&db, &two, &listed(), RulesetItemSort::Quantity).await;
    assert_eq!(
        ids(&rows),
        vec![2, 999_999, 3, 1],
        "units over horde and neutral only: item 2 has 1 and 999999 has 1 (tie by id), the alliance units of item 2 do not count"
    );
    db.teardown().await;
}

#[tokio::test]
async fn an_item_listed_only_by_an_unselected_faction_shows_only_when_unlisted_items_do() {
    let db = seeded().await;
    let all_items = ItemFilter::default();

    let (rows, total) = list_of(&db, &[Faction::Alliance], &all_items, RulesetItemSort::Name).await;

    assert_eq!(
        (ids(&rows), total),
        (vec![3, 2, 1, 4], 4),
        "the horde-only axe and the unsold dagger are catalogue items; 999999 is a placeholder"
    );
    let axe = rows.iter().find(|r| r.item_id == ItemId(3)).unwrap();
    assert_eq!(
        (axe.lowest_price, axe.factions.horde.min_price),
        (None, Some(700)),
        "no price here"
    );
    db.teardown().await;
}

#[tokio::test]
async fn a_page_past_the_end_has_the_total_for_every_sort_and_filter() {
    let db = seeded().await;
    let houses = houses_of(&db, "pvp").await;
    daily(&db, PVP[0], 1, "", today() - Duration::days(1), 100, 7).await;
    let past = |filter: ItemFilter, sort| {
        let (db, houses) = (&db, &houses);
        async move {
            let query = query(&filter, sort, false);
            list_ruleset_items(&handle(db), houses, &query, Page::new(7, 10), today())
                .await
                .unwrap()
        }
    };

    for sort in [RulesetItemSort::Name, RulesetItemSort::SoldPerDay, RulesetItemSort::Spread] {
        let (rows, total) = past(listed(), sort).await;
        assert_eq!((rows.len(), total), (0, 4), "{sort:?}: four listed items");
    }
    let narrowed = ItemFilter { search: Some("Linen".to_owned()), ..listed() };
    assert_eq!(past(narrowed, RulesetItemSort::Name).await.1, 1, "the total follows the filter");
    let nothing = ItemFilter { search: Some("zzz".to_owned()), ..listed() };
    assert_eq!(past(nothing, RulesetItemSort::Name).await.1, 0, "no match: total 0");
    db.teardown().await;
}
