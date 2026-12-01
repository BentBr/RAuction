//! Suggested-buy scoring: decides whether an item (and variant) is worth buying.
//!
//! Pure integer arithmetic; any overflow means "no deal".

use std::cmp::Ordering;

use crate::{Bps, Copper, Faction, ItemId, Variant};

/// Tunable thresholds for [`score`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DealParams {
    pub window_days: u16,
    pub min_days: u16,
    pub min_sold_per_day: u32,
    pub min_discount: Bps,
    pub max_share: Bps,
    pub ah_cut: Bps,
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
    pub reference_price: Copper,
    pub days: u16,
    pub sold_per_day: u32,
    /// Unit price ascending, with quantity.
    pub cheapest: Vec<(Copper, u32)>,
}

/// A suggested buy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deal {
    pub item_id: ItemId,
    pub variant: Variant,
    pub buy_up_to: Copper,
    pub quantity: u32,
    pub cost: Copper,
    pub expected_profit: Copper,
    pub reference_price: Copper,
    pub sold_per_day: u32,
    pub days: u16,
}

/// Score one item. `None` when it is not a suggested buy (too little history
/// or volume, nothing cheap enough, cap of zero, non-positive profit or any
/// arithmetic overflow).
///
/// A reference price or a listed unit price of zero or below is bad data, never a deal.
///
/// Walks `cheapest` (unit price ascending) while the price is at or below
/// `reference - min_discount`, taking units until the cap
/// `floor(sold_per_day * max_share)` is reached.
#[must_use]
pub fn score(input: &DealInput, params: &DealParams) -> Option<Deal> {
    if input.days < params.min_days || input.sold_per_day < params.min_sold_per_day {
        return None;
    }
    if input.reference_price.0 <= 0 || input.cheapest.iter().any(|&(price, _)| price.0 <= 0) {
        return None;
    }
    let threshold = input
        .reference_price
        .0
        .checked_sub(input.reference_price.apply_bps(params.min_discount).0)?;
    let (quantity, cost, buy_up_to) =
        take_cheapest(&input.cheapest, threshold, cap(input.sold_per_day, params.max_share)?)?;
    let net_unit =
        input.reference_price.apply_bps(Bps::new(Bps::FULL.checked_sub(params.ah_cut.get())?)?);
    let profit = net_unit.0.checked_mul(i64::from(quantity))?.checked_sub(cost)?;
    if profit <= 0 {
        return None;
    }
    Some(Deal {
        item_id: input.item_id,
        variant: input.variant.clone(),
        buy_up_to: Copper(buy_up_to),
        quantity,
        cost: Copper(cost),
        expected_profit: Copper(profit),
        reference_price: input.reference_price,
        sold_per_day: input.sold_per_day,
        days: input.days,
    })
}

/// `floor(sold_per_day * max_share / 10_000)`.
fn cap(sold_per_day: u32, max_share: Bps) -> Option<u32> {
    let scaled = u64::from(sold_per_day).checked_mul(u64::from(max_share.get()))?;
    u32::try_from(scaled.checked_div(u64::from(Bps::FULL))?).ok()
}

/// `(quantity, cost, price of the last unit)` of the units at or below
/// `threshold`, at most `cap`; `None` when no unit qualifies or on overflow.
fn take_cheapest(cheapest: &[(Copper, u32)], threshold: i64, cap: u32) -> Option<(u32, i64, i64)> {
    let mut quantity: u32 = 0;
    let mut cost: i64 = 0;
    let mut last_price: Option<i64> = None;
    for &(Copper(price), available) in cheapest {
        let remaining = cap.checked_sub(quantity)?;
        let take = available.min(remaining);
        if price > threshold || remaining == 0 {
            break;
        }
        if take == 0 {
            continue;
        }
        cost = cost.checked_add(price.checked_mul(i64::from(take))?)?;
        quantity = quantity.checked_add(take)?;
        last_price = Some(price);
    }
    last_price.map(|price| (quantity, cost, price))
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
        }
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
            sold_per_day: 1,
            days: 1,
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
            (10, Copper(600), Copper(6000), Copper(3500)),
            "10 units at 600, profit 10 * 950 - 6000"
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
        assert!(score(&with_cheapest(vec![(Copper(751), 10)]), &params()).is_none(), "751 > 750");
    }

    #[test]
    fn threshold_boundary_is_inclusive() {
        assert!(score(&with_cheapest(vec![(Copper(750), 10)]), &params()).is_some(), "750 ok");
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
}
