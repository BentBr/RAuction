//! The active listings of one item and variant.
mod common;
#[path = "common/read_fixtures.rs"]
mod fixtures;

use common::TestDb;
use fixtures::{HOUSE, handle, items_snapshot, snapshot, t0};
use rauction_domain::views::Page;
use rauction_domain::{HouseId, ItemId, SnapshotKind, Variant};
use rauction_persistence::read::current_listings;
use time::Duration;

#[tokio::test]
async fn current_listings_are_cheapest_first_with_a_total() {
    let db = TestDb::new().await;
    items_snapshot(
        &db,
        t0(),
        &[
            (5, 1, "", 4, 300),
            (6, 1, "", 1, 100),
            (7, 1, "", 2, 200),
            (8, 1, "b:1", 1, 50),
            (9, 2, "", 1, 1),
        ],
    )
    .await;
    let plain = Variant::none();

    let (all, all_total) =
        current_listings(&handle(&db), HOUSE, ItemId(1), &plain, Page::new(1, 10)).await.unwrap();
    assert_eq!(all_total, 3, "only this item and variant");
    assert_eq!(
        all.iter().map(|l| (l.unit_price, l.quantity)).collect::<Vec<_>>(),
        vec![(100, 1), (200, 2), (300, 4)],
        "price ascending"
    );
    assert_eq!(
        (all[0].time_left.as_str(), all[0].first_seen_at, all[0].bid),
        ("LONG", t0(), None),
        "details"
    );

    let (second, total) =
        current_listings(&handle(&db), HOUSE, ItemId(1), &plain, Page::new(2, 2)).await.unwrap();
    assert_eq!(
        second.iter().map(|l| l.unit_price).collect::<Vec<_>>(),
        vec![300],
        "page 2 of size 2"
    );
    assert_eq!(total, 3, "total on a later page");

    let (other, _) = current_listings(
        &handle(&db),
        HOUSE,
        ItemId(1),
        &Variant::from_stored("b:1"),
        Page::new(1, 10),
    )
    .await
    .unwrap();
    assert_eq!(other.len(), 1, "the variant has its own listings");
    db.teardown().await;
}

#[tokio::test]
async fn current_listings_leave_out_ended_ones_and_other_houses() {
    let db = TestDb::new().await;
    items_snapshot(&db, t0(), &[(1, 1, "", 1, 100), (2, 1, "", 1, 200)]).await;
    items_snapshot(&db, t0() + Duration::hours(3), &[(2, 1, "", 1, 200)]).await;
    snapshot(&db, HouseId(2), SnapshotKind::Items, t0(), &[(3, 1, "", 1, 1)]).await;

    let (rows, total) =
        current_listings(&handle(&db), HOUSE, ItemId(1), &Variant::none(), Page::new(1, 10))
            .await
            .unwrap();

    assert_eq!((rows.iter().map(|l| l.unit_price).collect::<Vec<_>>(), total), (vec![200], 1));
    let (none, zero) =
        current_listings(&handle(&db), HOUSE, ItemId(77), &Variant::none(), Page::new(1, 10))
            .await
            .unwrap();
    assert!(none.is_empty() && zero == 0, "nothing listed");
    db.teardown().await;
}
