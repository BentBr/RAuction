//! Auction house fees: the cut of a sale and the deposit of a posting.
//!
//! The rates are measured from player data; Blizzard has not published them. On a sale the
//! house keeps a share of the sale price (the cut), rounded down to the copper. Posting costs
//! a deposit: a share of what a vendor pays for the whole posting, rounded down, at least one
//! copper. The deposit comes back when the auction sells and is lost when it expires or is
//! cancelled. Pure integer arithmetic; overflow is `None`, never a panic.

use crate::{Bps, Copper, Faction};

/// The share of a posting's vendor value charged as deposit, in basis points.
///
/// Unlike [`Bps`] it may exceed 100 %: a 24 hour auction in a neutral house costs 300 %.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DepositRate(u32);

impl DepositRate {
    /// The highest rate: 300 %.
    pub const MAX: u32 = 30_000;

    /// `None` when `value` is above [`Self::MAX`].
    #[must_use]
    pub const fn new(value: u32) -> Option<Self> {
        if value <= Self::MAX { Some(Self(value)) } else { None }
    }

    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }
}

/// The cut and the deposit rate of one auction house.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeeRates {
    pub cut: Bps,
    pub deposit: DepositRate,
}

/// The deposit rate of a market: the neutral houses charge `neutral`, every other house (and
/// a market without a faction) `standard`.
#[must_use]
pub const fn deposit_rate_for(
    faction: Option<Faction>,
    standard: DepositRate,
    neutral: DepositRate,
) -> DepositRate {
    match faction {
        Some(Faction::Neutral) => neutral,
        Some(Faction::Alliance | Faction::Horde) | None => standard,
    }
}

/// What the house keeps of a sale at `price`: `floor(price * rate / 10 000)`.
///
/// `None` for a negative price, which is no sale price.
#[must_use]
pub fn cut(price: Copper, rate: Bps) -> Option<Copper> {
    if price.0 < 0 {
        return None;
    }
    Some(price.apply_bps(rate))
}

/// What the seller receives for a sale at `price`: the price minus the [`cut`]. The cut
/// rounds down, so the seller's side rounds up: 5 % of 10 copper keeps nothing.
///
/// `None` for a negative price.
#[must_use]
pub fn net_price(price: Copper, rate: Bps) -> Option<Copper> {
    price.0.checked_sub(cut(price, rate)?.0).map(Copper)
}

/// The deposit for posting `quantity` units as one auction:
/// `max(1, floor(vendor_price * quantity * rate / 10 000))`.
///
/// `vendor_price` is what a vendor pays for one unit; an item vendors do not buy (0 or
/// below) pays the minimum of one copper. `None` when the result does not fit in `i64`.
#[must_use]
pub fn deposit(vendor_price: Copper, quantity: u32, rate: DepositRate) -> Option<Copper> {
    let share = i128::from(vendor_price.0.max(0))
        .checked_mul(i128::from(quantity))?
        .checked_mul(i128::from(rate.0))?
        .checked_div(i128::from(Bps::FULL))?;
    i64::try_from(share.max(1)).ok().map(Copper)
}

/// The fees of selling one unit of an item in one house.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaleFees {
    pub rates: FeeRates,
    /// What the house keeps of the sale; `None` without a price.
    pub cut: Option<Copper>,
    /// What the seller receives; `None` without a price.
    pub net_price: Option<Copper>,
    /// The deposit for posting the unit; `None` when the vendor price is not known.
    pub deposit: Option<Copper>,
}

/// The fees of posting one unit and selling it at `price`.
///
/// `price` is `None` when there is no price to sell at; `vendor_price` is `None` when it is
/// not known what a vendor pays (the deposit is then unknown too) and 0 for an item vendors
/// do not buy. A figure that cannot be computed is `None`.
#[must_use]
pub fn unit_sale_fees(
    price: Option<Copper>,
    vendor_price: Option<Copper>,
    rates: FeeRates,
) -> SaleFees {
    SaleFees {
        rates,
        cut: price.and_then(|price| cut(price, rates.cut)),
        net_price: price.and_then(|price| net_price(price, rates.cut)),
        deposit: vendor_price.and_then(|vendor| deposit(vendor, 1, rates.deposit)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bps(value: u32) -> Bps {
        Bps::new(value).unwrap()
    }

    fn rate(value: u32) -> DepositRate {
        DepositRate::new(value).unwrap()
    }

    #[test]
    fn the_cut_rounds_down_so_the_seller_keeps_the_rest() {
        for (price, rate_bps, kept, net) in [
            (10, 500, 0, 10),
            (19, 500, 0, 19),
            (20, 500, 1, 19),
            (6713, 500, 335, 6378),
            (6713, 1500, 1006, 5707),
            (10, 1500, 1, 9),
            (0, 500, 0, 0),
            (1000, 0, 0, 1000),
            (1000, 10_000, 1000, 0),
        ] {
            let price = Copper(price);
            assert_eq!(cut(price, bps(rate_bps)), Some(Copper(kept)), "cut of {price}");
            assert_eq!(net_price(price, bps(rate_bps)), Some(Copper(net)), "net of {price}");
        }
    }

    #[test]
    fn the_cut_of_the_largest_price_does_not_overflow() {
        let max = Copper(i64::MAX);
        assert_eq!(cut(max, bps(10_000)), Some(max), "everything");
        assert_eq!(net_price(max, bps(10_000)), Some(Copper(0)), "nothing left");
        assert_eq!(
            net_price(max, bps(500)),
            Some(Copper(i64::MAX - 461_168_601_842_738_790)),
            "the product exceeds i64 yet the result is exact"
        );
    }

    #[test]
    fn a_negative_price_has_no_cut() {
        assert_eq!(cut(Copper(-1), bps(500)), None, "cut");
        assert_eq!(net_price(Copper(i64::MIN), bps(500)), None, "net");
    }

    #[test]
    fn the_deposit_is_a_share_of_the_vendor_value_of_the_whole_posting() {
        for (vendor, quantity, rate_bps, expected) in [
            (100, 1, 500, 5),
            (100, 1, 2000, 20),
            (100, 1, 6000, 60),
            (100, 1, 2500, 25),
            (100, 1, 10_000, 100),
            (100, 1, 30_000, 300),
            (2537, 20, 2000, 10_148),
            (7, 3, 2000, 4),
            (33, 1, 500, 1),
        ] {
            assert_eq!(
                deposit(Copper(vendor), quantity, rate(rate_bps)),
                Some(Copper(expected)),
                "{quantity} x {vendor} at {rate_bps}"
            );
        }
    }

    #[test]
    fn the_deposit_rounds_the_whole_posting_down_not_each_unit() {
        // 5 % of 19 copper is 0.95: one unit pays the minimum, 20 units pay floor(19).
        assert_eq!(deposit(Copper(19), 1, rate(500)), Some(Copper(1)), "one unit");
        assert_eq!(deposit(Copper(19), 20, rate(500)), Some(Copper(19)), "20 units");
    }

    #[test]
    fn the_deposit_is_at_least_one_copper() {
        assert_eq!(deposit(Copper(1), 1, rate(500)), Some(Copper(1)), "floor(0.05) is 0");
        assert_eq!(deposit(Copper(0), 200, rate(30_000)), Some(Copper(1)), "no vendor price");
        assert_eq!(deposit(Copper(-50), 5, rate(2000)), Some(Copper(1)), "a negative one");
        assert_eq!(deposit(Copper(500), 0, rate(2000)), Some(Copper(1)), "no units");
        assert_eq!(deposit(Copper(500), 3, rate(0)), Some(Copper(1)), "a rate of zero");
    }

    #[test]
    fn a_deposit_that_does_not_fit_is_none_not_a_panic() {
        assert_eq!(deposit(Copper(i64::MAX), u32::MAX, rate(30_000)), None, "far too large");
        assert_eq!(deposit(Copper(i64::MAX), 1, rate(10_001)), None, "just above i64");
        assert_eq!(
            deposit(Copper(i64::MAX), 1, rate(10_000)),
            Some(Copper(i64::MAX)),
            "exactly the largest amount"
        );
    }

    #[test]
    fn a_deposit_rate_may_reach_300_percent_and_no_more() {
        assert_eq!(DepositRate::new(30_000).map(DepositRate::get), Some(30_000), "boundary");
        assert_eq!(DepositRate::new(10_001).map(DepositRate::get), Some(10_001), "above 100 %");
        assert!(DepositRate::new(30_001).is_none(), "30 001 is rejected");
    }

    #[test]
    fn only_a_neutral_market_takes_the_neutral_deposit_rate() {
        let (standard, neutral) = (rate(2000), rate(10_000));
        for (faction, expected) in [
            (Some(Faction::Neutral), neutral),
            (Some(Faction::Alliance), standard),
            (Some(Faction::Horde), standard),
            (None, standard),
        ] {
            assert_eq!(deposit_rate_for(faction, standard, neutral), expected, "{faction:?}");
        }
    }

    fn rates() -> FeeRates {
        FeeRates { cut: bps(500), deposit: rate(2000) }
    }

    #[test]
    fn the_fees_of_one_unit_are_its_cut_net_price_and_deposit() {
        let fees = unit_sale_fees(Some(Copper(6713)), Some(Copper(2537)), rates());
        assert_eq!(
            (fees.cut, fees.net_price, fees.deposit),
            (Some(Copper(335)), Some(Copper(6378)), Some(Copper(507))),
            "5 % of 6713 and 20 % of 2537"
        );
        assert_eq!(fees.rates, rates(), "the rates are passed on");
    }

    #[test]
    fn without_a_price_only_the_deposit_is_known() {
        let fees = unit_sale_fees(None, Some(Copper(2537)), rates());
        assert_eq!((fees.cut, fees.net_price, fees.deposit), (None, None, Some(Copper(507))));
    }

    #[test]
    fn without_a_vendor_price_the_deposit_is_unknown_and_zero_pays_the_minimum() {
        let unknown = unit_sale_fees(Some(Copper(100)), None, rates());
        assert_eq!((unknown.cut, unknown.deposit), (Some(Copper(5)), None), "not known");
        let unsellable = unit_sale_fees(Some(Copper(100)), Some(Copper(0)), rates());
        assert_eq!(unsellable.deposit, Some(Copper(1)), "vendors do not buy it");
    }
}
