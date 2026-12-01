//! Shared by the catalogue and tooltip tests: make items count as listed.
#![expect(
    unreachable_pub,
    clippy::unwrap_used,
    reason = "test helper: pub items sit in a private test module, unwrap is the assertion"
)]

use rauction_domain::{
    AuctionId, Copper, HouseId, ItemId, Listing, SnapshotKind, TimeLeft, Variant,
};
use rauction_persistence::store_snapshot;
use time::{Date, OffsetDateTime};

use crate::common::TestDb;

/// Store one items snapshot at `at` that lists the given items, so they have an active listing.
pub async fn list_items_at(db: &TestDb, items: &[i32], at: OffsetDateTime) {
    let listings: Vec<Listing> = (1_i64..)
        .zip(items)
        .map(|(auction, item)| Listing {
            auction_id: AuctionId(auction),
            item_id: ItemId(*item),
            variant: Variant::none(),
            quantity: 1,
            unit_price: Copper(100),
            bid: None,
            time_left: TimeLeft::Long,
        })
        .collect();
    store_snapshot(&db.pool, HouseId(1), SnapshotKind::Items, at, at, &listings, 0).await.unwrap();
}

/// An `item_daily` row: the item was seen on `day` without being listed now.
pub async fn daily_row(db: &TestDb, item: i32, day: Date) {
    sqlx::query!(
        "INSERT INTO item_daily (house_id, day, item_id, variant, min_price, median_price, \
         avg_quantity) VALUES (1, $1, $2, '', 10, 10, 1)",
        day,
        item,
    )
    .execute(&db.pool)
    .await
    .unwrap();
}
