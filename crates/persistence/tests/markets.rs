mod common;

use common::TestDb;
use rauction_domain::{Faction, House, HouseAssignment, HouseId, SnapshotKind};
use rauction_persistence::{Db, MarketRow, markets};
use time::macros::datetime;

fn house(id: i32, name: &str) -> House {
    House { id: HouseId(id), name: name.to_owned() }
}

#[tokio::test]
async fn upsert_twice_keeps_one_row_with_the_new_name_and_checked_time() {
    let db = TestDb::new().await;
    let checked = datetime!(2026-11-30 10:00 UTC);

    markets::upsert(&db.pool, &[house(5, "Alliance")]).await.unwrap();
    markets::touch_checked(&db.pool, HouseId(5), SnapshotKind::Items, checked).await.unwrap();
    markets::upsert(&db.pool, &[house(5, "Alliance (renamed)")]).await.unwrap();

    let rows = markets::list(&db.pool).await.unwrap();
    assert_eq!(rows.len(), 1, "one row per house");
    let row = rows.first().unwrap();
    assert_eq!(row.house_id, HouseId(5), "house id");
    assert_eq!(row.name, "Alliance (renamed)", "name replaced");
    assert_eq!(row.items_checked_at, Some(checked), "checked time survives the upsert");
    db.teardown().await;
}

#[tokio::test]
async fn upsert_inserts_several_houses_and_list_orders_by_house() {
    let db = TestDb::new().await;
    markets::upsert(&db.pool, &[house(9, "Horde"), house(2, "Alliance"), house(5, "Blackwater")])
        .await
        .unwrap();

    let rows = markets::list(&db.pool).await.unwrap();
    let ids: Vec<i32> = rows.iter().map(|r| r.house_id.0).collect();
    assert_eq!(ids, vec![2, 5, 9], "ordered by house id");
    assert!(rows.iter().all(|r| r.items_modified_at.is_none()), "no times yet");
    db.teardown().await;
}

#[tokio::test]
async fn upsert_of_nothing_is_ok() {
    let db = TestDb::new().await;
    markets::upsert(&db.pool, &[]).await.unwrap();
    assert!(markets::list(&db.pool).await.unwrap().is_empty(), "nothing stored");
    db.teardown().await;
}

#[tokio::test]
async fn touch_checked_sets_only_the_given_kind() {
    let db = TestDb::new().await;
    let at = datetime!(2026-11-30 11:30 UTC);
    let later = datetime!(2026-11-30 12:00 UTC);
    markets::upsert(&db.pool, &[house(1, "Alliance")]).await.unwrap();

    markets::touch_checked(&db.pool, HouseId(1), SnapshotKind::Commodities, at).await.unwrap();
    let first = markets::list(&db.pool).await.unwrap().remove(0);
    assert_eq!(first.commodities_checked_at, Some(at), "commodities touched");
    assert_eq!(first.items_checked_at, None, "items untouched");

    markets::touch_checked(&db.pool, HouseId(1), SnapshotKind::Items, later).await.unwrap();
    let second = markets::list(&db.pool).await.unwrap().remove(0);
    assert_eq!(second.items_checked_at, Some(later), "items touched");
    assert_eq!(second.commodities_checked_at, Some(at), "commodities kept");
    assert_eq!(second.items_modified_at, None, "modified times are not touched here");
    db.teardown().await;
}

#[tokio::test]
async fn touch_checked_on_unknown_house_changes_nothing() {
    let db = TestDb::new().await;
    markets::touch_checked(
        &db.pool,
        HouseId(404),
        SnapshotKind::Items,
        datetime!(2026-11-30 0:00 UTC),
    )
    .await
    .unwrap();
    assert!(markets::list(&db.pool).await.unwrap().is_empty(), "no row appears");
    db.teardown().await;
}

#[tokio::test]
async fn a_db_handle_passes_as_the_pool_to_repository_functions() {
    let test_db = TestDb::new().await;
    let db = Db::from(test_db.pool.clone());

    markets::upsert(&db, &[house(7, "Horde")]).await.unwrap();

    let rows = markets::list(&db).await.unwrap();
    assert_eq!(rows.len(), 1, "written and read through the handle");
    test_db.teardown().await;
}

fn assignment(house: i32, ruleset: &str, faction: Faction) -> HouseAssignment {
    HouseAssignment { house: HouseId(house), ruleset: ruleset.to_owned(), faction }
}

fn placement(row: &MarketRow) -> (i32, Option<&str>, Option<Faction>) {
    (row.house_id.0, row.ruleset.as_deref(), row.faction)
}

#[tokio::test]
async fn assigned_houses_carry_their_ruleset_and_faction_and_others_have_none() {
    let db = TestDb::new().await;
    markets::upsert(&db.pool, &[house(110, "A"), house(113, "H"), house(112, "E")]).await.unwrap();

    markets::assign_sets(
        &db.pool,
        &[assignment(110, "pvp", Faction::Alliance), assignment(113, "pvp", Faction::Horde)],
    )
    .await
    .unwrap();

    let rows = markets::list(&db.pool).await.unwrap();
    let placed: Vec<_> = rows.iter().map(placement).collect();
    assert_eq!(
        placed,
        vec![
            (110, Some("pvp"), Some(Faction::Alliance)),
            (112, None, None),
            (113, Some("pvp"), Some(Faction::Horde)),
        ],
        "assigned houses carry both, an unnamed house neither"
    );
    db.teardown().await;
}

#[tokio::test]
async fn assigning_again_moves_changed_houses_and_clears_removed_ones() {
    let db = TestDb::new().await;
    markets::upsert(&db.pool, &[house(1, "A"), house(2, "H"), house(3, "N")]).await.unwrap();
    markets::assign_sets(
        &db.pool,
        &[
            assignment(1, "pvp", Faction::Alliance),
            assignment(2, "pvp", Faction::Horde),
            assignment(3, "pvp", Faction::Neutral),
        ],
    )
    .await
    .unwrap();

    markets::assign_sets(
        &db.pool,
        &[assignment(1, "normal", Faction::Horde), assignment(2, "pvp", Faction::Horde)],
    )
    .await
    .unwrap();

    let rows = markets::list(&db.pool).await.unwrap();
    let placed: Vec<_> = rows.iter().map(placement).collect();
    assert_eq!(
        placed,
        vec![
            (1, Some("normal"), Some(Faction::Horde)),
            (2, Some("pvp"), Some(Faction::Horde)),
            (3, None, None),
        ],
        "house 1 moved, house 3 was removed from the configuration"
    );
    db.teardown().await;
}

#[tokio::test]
async fn assigning_nothing_clears_everything_and_unknown_houses_are_skipped() {
    let db = TestDb::new().await;
    markets::upsert(&db.pool, &[house(1, "A")]).await.unwrap();
    markets::assign_sets(
        &db.pool,
        &[assignment(1, "pvp", Faction::Alliance), assignment(404, "pvp", Faction::Horde)],
    )
    .await
    .unwrap();
    assert_eq!(markets::list(&db.pool).await.unwrap().len(), 1, "no row appears for house 404");

    markets::assign_sets(&db.pool, &[]).await.unwrap();

    let row = markets::list(&db.pool).await.unwrap().remove(0);
    assert_eq!(placement(&row), (1, None, None), "cleared");
    db.teardown().await;
}

#[tokio::test]
async fn the_database_refuses_an_unknown_faction() {
    let db = TestDb::new().await;
    markets::upsert(&db.pool, &[house(1, "A")]).await.unwrap();

    let result = sqlx::query("UPDATE markets SET faction = 'orc' WHERE house_id = 1")
        .execute(&db.pool)
        .await;

    assert!(result.is_err(), "the check constraint names the three factions");
    db.teardown().await;
}
