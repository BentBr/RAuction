#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "test helpers outside #[test] fns: unwrap is the assertion, fixture arithmetic cannot overflow"
)]

mod common;

use common::TestDb;
use rauction_persistence::prune::{Pruned, Retention, prune_batch};
use sqlx::PgPool;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};

const NOW: OffsetDateTime = datetime!(2026-11-30 12:00 UTC);
/// Large enough that one batch does everything.
const ALL: i64 = 10_000;
const RETENTION: Retention = Retention {
    scans_days: 90,
    ended_listings_days: 30,
    item_stats_days: 30,
    item_daily_days: 400,
};

fn days_ago(days: i64) -> OffsetDateTime {
    NOW - Duration::days(days)
}

async fn scan(pool: &PgPool, started: OffsetDateTime, modified: OffsetDateTime) -> i64 {
    sqlx::query_scalar!(
        "INSERT INTO scans (house_id, kind, started_at, source_modified_at, status) \
         VALUES (1, 'items', $1, $2, 'ok') RETURNING id",
        started,
        modified,
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn listing(pool: &PgPool, auction: i64, ended_at: Option<OffsetDateTime>) {
    sqlx::query!(
        "INSERT INTO listings (house_id, auction_id, kind, item_id, quantity, unit_price, \
         time_left, first_seen_at, last_seen_at, ended_at, outcome) \
         VALUES (1, $1, 'items', 1, 1, 100, 'LONG', $2, $2, $3, \
                 CASE WHEN $3::timestamptz IS NULL THEN NULL ELSE 'unknown' END)",
        auction,
        days_ago(200),
        ended_at,
    )
    .execute(pool)
    .await
    .unwrap();
}

async fn sale(pool: &PgPool, scan_id: i64, at: OffsetDateTime) {
    sqlx::query!(
        "INSERT INTO sales_est (scan_id, house_id, item_id, quantity, unit_price, at) \
         VALUES ($1, 1, 1, 1, 100, $2)",
        scan_id,
        at,
    )
    .execute(pool)
    .await
    .unwrap();
}

async fn stats(pool: &PgPool, scan_id: i64, item: i32, at: OffsetDateTime) {
    sqlx::query!(
        "INSERT INTO item_stats (scan_id, house_id, item_id, min_price, median_price, quantity, \
         listing_count, at) VALUES ($1, 1, $2, 1, 1, 1, 1, $3)",
        scan_id,
        item,
        at,
    )
    .execute(pool)
    .await
    .unwrap();
}

async fn count(pool: &PgPool, table: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
        .fetch_one(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn prune_deletes_by_the_three_windows_and_keeps_the_rest() {
    let db = TestDb::new().await;
    let old_scan = scan(&db.pool, days_ago(95), days_ago(95)).await;
    let recent_scan = scan(&db.pool, days_ago(20), days_ago(20)).await;
    // The newest scan keeps its statistics whatever their age, so it is not the one tested.
    let newest_scan = scan(&db.pool, days_ago(1), days_ago(1)).await;
    listing(&db.pool, 1, Some(days_ago(40))).await;
    listing(&db.pool, 2, Some(days_ago(20))).await;
    listing(&db.pool, 3, None).await;
    stats(&db.pool, recent_scan, 1, days_ago(40)).await;
    stats(&db.pool, recent_scan, 2, days_ago(10)).await;
    sale(&db.pool, recent_scan, days_ago(40)).await;
    sale(&db.pool, recent_scan, days_ago(10)).await;
    sale(&db.pool, old_scan, days_ago(10)).await;
    sqlx::query!(
        "INSERT INTO item_daily (house_id, day, item_id, min_price, median_price, avg_quantity) \
         VALUES (1, '2026-01-01', 1, 1, 1, 1)"
    )
    .execute(&db.pool)
    .await
    .unwrap();

    let pruned = prune_batch(&db.pool, NOW, &RETENTION, ALL).await.unwrap();

    let kept =
        sqlx::query_scalar!("SELECT id FROM scans ORDER BY id").fetch_all(&db.pool).await.unwrap();
    assert_eq!(
        kept,
        vec![recent_scan, newest_scan],
        "scan older than 90 days gone, the others stay"
    );
    let auctions = sqlx::query_scalar!("SELECT auction_id FROM listings ORDER BY auction_id")
        .fetch_all(&db.pool)
        .await
        .unwrap();
    assert_eq!(auctions, vec![2, 3], "old ended listing gone, recent ended and active kept");
    assert_eq!(count(&db.pool, "item_stats").await, 1, "old stats gone");
    assert_eq!(count(&db.pool, "sales_est").await, 1, "old sale and the expired scan's sale gone");
    assert_eq!(count(&db.pool, "item_daily").await, 1, "daily rows inside their window stay");
    assert_eq!(pruned.scans, 1, "scan count");
    assert_eq!(pruned.listings, 1, "listing count");
    assert_eq!(pruned.item_stats, 1, "stats count");
    assert_eq!(pruned.sales_est, 2, "sales count: the old one and the expired scan's");
    db.teardown().await;
}

#[tokio::test]
async fn prune_is_a_no_op_on_an_empty_database_and_repeatable() {
    let db = TestDb::new().await;
    let first = prune_batch(&db.pool, NOW, &RETENTION, ALL).await.unwrap();
    let again = prune_batch(&db.pool, NOW, &RETENTION, ALL).await.unwrap();
    assert_eq!(first, again, "nothing to delete twice");
    assert_eq!(first.total(), 0, "all zero");
    db.teardown().await;
}

#[tokio::test]
async fn prune_keeps_rows_exactly_on_the_boundary() {
    let db = TestDb::new().await;
    let on_edge = scan(&db.pool, days_ago(90), days_ago(90)).await;
    listing(&db.pool, 1, Some(days_ago(30))).await;
    stats(&db.pool, on_edge, 1, days_ago(30)).await;

    prune_batch(&db.pool, NOW, &RETENTION, ALL).await.unwrap();

    assert_eq!(count(&db.pool, "scans").await, 1, "scan on the edge stays");
    assert_eq!(count(&db.pool, "listings").await, 1, "listing on the edge stays");
    assert_eq!(count(&db.pool, "item_stats").await, 1, "stats on the edge stay");
    db.teardown().await;
}

#[tokio::test]
async fn a_batch_deletes_the_oldest_rows_first_up_to_the_limit_and_the_rest_follow() {
    let db = TestDb::new().await;
    let recent_scan = scan(&db.pool, days_ago(5), days_ago(5)).await;
    scan(&db.pool, days_ago(1), days_ago(1)).await;
    // 25 ended listings 31..=55 days old (past the window), two inside it, one active.
    for (auction, age) in (1_i64..).zip(31_i64..=55) {
        listing(&db.pool, auction, Some(days_ago(age))).await;
    }
    listing(&db.pool, 100, Some(days_ago(10))).await;
    listing(&db.pool, 101, Some(days_ago(29))).await;
    listing(&db.pool, 102, None).await;
    // 25 old statistics rows and 25 old sales, one of each inside the window.
    for (item, age) in (1_i32..).zip(31_i64..=55) {
        stats(&db.pool, recent_scan, item, days_ago(age)).await;
        sale(&db.pool, recent_scan, days_ago(age)).await;
    }
    stats(&db.pool, recent_scan, 500, days_ago(3)).await;
    sale(&db.pool, recent_scan, days_ago(3)).await;

    let first = prune_batch(&db.pool, NOW, &RETENTION, 10).await.unwrap();
    assert_eq!(
        first,
        Pruned {
            scans: 0,
            listings: 10,
            item_stats: 10,
            sales_est: 10,
            item_daily: 0,
            lookup_failures: 0,
            more: true
        },
        "a full batch of each, more to do"
    );
    let oldest_left =
        sqlx::query_scalar!("SELECT min(auction_id) FROM listings").fetch_one(&db.pool).await;
    assert_eq!(oldest_left.unwrap(), Some(1), "the oldest listings are auctions 25 down to 16");
    let remaining = sqlx::query_scalar!("SELECT count(*) FROM listings WHERE auction_id <= 25")
        .fetch_one(&db.pool)
        .await;
    assert_eq!(remaining.unwrap(), Some(15), "ten of the 25 are gone, the oldest ones");
    let gone = sqlx::query_scalar!(
        "SELECT count(*) FROM listings WHERE auction_id >= 16 AND auction_id <= 25"
    )
    .fetch_one(&db.pool)
    .await;
    assert_eq!(gone.unwrap(), Some(0), "ages 55 down to 46 went first");

    let second = prune_batch(&db.pool, NOW, &RETENTION, 10).await.unwrap();
    assert!(second.more, "ten again");
    let third = prune_batch(&db.pool, NOW, &RETENTION, 10).await.unwrap();
    assert_eq!(
        third,
        Pruned {
            scans: 0,
            listings: 5,
            item_stats: 5,
            sales_est: 5,
            item_daily: 0,
            lookup_failures: 0,
            more: false
        },
        "the last five, nothing more to do"
    );

    let auctions = sqlx::query_scalar!("SELECT auction_id FROM listings ORDER BY auction_id")
        .fetch_all(&db.pool)
        .await
        .unwrap();
    assert_eq!(auctions, vec![100, 101, 102], "exactly the rows inside the window stay");
    assert_eq!(count(&db.pool, "item_stats").await, 1, "one stats row inside the window");
    assert_eq!(count(&db.pool, "sales_est").await, 1, "one sale inside the window");
    let again = prune_batch(&db.pool, NOW, &RETENTION, 10).await.unwrap();
    assert!(!again.more, "nothing left");
    db.teardown().await;
}

#[tokio::test]
async fn old_scans_are_deleted_in_batches_too() {
    let db = TestDb::new().await;
    for age in 91..=105 {
        scan(&db.pool, days_ago(age), days_ago(age)).await;
    }
    scan(&db.pool, days_ago(1), days_ago(1)).await;

    let first = prune_batch(&db.pool, NOW, &RETENTION, 10).await.unwrap();
    let second = prune_batch(&db.pool, NOW, &RETENTION, 10).await.unwrap();

    assert_eq!((first.scans, first.more), (10, true), "first batch");
    assert_eq!((second.scans, second.more), (5, false), "second batch");
    assert_eq!(count(&db.pool, "scans").await, 1, "only the recent scan stays");
    db.teardown().await;
}

// --- a scan is deleted only after its children are gone --------------------

/// `rows` statistics rows of one scan, all stamped `at`.
async fn bulk_stats(pool: &PgPool, scan_id: i64, rows: i32, at: OffsetDateTime) {
    sqlx::query(
        "INSERT INTO item_stats (scan_id, house_id, item_id, min_price, median_price, quantity, \
         listing_count, at) SELECT $1, 1, g, 1, 1, 1, 1, $3 FROM generate_series(1, $2) g",
    )
    .bind(scan_id)
    .bind(rows)
    .bind(at)
    .execute(pool)
    .await
    .unwrap();
}

/// `rows` sales rows of one scan, all stamped `at`.
async fn bulk_sales(pool: &PgPool, scan_id: i64, rows: i32, at: OffsetDateTime) {
    sqlx::query(
        "INSERT INTO sales_est (scan_id, house_id, item_id, quantity, unit_price, at) \
         SELECT $1, 1, g, 1, 100, $3 FROM generate_series(1, $2) g",
    )
    .bind(scan_id)
    .bind(rows)
    .bind(at)
    .execute(pool)
    .await
    .unwrap();
}

/// Run batches until nothing is left, checking after each one that no more than
/// one batch of child rows disappeared (a cascade would remove far more).
async fn prune_in_batches(pool: &PgPool, retention: &Retention, limit: i64) -> usize {
    let mut batches = 0;
    loop {
        let stats_before = count(pool, "item_stats").await;
        let sales_before = count(pool, "sales_est").await;
        let pruned = prune_batch(pool, NOW, retention, limit).await.unwrap();
        batches += 1;
        let stats_gone = stats_before - count(pool, "item_stats").await;
        let sales_gone = sales_before - count(pool, "sales_est").await;
        assert!(stats_gone <= limit, "batch {batches}: {stats_gone} statistics rows disappeared");
        assert!(sales_gone <= limit, "batch {batches}: {sales_gone} sales rows disappeared");
        assert_eq!(
            (i64::try_from(pruned.item_stats).unwrap(), i64::try_from(pruned.sales_est).unwrap()),
            (stats_gone, sales_gone),
            "batch {batches}: the report counts every child row that went"
        );
        if !pruned.more {
            return batches;
        }
        assert!(batches < 100, "the prune must converge");
    }
}

#[tokio::test]
async fn equal_windows_delete_children_in_bounded_batches_before_their_scan() {
    let db = TestDb::new().await;
    let equal = Retention {
        scans_days: 30,
        ended_listings_days: 30,
        item_stats_days: 30,
        item_daily_days: 400,
    };
    let old_a = scan(&db.pool, days_ago(40), days_ago(40)).await;
    let old_b = scan(&db.pool, days_ago(35), days_ago(35)).await;
    let recent = scan(&db.pool, days_ago(5), days_ago(5)).await;
    for (scan_id, age) in [(old_a, 40), (old_b, 35), (recent, 5)] {
        bulk_stats(&db.pool, scan_id, 25, days_ago(age)).await;
        bulk_sales(&db.pool, scan_id, 25, days_ago(age)).await;
    }

    let first = prune_batch(&db.pool, NOW, &equal, 10).await.unwrap();

    assert_eq!(count(&db.pool, "scans").await, 3, "scans with remaining children stay");
    assert_eq!(count(&db.pool, "item_stats").await, 65, "one batch of statistics went");
    assert_eq!(count(&db.pool, "sales_est").await, 65, "one batch of sales went");
    assert_eq!((first.scans, first.more), (0, true), "no scan yet, more to do");

    prune_in_batches(&db.pool, &equal, 10).await;

    let left = sqlx::query_scalar::<_, i64>("SELECT id FROM scans").fetch_all(&db.pool).await;
    assert_eq!(left.unwrap(), vec![recent], "exactly the expired scans are gone");
    assert_eq!(count(&db.pool, "item_stats").await, 25, "the recent scan keeps its statistics");
    assert_eq!(count(&db.pool, "sales_est").await, 25, "and its sales");
    db.teardown().await;
}

#[tokio::test]
async fn a_backlog_of_expired_scans_with_young_children_is_cleared_in_bounded_batches() {
    let db = TestDb::new().await;
    // The scans window was lowered: these scans are expired, their rows are not.
    let old: Vec<i64> = {
        let mut ids = Vec::new();
        for age in [100, 95, 91] {
            ids.push(scan(&db.pool, days_ago(age), days_ago(age)).await);
        }
        ids
    };
    let recent = scan(&db.pool, days_ago(10), days_ago(10)).await;
    for scan_id in &old {
        bulk_stats(&db.pool, *scan_id, 12, days_ago(10)).await;
        bulk_sales(&db.pool, *scan_id, 7, days_ago(10)).await;
    }
    bulk_stats(&db.pool, recent, 12, days_ago(10)).await;
    bulk_sales(&db.pool, recent, 7, days_ago(10)).await;

    let batches = prune_in_batches(&db.pool, &RETENTION, 5).await;

    assert!(batches > 1, "the backlog needed several batches");
    let left = sqlx::query_scalar::<_, i64>("SELECT id FROM scans").fetch_all(&db.pool).await;
    assert_eq!(left.unwrap(), vec![recent], "only the recent scan stays");
    assert_eq!(count(&db.pool, "item_stats").await, 12, "its statistics stay");
    assert_eq!(count(&db.pool, "sales_est").await, 7, "its sales stay");
    db.teardown().await;
}

#[tokio::test]
async fn an_expired_scan_without_children_goes_in_the_same_batch() {
    let db = TestDb::new().await;
    scan(&db.pool, days_ago(100), days_ago(100)).await;
    let with_children = scan(&db.pool, days_ago(99), days_ago(99)).await;
    bulk_stats(&db.pool, with_children, 3, days_ago(99)).await;
    scan(&db.pool, days_ago(1), days_ago(1)).await;

    let pruned = prune_batch(&db.pool, NOW, &RETENTION, 10).await.unwrap();

    assert_eq!(pruned.scans, 2, "the childless scan and the one whose children just went");
    assert_eq!(pruned.item_stats, 3, "its children went first");
    assert_eq!(count(&db.pool, "scans").await, 1, "both gone, the newest scan stays");
    db.teardown().await;
}

// --- item_daily ------------------------------------------------------------

async fn daily(pool: &PgPool, item: i32, day: time::Date) {
    sqlx::query!(
        "INSERT INTO item_daily (house_id, day, item_id, min_price, median_price, avg_quantity) \
         VALUES (1, $1, $2, 1, 1, 1)",
        day,
        item,
    )
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn daily_rows_older_than_their_window_go_and_the_boundary_day_stays() {
    let db = TestDb::new().await;
    let edge = (NOW - Duration::days(400)).date();
    daily(&db.pool, 1, edge - Duration::days(1)).await;
    daily(&db.pool, 2, edge).await;
    daily(&db.pool, 3, edge + Duration::days(1)).await;
    daily(&db.pool, 4, NOW.date()).await;

    let pruned = prune_batch(&db.pool, NOW, &RETENTION, ALL).await.unwrap();

    let items = sqlx::query_scalar!("SELECT item_id FROM item_daily ORDER BY item_id")
        .fetch_all(&db.pool)
        .await
        .unwrap();
    assert_eq!(items, vec![2, 3, 4], "only the day before the boundary went");
    assert_eq!(pruned.item_daily, 1, "daily count");
    assert_eq!(pruned.total(), 1, "the total includes daily rows");
    assert!(!pruned.more, "nothing more");
    db.teardown().await;
}

#[tokio::test]
async fn daily_rows_are_deleted_oldest_first_in_bounded_batches() {
    let db = TestDb::new().await;
    let oldest = (NOW - Duration::days(400)).date() - Duration::days(1);
    for item in 1..=25_i32 {
        daily(&db.pool, item, oldest - Duration::days(i64::from(item))).await;
    }
    daily(&db.pool, 100, NOW.date()).await;

    let first = prune_batch(&db.pool, NOW, &RETENTION, 10).await.unwrap();
    assert_eq!((first.item_daily, first.more), (10, true), "a full batch, more to do");
    let oldest_gone =
        sqlx::query_scalar!("SELECT count(*) FROM item_daily WHERE item_id BETWEEN 16 AND 25")
            .fetch_one(&db.pool)
            .await
            .unwrap();
    assert_eq!(oldest_gone, Some(0), "items 25 down to 16 hold the oldest days and went first");
    let second = prune_batch(&db.pool, NOW, &RETENTION, 10).await.unwrap();
    let third = prune_batch(&db.pool, NOW, &RETENTION, 10).await.unwrap();
    assert_eq!((second.item_daily, second.more), (10, true), "second batch");
    assert_eq!((third.item_daily, third.more), (5, false), "last batch");
    assert_eq!(count(&db.pool, "item_daily").await, 1, "the current row stays");
    db.teardown().await;
}
