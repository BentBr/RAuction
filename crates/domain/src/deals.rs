//! Suggested-buy scoring: decides whether an item (and variant) is worth buying.
//!
//! Pure integer arithmetic; any overflow means "no deal".

use std::cmp::Ordering;

use crate::fees::{self, DepositRate};
use crate::{Bps, Copper, Faction, ItemId, Variant};

/// Tunable thresholds for [`score`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DealParams {
    pub window_days: u16,
    pub min_days: u16,
    pub min_sold_per_day: u32,
    pub min_discount: Bps,
    pub max_share: Bps,
    /// The share of a sale the market's house keeps.
    pub ah_cut: Bps,
    /// The deposit rate of the market's house, for the deposit a deal reports.
    pub deposit_rate: DepositRate,
    pub filter: DealFilter,
}

/// Optional narrowing of the suggested buys; every field left `None` filters nothing.
///
/// The category (`class_id`, `subclass_id`) is applied where the candidates are read; the
/// rest is applied by [`score`] to the deal it builds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct DealFilter {
    /// Only items of this item class.
    pub class_id: Option<i32>,
    /// Only items of this subclass (of `class_id`).
    pub subclass_id: Option<i32>,
    /// Only items with an estimated sold per day of at most this.
    pub max_sold_per_day: Option<u32>,
    /// Only deals whose `buy_up_to` is at least this.
    pub price_min: Option<Copper>,
    /// Only deals whose `buy_up_to` is at most this.
    pub price_max: Option<Copper>,
    /// The most one deal may cost: the quantity is cut to the units that fit.
    pub max_cost: Option<Copper>,
    /// Only the deals of this item, every variant of it.
    pub item_id: Option<ItemId>,
}

/// The auction house cut of a market: the neutral houses charge `neutral`, every other house
/// (and a market without a faction) `standard`.
#[must_use]
pub const fn ah_cut_for(faction: Option<Faction>, standard: Bps, neutral: Bps) -> Bps {
    match faction {
        Some(Faction::Neutral) => neutral,
        Some(Faction::Alliance | Faction::Horde) | None => standard,
    }
}

/// Market facts for one item and variant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DealInput {
    pub item_id: ItemId,
    pub variant: Variant,
    /// The usual price: the median of the daily median estimated sold prices (each day's median
    /// weighted by the units sold).
    pub reference_price: Copper,
    pub days: u16,
    pub sold_per_day: u32,
    /// Unit price ascending, with quantity.
    pub cheapest: Vec<(Copper, u32)>,
    /// The lowest listed unit price above the discount threshold (so above every entry of
    /// `cheapest`), `None` when nothing is listed there.
    pub next_price: Option<Copper>,
    /// What a vendor pays for one unit: `None` when it is not known, 0 for an item vendors do
    /// not buy.
    pub vendor_price: Option<Copper>,
}

/// A suggested buy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deal {
    pub item_id: ItemId,
    pub variant: Variant,
    pub buy_up_to: Copper,
    pub quantity: u32,
    pub cost: Copper,
    /// `quantity` times the net price, minus the cost. The deposit is not subtracted: it
    /// comes back when the auction sells.
    pub expected_profit: Copper,
    /// The usual price: the median of the daily median estimated sold prices (each day's median
    /// weighted by the units sold).
    pub reference_price: Copper,
    /// The unit price to list the bought units for: the usual price, or one copper below the
    /// cheapest listing priced above `buy_up_to` when that is lower.
    pub suggested_price: Copper,
    /// What the seller receives for one unit sold at the suggested price: the price minus the
    /// auction house cut.
    pub net_price: Copper,
    /// What the house keeps when the whole quantity sells at the suggested price: `quantity`
    /// times the cut of one unit.
    pub cut: Copper,
    /// How far `buy_up_to` is below the usual price after the cut, rounded down.
    pub discount: Bps,
    /// The deposit for posting the whole quantity as one auction; `None` when the item's
    /// vendor price is not known. Returned on a sale, lost when the auction expires.
    pub deposit: Option<Copper>,
    pub sold_per_day: u32,
    pub days: u16,
    /// The quantity was reduced to stay within the maximum cost.
    pub capped_by_cost: bool,
}

/// Score one item. `None` when it is not a suggested buy (too little history
/// or volume, nothing cheap enough, cap of zero, non-positive profit or any
/// arithmetic overflow).
///
/// A reference price or a listed unit price of zero or below is bad data, never a deal.
///
/// The discount is measured against what a seller receives: with `net` the reference price
/// after the auction house cut, walks `cheapest` (unit price ascending) while the price is at
/// or below `net - min_discount`, taking units until the cap
/// `floor(sold_per_day * max_share)` is reached. With a `max_cost` the units are also limited
/// to the cheapest ones whose total fits it (the deal is flagged `capped_by_cost` when that
/// removed units; none fitting is no deal), and cost and profit are those of the reduced
/// quantity. The item, sold, price and cost filters of [`DealParams::filter`] apply as well;
/// the price bounds test the final `buy_up_to`.
///
/// The units are meant to be listed at the suggested price: the reference price, or one
/// copper below the cheapest listing priced above `buy_up_to` (among `cheapest` and
/// `next_price`) when that is lower. Units a cap left at the price `buy_up_to` itself do not
/// count: they are expected to sell with the item's daily sales. The profit is the quantity times the
/// suggested price after the auction house cut (the cut of one unit, rounded down), minus the
/// cost. A suggested price that is not above `buy_up_to` is no deal. The deposit of the
/// posting is reported, not subtracted: it comes back when the auction sells.
#[must_use]
pub fn score(input: &DealInput, params: &DealParams) -> Option<Deal> {
    if params.filter.item_id.is_some_and(|only| only != input.item_id) {
        return None;
    }
    if input.days < params.min_days || input.sold_per_day < params.min_sold_per_day {
        return None;
    }
    if params.filter.max_sold_per_day.is_some_and(|max| input.sold_per_day > max) {
        return None;
    }
    if input.reference_price.0 <= 0 || input.cheapest.iter().any(|&(price, _)| price.0 <= 0) {
        return None;
    }
    let net_reference = fees::net_price(input.reference_price, params.ah_cut)?;
    let threshold = net_reference.0.checked_sub(net_reference.apply_bps(params.min_discount).0)?;
    let taken = take_cheapest(
        &input.cheapest,
        threshold,
        cap(input.sold_per_day, params.max_share)?,
        params.filter.max_cost,
    )?;
    let Taken { quantity, cost, last_price: buy_up_to, capped_by_cost } = taken;
    let price = Copper(buy_up_to);
    if params.filter.price_min.is_some_and(|min| price < min)
        || params.filter.price_max.is_some_and(|max| price > max)
    {
        return None;
    }
    let suggested_price = suggested_price(input, price)?;
    if suggested_price <= price {
        return None;
    }
    let unit_cut = fees::cut(suggested_price, params.ah_cut)?;
    let net_price = fees::net_price(suggested_price, params.ah_cut)?;
    let profit = net_price.0.checked_mul(i64::from(quantity))?.checked_sub(cost)?;
    if profit <= 0 {
        return None;
    }
    let deposit = match input.vendor_price {
        Some(vendor) => Some(fees::deposit(vendor, quantity, params.deposit_rate)?),
        None => None,
    };
    Some(Deal {
        item_id: input.item_id,
        variant: input.variant.clone(),
        buy_up_to: Copper(buy_up_to),
        quantity,
        cost: Copper(cost),
        expected_profit: Copper(profit),
        reference_price: input.reference_price,
        suggested_price,
        net_price,
        cut: Copper(unit_cut.0.checked_mul(i64::from(quantity))?),
        discount: discount(net_reference, price)?,
        deposit,
        sold_per_day: input.sold_per_day,
        days: input.days,
        capped_by_cost,
    })
}

/// The unit price to list the bought units for: the reference price, or one copper below the
/// competitor when that is lower. The competitor is the lowest price above `buy_up_to` among
/// `cheapest` and `next_price`; units left at `buy_up_to` itself do not count. `None` on overflow.
fn suggested_price(input: &DealInput, buy_up_to: Copper) -> Option<Copper> {
    let competitor = input
        .cheapest
        .iter()
        .map(|&(price, _)| price)
        .chain(input.next_price)
        .filter(|&price| price > buy_up_to)
        .min();
    match competitor {
        Some(Copper(price)) => Some(input.reference_price.min(Copper(price.checked_sub(1)?))),
        None => Some(input.reference_price),
    }
}

/// How far `price` is below `net_reference`, rounded down to the basis point; `None` when the
/// price is above it, the reference is not positive, or on overflow.
fn discount(net_reference: Copper, price: Copper) -> Option<Bps> {
    let below = i128::from(net_reference.0.checked_sub(price.0)?);
    let share =
        below.checked_mul(i128::from(Bps::FULL))?.checked_div(i128::from(net_reference.0))?;
    Bps::new(u32::try_from(share).ok()?)
}

/// `floor(sold_per_day * max_share / 10_000)`.
fn cap(sold_per_day: u32, max_share: Bps) -> Option<u32> {
    let scaled = u64::from(sold_per_day).checked_mul(u64::from(max_share.get()))?;
    u32::try_from(scaled.checked_div(u64::from(Bps::FULL))?).ok()
}

/// What [`take_cheapest`] took.
struct Taken {
    quantity: u32,
    cost: i64,
    /// The unit price of the last unit taken.
    last_price: i64,
    capped_by_cost: bool,
}

/// The units at or below `threshold`, at most `cap` and, with a `max_cost`, at most the
/// cheapest ones that cost that much together; `None` when no unit qualifies or on overflow.
fn take_cheapest(
    cheapest: &[(Copper, u32)],
    threshold: i64,
    cap: u32,
    max_cost: Option<Copper>,
) -> Option<Taken> {
    let mut quantity: u32 = 0;
    let mut cost: i64 = 0;
    let mut last_price: Option<i64> = None;
    let mut capped_by_cost = false;
    for &(Copper(price), available) in cheapest {
        let remaining = cap.checked_sub(quantity)?;
        let mut take = available.min(remaining);
        if price > threshold || remaining == 0 {
            break;
        }
        if take == 0 {
            continue;
        }
        let mut out_of_budget = false;
        if let Some(Copper(budget)) = max_cost {
            let affordable = budget.checked_sub(cost)?.checked_div(price)?;
            let affordable = u32::try_from(affordable.max(0)).unwrap_or(u32::MAX);
            if affordable < take {
                take = affordable;
                capped_by_cost = true;
                out_of_budget = true;
            }
        }
        if take > 0 {
            cost = cost.checked_add(price.checked_mul(i64::from(take))?)?;
            quantity = quantity.checked_add(take)?;
            last_price = Some(price);
        }
        if out_of_budget {
            break;
        }
    }
    last_price.map(|last_price| Taken { quantity, cost, last_price, capped_by_cost })
}

/// The ranking order of two deals: expected profit descending, then item id, then variant
/// ascending.
#[must_use]
pub fn deal_order(a: &Deal, b: &Deal) -> Ordering {
    b.expected_profit
        .cmp(&a.expected_profit)
        .then_with(|| a.item_id.cmp(&b.item_id))
        .then_with(|| a.variant.cmp(&b.variant))
}

/// Order by [`deal_order`]: expected profit descending, ties broken by item id ascending and
/// then by variant key ascending, so equal profits always come out in the same order.
#[must_use]
pub fn rank(mut deals: Vec<Deal>) -> Vec<Deal> {
    deals.sort_by(deal_order);
    deals
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params() -> DealParams {
        DealParams {
            window_days: 14,
            min_days: 5,
            min_sold_per_day: 20,
            min_discount: Bps::new(2500).unwrap(),
            max_share: Bps::new(2000).unwrap(),
            ah_cut: Bps::new(500).unwrap(),
            deposit_rate: DepositRate::new(2000).unwrap(),
            filter: DealFilter::default(),
        }
    }

    #[test]
    fn only_a_neutral_market_takes_the_neutral_cut() {
        let (standard, neutral) = (Bps::new(500).unwrap(), Bps::new(1500).unwrap());
        for (faction, expected) in [
            (Some(Faction::Neutral), neutral),
            (Some(Faction::Alliance), standard),
            (Some(Faction::Horde), standard),
            (None, standard),
        ] {
            assert_eq!(ah_cut_for(faction, standard, neutral), expected, "{faction:?}");
        }
    }

    fn base() -> DealInput {
        DealInput {
            item_id: ItemId(1),
            variant: Variant::none(),
            reference_price: Copper(1000),
            days: 14,
            sold_per_day: 50,
            cheapest: vec![(Copper(600), 10), (Copper(700), 10), (Copper(760), 5)],
            next_price: None,
            vendor_price: None,
        }
    }

    /// Only one price level is listed below the threshold and nothing above it.
    fn alone() -> DealInput {
        with_cheapest(vec![(Copper(600), 10)])
    }

    fn with_days(days: u16) -> DealInput {
        DealInput { days, ..base() }
    }

    fn with_sold(sold_per_day: u32) -> DealInput {
        DealInput { sold_per_day, ..base() }
    }

    fn with_cheapest(cheapest: Vec<(Copper, u32)>) -> DealInput {
        DealInput { cheapest, ..base() }
    }

    fn with_sold_and_share(sold_per_day: u32, share_bps: u32) -> (DealInput, DealParams) {
        let p = DealParams { max_share: Bps::new(share_bps).unwrap(), ..params() };
        (with_sold(sold_per_day), p)
    }

    fn deal_with(item: i32, profit: i64) -> Deal {
        Deal {
            item_id: ItemId(item),
            variant: Variant::none(),
            buy_up_to: Copper(1),
            quantity: 1,
            cost: Copper(1),
            expected_profit: Copper(profit),
            reference_price: Copper(1),
            suggested_price: Copper(1),
            net_price: Copper(1),
            cut: Copper(0),
            discount: Bps::new(0).unwrap(),
            deposit: None,
            sold_per_day: 1,
            days: 1,
            capped_by_cost: false,
        }
    }

    #[test]
    fn a_zero_or_negative_price_is_no_deal_and_does_not_panic() {
        for reference in [0, -1, i64::MIN] {
            let input = DealInput { reference_price: Copper(reference), ..base() };
            assert!(score(&input, &params()).is_none(), "reference {reference}");
        }
        for price in [0, -5, i64::MIN] {
            let input = with_cheapest(vec![(Copper(price), 10), (Copper(600), 10)]);
            assert!(score(&input, &params()).is_none(), "listed at {price}");
        }
        let free = DealInput { reference_price: Copper(0), ..with_cheapest(vec![(Copper(0), 5)]) };
        assert!(score(&free, &params()).is_none(), "everything free is not a deal either");
        assert!(score(&base(), &params()).is_some(), "the same input with real prices scores");
    }

    #[test]
    fn takes_cheap_listing_within_cap() {
        let d = score(&base(), &params()).unwrap();
        assert_eq!(
            (d.quantity, d.buy_up_to, d.cost, d.expected_profit),
            (10, Copper(600), Copper(6000), Copper(650)),
            "10 units at 600, listed at 699 under the 700 listing: 10 * (699 - 34) - 6000"
        );
    }

    #[test]
    fn cap_spans_two_listings() {
        let d = score(&with_sold(75), &params()).unwrap();
        assert_eq!(
            (d.quantity, d.buy_up_to, d.cost),
            (15, Copper(700), Copper(9500)),
            "10 at 600 plus 5 at 700"
        );
    }

    #[test]
    fn too_little_history_is_none() {
        assert!(score(&with_days(4), &params()).is_none(), "4 < 5 days");
    }

    #[test]
    fn too_illiquid_is_none() {
        assert!(score(&with_sold(19), &params()).is_none(), "19 < 20 per day");
    }

    #[test]
    fn not_cheap_enough_is_none() {
        // The usual price of 1000 nets 950 after the 5 % cut; 25 % below that is 713.
        assert!(score(&with_cheapest(vec![(Copper(714), 10)]), &params()).is_none(), "714 > 713");
    }

    #[test]
    fn threshold_boundary_is_inclusive() {
        assert!(score(&with_cheapest(vec![(Copper(713), 10)]), &params()).is_some(), "713 ok");
    }

    #[test]
    fn cap_floors_to_zero_is_none() {
        let (input, p) = with_sold_and_share(20, 400);
        assert!(score(&input, &p).is_none(), "floor(20 * 4%) = 0");
    }

    #[test]
    fn empty_cheapest_is_none() {
        assert!(score(&with_cheapest(vec![]), &params()).is_none(), "nothing listed");
    }

    #[test]
    fn non_positive_profit_is_none() {
        // 5 % cut on 1000 nets 950; buying at 950 earns exactly 0.
        let p = DealParams { min_discount: Bps::new(0).unwrap(), ..params() };
        assert!(score(&with_cheapest(vec![(Copper(950), 10)]), &p).is_none(), "zero profit");
        assert!(score(&with_cheapest(vec![(Copper(949), 10)]), &p).is_some(), "profit 1 each");
    }

    #[test]
    fn overflow_is_none() {
        let input = DealInput {
            reference_price: Copper(i64::MAX),
            cheapest: vec![(Copper(i64::MAX / 2), u32::MAX)],
            sold_per_day: u32::MAX,
            ..base()
        };
        let p = DealParams { max_share: Bps::new(10_000).unwrap(), ..params() };
        assert!(score(&input, &p).is_none(), "cost overflows i64");
    }

    #[test]
    fn equal_profits_rank_by_item_then_variant_whatever_the_input_order() {
        let of = |item: i32, variant: &str| Deal {
            variant: Variant::from_stored(variant),
            ..deal_with(item, 500)
        };
        let expected = vec![of(1, ""), of(1, "b:5"), of(1, "m:1=1"), of(2, ""), of(2, "b:1")];
        let mut shuffled = vec![of(2, "b:1"), of(1, "m:1=1"), of(1, ""), of(2, ""), of(1, "b:5")];

        assert_eq!(rank(shuffled.clone()), expected, "one input order");
        shuffled.reverse();
        assert_eq!(rank(shuffled), expected, "the reverse order gives the same ranking");
        let richer = vec![of(9, "z"), Deal { expected_profit: Copper(501), ..of(9, "a") }];
        assert_eq!(rank(richer)[0].variant.as_str(), "a", "profit still comes first");
    }

    #[test]
    fn rank_orders_by_profit_desc_then_item_asc() {
        let ranked = rank(vec![deal_with(1, 10), deal_with(3, 30), deal_with(2, 30)]);
        let ids: Vec<i32> = ranked.iter().map(|d| d.item_id.0).collect();
        assert_eq!(ids, vec![2, 3, 1], "profit desc, ties by item id asc");
    }

    fn filtered(filter: DealFilter) -> DealParams {
        DealParams { filter, ..params() }
    }

    fn capped(max_cost: i64) -> DealParams {
        filtered(DealFilter { max_cost: Some(Copper(max_cost)), ..DealFilter::default() })
    }

    /// Sold 75 a day: the share cap is 15 units, 10 at 600 and 5 at 700 for 9500.
    fn wide() -> DealInput {
        with_sold(75)
    }

    #[test]
    fn no_filter_leaves_the_deal_uncapped() {
        let d = score(&wide(), &params()).unwrap();
        assert_eq!((d.quantity, d.cost, d.capped_by_cost), (15, Copper(9500), false));
    }

    #[test]
    fn a_cost_cap_that_fits_exactly_keeps_every_unit() {
        let d = score(&wide(), &capped(9500)).unwrap();
        assert_eq!((d.quantity, d.cost, d.buy_up_to), (15, Copper(9500), Copper(700)));
        assert!(!d.capped_by_cost, "nothing was removed");
    }

    #[test]
    fn a_cost_cap_above_the_full_cost_changes_nothing() {
        let d = score(&wide(), &capped(1_000_000)).unwrap();
        assert_eq!((d.quantity, d.cost, d.capped_by_cost), (15, Copper(9500), false));
    }

    #[test]
    fn one_copper_under_the_full_cost_drops_one_unit() {
        let d = score(&wide(), &capped(9499)).unwrap();
        assert_eq!(
            (d.quantity, d.cost, d.buy_up_to, d.expected_profit),
            (14, Copper(8800), Copper(700), Copper(1308)),
            "10 at 600 and 4 at 700, listed at 759: 14 * (759 - 37) - 8800"
        );
        assert!(d.capped_by_cost);
    }

    #[test]
    fn a_cost_cap_inside_the_first_listing_takes_the_units_that_fit() {
        let d = score(&wide(), &capped(5999)).unwrap();
        assert_eq!(
            (d.quantity, d.cost, d.buy_up_to, d.expected_profit),
            (9, Copper(5400), Copper(600), Copper(585)),
            "9 x 600 is 5400, a tenth unit would make 6000; listed at 699: 9 * 665 - 5400"
        );
        assert!(d.capped_by_cost);
    }

    #[test]
    fn a_cost_cap_ending_exactly_on_a_listing_boundary_stops_there() {
        let d = score(&wide(), &capped(6699)).unwrap();
        assert_eq!((d.quantity, d.cost, d.buy_up_to), (10, Copper(6000), Copper(600)), "699 < 700");
        assert!(d.capped_by_cost, "the 5 units at 700 were left out");
    }

    #[test]
    fn a_cost_cap_below_one_unit_is_no_deal() {
        assert!(score(&wide(), &capped(599)).is_none(), "the cheapest unit costs 600");
        assert!(score(&wide(), &capped(600)).is_some(), "one unit at 600 fits");
        assert!(score(&wide(), &capped(0)).is_none(), "a cap of zero fits nothing");
        assert!(score(&wide(), &capped(-5)).is_none(), "a negative cap fits nothing");
    }

    #[test]
    fn a_cost_cap_is_not_flagged_when_the_listings_ran_out_first() {
        let input = DealInput { sold_per_day: 500, cheapest: vec![(Copper(600), 3)], ..base() };
        let d = score(&input, &capped(10_000)).unwrap();
        assert_eq!((d.quantity, d.capped_by_cost), (3, false), "only 3 are listed");
    }

    fn taken(
        cheapest: &[(i64, u32)],
        cap: u32,
        max_cost: Option<i64>,
    ) -> Option<(u32, i64, i64, bool)> {
        let levels: Vec<(Copper, u32)> = cheapest.iter().map(|&(p, q)| (Copper(p), q)).collect();
        take_cheapest(&levels, i64::MAX, cap, max_cost.map(Copper))
            .map(|t| (t.quantity, t.cost, t.last_price, t.capped_by_cost))
    }

    #[test]
    fn a_budget_of_i64_max_takes_what_fits_without_overflowing() {
        let near_max = i64::MAX - 1;
        assert_eq!(
            taken(&[(near_max, 3)], 20, Some(i64::MAX)),
            Some((1, near_max, near_max, true)),
            "one unit fits, the other two do not"
        );
        assert_eq!(
            taken(&[(1, 5)], 20, Some(i64::MAX)),
            Some((5, 5, 1, false)),
            "a huge budget buys every listed unit"
        );
        assert!(taken(&[(near_max, 3)], 20, None).is_none(), "three such units overflow the cost");
        assert!(taken(&[(i64::MAX, 2)], 20, Some(i64::MAX - 1)).is_none(), "not even one fits");
    }

    #[test]
    fn a_cap_that_leaves_the_price_range_removes_the_deal() {
        let min_650 =
            filtered(DealFilter { price_min: Some(Copper(650)), ..DealFilter::default() });
        assert_eq!(
            score(&wide(), &min_650).unwrap().buy_up_to,
            Copper(700),
            "uncapped it pays 700"
        );
        let capped_min = filtered(DealFilter {
            price_min: Some(Copper(650)),
            max_cost: Some(Copper(6000)),
            ..DealFilter::default()
        });
        assert!(score(&wide(), &capped_min).is_none(), "capped to 600 it is below the minimum");
    }

    #[test]
    fn max_sold_per_day_is_inclusive() {
        let at =
            |max| filtered(DealFilter { max_sold_per_day: Some(max), ..DealFilter::default() });
        assert!(score(&base(), &at(50)).is_some(), "50 is allowed at a maximum of 50");
        assert!(score(&base(), &at(49)).is_none(), "50 is above 49");
        assert!(score(&base(), &at(0)).is_none(), "a maximum of 0 leaves the minimum of 20 unmet");
    }

    #[test]
    fn price_bounds_test_the_unit_price_to_pay_inclusively() {
        let bounds = |min: Option<i64>, max: Option<i64>| {
            filtered(DealFilter {
                price_min: min.map(Copper),
                price_max: max.map(Copper),
                ..DealFilter::default()
            })
        };
        assert!(score(&base(), &bounds(Some(600), Some(600))).is_some(), "600 on both bounds");
        assert!(score(&base(), &bounds(Some(601), None)).is_none(), "below the minimum");
        assert!(score(&base(), &bounds(None, Some(599))).is_none(), "above the maximum");
        assert!(score(&wide(), &bounds(None, Some(650))).is_none(), "buy up to 700");
        assert!(score(&wide(), &bounds(None, Some(700))).is_some());
    }

    #[test]
    fn the_price_bounds_see_the_price_after_the_cost_cap() {
        let both = filtered(DealFilter {
            price_max: Some(Copper(650)),
            max_cost: Some(Copper(6000)),
            ..DealFilter::default()
        });
        let d = score(&wide(), &both).unwrap();
        assert_eq!((d.quantity, d.buy_up_to), (10, Copper(600)), "the 700 units were cut first");
    }

    #[test]
    fn a_profit_that_overflows_with_a_cost_cap_is_no_deal_not_a_panic() {
        let input = |reference| DealInput {
            reference_price: Copper(reference),
            cheapest: vec![(Copper(1000), 5)],
            ..base()
        };
        let free_discount = DealParams { min_discount: Bps::new(0).unwrap(), ..capped(3000) };
        assert!(score(&input(i64::MAX), &free_discount).is_none(), "3 x the net price overflows");
        let one_unit = DealParams { min_discount: Bps::new(0).unwrap(), ..capped(1000) };
        let d = score(&input(i64::MAX), &one_unit).unwrap();
        assert_eq!(d.quantity, 1, "a single unit does not overflow");
        assert!(d.capped_by_cost);
    }

    fn priced(input: &DealInput, p: &DealParams) -> Option<(i64, i64, i64)> {
        score(input, p).map(|d| (d.buy_up_to.0, d.suggested_price.0, d.expected_profit.0))
    }

    #[test]
    fn without_a_listing_that_stays_the_suggested_price_is_the_usual_price() {
        let d = score(&alone(), &params()).unwrap();
        assert_eq!(
            (d.reference_price, d.suggested_price, d.expected_profit),
            (Copper(1000), Copper(1000), Copper(3500)),
            "no competitor: 10 * 950 - 6000"
        );
    }

    #[test]
    fn a_listing_between_the_buy_price_and_the_usual_price_caps_the_suggested_price() {
        let input = DealInput { next_price: Some(Copper(900)), ..alone() };
        assert_eq!(
            priced(&input, &params()),
            Some((600, 899, 2550)),
            "one copper under the 900 listing: 10 * (899 - 44) - 6000"
        );
        let at_usual = DealInput { next_price: Some(Copper(1000)), ..alone() };
        assert_eq!(priced(&at_usual, &params()), Some((600, 999, 3500)), "under an equal one too");
    }

    #[test]
    fn a_listing_above_the_usual_price_does_not_raise_the_suggested_price() {
        for next in [1001, 5000, i64::MAX] {
            let input = DealInput { next_price: Some(Copper(next)), ..alone() };
            assert_eq!(priced(&input, &params()), Some((600, 1000, 3500)), "next at {next}");
        }
    }

    #[test]
    fn the_lowest_of_the_cheap_levels_left_and_the_next_price_competes() {
        let lower = DealInput { next_price: Some(Copper(690)), ..base() };
        assert_eq!(
            priced(&lower, &params()).map(|p| p.1),
            Some(689),
            "690 is below the 700 level that stays"
        );
        let higher = DealInput { next_price: Some(Copper(800)), ..base() };
        assert_eq!(priced(&higher, &params()).map(|p| p.1), Some(699), "the 700 level is lower");
    }

    #[test]
    fn a_cheap_level_the_share_cap_left_untouched_is_the_competitor() {
        // The cap of 10 units ends the purchase at 600; the 700 level is cheap but stays.
        assert_eq!(priced(&base(), &params()), Some((600, 699, 650)), "10 * 665 - 6000");
        // A cap of 15 ends inside the 700 level: the next price above 700 competes.
        assert_eq!(
            priced(&wide(), &params()),
            Some((700, 759, 1330)),
            "listed under 760: 15 * 722 - 9500"
        );
    }

    #[test]
    fn a_price_at_or_below_the_buy_price_never_competes() {
        for next in [600, 1] {
            let input = DealInput { next_price: Some(Copper(next)), ..alone() };
            assert_eq!(priced(&input, &params()), Some((600, 1000, 3500)), "next at {next}");
        }
    }

    #[test]
    fn a_suggested_price_that_does_not_pay_is_no_deal() {
        let next = |price| DealInput { next_price: Some(Copper(price)), ..alone() };
        // 632 keeps a cut of 31 and nets 601: 10 * 601 pays 10; 631 nets 600, exactly the cost.
        assert_eq!(priced(&next(633), &params()), Some((600, 632, 10)), "just pays");
        assert!(score(&next(632), &params()).is_none(), "listed at 631 the profit is 0");
        assert!(score(&next(601), &params()).is_none(), "listed at the buy price");
    }

    #[test]
    fn a_suggested_price_equal_to_the_buy_price_is_no_deal_even_without_a_cut() {
        // 10 at 600 and 5 at 700, listed at 700 under a 701 listing: without a cut the cheap
        // first level would still pay, but selling at the price just paid is no suggestion.
        let no_cut = DealParams { ah_cut: Bps::new(0).unwrap(), ..params() };
        let input = |next| DealInput {
            cheapest: vec![(Copper(600), 10), (Copper(700), 10)],
            next_price: Some(Copper(next)),
            ..with_sold(75)
        };
        assert!(score(&input(701), &no_cut).is_none(), "suggested 700 = buy price 700");
        assert_eq!(priced(&input(702), &no_cut), Some((700, 701, 1015)), "15 * 701 - 9500");
    }

    #[test]
    fn a_suggested_price_that_overflows_is_no_deal_not_a_panic() {
        let input = DealInput {
            reference_price: Copper(i64::MAX),
            cheapest: vec![(Copper(1000), 5)],
            next_price: Some(Copper(i64::MAX)),
            sold_per_day: u32::MAX,
            ..base()
        };
        let all = DealParams {
            min_discount: Bps::new(0).unwrap(),
            max_share: Bps::new(10_000).unwrap(),
            ..params()
        };
        assert!(score(&input, &all).is_none(), "5 x the net of i64::MAX - 1 overflows");
        let one = DealParams { min_discount: Bps::new(0).unwrap(), ..capped(1000) };
        let d = score(&input, &one).unwrap();
        assert_eq!(
            (d.quantity, d.suggested_price),
            (1, Copper(i64::MAX - 1)),
            "one unit, one copper under the listing"
        );
        let lowest = DealInput { next_price: Some(Copper(i64::MIN)), ..alone() };
        assert_eq!(priced(&lowest, &params()), Some((600, 1000, 3500)), "never subtracted from");
    }

    fn neutral() -> DealParams {
        DealParams {
            ah_cut: Bps::new(1500).unwrap(),
            deposit_rate: DepositRate::new(10_000).unwrap(),
            ..params()
        }
    }

    #[test]
    fn the_discount_is_measured_against_the_usual_price_after_the_cut() {
        let at = |price| with_cheapest(vec![(Copper(price), 10)]);
        // 1000 nets 850 after the neutral cut of 15 %; 25 % below that is floor(637.5).
        assert!(score(&at(638), &neutral()).is_some(), "638 is at the neutral threshold");
        assert!(score(&at(639), &neutral()).is_none(), "639 is above it");
        assert!(score(&at(639), &params()).is_some(), "at a 5 % cut 639 is cheap");
        let no_cut = DealParams { ah_cut: Bps::new(0).unwrap(), ..params() };
        assert!(score(&at(750), &no_cut).is_some(), "without a cut the threshold is 750");
        assert!(score(&at(751), &no_cut).is_none(), "751 is above it");
    }

    fn fees_of(deal: &Deal) -> (i64, i64, u32, Option<i64>) {
        (deal.net_price.0, deal.cut.0, deal.discount.get(), deal.deposit.map(|d| d.0))
    }

    #[test]
    fn a_deal_reports_the_net_price_the_cut_and_the_discount() {
        let d = score(&base(), &params()).unwrap();
        assert_eq!(
            fees_of(&d),
            (665, 340, 3684, None),
            "699 keeps 34 a unit, 340 for 10; 600 is floor(36.84 %) below the net 950"
        );
        assert_eq!(d.expected_profit, Copper(10 * 665 - 6000), "the profit uses the net price");
        let n = score(&alone(), &neutral()).unwrap();
        assert_eq!(
            (fees_of(&n), n.expected_profit),
            ((850, 1500, 2941, None), Copper(2500)),
            "neutral: 1000 keeps 150 a unit; 600 is floor(29.41 %) below the net 850"
        );
    }

    #[test]
    fn the_cut_of_each_unit_rounds_down_in_the_sellers_favour() {
        // 5 % of 10 copper is half a copper: nothing is kept, the seller receives all 10.
        let input =
            DealInput { reference_price: Copper(10), ..with_cheapest(vec![(Copper(5), 10)]) };
        let d = score(&input, &params()).unwrap();
        assert_eq!(
            (d.suggested_price, d.net_price, d.cut, d.expected_profit),
            (Copper(10), Copper(10), Copper(0), Copper(50)),
            "10 * 10 - 50"
        );
    }

    #[test]
    fn the_deposit_is_reported_for_the_whole_quantity_and_not_subtracted() {
        let vendor = |price| DealInput { vendor_price: Some(Copper(price)), ..base() };
        let known = score(&vendor(25), &params()).unwrap();
        assert_eq!(known.deposit, Some(Copper(50)), "20 % of 10 x 25");
        assert_eq!(known.expected_profit, Copper(650), "the same profit as without a deposit");
        assert_eq!(
            score(&vendor(25), &neutral()).map(|d| d.deposit),
            None,
            "listed at 699 the neutral cut leaves no profit"
        );
        let alone_neutral = DealInput { vendor_price: Some(Copper(25)), ..alone() };
        assert_eq!(
            score(&alone_neutral, &neutral()).unwrap().deposit,
            Some(Copper(250)),
            "100 % of 10 x 25"
        );
        assert_eq!(
            score(&vendor(0), &params()).unwrap().deposit,
            Some(Copper(1)),
            "an item vendors do not buy pays the minimum"
        );
        assert_eq!(score(&base(), &params()).unwrap().deposit, None, "unknown vendor price");
    }

    #[test]
    fn a_deposit_that_overflows_is_no_deal_not_a_panic() {
        let input = DealInput { vendor_price: Some(Copper(i64::MAX)), ..base() };
        assert!(score(&input, &params()).is_none(), "10 x i64::MAX does not fit");
    }

    #[test]
    fn the_item_filter_keeps_only_that_item_in_every_variant() {
        let only =
            |item| filtered(DealFilter { item_id: Some(ItemId(item)), ..DealFilter::default() });
        assert!(score(&base(), &only(1)).is_some(), "item 1");
        assert!(score(&base(), &only(2)).is_none(), "another item");
        let variant = DealInput { variant: Variant::from_stored("b:5"), ..base() };
        assert!(score(&variant, &only(1)).is_some(), "a variant of item 1");
    }
}
