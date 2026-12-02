//! The scan writer and the variant key of the suffix alone: auctions that differ only in their
//! scaling are one variant, and a listing stored under the older key form is unchanged after the
//! key migration when the next snapshot lists it again.

#![expect(clippy::panic, reason = "test helper outside #[test] fns: panic is the assertion")]

mod common;
#[path = "common/scan.rs"]
#[expect(dead_code, reason = "this file uses part of the shared helpers")]
mod scan;

use common::TestDb;
use rauction_domain::{Listing, TimeLeft, Variant};
use rauction_persistence::{ScanResult, Written};
use scan::{listing, store, t0, t1};

fn stored(result: ScanResult) -> (Written, u32) {
    match result {
        ScanResult::Stored { written, sold_est, unknown, .. } => {
            (written, sold_est.saturating_add(unknown))
        }
        other => panic!("expected a stored snapshot, got {other:?}"),
    }
}

fn amulet(auction: i64, variant: &str, quantity: u32, price: i64) -> Listing {
    Listing {
        variant: Variant::from_stored(variant),
        ..listing(auction, 1443, quantity, price, TimeLeft::Long)
    }
}

#[tokio::test]
async fn a_listing_stored_under_the_older_key_is_unchanged_after_the_migration() {
    let db = TestDb::migrated_to(Some(20)).await;
    let old = [amulet(1, "m:28=7566", 1, 500), amulet(2, "b:12719;m:28=5249", 2, 900)];
    store(&db, t0(), &old).await;
    sqlx::migrate!("../../migrations").run(&db.pool).await.unwrap();

    let again = [
        amulet(1, Variant::from_bonus_lists(&[]).as_str(), 1, 500),
        amulet(2, Variant::from_bonus_lists(&[12719]).as_str(), 2, 900),
    ];
    let result = store(&db, t1(), &again).await;

    let none_written = Written { inserted: 0, updated: 0, unchanged: 2 };
    assert_eq!(stored(result), (none_written, 0), "nothing closed, inserted or rewritten");
    let active: Vec<(i64, String)> = sqlx::query_as(
        "SELECT auction_id, variant FROM listings WHERE ended_at IS NULL ORDER BY auction_id",
    )
    .fetch_all(&db.pool)
    .await
    .unwrap();
    assert_eq!(
        active,
        vec![(1, String::new()), (2, "b:12719".to_owned())],
        "both auctions stay active under the suffix key"
    );
    db.teardown().await;
}

#[tokio::test]
async fn auctions_of_one_suffix_are_one_statistics_row() {
    let db = TestDb::new().await;
    // What the source gives for auctions that differ only in their scaling modifier.
    let plain = Variant::from_bonus_lists(&[]);
    let whale = Variant::from_bonus_lists(&[12719]);
    let listings = [
        amulet(1, plain.as_str(), 1, 500),
        amulet(2, plain.as_str(), 3, 300),
        amulet(3, plain.as_str(), 1, 700),
        amulet(4, whale.as_str(), 1, 900),
    ];

    store(&db, t0(), &listings).await;

    let rows: Vec<(String, i64, i64, i64, i32)> = sqlx::query_as(
        "SELECT variant, min_price, median_price, quantity, listing_count FROM item_stats \
         ORDER BY variant",
    )
    .fetch_all(&db.pool)
    .await
    .unwrap();
    assert_eq!(
        rows,
        vec![(String::new(), 300, 500, 5, 3), ("b:12719".to_owned(), 900, 900, 1, 1)],
        "one row for the plain item, one for the suffix"
    );
    db.teardown().await;
}
