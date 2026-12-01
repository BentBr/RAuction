use rauction_domain::next_expected;
use rauction_domain::views::MarketOverview;
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::rulesets::FactionDto;

/// Scan state of one kind of auctions (items or commodities) of a market.
#[derive(Debug, Serialize, ToSchema)]
pub struct KindStatusDto {
    /// Listings in the newest stored scan of this kind (0 when there is none).
    pub listing_count: i32,
    /// When the scanner last asked the source for this kind, also when nothing changed.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    pub last_checked_at: Option<OffsetDateTime>,
    /// When the source last published new data of this kind.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    pub last_modified_at: Option<OffsetDateTime>,
    /// When the source is expected to publish this kind next: the last publication plus
    /// `SCAN_EXPECTED_PERIOD_SECONDS` (an hour by default), moved forward by whole periods
    /// while that lies in the past, so an overdue publication reads as one period later than
    /// the missed one and never as a time already gone. `null` when nothing was published yet.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    pub next_expected_at: Option<OffsetDateTime>,
}

/// What the status of a kind is measured against: the current time and the expected time
/// between two publications.
#[derive(Debug, Clone, Copy)]
pub struct ScanTiming {
    pub now: OffsetDateTime,
    pub expected_period_seconds: i64,
}

impl KindStatusDto {
    fn new(
        listing_count: i32,
        checked: Option<OffsetDateTime>,
        modified: Option<OffsetDateTime>,
        timing: ScanTiming,
    ) -> Self {
        Self {
            listing_count,
            last_checked_at: checked,
            last_modified_at: modified,
            next_expected_at: next_expected(modified, timing.now, timing.expected_period_seconds),
        }
    }
}

/// One auction house of the installation.
#[derive(Debug, Serialize, ToSchema)]
pub struct MarketDto {
    pub house_id: i32,
    pub name: String,
    /// The key of the ruleset the house belongs to (see `/rulesets`); `null` for a house no
    /// configured set names.
    #[schema(required = true)]
    pub ruleset: Option<String>,
    /// The faction of the house within its ruleset; `null` together with `ruleset`.
    #[schema(required = true)]
    pub faction: Option<FactionDto>,
    /// Item auctions (gear and other single items).
    pub items: KindStatusDto,
    /// Commodity auctions (stackable goods sold by unit price).
    pub commodities: KindStatusDto,
    /// `true` when the market has no listings of either kind.
    pub empty: bool,
}

impl MarketDto {
    #[must_use]
    pub fn new(m: MarketOverview, timing: ScanTiming) -> Self {
        Self {
            house_id: m.house_id.0,
            name: m.name,
            ruleset: m.ruleset,
            faction: m.faction.map(FactionDto::from),
            empty: m.items_listing_count == 0 && m.commodities_listing_count == 0,
            items: KindStatusDto::new(
                m.items_listing_count,
                m.items_checked_at,
                m.items_modified_at,
                timing,
            ),
            commodities: KindStatusDto::new(
                m.commodities_listing_count,
                m.commodities_checked_at,
                m.commodities_modified_at,
                timing,
            ),
        }
    }
}
