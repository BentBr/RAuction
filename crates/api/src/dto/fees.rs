use rauction_domain::SaleFees;
use serde::Serialize;
use utoipa::ToSchema;

/// The auction house fees of selling one unit of an item in one faction's house at that
/// house's current lowest price. The rates are measured from player data, not published by
/// Blizzard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
pub struct SaleFeesDto {
    /// The share of the sale price the house keeps, in basis points (500 is 5 %).
    pub cut_bps: u32,
    /// What the house keeps of a sale at `min_price`, in copper, rounded down; `null` when
    /// the item is not listed there.
    #[schema(required = true)]
    pub cut: Option<i64>,
    /// What the seller receives for a sale at `min_price`, in copper: the price minus `cut`;
    /// `null` when the item is not listed there.
    #[schema(required = true)]
    pub net_price: Option<i64>,
    /// The share of the item's vendor price paid as deposit when posting, in basis points
    /// (the server's configured auction length; it can exceed 10000).
    pub deposit_bps: u32,
    /// The deposit in copper for posting one unit: `deposit_bps` of what a vendor pays for
    /// it, rounded down, at least 1 copper (an item vendors do not buy pays that minimum).
    /// Returned when the auction sells, lost when it expires or is cancelled. It does not
    /// depend on the listed price; `null` when the item's vendor price is not known yet.
    #[schema(required = true)]
    pub deposit: Option<i64>,
}

impl From<SaleFees> for SaleFeesDto {
    fn from(fees: SaleFees) -> Self {
        Self {
            cut_bps: fees.rates.cut.get(),
            cut: fees.cut.map(|c| c.0),
            net_price: fees.net_price.map(|c| c.0),
            deposit_bps: fees.rates.deposit.get(),
            deposit: fees.deposit.map(|c| c.0),
        }
    }
}
