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

impl From<MarketOverview> for MarketDto {
    fn from(m: MarketOverview) -> Self {
        Self {
            house_id: m.house_id.0,
            name: m.name,
            ruleset: m.ruleset,
            faction: m.faction.map(FactionDto::from),
            empty: m.items_listing_count == 0 && m.commodities_listing_count == 0,
            items: KindStatusDto {
                listing_count: m.items_listing_count,
                last_checked_at: m.items_checked_at,
                last_modified_at: m.items_modified_at,
            },
            commodities: KindStatusDto {
                listing_count: m.commodities_listing_count,
                last_checked_at: m.commodities_checked_at,
                last_modified_at: m.commodities_modified_at,
            },
        }
    }
}
