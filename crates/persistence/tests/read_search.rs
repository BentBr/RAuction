//! Search input that needs care: non-ASCII letters, NUL bytes and long terms.
#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "test helpers outside #[test] fns: unwrap is the assertion, fixture arithmetic cannot overflow"
)]

#[path = "common/read_catalogue_fixtures.rs"]
mod catalogue_fixtures;
mod common;

use catalogue_fixtures::{catalogue_item, seed_catalogue, seed_classes};
use common::TestDb;
use rauction_domain::HouseId;
use rauction_domain::views::{ItemFilter, ItemSort, Page};
use rauction_persistence::Db;
use rauction_persistence::read::list_items;
use time::macros::date;

async fn found(db: &TestDb, term: &str) -> Vec<i32> {
    let filter = ItemFilter { search: Some(term.to_owned()), ..ItemFilter::default() };
    let (rows, _) = list_items(
        &Db::from(db.pool.clone()),
        HouseId(1),
        &filter,
        ItemSort::Name,
        false,
        Page::new(1, 100),
        date!(2026 - 11 - 30),
    )
    .await
    .unwrap();
    rows.iter().map(|r| r.item_id.0).collect()
}

#[tokio::test]
async fn a_search_ignores_case_of_non_ascii_letters() {
    let db = TestDb::new().await;
    seed_classes(&db).await;
    seed_catalogue(&db, &[catalogue_item(1, "Äther", "COMMON", 0, 1, 1)]).await;

    assert_eq!(found(&db, "äther").await, vec![1], "lower case finds upper case");
    assert_eq!(found(&db, "ÄTHER").await, vec![1], "upper case finds itself");
    db.teardown().await;
}

#[tokio::test]
async fn a_search_with_a_nul_byte_or_an_enormous_term_still_works() {
    let db = TestDb::new().await;
    let long_name = format!("{} tail", "x".repeat(100));
    seed_catalogue(
        &db,
        &[
            catalogue_item(2, "Iron Sword", "EPIC", 2, 7, 20),
            catalogue_item(3, &long_name, "COMMON", 0, 1, 1),
        ],
    )
    .await;

    assert_eq!(found(&db, "Iron\0 Sword").await, vec![2], "NUL is dropped");
    assert_eq!(
        found(&db, &"x".repeat(500)).await,
        vec![3],
        "a long term is cut to its first 100 characters, which the name contains"
    );
    db.teardown().await;
}
