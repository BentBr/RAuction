//! Snapshot and listing fixtures.
#![expect(
    clippy::unnecessary_wraps,
    clippy::unwrap_used,
    unreachable_pub,
    reason = "test helper: unwrap is the assertion, snapshots are scripted as Results, pub items sit in a private test module"
)]

use rauction_domain::{
    AuctionId, Copper, ItemId, Listing, Snapshot, SnapshotKind, SourceError, TimeLeft, Variant,
};
use time::OffsetDateTime;

pub const ITEMS: SnapshotKind = SnapshotKind::Items;
pub const COMMODITIES: SnapshotKind = SnapshotKind::Commodities;

pub const fn listing(auction: i64, item: i32) -> Listing {
    Listing {
        auction_id: AuctionId(auction),
        item_id: ItemId(item),
        variant: Variant::none(),
        quantity: 1,
        unit_price: Copper(1000),
        bid: None,
        time_left: TimeLeft::Long,
    }
}

/// A fresh snapshot with two listings.
pub fn fresh(modified_at: OffsetDateTime) -> Result<Snapshot, SourceError> {
    fresh_with(modified_at, 2)
}

pub fn fresh_with(modified_at: OffsetDateTime, count: i64) -> Result<Snapshot, SourceError> {
    let listings = (1..=count).map(|id| listing(id, i32::try_from(id % 50).unwrap())).collect();
    Ok(Snapshot::Fresh { modified_at, listings, skipped: 0 })
}

/// A fresh commodities snapshot with two listings. Its auction IDs sit far from the
/// item auctions' so the two kinds never collide in the `listings` primary key.
pub fn fresh_commodities(modified_at: OffsetDateTime) -> Result<Snapshot, SourceError> {
    let listings = (1_000_001..=1_000_002).map(|id| listing(id, 1)).collect();
    Ok(Snapshot::Fresh { modified_at, listings, skipped: 0 })
}

pub const fn not_modified() -> Result<Snapshot, SourceError> {
    Ok(Snapshot::NotModified)
}
