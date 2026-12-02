//! The migration that makes the variant key the bonus lists alone: rows stored with a modifier
//! in their key are rewritten, and the statistics rows that then share a key are merged.

#![expect(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] fns: unwrap is the assertion"
)]

mod common;

use common::TestDb;
use sqlx::PgPool;
use time::OffsetDateTime;
use time::macros::{date, datetime};

/// The newest migration with the old key form.
const BEFORE: i64 = 20;
const AT: OffsetDateTime = datetime!(2026-11-30 10:00 UTC);

async fn before_merge() -> TestDb {
    TestDb::migrated_to(Some(BEFORE)).await
}

async fn migrate(db: &TestDb) {
    sqlx::migrate!("../../migrations").run(&db.pool).await.unwrap();
}

async fn scan(pool: &PgPool, id: i64) {
    sqlx::query(
        "INSERT INTO scans (id, house_id, kind, started_at, source_modified_at, status) \
         VALUES ($1, 1, 'items', $2, $2 + make_interval(hours => $1::int4), 'ok')",
    )
    .bind(id)
    .bind(AT)
    .execute(pool)
    .await
    .unwrap();
}

/// `(scan, item, variant, min, median, quantity, listing count)`.
type StatRow = (i64, i32, &'static str, i64, i64, i64, i32);

async fn stat(pool: &PgPool, row: StatRow) {
    let (scan_id, item, variant, min, median, quantity, count) = row;
    sqlx::query(
        "INSERT INTO item_stats (scan_id, house_id, item_id, variant, min_price, median_price, \
                                 quantity, listing_count, at) \
         VALUES ($1, 1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(scan_id)
    .bind(item)
    .bind(variant)
    .bind(min)
    .bind(median)
    .bind(quantity)
    .bind(count)
    .bind(AT)
    .execute(pool)
    .await
    .unwrap();
}

async fn stats(pool: &PgPool) -> Vec<(i64, i32, String, i64, i64, i64, i32)> {
    sqlx::query_as(
        "SELECT scan_id, item_id, variant, min_price, median_price, quantity, listing_count \
         FROM item_stats ORDER BY scan_id, item_id, variant",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

/// `(item, variant, min, median, avg quantity, sold qty, sold count, median sold price)`.
type DailyRow = (i32, &'static str, i64, i64, i64, i64, i32, Option<i64>);

async fn daily(pool: &PgPool, row: DailyRow) {
    let (item, variant, min, median, avg, sold, count, sold_median) = row;
    sqlx::query(
        "INSERT INTO item_daily (house_id, day, item_id, variant, min_price, median_price, \
                                 avg_quantity, sold_qty, sold_count, median_sold_price) \
         VALUES (1, $1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(date!(2026 - 11 - 30))
    .bind(item)
    .bind(variant)
    .bind(min)
    .bind(median)
    .bind(avg)
    .bind(sold)
    .bind(count)
    .bind(sold_median)
    .execute(pool)
    .await
    .unwrap();
}

async fn dailies(pool: &PgPool) -> Vec<(i32, String, i64, i64, i64, i64, i32, Option<i64>)> {
    sqlx::query_as(
        "SELECT item_id, variant, min_price, median_price, avg_quantity, sold_qty, sold_count, \
                median_sold_price \
         FROM item_daily ORDER BY item_id, variant",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn listings_and_sales_keep_their_rows_under_the_suffix_key() {
    let db = before_merge().await;
    scan(&db.pool, 1).await;
    let keys = ["", "m:28=7566", "b:12719;m:28=5249", "b:12719", "b:5,12742;m:28=1"];
    for (auction, key) in (1_i64..).zip(keys) {
        sqlx::query(
            "INSERT INTO listings (house_id, auction_id, kind, item_id, variant, quantity, \
                                   unit_price, time_left, first_seen_at, last_seen_at) \
             VALUES (1, $1, 'items', 1443, $2, 1, 100, 'LONG', $3, $3)",
        )
        .bind(auction)
        .bind(key)
        .bind(AT)
        .execute(&db.pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO sales_est (scan_id, house_id, item_id, variant, quantity, unit_price, \
                                    at, auction_id, cause) \
             VALUES (1, 1, 1443, $1, 1, 100, $2, $3, 'vanished')",
        )
        .bind(key)
        .bind(AT)
        .bind(auction)
        .execute(&db.pool)
        .await
        .unwrap();
    }

    migrate(&db).await;

    let expected = vec![
        (1, String::new()),
        (2, String::new()),
        (3, "b:12719".to_owned()),
        (4, "b:12719".to_owned()),
        (5, "b:5,12742".to_owned()),
    ];
    let listings: Vec<(i64, String)> =
        sqlx::query_as("SELECT auction_id, variant FROM listings ORDER BY auction_id")
            .fetch_all(&db.pool)
            .await
            .unwrap();
    assert_eq!(listings, expected, "every listing kept, under the suffix key");
    let sales: Vec<(i64, String)> =
        sqlx::query_as("SELECT auction_id, variant FROM sales_est ORDER BY auction_id")
            .fetch_all(&db.pool)
            .await
            .unwrap();
    assert_eq!(sales, expected, "every sale kept, under the suffix key");
    db.teardown().await;
}

#[tokio::test]
async fn statistics_of_one_scan_that_share_a_key_are_merged() {
    let db = before_merge().await;
    scan(&db.pool, 1).await;
    scan(&db.pool, 2).await;
    let rows: [StatRow; 9] = [
        // Two fragments, no plain row: median 200 over 1 listing (10 units) and 300 over 3
        // listings (2 units). Weighted by listings the median is 300 (by units it would be 200).
        (1, 1, "m:28=1", 100, 300, 2, 3),
        (1, 1, "m:28=2", 50, 200, 10, 1),
        // The plain row and two fragments: medians 100 (2 listings), 150 (2), 500 (1).
        (1, 2, "", 400, 500, 2, 1),
        (1, 2, "m:28=1", 90, 100, 3, 2),
        (1, 2, "m:28=2", 150, 150, 4, 2),
        // A suffix and its scaled form; the plain item stays apart.
        (1, 3, "b:7", 70, 70, 1, 1),
        (1, 3, "b:7;m:28=1", 60, 80, 1, 1),
        (1, 3, "", 10, 10, 1, 1),
        // Another scan is never merged with the first.
        (2, 1, "m:28=3", 999, 999, 1, 1),
    ];
    for row in rows {
        stat(&db.pool, row).await;
    }

    migrate(&db).await;

    assert_eq!(
        stats(&db.pool).await,
        vec![
            (1, 1, String::new(), 50, 300, 12, 4),
            (1, 2, String::new(), 90, 150, 9, 5),
            (1, 3, String::new(), 10, 10, 1, 1),
            (1, 3, "b:7".to_owned(), 60, 70, 2, 2),
            (2, 1, String::new(), 999, 999, 1, 1),
        ],
        "least minimum, listing-weighted median of medians, summed quantity and count"
    );
    db.teardown().await;
}

#[tokio::test]
async fn daily_rows_of_a_day_without_statistics_are_merged_by_rule() {
    let db = before_merge().await;
    let rows: [DailyRow; 9] = [
        // Two fragments, the second only sold (no units listed): the listed minimum wins, the
        // median follows the listed units and the sold median the sale rows (4 against 1).
        (1, "m:28=1", 100, 300, 5, 8, 1, Some(250)),
        (1, "m:28=2", 80, 200, 0, 2, 4, Some(180)),
        // The plain row and two fragments, one of them with sales.
        (2, "", 500, 500, 2, 0, 0, None),
        (2, "m:28=1", 100, 100, 3, 1, 1, Some(90)),
        (2, "m:28=2", 150, 150, 4, 0, 0, None),
        // Fragments without any sale keep no sold median.
        (3, "b:7;m:28=1", 40, 40, 1, 0, 0, None),
        (3, "b:7;m:28=2", 30, 50, 1, 0, 0, None),
        // Only sales: the least minimum and the lowest median.
        (4, "m:28=1", 70, 70, 0, 1, 1, Some(70)),
        (4, "m:28=2", 60, 60, 0, 1, 1, Some(60)),
    ];
    for row in rows {
        daily(&db.pool, row).await;
    }

    migrate(&db).await;

    assert_eq!(
        dailies(&db.pool).await,
        vec![
            (1, String::new(), 100, 300, 5, 10, 5, Some(180)),
            (2, String::new(), 100, 150, 9, 1, 1, Some(90)),
            (3, "b:7".to_owned(), 30, 40, 2, 0, 0, None),
            (4, String::new(), 60, 60, 0, 2, 2, Some(60)),
        ],
        "listed minimum first, weighted medians, summed quantities and sales"
    );
    db.teardown().await;
}

#[tokio::test]
async fn no_key_with_a_modifier_and_no_duplicate_key_remains() {
    let db = before_merge().await;
    scan(&db.pool, 1).await;
    for (variant, median) in [("", 1), ("m:28=1", 2), ("m:28=2", 3), ("b:9;m:28=1", 4)] {
        stat(&db.pool, (1, 1, variant, median, median, 1, 1)).await;
        daily(&db.pool, (1, variant, median, median, 1, 0, 0, None)).await;
    }

    migrate(&db).await;

    let left: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM item_stats WHERE variant LIKE '%m:%') \
              + (SELECT count(*) FROM item_daily WHERE variant LIKE '%m:%')",
    )
    .fetch_one(&db.pool)
    .await
    .unwrap();
    assert_eq!(left, 0, "no old key left");
    let keys: Vec<String> = sqlx::query_scalar("SELECT variant FROM item_daily ORDER BY variant")
        .fetch_all(&db.pool)
        .await
        .unwrap();
    assert_eq!(keys, vec![String::new(), "b:9".to_owned()], "one row per suffix");
    db.teardown().await;
}

#[tokio::test]
async fn the_key_rewrite_leaves_a_key_in_the_new_form_unchanged() {
    let db = TestDb::new().await;
    let keys = ["", "b:7", "b:5,12742", "b:-3,10", "m:28=1", "b:7;m:28=1", "b:7;m:9=2,28=1"];

    for key in keys {
        let (once, twice): (String, String) = sqlx::query_as(
            "SELECT variant_suffix_key($1), variant_suffix_key(variant_suffix_key($1))",
        )
        .bind(key)
        .fetch_one(&db.pool)
        .await
        .unwrap();
        assert_eq!(once, twice, "{key}: applying it twice changes nothing");
        if !key.contains("m:") {
            assert_eq!(once, key, "{key}: a new key stays as it is");
        }
    }
    db.teardown().await;
}
