//! The variant key migration on data written by the scan writer: daily rows of the current day
//! are rebuilt with the writer's own statement, a day with statistics for only some of its scans
//! is merged by rule, and keys with a modifier are refused afterwards.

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
use scan::{HOUSE, listing, store, t0};
use sqlx::PgPool;
use time::macros::date;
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

fn hours(h: i64) -> OffsetDateTime {
    t0() + Duration::hours(h)
}

type Daily = (Date, String, i64, i64, i64, i64, i32, Option<i64>);

async fn amulet_days(pool: &PgPool) -> Vec<Daily> {
    sqlx::query_as(
        "SELECT day, variant, min_price, median_price, avg_quantity, sold_qty, sold_count, \
                median_sold_price \
         FROM item_daily WHERE item_id = $1 ORDER BY day, variant",
    )
    .bind(AMULET)
    .fetch_all(pool)
    .await
    .unwrap()
}

/// Day 2026-11-29: two snapshots, the second with a sale (auction 14 vanished). Day 2026-11-30:
/// three snapshots with the amulet in several scaled forms, sales by decrease and by vanishing.
/// With `prune_first_scan` the statistics of the first snapshot of 2026-11-30 are deleted
/// afterwards while its scan row stays, as a prune that has not reached the scan row leaves it.
async fn seeded_before_the_migration(prune_first_scan: bool) -> TestDb {
    let db = TestDb::migrated_to(Some(20)).await;
    let early = [
        amulet(11, "m:28=1", 1, 500),
        amulet(12, "m:28=2", 1, 300),
        amulet(13, "", 1, 700),
        keeper(),
    ];
    let mut first = early.to_vec();
    first.push(amulet(14, "", 1, 600));
    store(&db, hours(-24), &first).await;
    store(&db, hours(-23), &early).await;
    let snapshots = [
        vec![
            amulet(1, "m:28=1", 1, 500),
            amulet(2, "m:28=2", 3, 300),
            amulet(3, "", 1, 700),
            amulet(4, "b:7;m:28=1", 1, 900),
            amulet(5, "b:7", 2, 800),
            keeper(),
        ],
        vec![
            amulet(2, "m:28=2", 2, 300),
            amulet(3, "", 1, 700),
            amulet(4, "b:7;m:28=1", 1, 900),
            amulet(5, "b:7", 2, 800),
            amulet(6, "m:28=3", 1, 450),
            keeper(),
        ],
        vec![
            amulet(2, "m:28=2", 2, 300),
            amulet(3, "", 1, 700),
            amulet(5, "b:7", 2, 800),
            amulet(6, "m:28=3", 1, 450),
            keeper(),
        ],
    ];
    for (hour, listings) in (0..).zip(snapshots) {
        store(&db, hours(hour), &listings).await;
    }
    if prune_first_scan {
        sqlx::query("DELETE FROM item_stats WHERE at = $1")
            .bind(hours(0))
            .execute(&db.pool)
            .await
            .unwrap();
    }
    db
}

#[tokio::test]
async fn daily_rows_of_a_day_with_its_statistics_are_what_the_writer_builds() {
    let db = seeded_before_the_migration(false).await;

    sqlx::migrate!("../../migrations").run(&db.pool).await.unwrap();
    let migrated = amulet_days(&db.pool).await;
    let keys: Vec<DailyKey> = ["", "b:7"]
        .into_iter()
        .map(|key| DailyKey {
            day: date!(2026 - 11 - 30),
            item: ItemId(AMULET),
            variant: Variant::from_stored(key),
        })
        .collect();
    rebuild_daily(&db.pool, HOUSE, &keys).await.unwrap();

    let rebuilt = amulet_days(&db.pool).await;
    assert_eq!(migrated, rebuilt, "the writer's own statement changes nothing");
    let day: Vec<&Daily> = rebuilt.iter().filter(|r| r.0 == date!(2026 - 11 - 30)).collect();
    assert_eq!(day.len(), 2, "one row for the plain amulet and one for the suffix: {day:?}");
    assert_eq!((day[0].5, day[0].6), (2, 2), "two units sold: one decrease, one vanished");
    db.teardown().await;
}

#[tokio::test]
async fn a_day_with_statistics_for_only_some_of_its_scans_is_merged_by_rule() {
    let db = seeded_before_the_migration(true).await;

    sqlx::migrate!("../../migrations").run(&db.pool).await.unwrap();

    let day = date!(2026 - 11 - 30);
    let rows: Vec<Daily> = amulet_days(&db.pool).await.into_iter().filter(|r| r.0 == day).collect();
    assert_eq!(
        rows,
        vec![
            (day, String::new(), 300, 450, 5, 2, 2, Some(300)),
            (day, "b:7".to_owned(), 800, 800, 3, 1, 1, Some(900)),
        ],
        "merged by rule: least listed minimum, medians weighted by units and by sales, sums"
    );
    db.teardown().await;
}

#[tokio::test]
async fn a_key_with_a_modifier_is_refused_after_the_migration() {
    let db = seeded_before_the_migration(false).await;
    sqlx::migrate!("../../migrations").run(&db.pool).await.unwrap();

    let statements = [
        "UPDATE listings SET variant = 'b:7;m:28=1' WHERE auction_id = 5",
        "UPDATE sales_est SET variant = 'm:28=1' WHERE id = (SELECT min(id) FROM sales_est)",
        "UPDATE item_stats SET variant = 'b:7;m:28=1' WHERE variant = 'b:7'",
        "UPDATE item_daily SET variant = 'b:7;m:28=1' WHERE variant = 'b:7'",
    ];
    for statement in statements {
        let error = sqlx::query(statement).execute(&db.pool).await.unwrap_err();
        let code = error
            .as_database_error()
            .and_then(sqlx::error::DatabaseError::code)
            .map(std::borrow::Cow::into_owned);
        assert_eq!(code.as_deref(), Some("23514"), "{statement}: a check violation, {error}");
    }
    let new_key = sqlx::query("UPDATE listings SET variant = 'b:8' WHERE auction_id = 5")
        .execute(&db.pool)
        .await;
    assert!(new_key.is_ok(), "a key in the new form is accepted: {new_key:?}");
    db.teardown().await;
}

#[tokio::test]
async fn a_snapshot_with_a_key_in_the_older_form_is_not_stored() {
    let db = TestDb::new().await;

    let result = rauction_persistence::store_snapshot(
        &db.pool,
        HOUSE,
        rauction_domain::SnapshotKind::Items,
        t0(),
        t0(),
        &[amulet(1, "b:7;m:28=1", 1, 900), keeper()],
        0,
    )
    .await;

    assert!(result.is_err(), "a writer of the older key form fails: {result:?}");
    let listings: i64 =
        sqlx::query_scalar("SELECT count(*) FROM listings").fetch_one(&db.pool).await.unwrap();
    assert_eq!(listings, 0, "nothing of the snapshot is written");
    db.teardown().await;
}
