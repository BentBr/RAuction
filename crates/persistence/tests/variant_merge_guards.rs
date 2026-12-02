//! The variant key migration rebuilds a day's daily rows from the stored statistics and sales only
//! when both are complete. A day whose sales were pruned while statistics stayed (the kept newest
//! scan of a house, an interrupted prune) and the first remaining day are merged by rule, so no
//! sold unit and no sold-only row is lost; a house whose data starts with its newest scan is
//! rebuilt when that day is today.

#![expect(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] fns: unwrap is the assertion"
)]

mod common;
#[path = "common/scan.rs"]
#[expect(dead_code, reason = "this file uses part of the shared helpers")]
mod scan;

use common::TestDb;
use rauction_domain::{Listing, TimeLeft, Variant};
use scan::{listing, store};
use sqlx::PgPool;
use time::macros::{date, datetime};
use time::{Date, Duration, OffsetDateTime};

const AMULET: i32 = 1443;

fn amulet(auction: i64, variant: &str, quantity: u32, price: i64) -> Listing {
    Listing {
        variant: Variant::from_stored(variant),
        ..listing(auction, AMULET, quantity, price, TimeLeft::Long)
    }
}

/// Present in every snapshot, so none is empty or shrinks by half.
const fn keeper() -> Listing {
    listing(900, 99, 1, 1, TimeLeft::VeryLong)
}

type Daily = (String, i64, i64, i64, i64, i32, Option<i64>);

async fn amulet_day(pool: &PgPool, day: Date) -> Vec<Daily> {
    sqlx::query_as(
        "SELECT variant, min_price, median_price, avg_quantity, sold_qty, sold_count, \
                median_sold_price \
         FROM item_daily WHERE item_id = $1 AND day = $2 ORDER BY variant",
    )
    .bind(AMULET)
    .bind(day)
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn delete(pool: &PgPool, statement: &'static str, before: OffsetDateTime) {
    sqlx::query(statement).bind(before).execute(pool).await.unwrap();
}

async fn migrate(db: &TestDb) {
    sqlx::migrate!("../../migrations").run(&db.pool).await.unwrap();
}

#[tokio::test]
async fn an_old_day_with_only_the_kept_newest_scan_keeps_its_sales_and_sold_only_key() {
    let db = TestDb::migrated_to(Some(20)).await;
    let early = [
        amulet(21, "b:9;m:28=1", 1, 400),
        amulet(22, "m:28=1", 2, 500),
        amulet(23, "", 1, 700),
        keeper(),
    ];
    store(&db, datetime!(2026-11-27 10:00 UTC), &early).await;
    store(&db, datetime!(2026-11-27 23:00 UTC), &early).await;
    // The newest scan of the house: 22 sells one unit, 21 vanishes inside its time left.
    let newest = [amulet(22, "m:28=1", 1, 500), amulet(23, "", 1, 700), keeper()];
    store(&db, datetime!(2026-11-28 00:30 UTC), &newest).await;
    // The prune later removed every sale and the statistics of all but the newest scan, whose
    // statistics it keeps however old; the older scan rows are still there.
    let later = datetime!(2026-12-30 00:00 UTC);
    delete(&db.pool, "DELETE FROM sales_est WHERE at < $1", later).await;
    delete(&db.pool, "DELETE FROM item_stats WHERE at < $1", datetime!(2026-11-28 00:00 UTC)).await;

    migrate(&db).await;

    assert_eq!(
        amulet_day(&db.pool, date!(2026 - 11 - 28)).await,
        vec![
            (String::new(), 500, 500, 2, 1, 1, Some(500)),
            ("b:9".to_owned(), 400, 400, 0, 1, 1, Some(400)),
        ],
        "merged by rule: the sold units stay and the sold-only suffix keeps its row"
    );
    db.teardown().await;
}

#[tokio::test]
async fn a_day_whose_sales_an_interrupted_prune_deleted_keeps_its_sold_units() {
    let db = TestDb::migrated_to(Some(20)).await;
    let base = [amulet(31, "m:28=1", 1, 500), amulet(32, "", 1, 700), keeper()];
    store(&db, datetime!(2026-11-28 10:00 UTC), &base).await;
    let mut with_scaled = base.to_vec();
    with_scaled.push(amulet(33, "m:28=2", 1, 300));
    store(&db, datetime!(2026-11-29 10:00 UTC), &with_scaled).await;
    store(&db, datetime!(2026-11-29 11:00 UTC), &base).await;
    let mut with_another = base.to_vec();
    with_another.push(amulet(35, "m:28=3", 1, 450));
    store(&db, datetime!(2026-11-30 10:00 UTC), &with_another).await;
    store(&db, datetime!(2026-11-30 11:00 UTC), &base).await;
    // The prune deleted the sales before 2026-11-30 and stopped before the statistics.
    delete(&db.pool, "DELETE FROM sales_est WHERE at < $1", datetime!(2026-11-30 00:00 UTC)).await;

    migrate(&db).await;

    assert_eq!(
        amulet_day(&db.pool, date!(2026 - 11 - 29)).await,
        vec![(String::new(), 300, 500, 3, 1, 1, Some(300))],
        "merged by rule: the sale of auction 33 stays"
    );
    db.teardown().await;
}

#[tokio::test]
async fn the_first_remaining_day_is_merged_by_rule_even_with_all_its_statistics() {
    let db = TestDb::migrated_to(Some(20)).await;
    store(&db, datetime!(2026-11-30 10:00 UTC), &[amulet(41, "m:28=1", 2, 500), keeper()]).await;
    let both = [amulet(41, "m:28=1", 2, 500), amulet(42, "", 4, 700), keeper()];
    store(&db, datetime!(2026-11-30 11:00 UTC), &both).await;

    migrate(&db).await;

    assert_eq!(
        amulet_day(&db.pool, date!(2026 - 11 - 30)).await,
        vec![(String::new(), 500, 700, 6, 0, 0, None)],
        "merged by rule (the writer would build an average of 4 and a median of 500)"
    );
    db.teardown().await;
}

#[tokio::test]
async fn the_day_of_a_house_whose_data_starts_with_its_newest_scan_today_is_rebuilt() {
    let old = TestDb::migrated_to(Some(20)).await;
    let fresh = TestDb::new().await;
    let at = this_hour(&old.pool).await;
    let listings = |scaled: &str| {
        [amulet(51, scaled, 3, 500), amulet(52, "", 1, 700), amulet(53, "", 1, 800), keeper()]
    };
    store(&old, at, &listings("m:28=1")).await;
    store(&fresh, at, &listings("")).await;

    migrate(&old).await;

    let migrated = amulet_day(&old.pool, at.date()).await;
    assert_eq!(
        migrated,
        amulet_day(&fresh.pool, at.date()).await,
        "rebuilt like a snapshot stored with the new key (a rule merge would give median 500)"
    );
    assert_eq!(migrated[0].2, 700, "the median over the listings 500, 700 and 800");
    old.teardown().await;
    fresh.teardown().await;
}

#[tokio::test]
async fn an_old_single_day_whose_earlier_scans_are_gone_is_merged_by_rule() {
    let db = TestDb::migrated_to(Some(20)).await;
    let first = this_hour(&db.pool).await - Duration::days(30);
    let ended = Listing { time_left: TimeLeft::Short, ..amulet(61, "m:28=1", 2, 500) };
    // Auction 61 ends unsold (its time left was short) when the newest scan comes.
    store(&db, first, &[ended, amulet(62, "", 1, 700), keeper()]).await;
    store(&db, first + Duration::hours(1), &[amulet(62, "", 1, 700), keeper()]).await;
    // Past both retentions the first scan lost its statistics and then its scan row; the newest
    // scan keeps its statistics.
    delete(&db.pool, "DELETE FROM item_stats WHERE at = $1", first).await;
    delete(&db.pool, "DELETE FROM scans WHERE source_modified_at = $1", first).await;

    migrate(&db).await;

    assert_eq!(
        amulet_day(&db.pool, first.date()).await,
        vec![(String::new(), 500, 500, 3, 0, 0, None)],
        "merged by rule: the units of auction 61 stay (a rebuild would keep only 700)"
    );
    db.teardown().await;
}

/// The start of the current hour by the database clock, which the migration reads too.
async fn this_hour(pool: &PgPool) -> OffsetDateTime {
    sqlx::query_scalar("SELECT date_trunc('hour', now())").fetch_one(pool).await.unwrap()
}
