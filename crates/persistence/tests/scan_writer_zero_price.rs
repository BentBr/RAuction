//! A listing stored with a unit price of 0 (written before such auctions were skipped at parse
//! time) never becomes a sale or a statistic when it later goes away or shrinks.

#![expect(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] fns: unwrap is the assertion"
)]

mod common;
#[path = "common/scan.rs"]
#[expect(dead_code, reason = "this file uses part of the shared helpers")]
mod scan;

use common::TestDb;
use rauction_domain::{House, TimeLeft};
use rauction_persistence::markets;
use scan::{HOUSE, listing, outcome_of, sales_detail, store, t0, t1};

/// Item 7 is stored at price 0 and item 8 at 500, both last seen at [`t0`], LONG, quantity 3.
async fn with_stored_listings(db: &TestDb) {
    markets::upsert(&db.pool, &[House { id: HOUSE, name: "Alliance".to_owned() }]).await.unwrap();
    for (auction, item, price) in [(70, 7, 0_i64), (80, 8, 500)] {
        sqlx::query(
            "INSERT INTO listings (house_id, auction_id, kind, item_id, variant, quantity, \
                                   unit_price, time_left, first_seen_at, last_seen_at) \
             VALUES ($1, $2, 'items', $3, '', 3, $4, 'LONG', $5, $5)",
        )
        .bind(HOUSE.0)
        .bind(auction)
        .bind(item)
        .bind(price)
        .bind(t0())
        .execute(&db.pool)
        .await
        .unwrap();
    }
}

async fn daily_rows_of(db: &TestDb, item: i32) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM item_daily WHERE item_id = $1")
        .bind(item)
        .fetch_one(&db.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn a_stored_zero_price_listing_that_vanishes_is_ended_as_unknown_without_a_sale() {
    let db = TestDb::new().await;
    with_stored_listings(&db).await;

    // An hour later both are gone; LONG listings seen an hour ago would count as sold.
    store(&db, t1(), &[listing(900, 99, 1, 1, TimeLeft::VeryLong)]).await;

    assert_eq!(
        sales_detail(&db).await,
        vec![(8, 3, 500, Some(80), "vanished".to_owned())],
        "only the priced listing is a sale"
    );
    assert_eq!(outcome_of(&db, 80).await.0.as_deref(), Some("sold_est"), "priced: sold");
    let (outcome, ended) = outcome_of(&db, 70).await;
    assert_eq!(outcome.as_deref(), Some("unknown"), "zero price: unknown");
    assert_eq!(ended, Some(t1()), "and ended");
    assert_eq!(daily_rows_of(&db, 7).await, 0, "no daily row with a price of 0");
    assert_eq!(daily_rows_of(&db, 8).await, 1, "the real sale still makes its row");
    db.teardown().await;
}

#[tokio::test]
async fn a_quantity_drop_of_a_zero_price_listing_is_not_a_sale() {
    let db = TestDb::new().await;
    with_stored_listings(&db).await;

    store(
        &db,
        t1(),
        &[listing(70, 7, 1, 0, TimeLeft::Long), listing(80, 8, 1, 500, TimeLeft::Long)],
    )
    .await;

    assert_eq!(
        sales_detail(&db).await,
        vec![(8, 2, 500, Some(80), "decrease".to_owned())],
        "only the priced listing's drop is a sale"
    );
    db.teardown().await;
}
