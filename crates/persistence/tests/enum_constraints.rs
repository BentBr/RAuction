//! The value sets of the stored enums: every CHECK constraint lists exactly the texts of its
//! Rust enum, and a read refuses stored text outside the set.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "helpers of a test file: a failed setup or a wrong result aborts the test"
)]

mod common;

use common::TestDb;
use rauction_domain::views::Page;
use rauction_domain::{
    Faction, Found, House, HouseId, ItemId, ListingOutcome, NameSource, ScanStatus, SnapshotKind,
    TimeLeft, TooltipSource, Variant,
};
use rauction_persistence::lookup_failures::LookupPass;
use rauction_persistence::tooltips::upsert_tooltip;
use rauction_persistence::{Db, PersistenceError, SalesCause, markets, read};
use sqlx::PgPool;
use time::macros::datetime;

/// The name and the listed values of the one CHECK constraint that limits `column` of `table`
/// to a list of texts.
async fn value_list(pool: &PgPool, table: &str, column: &str) -> (String, Vec<String>) {
    let constraints: Vec<(String, String)> = sqlx::query_as(
        "SELECT c.conname::text, pg_get_constraintdef(c.oid) FROM pg_constraint c \
         JOIN pg_class t ON t.oid = c.conrelid \
         WHERE t.relname = $1 AND c.contype = 'c' ORDER BY c.conname",
    )
    .bind(table)
    .fetch_all(pool)
    .await
    .unwrap();
    let opening = format!("({column} = ANY (ARRAY[");
    let mut lists = constraints.into_iter().filter(|(_, definition)| definition.contains(&opening));
    let (name, definition) =
        lists.next().unwrap_or_else(|| panic!("{table}.{column} has no value list constraint"));
    assert!(lists.next().is_none(), "{table}.{column} has more than one value list");
    let list = definition.split_once(&opening).unwrap().1.split_once(']').unwrap().0;
    let values = list
        .split(',')
        .map(|entry| {
            let quoted = entry.trim().strip_suffix("::text").expect("a text entry");
            quoted.trim_matches('\'').to_owned()
        })
        .collect();
    (name, values)
}

fn sorted(mut texts: Vec<String>) -> Vec<String> {
    texts.sort();
    texts
}

fn texts<T: Copy>(all: &[T], text_of: impl Fn(T) -> &'static str) -> Vec<String> {
    all.iter().map(|member| text_of(*member).to_owned()).collect()
}

#[tokio::test]
async fn every_value_list_constraint_lists_exactly_its_enum() {
    let db = TestDb::new().await;
    let kinds = texts(&SnapshotKind::ALL, SnapshotKind::as_str);
    let cases = [
        ("scans", "kind", kinds.clone()),
        ("listings", "kind", kinds),
        ("scans", "status", texts(&ScanStatus::ALL, ScanStatus::as_str)),
        ("listings", "time_left", texts(&TimeLeft::ALL, TimeLeft::as_str)),
        ("listings", "outcome", texts(&ListingOutcome::ALL, ListingOutcome::as_str)),
        ("sales_est", "cause", texts(&SalesCause::ALL, SalesCause::as_str)),
        ("items", "name_source", texts(&NameSource::ALL, NameSource::as_str)),
        ("item_tooltips", "source", texts(&TooltipSource::ALL, TooltipSource::as_str)),
        ("item_tooltips", "downgrade_to", texts(&Found::HELD_BACK, Found::as_str)),
        ("lookup_failures", "kind", texts(&LookupPass::ALL, LookupPass::as_str)),
        ("markets", "faction", texts(&Faction::ALL, Faction::as_str)),
    ];

    for (table, column, of_enum) in cases {
        let (_, of_constraint) = value_list(&db.pool, table, column).await;
        assert_eq!(sorted(of_constraint), sorted(of_enum), "{table}.{column}");
    }
    db.teardown().await;
}

/// Lift the value list of `table.column`, as only a schema that has drifted from the enums could.
async fn lift(pool: &PgPool, table: &str, column: &str) {
    let (constraint, _) = value_list(pool, table, column).await;
    sqlx::query(sqlx::AssertSqlSafe(format!("ALTER TABLE {table} DROP CONSTRAINT {constraint}")))
        .execute(pool)
        .await
        .unwrap();
}

fn assert_unknown<T: std::fmt::Debug>(
    result: Result<T, PersistenceError>,
    column: &str,
    text: &str,
) {
    match result {
        Err(PersistenceError::UnknownStored { column: named, text: found }) => {
            assert_eq!((named, found.as_str()), (column, text), "names the column and the text");
        }
        other => panic!("{column}: expected an unknown stored value, got {other:?}"),
    }
}

#[tokio::test]
async fn a_read_refuses_stored_text_outside_the_set() {
    let db = TestDb::new().await;
    let handle = Db::from(db.pool.clone());
    let house = HouseId(5);
    markets::upsert(&db.pool, &[House { id: house, name: "Horde".to_owned() }]).await.unwrap();
    for (table, column) in
        [("markets", "faction"), ("scans", "status"), ("scans", "kind"), ("listings", "time_left")]
    {
        lift(&db.pool, table, column).await;
    }

    sqlx::query("UPDATE markets SET ruleset = 'pvp', faction = 'pirate' WHERE house_id = 5")
        .execute(&db.pool)
        .await
        .unwrap();
    assert_unknown(markets::list(&db.pool).await, "markets.faction", "pirate");
    assert_unknown(read::markets_overview(&handle).await, "markets.faction", "pirate");
    assert_unknown(read::ruleset_houses(&handle, "pvp").await, "markets.faction", "pirate");

    sqlx::query(
        "INSERT INTO scans (house_id, kind, started_at, status) \
         VALUES (5, 'items', '2026-11-30T10:00:00Z', 'done')",
    )
    .execute(&db.pool)
    .await
    .unwrap();
    assert_unknown(read::recent_scans(&handle, house, 10).await, "scans.status", "done");
    assert_unknown(read::scan_log(&handle, house, Page::new(1, 10)).await, "scans.status", "done");
    sqlx::query("UPDATE scans SET kind = 'pets', status = 'ok'").execute(&db.pool).await.unwrap();
    assert_unknown(read::recent_scans(&handle, house, 10).await, "scans.kind", "pets");

    sqlx::query(
        "INSERT INTO listings (house_id, auction_id, kind, item_id, variant, quantity, unit_price, \
                               time_left, first_seen_at, last_seen_at) \
         VALUES (5, 1, 'items', 7, '', 1, 100, 'FOREVER', '2026-11-30T10:00:00Z', \
                 '2026-11-30T10:00:00Z')",
    )
    .execute(&db.pool)
    .await
    .unwrap();
    assert_unknown(
        read::current_listings(&handle, house, ItemId(7), &Variant::none(), Page::new(1, 10)).await,
        "listings.time_left",
        "FOREVER",
    );
    db.teardown().await;
}

#[tokio::test]
async fn storing_a_tooltip_refuses_a_held_back_result_outside_the_set() {
    let db = TestDb::new().await;
    lift(&db.pool, "item_tooltips", "downgrade_to").await;
    sqlx::query(
        "INSERT INTO items (id, name, quality, class_id, subclass_id, level, required_level, \
                            icon_url, synced_at) \
         VALUES (7, 'Helm', 'COMMON', 0, 0, 1, 1, '', '2026-11-30T10:00:00Z')",
    )
    .execute(&db.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO item_tooltips (item_id, fetched_at, downgrade_to, downgrade_seen_at) \
         VALUES (7, '2026-11-30T10:00:00Z', 'retail', '2026-11-30T10:00:00Z')",
    )
    .execute(&db.pool)
    .await
    .unwrap();

    let result = upsert_tooltip(&db.pool, ItemId(7), None, datetime!(2026-11-30 11:00 UTC)).await;

    assert_unknown(result, "item_tooltips.downgrade_to", "retail");
    db.teardown().await;
}
