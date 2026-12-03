use rauction_config::DealSettings;
use rauction_domain::{Deal, DealParams};
use serde::Serialize;
use utoipa::ToSchema;

use super::items::display_name;
use super::variant_label::{VariantLabelDto, label_of};

/// A suggested buy: cheap listings of an item (and variant) worth buying to resell.
#[derive(Debug, Serialize, ToSchema)]
pub struct DealDto {
    pub item_id: i32,
    /// The catalogue name, or `Item #<id>` when the catalogue does not know the item.
    pub name: String,
    #[schema(required = true)]
    pub quality: Option<String>,
    #[schema(required = true)]
    pub icon_url: Option<String>,
    /// Variant key; empty for the plain item.
    pub variant: String,
    /// What the key means (suffix name and stats); `null` for the plain item and
    /// for keys the bundled game data does not know.
    #[schema(required = true)]
    pub variant_label: Option<VariantLabelDto>,
    /// The highest unit price to pay, in copper: the price of the last unit taken.
    pub buy_up_to: i64,
    /// Units to buy: the cheap units, capped at a share of the estimated sold per day.
    pub quantity: u32,
    /// What the units cost together, in copper.
    pub cost: i64,
    /// Estimated profit in copper: `quantity` times `net_price` minus the cost. The cut is
    /// higher in a neutral (Blackwater) house than in an Alliance or Horde house. The deposit
    /// is not subtracted: it comes back when the auction sells. Based on estimated sales, not
    /// a guarantee.
    pub expected_profit: i64,
    /// The usual price in copper: the median, over the days of the window, of the day's
    /// median estimated sold unit price. Only what was estimated as sold counts (days without
    /// a sale are skipped), never the listed prices.
    pub reference_price: i64,
    /// The unit price in copper to list the bought units for: the usual price
    /// (`reference_price`), capped one copper below the cheapest listing of this item and
    /// variant that stays in the house once the suggested units are bought. Always above
    /// `buy_up_to`.
    pub suggested_price: i64,
    /// What the seller receives for one unit sold at `suggested_price`, in copper: the price
    /// minus the auction house cut of that unit (the cut is rounded down to the copper).
    pub net_price: i64,
    /// What the auction house keeps when the whole `quantity` sells at `suggested_price`, in
    /// copper: `quantity` times the cut of one unit.
    pub cut: i64,
    /// How far `buy_up_to` is below the usual price after the cut (`reference_price` minus
    /// its cut), in basis points, rounded down.
    pub discount_bps: u32,
    /// The deposit in copper for posting the whole `quantity` as one auction: the server's
    /// deposit rate times what a vendor pays for the units, rounded down, at least 1 copper
    /// (an item vendors do not buy pays that minimum). It is returned when the auction sells
    /// and lost when it expires or is cancelled, so it is not part of `expected_profit`.
    /// `null` when the item's vendor price is not known yet.
    #[schema(required = true)]
    pub deposit: Option<i64>,
    /// Estimated units sold per day over the window (floored). Sales are estimated.
    pub estimated_sold_per_day: u32,
    /// Days with data in the window.
    pub days: u16,
    /// `true` when `quantity` was reduced to stay within the request's `max_cost`; `cost` and
    /// `expected_profit` are those of the reduced quantity.
    pub capped_by_cost: bool,
}

impl DealDto {
    /// `label` is the catalogue name and quality and icon, when the item has them.
    #[must_use]
    pub fn new(deal: &Deal, label: Option<&rauction_domain::views::ItemLabel>) -> Self {
        Self {
            item_id: deal.item_id.0,
            name: display_name(deal.item_id, label.map_or("", |l| l.name.as_str())),
            quality: label.and_then(|l| l.quality.clone()),
            icon_url: label.and_then(|l| l.icon_url.clone()),
            variant: deal.variant.as_str().to_owned(),
            variant_label: label_of(&deal.variant),
            buy_up_to: deal.buy_up_to.0,
            quantity: deal.quantity,
            cost: deal.cost.0,
            expected_profit: deal.expected_profit.0,
            reference_price: deal.reference_price.0,
            suggested_price: deal.suggested_price.0,
            net_price: deal.net_price.0,
            cut: deal.cut.0,
            discount_bps: deal.discount.get(),
            deposit: deal.deposit.map(|d| d.0),
            estimated_sold_per_day: deal.sold_per_day,
            days: deal.days,
            capped_by_cost: deal.capped_by_cost,
        }
    }
}

/// The five thresholds of the suggested buys and the optional filters.
///
/// The auction house cut and deposit rate are not among them: they are not request settings. The filters are
/// `null` when not given and in the server defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
pub struct DealThresholdsDto {
    /// Cheap listings are at or below the reference price after the auction house cut minus
    /// this share, in basis points.
    pub min_discount_bps: u32,
    /// Minimum estimated units sold per day.
    pub min_sold_per_day: u32,
    /// The quantity to buy is capped at this share of the estimated sold per day, in basis
    /// points.
    pub max_share_bps: u32,
    /// Complete UTC days the reference price and the sold estimate look back.
    pub window_days: u32,
    /// Days of history an item needs.
    pub min_days: u32,
    /// Only items of this item class.
    #[schema(required = true)]
    pub class: Option<i32>,
    /// Only items of this subclass.
    #[schema(required = true)]
    pub subclass: Option<i32>,
    /// Maximum estimated units sold per day.
    #[schema(required = true)]
    pub max_sold_per_day: Option<u32>,
    /// Lowest unit price to pay, in copper.
    #[schema(required = true)]
    pub price_min: Option<i64>,
    /// Highest unit price to pay, in copper.
    #[schema(required = true)]
    pub price_max: Option<i64>,
    /// The most one deal may cost, in copper.
    #[schema(required = true)]
    pub max_cost: Option<i64>,
}

impl From<&DealParams> for DealThresholdsDto {
    fn from(params: &DealParams) -> Self {
        let filter = &params.filter;
        Self {
            class: filter.class_id,
            subclass: filter.subclass_id,
            max_sold_per_day: filter.max_sold_per_day,
            price_min: filter.price_min.map(|c| c.0),
            price_max: filter.price_max.map(|c| c.0),
            max_cost: filter.max_cost.map(|c| c.0),
            min_discount_bps: params.min_discount.get(),
            min_sold_per_day: params.min_sold_per_day,
            max_share_bps: params.max_share.get(),
            window_days: params.window_days.into(),
            min_days: params.min_days.into(),
        }
    }
}

impl From<&DealSettings> for DealThresholdsDto {
    fn from(settings: &DealSettings) -> Self {
        Self {
            class: None,
            subclass: None,
            max_sold_per_day: None,
            price_min: None,
            price_max: None,
            max_cost: None,
            min_discount_bps: settings.min_discount_bps,
            min_sold_per_day: settings.min_sold_per_day,
            max_share_bps: settings.max_share_bps,
            window_days: settings.window_days.into(),
            min_days: settings.min_days.into(),
        }
    }
}

/// The thresholds a suggested-buys request was scored with next to the server defaults, so a
/// client can show which value applies when a setting is left empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
pub struct DealSettingsDto {
    /// The values used for this request: what it gave, the defaults for the rest.
    pub applied: DealThresholdsDto,
    /// The server's `DEALS_*` settings.
    pub defaults: DealThresholdsDto,
}

impl DealSettingsDto {
    #[must_use]
    pub fn new(applied: &DealParams, defaults: &DealSettings) -> Self {
        Self { applied: applied.into(), defaults: defaults.into() }
    }
}
