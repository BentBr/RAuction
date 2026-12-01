use rauction_domain::Deal;
use serde::Serialize;
use utoipa::ToSchema;

use super::items::display_name;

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
    /// The highest unit price to pay, in copper: the price of the last unit taken.
    pub buy_up_to: i64,
    /// Units to buy: the cheap units, capped at a share of the estimated sold per day.
    pub quantity: u32,
    /// What the units cost together, in copper.
    pub cost: i64,
    /// Estimated profit in copper: `quantity` times (reference price minus the auction
    /// house cut) minus the cost. The cut is higher in a neutral (Blackwater) house than in an
    /// Alliance or Horde house. Based on estimated sales, not a guarantee.
    pub expected_profit: i64,
    /// The median of the daily median prices over the window, in copper.
    pub reference_price: i64,
    /// Estimated units sold per day over the window (floored). Sales are estimated.
    pub estimated_sold_per_day: u32,
    /// Days with data in the window.
    pub days: u16,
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
            buy_up_to: deal.buy_up_to.0,
            quantity: deal.quantity,
            cost: deal.cost.0,
            expected_profit: deal.expected_profit.0,
            reference_price: deal.reference_price.0,
            estimated_sold_per_day: deal.sold_per_day,
            days: deal.days,
        }
    }
}
