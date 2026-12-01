//! A snapshot writes only what changed: an unchanged listing keeps its row version, a changed
//! one is rewritten, and the sold rule still measures from the last snapshot that listed it.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    clippy::arithmetic_side_effects,
    reason = "test helpers outside #[test] fns: unwrap and panic are the assertion, fixture arithmetic cannot overflow"
)]

mod common;
#[path = "common/scan.rs"]
#[expect(dead_code, reason = "this file uses part of the shared helpers")]
mod scan;

use common::TestDb;
use rauction_domain::{Copper, Listing, TimeLeft, Variant};
use rauction_persistence::{ScanResult, Written};
use scan::{listing, outcome_of, sales_detail, store, t0};
use time::{Duration, OffsetDateTime};

fn hours(h: i64) -> OffsetDateTime {
    t0() + Duration::hours(h)
}

/// The row version of a listing: changes with every write of the row, also one that sets
/// the same values.
async fn xmin(db: &TestDb, auction: i64) -> String {
    sqlx::query_scalar("SELECT xmin::text FROM listings WHERE auction_id = $1")
        .bind(auction)
        .fetch_one(&db.pool)
        .await
        .unwrap()
}

async fn seen(db: &TestDb, auction: i64) -> (OffsetDateTime, OffsetDateTime) {
    sqlx::query_as("SELECT first_seen_at, last_seen_at FROM listings WHERE auction_id = $1")
        .bind(auction)
        .fetch_one(&db.pool)
        .await
        .unwrap()
}

fn written(result: ScanResult) -> (Written, u32) {
    match result {
        ScanResult::Stored { written, sold_est, unknown, .. } => (written, sold_est + unknown),
        other => panic!("expected a stored snapshot, got {other:?}"),
    }
}

const fn counts(inserted: u32, updated: u32, unchanged: u32) -> Written {
    Written { inserted, updated, unchanged }
}

/// Present in every snapshot, so none is empty.
const fn keeper() -> Listing {
    listing(900, 99, 1, 1, TimeLeft::VeryLong)
}

#[tokio::test]
async fn an_unchanged_listing_keeps_its_row_and_a_changed_one_is_rewritten() {
    let db = TestDb::new().await;
    let a = listing(1, 1, 5, 500, TimeLeft::Long);
    store(&db, t0(), &[a.clone(), listing(2, 1, 3, 700, TimeLeft::Long), keeper()]).await;
    let (a_before, b_before) = (xmin(&db, 1).await, xmin(&db, 2).await);

    let result =
        store(&db, hours(1), &[a.clone(), listing(2, 1, 2, 700, TimeLeft::Long), keeper()]).await;

    assert_eq!(xmin(&db, 1).await, a_before, "the unchanged listing was not written");
    assert_ne!(xmin(&db, 2).await, b_before, "the changed listing was written");
    assert_eq!(written(result), (counts(0, 1, 2), 0), "one updated, two unchanged, none closed");
    let row: (i32, OffsetDateTime) =
        sqlx::query_as("SELECT quantity, last_seen_at FROM listings WHERE auction_id = 2")
            .fetch_one(&db.pool)
            .await
            .unwrap();
    assert_eq!(row, (2, hours(1)), "the changed listing carries the new quantity and time");
    assert_eq!(seen(&db, 1).await.0, t0(), "first seen stays");
    db.teardown().await;
}

#[tokio::test]
async fn every_stored_column_counts_as_a_change() {
    let db = TestDb::new().await;
    let base = listing(1, 1, 5, 500, TimeLeft::VeryLong);
    let changes = [
        Listing { quantity: 6, ..base.clone() },
        Listing { unit_price: Copper(501), ..base.clone() },
        Listing { bid: Some(Copper(400)), ..base.clone() },
        Listing { bid: None, ..base.clone() },
        Listing { time_left: TimeLeft::Long, ..base.clone() },
        Listing { variant: Variant::from_parts(&[5], &[]), ..base.clone() },
        Listing { item_id: rauction_domain::ItemId(2), ..base.clone() },
    ];
    store(&db, t0(), &[base, keeper()]).await;
    for (step, changed) in changes.iter().enumerate() {
        let before = xmin(&db, 1).await;
        let at = hours(i64::try_from(step).unwrap() + 1);
        let result = store(&db, at, &[changed.clone(), keeper()]).await;
        assert_ne!(xmin(&db, 1).await, before, "step {step} rewrote the row");
        assert_eq!(written(result).0, counts(0, 1, 1), "step {step}: one updated");
        assert_eq!(seen(&db, 1).await.1, at, "step {step}: last seen moves with the change");
    }
    db.teardown().await;
}

#[tokio::test]
async fn new_listings_are_inserted_and_missing_ones_closed() {
    let db = TestDb::new().await;
    store(&db, t0(), &[listing(1, 1, 5, 500, TimeLeft::Long), keeper()]).await;

    let result = store(&db, hours(1), &[listing(2, 1, 5, 500, TimeLeft::Long), keeper()]).await;

    assert_eq!(written(result), (counts(1, 0, 1), 1), "one inserted, one unchanged, one closed");
    db.teardown().await;
}

#[tokio::test]
async fn a_listing_unchanged_for_several_scans_is_sold_by_the_time_since_it_was_last_listed() {
    let db = TestDb::new().await;
    let a = listing(1, 1, 5, 500, TimeLeft::Long);
    for h in 0..=3 {
        store(&db, hours(h), &[a.clone(), keeper()]).await;
    }
    assert_eq!(seen(&db, 1).await, (t0(), t0()), "never rewritten while unchanged");

    // Gone 30 minutes after the last snapshot that listed it: under LONG's 2 hours.
    let gone = hours(3) + Duration::minutes(30);
    let result = store(&db, gone, &[keeper()]).await;

    assert!(matches!(result, ScanResult::Stored { sold_est: 1, unknown: 0, .. }), "{result:?}");
    assert_eq!(outcome_of(&db, 1).await, (Some("sold_est".to_owned()), Some(gone)), "sold");
    assert_eq!(
        sales_detail(&db).await,
        vec![(1, 5, 500, Some(1), "vanished".to_owned())],
        "the full quantity sold"
    );
    assert_eq!(seen(&db, 1).await, (t0(), hours(3)), "an ended row keeps its last sighting");
    db.teardown().await;
}

#[tokio::test]
async fn a_listing_unchanged_for_several_scans_and_gone_after_its_bucket_is_unknown() {
    let db = TestDb::new().await;
    let a = listing(1, 1, 5, 500, TimeLeft::Long);
    for h in 0..=1 {
        store(&db, hours(h), &[a.clone(), keeper()]).await;
    }

    // Exactly LONG's two hours after the last snapshot that listed it.
    let result = store(&db, hours(3), &[keeper()]).await;

    assert!(matches!(result, ScanResult::Stored { sold_est: 0, unknown: 1, .. }), "{result:?}");
    assert!(sales_detail(&db).await.is_empty(), "no sale");
    assert_eq!(seen(&db, 1).await, (t0(), hours(1)), "last sighting at the second snapshot");
    db.teardown().await;
}

#[tokio::test]
async fn a_returning_listing_is_written_again_and_counted_as_updated() {
    let db = TestDb::new().await;
    let a = listing(1, 1, 5, 500, TimeLeft::VeryLong);
    store(&db, t0(), &[a.clone(), keeper()]).await;
    store(&db, hours(1), &[keeper()]).await;

    let back = store(&db, hours(2), &[a, keeper()]).await;

    assert_eq!(written(back), (counts(0, 1, 1), 0), "reactivated counts as updated");
    assert_eq!(outcome_of(&db, 1).await, (None, None), "active again");
    assert_eq!(seen(&db, 1).await, (t0(), hours(2)), "seen again now");
    db.teardown().await;
}
