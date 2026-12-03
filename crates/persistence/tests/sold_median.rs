//! The day's median sold price is weighted by units, in the scan writer and in the migration
//! that rebuilds the stored days whose sales are still complete.

#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "test helpers outside #[test] fns: unwrap is the assertion, fixture time arithmetic cannot overflow"
)]

mod common;
#[path = "common/scan.rs"]
#[expect(dead_code, reason = "this file uses part of the shared helpers")]
mod scan;

use common::TestDb;
use rauction_domain::{ItemId, Listing, TimeLeft, Variant};
use rauction_persistence::{DailyKey, rebuild_daily};
use scan::{HOUSE, listing, sales, store, t0, t1};
use sqlx::PgPool;
use time::macros::{date, datetime};
use time::{Date, OffsetDateTime};

const GROG: i32 = 4600;
const WINE: i32 = 2593;

/// Present in every snapshot, so none is empty or under half of the one before.
fn keepers() -> Vec<Listing> {
    (0..4).map(|n| listing(900 + i64::from(n), 90 + n, 1, 1, TimeLeft::VeryLong)).collect()
}

fn with_keepers(listings: &[Listing]) -> Vec<Listing> {
    let mut all = listings.to_vec();
    all.extend(keepers());
    all
}

const fn grog(auction: i64, quantity: u32, price: i64) -> Listing {
    listing(auction, GROG, quantity, price, TimeLeft::Long)
}

/// `(sold units, sale rows, median sold price, median price)` of an item's day.
async fn day_of(pool: &PgPool, item: i32, day: Date) -> (i64, i32, Option<i64>, i64) {
    sqlx::query_as(
        "SELECT sold_qty, sold_count, median_sold_price, median_price \
         FROM item_daily WHERE item_id = $1 AND day = $2",
    )
    .bind(item)
    .bind(day)
    .fetch_one(pool)
    .await
    .unwrap()
}

const TODAY: Date = date!(2026 - 11 - 30);

/// A whole `item_daily` row without its house and variant.
type Row = (Date, i32, i64, i64, i64, i64, i32, Option<i64>);

#[tokio::test]
async fn a_big_cheap_sale_outweighs_single_units_sold_high() {
    let db = TestDb::new().await;
    store(&db, t0(), &with_keepers(&[grog(1, 1, 9000), grog(2, 20, 500), grog(3, 1, 8000)])).await;
    store(&db, t1(), &keepers()).await;

    let mut sold = sales(&db).await;
    sold.sort_unstable();
    assert_eq!(sold, vec![(GROG, 1, 8000), (GROG, 1, 9000), (GROG, 20, 500)], "three sales");
    let (units, rows, sold_median, _) = day_of(&db.pool, GROG, TODAY).await;
    assert_eq!((units, rows), (22, 3), "units and sales of the day");
    assert_eq!(sold_median, Some(500), "20 of 22 units went for 500; per sale it would be 8000");
    db.teardown().await;
}

#[tokio::test]
async fn units_of_a_quantity_decrease_weigh_like_any_other() {
    let db = TestDb::new().await;
    store(&db, t0(), &with_keepers(&[grog(1, 30, 400), grog(2, 2, 7000), grog(3, 2, 6000)])).await;
    store(&db, t1(), &with_keepers(&[grog(1, 5, 400)])).await;

    let (units, rows, sold_median, _) = day_of(&db.pool, GROG, TODAY).await;
    assert_eq!((units, rows), (29, 3), "25 by decrease, 4 vanished");
    assert_eq!(sold_median, Some(400), "25 of 29 units went for 400");
    db.teardown().await;
}

#[tokio::test]
async fn an_even_split_takes_the_lower_price_and_equal_prices_add_up() {
    let db = TestDb::new().await;
    store(
        &db,
        t0(),
        &with_keepers(&[grog(1, 2, 100), grog(2, 1, 300), grog(3, 1, 300), grog(4, 3, 200)]),
    )
    .await;
    store(&db, t1(), &with_keepers(&[grog(4, 3, 200)])).await;
    let half = day_of(&db.pool, GROG, TODAY).await;
    assert_eq!(half.0, 4, "auctions 1, 2 and 3");
    assert_eq!(half.2, Some(100), "half of the units at 100: the lower price, as a median");

    // Auction 4 goes too: 2 at 100, 3 at 200, 2 at 300 (the two units at 300 are two sales).
    store(&db, t1() + time::Duration::hours(1), &keepers()).await;
    let all = day_of(&db.pool, GROG, TODAY).await;
    assert_eq!((all.0, all.1), (7, 4), "all four auctions");
    assert_eq!(all.2, Some(200), "the fourth of seven units went for 200");
    db.teardown().await;
}

#[tokio::test]
async fn a_retracted_sale_takes_its_units_out_of_the_median() {
    let db = TestDb::new().await;
    store(&db, t0(), &with_keepers(&[grog(1, 20, 500), grog(2, 1, 9000), grog(3, 1, 8000)])).await;
    store(&db, t1(), &keepers()).await;
    assert_eq!(day_of(&db.pool, GROG, TODAY).await.2, Some(500), "20 of 22 units for 500");

    // Auction 1 is listed again: its sale was a phantom and its 20 units no longer count.
    store(&db, t1() + time::Duration::hours(1), &with_keepers(&[grog(1, 20, 500)])).await;
    let left = day_of(&db.pool, GROG, TODAY).await;
    assert_eq!((left.0, left.1), (2, 2), "the two single units stay sold");
    assert_eq!(left.2, Some(8000), "one unit at 8000, one at 9000");
    db.teardown().await;
}

#[tokio::test]
async fn a_single_sale_is_its_own_median_and_no_sale_has_none() {
    let db = TestDb::new().await;
    store(&db, t0(), &with_keepers(&[grog(1, 3, 650), listing(2, WINE, 4, 80, TimeLeft::Long)]))
        .await;
    store(&db, t1(), &with_keepers(&[listing(2, WINE, 4, 80, TimeLeft::Long)])).await;

    assert_eq!(day_of(&db.pool, GROG, TODAY).await.2, Some(650), "the one sale");
    assert_eq!(day_of(&db.pool, WINE, TODAY).await, (0, 0, None, 80), "listed, never sold");
    db.teardown().await;
}

fn at(day: Date, hour: u8, minute: u8) -> OffsetDateTime {
    day.with_hms(hour, minute, 0).unwrap().assume_utc()
}

/// Sales on 28, 29 and 30 November. The grog sells one unit at 9000, one at 8000 and twenty at
/// 500 on each of the three days; the sale at 8000 of the 28th is then deleted, as a
/// prune that is part way through that day leaves it. The wine is listed
/// late on the 29th only and is gone in the first snapshot of the 30th, so that day has sales
/// of it and no statistics. The sold medians are then set to what counting each sale once
/// gave (8000 for both).
async fn seeded_with_per_sale_medians() -> TestDb {
    let db = TestDb::migrated_to(Some(21)).await;
    let mut auction = 0;
    let mut batch = |item: i32| -> Vec<Listing> {
        [(1, 9000), (1, 8000), (20, 500)]
            .into_iter()
            .map(|(quantity, price)| {
                auction += 1;
                listing(auction, item, quantity, price, TimeLeft::Long)
            })
            .collect()
    };
    let (d28, d29, d30) = (date!(2026 - 11 - 28), date!(2026 - 11 - 29), TODAY);
    store(&db, at(d28, 10, 0), &with_keepers(&batch(GROG))).await;
    store(&db, at(d28, 11, 0), &keepers()).await;
    store(&db, at(d29, 10, 0), &with_keepers(&batch(GROG))).await;
    store(&db, at(d29, 11, 0), &keepers()).await;
    store(&db, at(d29, 23, 0), &with_keepers(&batch(WINE))).await;
    store(&db, at(d30, 0, 30), &keepers()).await;
    store(&db, at(d30, 10, 0), &with_keepers(&batch(GROG))).await;
    store(&db, at(d30, 11, 0), &keepers()).await;

    assert_eq!(day_of(&db.pool, WINE, d30).await, (22, 3, Some(500), 500), "sold out unlisted");
    let pruned = sqlx::query("DELETE FROM sales_est WHERE at < $1 AND unit_price = 8000")
        .bind(at(d29, 0, 0))
        .execute(&db.pool)
        .await
        .unwrap();
    assert_eq!(pruned.rows_affected(), 1, "one sale of the 28th");
    sqlx::query("UPDATE item_daily SET median_sold_price = 8000 WHERE median_sold_price = 500")
        .execute(&db.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE item_daily SET median_price = 8000 WHERE item_id = $1 AND day = $2")
        .bind(WINE)
        .bind(d30)
        .execute(&db.pool)
        .await
        .unwrap();
    db
}

#[tokio::test]
async fn the_migration_rebuilds_the_days_whose_sales_are_all_there() {
    let db = seeded_with_per_sale_medians().await;
    let (d28, d29) = (date!(2026 - 11 - 28), date!(2026 - 11 - 29));

    sqlx::migrate!("../../migrations").run(&db.pool).await.unwrap();

    assert_eq!(day_of(&db.pool, GROG, d29).await.2, Some(500), "a complete day, by units");
    assert_eq!(day_of(&db.pool, GROG, TODAY).await.2, Some(500), "the newest day, by units");
    assert_eq!(
        day_of(&db.pool, GROG, d28).await.2,
        Some(8000),
        "a day that lost a sale to the prune is kept as stored; its rest alone would give 500"
    );
    assert_eq!(
        day_of(&db.pool, WINE, TODAY).await,
        (22, 3, Some(500), 500),
        "a day without statistics takes the sold median as its median price too"
    );
    assert_eq!(
        day_of(&db.pool, GROG, TODAY).await.3,
        8000,
        "a listed day keeps the median of its listed prices (500, 8000 and 9000)"
    );
    db.teardown().await;
}

#[tokio::test]
async fn the_migrated_days_are_what_the_writer_builds() {
    let db = seeded_with_per_sale_medians().await;
    sqlx::migrate!("../../migrations").run(&db.pool).await.unwrap();
    let all = "SELECT day, item_id, min_price, median_price, avg_quantity, sold_qty, sold_count, \
                      median_sold_price \
               FROM item_daily WHERE day > '2026-11-28' ORDER BY day, item_id";
    let migrated: Vec<Row> = sqlx::query_as(all).fetch_all(&db.pool).await.unwrap();

    let keys: Vec<DailyKey> = [(date!(2026 - 11 - 29), GROG), (TODAY, GROG), (TODAY, WINE)]
        .into_iter()
        .map(|(day, item)| DailyKey { day, item: ItemId(item), variant: Variant::none() })
        .collect();
    rebuild_daily(&db.pool, HOUSE, &keys).await.unwrap();

    let rebuilt: Vec<Row> = sqlx::query_as(all).fetch_all(&db.pool).await.unwrap();
    assert_eq!(migrated, rebuilt, "the writer's own statement changes nothing");
    db.teardown().await;
}

#[tokio::test]
async fn the_migration_leaves_a_database_without_sales_alone() {
    let db = TestDb::migrated_to(Some(21)).await;
    store(&db, datetime!(2026-11-30 10:00 UTC), &with_keepers(&[grog(1, 3, 650)])).await;
    sqlx::migrate!("../../migrations").run(&db.pool).await.unwrap();
    assert_eq!(day_of(&db.pool, GROG, TODAY).await, (0, 0, None, 650), "nothing sold");
    db.teardown().await;
}
