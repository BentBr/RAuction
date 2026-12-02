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
use scan::{bulk, listing, outcome_of, sales_detail, store, t0};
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
        Listing { variant: Variant::from_bonus_lists(&[5]), ..base.clone() },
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

#[tokio::test]
async fn a_drop_then_an_unchanged_scan_then_gone_counts_the_drop_once_and_measures_from_the_last_listing()
 {
    let db = TestDb::new().await;
    store(&db, t0(), &[listing(1, 1, 10, 500, TimeLeft::Long), keeper()]).await;
    let dropped = store(&db, hours(1), &[listing(1, 1, 6, 500, TimeLeft::Long), keeper()]).await;
    let same = store(&db, hours(2), &[listing(1, 1, 6, 500, TimeLeft::Long), keeper()]).await;
    assert_eq!(written(dropped).0, counts(0, 1, 1), "the drop rewrites the row");
    assert_eq!(written(same).0, counts(0, 0, 2), "the scan after it does not");

    // 90 minutes after the last snapshot that listed it (sold), 150 after its last change
    // (that would be unknown for LONG).
    let gone = hours(2) + Duration::minutes(90);
    let result = store(&db, gone, &[keeper()]).await;

    assert!(matches!(result, ScanResult::Stored { sold_est: 1, unknown: 0, .. }), "{result:?}");
    assert_eq!(
        sales_detail(&db).await,
        vec![
            (1, 4, 500, Some(1), "decrease".to_owned()),
            (1, 6, 500, Some(1), "vanished".to_owned()),
        ],
        "the drop once, then the rest"
    );
    assert_eq!(seen(&db, 1).await, (t0(), hours(2)), "last sighting: the unchanged scan");
    db.teardown().await;
}

#[tokio::test]
async fn after_a_gap_without_snapshots_the_close_measures_from_the_scan_before_the_gap() {
    let db = TestDb::new().await;
    let both = [listing(1, 1, 1, 500, TimeLeft::Long), listing(2, 2, 1, 900, TimeLeft::VeryLong)];
    store(&db, t0(), &[both[0].clone(), both[1].clone(), keeper()]).await;
    store(&db, hours(1), &[both[0].clone(), both[1].clone(), keeper()]).await;

    // No snapshot for 11.5 hours, then both are gone: LONG is past its 2 hours (unknown), and
    // VERY_LONG is still under its 12 hours from the scan before the gap (12.5 from the first).
    let gone = hours(1) + Duration::minutes(690);
    let result = store(&db, gone, &[keeper()]).await;

    assert!(matches!(result, ScanResult::Stored { sold_est: 1, unknown: 1, .. }), "{result:?}");
    assert_eq!(outcome_of(&db, 1).await.0.as_deref(), Some("unknown"), "LONG after the gap");
    assert_eq!(outcome_of(&db, 2).await.0.as_deref(), Some("sold_est"), "VERY_LONG within 12 h");
    assert_eq!(seen(&db, 1).await.1, hours(1), "last sighting before the gap");
    assert_eq!(seen(&db, 2).await.1, hours(1), "last sighting before the gap");
    db.teardown().await;
}

#[tokio::test]
async fn rejected_and_duplicate_snapshots_in_between_do_not_count_as_sightings() {
    let db = TestDb::new().await;
    let all = bulk(1200);
    store(&db, t0(), &all).await;
    let untouched = xmin(&db, 1).await;

    assert_eq!(store(&db, t0(), &all).await, ScanResult::Duplicate, "the same publication again");
    let rejected = store(&db, hours(1), &bulk(500)).await;
    assert!(matches!(rejected, ScanResult::Rejected { .. }), "{rejected:?}");

    // 150 minutes after the last stored snapshot: LONG listing 1200 is unknown. Measured from
    // the rejected snapshot it would be 90 minutes and sold.
    let result = store(&db, t0() + Duration::minutes(150), &all[..1199]).await;

    assert!(matches!(result, ScanResult::Stored { sold_est: 0, unknown: 1, .. }), "{result:?}");
    assert_eq!(written(result).0, counts(0, 0, 1199), "nothing rewritten");
    assert_eq!(xmin(&db, 1).await, untouched, "listing 1 untouched through all of it");
    assert_eq!(seen(&db, 1200).await.1, t0(), "last sighting: the stored snapshot");
    db.teardown().await;
}
