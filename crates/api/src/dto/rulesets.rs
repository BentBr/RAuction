use rauction_domain::views::{
    FactionFigures, MarketOverview, RulesetItemDetail, RulesetItemRow, RulesetRow,
};
use rauction_domain::{Deal, Faction, HouseId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::deals::DealDto;
use super::items::{VariantDto, display_name};
use super::markets::{KindStatusDto, MarketDto, ScanTiming};

/// The faction an auction house serves within its ruleset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum FactionDto {
    /// Stormwind, Ironforge and Darnassus.
    Alliance,
    /// Orgrimmar, Undercity and Thunder Bluff.
    Horde,
    /// The Blackwater houses: Booty Bay, Gadgetzan and Everlook.
    Neutral,
}

impl From<Faction> for FactionDto {
    fn from(faction: Faction) -> Self {
        match faction {
            Faction::Alliance => Self::Alliance,
            Faction::Horde => Self::Horde,
            Faction::Neutral => Self::Neutral,
        }
    }
}

impl From<FactionDto> for Faction {
    fn from(faction: FactionDto) -> Self {
        match faction {
            FactionDto::Alliance => Self::Alliance,
            FactionDto::Horde => Self::Horde,
            FactionDto::Neutral => Self::Neutral,
        }
    }
}

/// One game ruleset with its three auction houses.
#[derive(Debug, Serialize, ToSchema)]
pub struct RulesetDto {
    /// The key to use in the ruleset routes, such as `pvp`.
    pub key: String,
    /// The name to show: `PvP`, `Normal`, `Roleplay`, `Roleplay PvP`, `Hardcore`; any other key as given.
    pub name: String,
    /// The ruleset's houses in the order alliance, horde, neutral. A house the scanner has
    /// not stored yet is missing.
    pub markets: Vec<RulesetMarketDto>,
    /// The newest successful check over the ruleset's houses and kinds: a snapshot stored or
    /// found unchanged (`last_checked_at` of the houses); failed checks do not count. `null`
    /// before the first one.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    pub last_scan_at: Option<OffsetDateTime>,
    /// The earliest `next_expected_at` over the ruleset's houses and kinds: when the next
    /// publication of any of them is expected. `null` when nothing was published yet.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    pub next_expected_at: Option<OffsetDateTime>,
}

/// One auction house of a ruleset.
#[derive(Debug, Serialize, ToSchema)]
pub struct RulesetMarketDto {
    /// Blizzard's numbered auction house; the key of the market routes (listings, history,
    /// scans).
    pub house_id: i32,
    pub faction: FactionDto,
    pub name: String,
    /// Item auctions (gear and other single items).
    pub items: KindStatusDto,
    /// Commodity auctions (stackable goods sold by unit price).
    pub commodities: KindStatusDto,
    /// `true` when the market has no listings of either kind.
    pub empty: bool,
}

impl RulesetDto {
    /// `name` is the display name of the ruleset.
    #[must_use]
    pub fn new(name: String, row: RulesetRow, timing: ScanTiming) -> Self {
        let markets: Vec<RulesetMarketDto> =
            row.markets.into_iter().filter_map(|m| RulesetMarketDto::new(m, timing)).collect();
        let kinds = || markets.iter().flat_map(|m| [&m.items, &m.commodities]);
        Self {
            key: row.key,
            name,
            last_scan_at: kinds().filter_map(|k| k.last_checked_at).max(),
            next_expected_at: kinds().filter_map(|k| k.next_expected_at).min(),
            markets,
        }
    }
}

impl RulesetMarketDto {
    /// `None` for a market without a faction (one no configured set names).
    #[must_use]
    pub fn new(market: MarketOverview, timing: ScanTiming) -> Option<Self> {
        let faction = market.faction?.into();
        let status = MarketDto::new(market, timing);
        Some(Self {
            house_id: status.house_id,
            faction,
            name: status.name,
            items: status.items,
            commodities: status.commodities,
            empty: status.empty,
        })
    }
}

/// One item's figures in the house of one faction.
///
/// The figures come from that house's newest successful scan of each kind, however old it is:
/// a house whose scans stopped keeps showing its last data. A house that was never scanned
/// reads like an item that is not listed (`min_price` null, `quantity` 0); the `/rulesets`
/// markets carry the per-house `last_checked_at` and `last_modified_at` that tell the two apart.
#[derive(Debug, Serialize, ToSchema)]
pub struct FactionFiguresDto {
    /// The faction's auction house; `null` when the scanner has no stored market for it.
    #[schema(required = true)]
    pub house_id: Option<i32>,
    /// The lowest unit price over all variants of the item currently listed in this house,
    /// in copper; `null` when the item is not listed there.
    #[schema(required = true)]
    pub min_price: Option<i64>,
    /// Units listed over all variants in this house; 0 when it is not listed there.
    pub quantity: i64,
    /// Estimated units sold per day in this house over all variants (the units sold in the last
    /// 14 complete UTC days divided by the days among them on which the house has any data,
    /// floored once); 0 without data. Sales are estimated.
    pub estimated_sold_per_day: i64,
}

impl From<&FactionFigures> for FactionFiguresDto {
    fn from(figures: &FactionFigures) -> Self {
        Self {
            house_id: figures.house_id.map(|HouseId(id)| id),
            min_price: figures.min_price,
            quantity: figures.quantity,
            estimated_sold_per_day: figures.sold_per_day,
        }
    }
}

/// One row of a ruleset's item list: an item with the figures of its three factions.
///
/// Each faction object is the item list row of that faction's market (lowest price over all
/// variants, units over all variants, item-level estimated sold per day) and always present.
#[derive(Debug, Serialize, ToSchema)]
pub struct RulesetItemDto {
    pub item_id: i32,
    /// The catalogue name, or `Item #<id>` when the catalogue does not know the item.
    pub name: String,
    /// `COMMON`, `UNCOMMON`, `RARE`, `EPIC`, ... as the catalogue spells it.
    #[schema(required = true)]
    pub quality: Option<String>,
    #[schema(required = true)]
    pub class_id: Option<i32>,
    #[schema(required = true)]
    pub subclass_id: Option<i32>,
    #[schema(required = true)]
    pub icon_url: Option<String>,
    /// The lowest `min_price` of the three factions, in copper; `null` when nobody lists it.
    #[schema(required = true)]
    pub lowest_price: Option<i64>,
    /// The highest `min_price` minus the lowest, in copper, over the factions that list the
    /// item; `null` when fewer than two do.
    #[schema(required = true)]
    pub spread: Option<i64>,
    pub alliance: FactionFiguresDto,
    pub horde: FactionFiguresDto,
    pub neutral: FactionFiguresDto,
}

impl From<RulesetItemRow> for RulesetItemDto {
    fn from(row: RulesetItemRow) -> Self {
        Self {
            item_id: row.item_id.0,
            name: display_name(row.item_id, &row.name),
            quality: row.quality,
            class_id: row.class_id,
            subclass_id: row.subclass_id,
            icon_url: row.icon_url,
            lowest_price: row.lowest_price,
            spread: row.spread,
            alliance: (&row.factions.alliance).into(),
            horde: (&row.factions.horde).into(),
            neutral: (&row.factions.neutral).into(),
        }
    }
}

/// One item's figures in the house of one faction, with its variants there.
#[derive(Debug, Serialize, ToSchema)]
pub struct FactionDetailDto {
    /// The faction's auction house; `null` when the scanner has no stored market for it.
    #[schema(required = true)]
    pub house_id: Option<i32>,
    /// The lowest unit price over all variants in this house, in copper; `null` when not
    /// listed there.
    #[schema(required = true)]
    pub min_price: Option<i64>,
    /// Units listed over all variants in this house.
    pub quantity: i64,
    /// Estimated units sold per day in this house over all variants, as in the item list.
    pub estimated_sold_per_day: i64,
    /// The variants listed in this house, cheapest first, each with its own figures; an item
    /// nobody lists there has one priceless entry.
    pub variants: Vec<VariantDto>,
}

/// An item of a ruleset with its three factions and their variants.
#[derive(Debug, Serialize, ToSchema)]
pub struct RulesetItemDetailDto {
    pub item_id: i32,
    pub name: String,
    #[schema(required = true)]
    pub quality: Option<String>,
    #[schema(required = true)]
    pub class_id: Option<i32>,
    #[schema(required = true)]
    pub subclass_id: Option<i32>,
    #[schema(required = true)]
    pub icon_url: Option<String>,
    /// The lowest `min_price` of the three factions, in copper; `null` when nobody lists it.
    #[schema(required = true)]
    pub lowest_price: Option<i64>,
    /// The highest `min_price` minus the lowest over the factions that list the item, in
    /// copper; `null` when fewer than two do.
    #[schema(required = true)]
    pub spread: Option<i64>,
    pub alliance: FactionDetailDto,
    pub horde: FactionDetailDto,
    pub neutral: FactionDetailDto,
}

impl From<RulesetItemDetail> for RulesetItemDetailDto {
    fn from(detail: RulesetItemDetail) -> Self {
        let RulesetItemDetail { row, variants } = detail;
        let of = |faction: Faction| {
            let figures = FactionFiguresDto::from(row.factions.get(faction));
            FactionDetailDto {
                house_id: figures.house_id,
                min_price: figures.min_price,
                quantity: figures.quantity,
                estimated_sold_per_day: figures.estimated_sold_per_day,
                variants: variants.get(faction).iter().map(VariantDto::from).collect(),
            }
        };
        Self {
            item_id: row.item_id.0,
            name: display_name(row.item_id, &row.name),
            quality: row.quality.clone(),
            class_id: row.class_id,
            subclass_id: row.subclass_id,
            icon_url: row.icon_url.clone(),
            lowest_price: row.lowest_price,
            spread: row.spread,
            alliance: of(Faction::Alliance),
            horde: of(Faction::Horde),
            neutral: of(Faction::Neutral),
        }
    }
}

/// A suggested buy of one of the ruleset's markets.
#[derive(Debug, Serialize, ToSchema)]
pub struct RulesetDealDto {
    /// The faction whose house has the cheap listings.
    pub faction: FactionDto,
    /// That faction's auction house.
    pub house_id: i32,
    #[serde(flatten)]
    pub deal: DealDto,
}

impl RulesetDealDto {
    /// `label` is the catalogue name, quality and icon of the deal's item, when it has them.
    #[must_use]
    pub fn new(
        faction: Faction,
        house: HouseId,
        deal: &Deal,
        label: Option<&rauction_domain::views::ItemLabel>,
    ) -> Self {
        Self { faction: faction.into(), house_id: house.0, deal: DealDto::new(deal, label) }
    }
}
