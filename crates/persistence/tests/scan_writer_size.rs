//! Size checks of a big items house: many item keys, snapshots in which most
//! listings are unchanged, and the many statistics of one day. Runs on demand:
//! `./scripts/cargo-in-network.sh test -p rauction-persistence --test scan_writer_size -- --ignored --nocapture`

#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "test helpers outside #[test] fns: unwrap is the assertion, fixture arithmetic cannot overflow"
)]

mod common;
#[path = "common/scan.rs"]
#[expect(dead_code, reason = "this file uses part of the shared helpers")]
mod scan;

use common::TestDb;
use rauction_domain::{AuctionId, Copper, ItemId, Listing, TimeLeft, Variant};
use rauction_persistence::{ScanResult, Written};
use scan::{store, t0, t1};

/// `n` listings over `n / 4` item keys (half of them with a variant), all `VERY_LONG`.
fn spread(n: i64) -> Vec<Listing> {
    (1..=n)
        .map(|id| {
            let item = i32::try_from(id / 4).unwrap();
            let variant =
                if item % 2 == 0 { Variant::none() } else { Variant::from_bonus_lists(&[5]) };
            Listing {
                auction_id: AuctionId(id),
                item_id: ItemId(item),
                variant,
                quantity: 1,
                unit_price: Copper(1000 + id),
                bid: None,
                time_left: TimeLeft::VeryLong,
            }
        })
        .collect()
}

#[tokio::test]
#[ignore = "size check: 200 000 listings over 50 000 item keys, run on demand"]
async fn a_big_house_with_many_item_keys_stores_its_second_snapshot_in_seconds() {
    let db = TestDb::new().await;
    let first = spread(200_000);
    store(&db, t0(), &first).await;

    // An hour later: every 10th listing gone, every 20th with a lower price, the rest unchanged.
    let second: Vec<Listing> = first
        .iter()
        .filter(|l| l.auction_id.0 % 10 != 0)
        .map(|l| {
            let cheaper = Copper(l.unit_price.0 - 1);
            if l.auction_id.0 % 20 == 5 {
                Listing { unit_price: cheaper, ..l.clone() }
            } else {
                l.clone()
            }
        })
        .collect();
    let started = std::time::Instant::now();
    let result = store(&db, t1(), &second).await;
    let took = started.elapsed();
    println!("second snapshot of 180 000 listings over 50 000 item keys: {took:?} {result:?}");

    let ScanResult::Stored { written, sold_est, .. } = result else {
        panic!("not stored: {result:?}");
    };
    assert_eq!(written, Written { inserted: 0, updated: 10_000, unchanged: 170_000 }, "counts");
    assert_eq!(sold_est, 20_000, "the missing VERY_LONG listings sold after an hour");
    assert!(took.as_secs() < 20, "under 20 seconds, took {took:?}");
    db.teardown().await;
}

/// Hour `h` of a day: the [`spread`] listings with every 20th price lowered (a different 20th
/// each hour) and 2,000 listings of its own on the first item keys, which are gone an hour later.
fn hour_of_day(base: &[Listing], h: i64) -> Vec<Listing> {
    let mut listings: Vec<Listing> = base
        .iter()
        .map(|l| {
            let changed = l.auction_id.0 % 20 == h % 20;
            let price = if changed { Copper(l.unit_price.0 - 1 - h) } else { l.unit_price };
            Listing { unit_price: price, ..l.clone() }
        })
        .collect();
    listings.extend(
        base.iter().take(2000).zip(0..).map(|(l, i)| Listing {
            auction_id: AuctionId(1_000_000 + h * 10_000 + i),
            ..l.clone()
        }),
    );
    listings
}

#[tokio::test]
#[ignore = "size check: 20 snapshots of 200 000 listings over 50 000 item keys in one day"]
async fn the_twentieth_snapshot_of_a_day_stores_in_seconds() {
    let db = TestDb::new().await;
    let base = spread(200_000);
    let day_start = time::macros::datetime!(2026-12-01 00:30 UTC);
    let mut last = std::time::Duration::ZERO;
    for h in 0..20 {
        let at = day_start + time::Duration::hours(h);
        let started = std::time::Instant::now();
        let result = store(&db, at, &hour_of_day(&base, h)).await;
        last = started.elapsed();
        assert!(matches!(result, ScanResult::Stored { .. }), "hour {h}: {result:?}");
        if h == 19 {
            println!("snapshot 20 of the day: {last:?} {result:?}");
        }
    }
    assert!(last.as_secs() < 20, "the 20th snapshot of the day under 20 seconds, took {last:?}");
    db.teardown().await;
}
