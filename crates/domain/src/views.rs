//! Read-side view types: what the item list, an item page, the price history
//! and the scan log show. Plain data; the persistence crate fills them.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

pub use crate::ruleset_views::{
    FactionFigures, FactionSelection, PerFaction, RulesetHouses, RulesetItemDetail,
    RulesetItemQuery, RulesetItemRow, RulesetItemSort, RulesetRow,
};
use crate::{
    Faction, HouseId, ItemId, ScanId, ScanStatus, SnapshotKind, TimeLeft, Tooltip, Variant,
};

/// The largest page the read queries serve.
pub const MAX_PAGE_SIZE: u32 = 100;

/// Filter of the item list. Every field narrows the list; an unset field does
/// not.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ItemFilter {
    /// Case-insensitive substring of the item name. A bare number or
    /// `Item #<number>` also matches that item ID.
    pub search: Option<String>,
    pub class_id: Option<i32>,
    pub subclass_id: Option<i32>,
    /// Quality spelling as stored (`COMMON`, `EPIC`, ...), compared without regard to case.
    pub quality: Option<String>,
    /// Bounds on the level the item requires (inclusive).
    pub level_min: Option<i32>,
    pub level_max: Option<i32>,
    /// Bounds on the item's lowest current price in copper (inclusive).
    pub price_min: Option<i64>,
    pub price_max: Option<i64>,
    /// Only items with an active listing; off also lists catalogue items that
    /// nobody sells.
    pub listed_only: bool,
}

/// Sort column of the item list. Ties are broken by item ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemSort {
    Name,
    Price,
    Quantity,
    SoldPerDay,
}

impl ItemSort {
    /// Every sort column.
    pub const ALL: [Self; 4] = [Self::Name, Self::Price, Self::Quantity, Self::SoldPerDay];
}

/// One page of a list: `page` counts from 1, `size` is at most [`MAX_PAGE_SIZE`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Page {
    pub page: u32,
    pub size: u32,
}

impl Page {
    /// A page of `size` rows (clamped to 1 to [`MAX_PAGE_SIZE`]); `page` below 1 is 1.
    #[must_use]
    pub fn new(page: u32, size: u32) -> Self {
        Self { page: page.max(1), size: size.clamp(1, MAX_PAGE_SIZE) }
    }

    /// Rows on the page, with the same clamping as [`Page::new`].
    #[must_use]
    pub fn limit(self) -> i64 {
        i64::from(self.size.clamp(1, MAX_PAGE_SIZE))
    }

    /// Rows before the page, with the same clamping as [`Page::new`].
    #[must_use]
    pub fn offset(self) -> i64 {
        let rows_before = i64::from(self.page.max(1).saturating_sub(1));
        rows_before.saturating_mul(self.limit())
    }
}

/// One row of the item list or an item's variant list.
///
/// In the item list a row is an item: `variant` is the one holding the lowest
/// price, `min_price` the lowest price over all variants, `quantity` the units
/// listed over all variants. An item without an active listing has no
/// `min_price`, quantity 0 and the empty variant. An item with no usable name
/// is called `Item #<id>`; `class_id` and `subclass_id` are `None` when the
/// item has no catalogue category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemRow {
    pub item_id: ItemId,
    pub variant: Variant,
    pub name: String,
    pub quality: Option<String>,
    pub class_id: Option<i32>,
    pub subclass_id: Option<i32>,
    pub icon_url: Option<String>,
    pub min_price: Option<i64>,
    pub quantity: i64,
    /// Estimated units sold per day: the units sold over the 14 complete UTC
    /// days before the query's `today` (a UTC date), divided by the number of
    /// those days on which the house has any data (not the days this item was
    /// listed), rounded down. Today's partial day never counts, so a house
    /// with no complete day yet reports 0. An item row sums the units of all
    /// its variants and floors once, so it can be higher than the sum of its
    /// floored variant rows.
    pub sold_per_day: i64,
}

/// One active listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListingRow {
    pub unit_price: i64,
    pub quantity: i32,
    pub bid: Option<i64>,
    pub time_left: TimeLeft,
    pub first_seen_at: OffsetDateTime,
}

/// How far back the price history and the sales history reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum HistoryRange {
    /// The last 24 hours, one point per scan.
    Day,
    /// The last 7 days, one point per scan.
    Week,
    /// Every stored day, one point per day: at most the daily retention
    /// (`RETENTION_ITEM_DAILY_DAYS`).
    All,
}

impl HistoryRange {
    /// Every range, shortest first.
    pub const ALL: [Self; 3] = [Self::Day, Self::Week, Self::All];
}

/// One point of the price history: a scan, or a UTC day (`at` is its midnight)
/// with the day's lowest and median price and average quantity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryPoint {
    pub at: OffsetDateTime,
    pub min_price: i64,
    pub median_price: i64,
    pub quantity: i64,
}

/// One point of the sales history: the estimated units sold in a scan, or in a
/// UTC day (`at` is its midnight). A scan's `at` is the one its price point has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SalesPoint {
    pub at: OffsetDateTime,
    pub sold_qty: i64,
}

/// One stored scan of a house.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanRow {
    pub id: ScanId,
    pub kind: SnapshotKind,
    pub started_at: OffsetDateTime,
    pub source_modified_at: Option<OffsetDateTime>,
    pub listing_count: i32,
    pub skipped_count: i32,
    pub status: ScanStatus,
    pub error: Option<String>,
}

/// One market with its scan bookkeeping and listing counts.
///
/// The listing counts are those of the newest stored `ok` scan of each kind
/// (0 when there is none); the times are those the scanner recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarketOverview {
    pub house_id: HouseId,
    pub name: String,
    /// The configured ruleset key; `None` for a house no configured set names.
    pub ruleset: Option<String>,
    /// The faction of the house within its ruleset; `None` together with `ruleset`.
    pub faction: Option<Faction>,
    pub items_listing_count: i32,
    pub commodities_listing_count: i32,
    pub items_checked_at: Option<OffsetDateTime>,
    pub items_modified_at: Option<OffsetDateTime>,
    pub commodities_checked_at: Option<OffsetDateTime>,
    pub commodities_modified_at: Option<OffsetDateTime>,
}

/// When the scanner last did something: the newest time any market's endpoint was checked
/// (also when nothing changed) and the newest time a successful scan started. `None` before
/// there is any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScannerActivity {
    pub last_checked_at: Option<OffsetDateTime>,
    pub last_scan_at: Option<OffsetDateTime>,
}

/// What names an item: its catalogue name (empty when only a placeholder is
/// stored), quality and icon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemLabel {
    pub item_id: ItemId,
    pub name: String,
    pub quality: Option<String>,
    pub icon_url: Option<String>,
}

/// An item with its stored tooltip, as the tooltip route shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemTooltipView {
    pub item_id: ItemId,
    /// The catalogue name; empty for an item the catalogue has no name for.
    pub name: String,
    pub quality: Option<String>,
    /// 0 for an item without catalogue data.
    pub level: i32,
    pub required_level: i32,
    pub icon_url: Option<String>,
    pub class_id: Option<i32>,
    pub subclass_id: Option<i32>,
    /// `None` when the item has no stored tooltip: never looked up, or looked up and
    /// nothing found.
    pub tooltip: Option<Tooltip>,
    /// When the stored result was fetched; `None` when never looked up.
    pub fetched_at: Option<OffsetDateTime>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_clamps_and_computes_offsets() {
        assert_eq!(Page::new(0, 0), Page { page: 1, size: 1 }, "below the minimum");
        assert_eq!(Page::new(3, 500).size, MAX_PAGE_SIZE, "size capped");
        assert_eq!(Page { page: 1, size: 25 }.offset(), 0, "first page starts at 0");
        assert_eq!(Page { page: 3, size: 25 }.offset(), 50, "third page of 25");
        assert_eq!(Page { page: 0, size: 25 }.offset(), 0, "page 0 is page 1");
        assert_eq!(Page { page: 2, size: 1000 }.limit(), 100, "limit capped");
        assert_eq!(
            Page { page: u32::MAX, size: 100 }.offset(),
            i64::from(u32::MAX - 1) * 100,
            "largest page does not overflow"
        );
    }

    #[test]
    fn the_default_filter_narrows_nothing() {
        let filter = ItemFilter::default();
        assert!(filter.search.is_none() && filter.class_id.is_none(), "no narrowing");
        assert!(!filter.listed_only, "listed only is opt-in");
    }
}
