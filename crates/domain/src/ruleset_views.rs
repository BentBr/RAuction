//! Read-side view types of a ruleset: its three markets side by side and the items with
//! the figures of all three factions. Plain data; the persistence crate fills them.

use crate::views::{ItemFilter, ItemRow, MarketOverview};
use crate::{Copper, Faction, HouseId, ItemId};

/// One value per faction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PerFaction<T> {
    pub alliance: T,
    pub horde: T,
    pub neutral: T,
}

impl<T> PerFaction<T> {
    /// The value of `faction`.
    #[must_use]
    pub const fn get(&self, faction: Faction) -> &T {
        match faction {
            Faction::Alliance => &self.alliance,
            Faction::Horde => &self.horde,
            Faction::Neutral => &self.neutral,
        }
    }

    /// Build the three values from a function of the faction.
    pub fn from_fn(mut make: impl FnMut(Faction) -> T) -> Self {
        Self {
            alliance: make(Faction::Alliance),
            horde: make(Faction::Horde),
            neutral: make(Faction::Neutral),
        }
    }

    /// Turn every value into another one.
    pub fn map<U>(&self, mut convert: impl FnMut(Faction, &T) -> U) -> PerFaction<U> {
        PerFaction::from_fn(|faction| convert(faction, self.get(faction)))
    }

    /// The values in the order alliance, horde, neutral.
    #[must_use]
    pub const fn values(&self) -> [&T; 3] {
        [&self.alliance, &self.horde, &self.neutral]
    }
}

/// The markets of one configured ruleset that are stored, in the order alliance, horde,
/// neutral. A configured house Blizzard's index lacked has no market, so there can be fewer
/// than three.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RulesetRow {
    pub key: String,
    pub markets: Vec<MarketOverview>,
}

/// The factions an item list takes into account; every figure derived across factions (lowest
/// price, spread, `listed_only`, the price filter and the cross-faction sorts) looks at the
/// selected ones only.
pub type FactionSelection = PerFaction<bool>;

impl FactionSelection {
    /// All three factions.
    #[must_use]
    pub const fn all() -> Self {
        Self { alliance: true, horde: true, neutral: true }
    }

    /// Exactly the given factions.
    #[must_use]
    pub fn of(factions: &[Faction]) -> Self {
        Self::from_fn(|faction| factions.contains(&faction))
    }

    /// Whether `faction` is selected.
    #[must_use]
    pub const fn selects(&self, faction: Faction) -> bool {
        *self.get(faction)
    }
}

/// What a ruleset item list is asked for besides its page: the filter, the factions it
/// considers and the order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RulesetItemQuery {
    pub filter: ItemFilter,
    pub factions: FactionSelection,
    pub sort: RulesetItemSort,
    pub desc: bool,
}

/// The houses of a ruleset by faction; `None` for a faction whose house is not stored.
pub type RulesetHouses = PerFaction<Option<HouseId>>;

/// Sort column of the ruleset item list. Ties are broken by item ID. Prices sort with
/// missing ones last in both directions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RulesetItemSort {
    Name,
    /// The lowest price across the selected factions.
    LowestPrice,
    /// The price in one faction's house.
    Price(Faction),
    /// The units listed over the selected factions.
    Quantity,
    /// The sum of the selected factions' estimated sold per day.
    SoldPerDay,
    /// Highest faction price minus lowest; items listed by fewer than two factions have none.
    Spread,
}

impl RulesetItemSort {
    /// Every sort column.
    pub const ALL: [Self; 8] = [
        Self::Name,
        Self::LowestPrice,
        Self::Price(Faction::Alliance),
        Self::Price(Faction::Horde),
        Self::Price(Faction::Neutral),
        Self::Quantity,
        Self::SoldPerDay,
        Self::Spread,
    ];
}

/// One item's figures in the house of one faction.
///
/// `min_price` is the lowest price over all variants of the item currently listed there
/// (`None` when it is not listed), `quantity` the units over all variants (0 when not listed)
/// and `sold_per_day` the item-level estimate of that house as `ItemRow::sold_per_day` defines it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactionFigures {
    /// The house; `None` when the ruleset has no stored market for the faction.
    pub house_id: Option<HouseId>,
    pub min_price: Option<i64>,
    pub quantity: i64,
    pub sold_per_day: i64,
}

/// One row of the ruleset item list: an item with its three faction figures.
///
/// An item with no usable name is called `Item #<id>`; `class_id` and `subclass_id` are `None`
/// when the item has no catalogue category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RulesetItemRow {
    pub item_id: ItemId,
    pub name: String,
    pub quality: Option<String>,
    pub class_id: Option<i32>,
    pub subclass_id: Option<i32>,
    pub icon_url: Option<String>,
    /// The lowest `min_price` of the three factions; `None` when nobody lists the item.
    pub lowest_price: Option<i64>,
    /// The highest `min_price` minus the lowest, over the factions that list the item; `None`
    /// when fewer than two do.
    pub spread: Option<i64>,
    pub factions: PerFaction<FactionFigures>,
}

impl RulesetItemRow {
    /// The lowest price and the spread of `prices`, the figures the row carries.
    ///
    /// The spread is the highest price minus the lowest, `None` unless at least two factions
    /// list the item; the lowest is `None` unless one does.
    #[must_use]
    pub fn lowest_and_spread(prices: [Option<i64>; 3]) -> (Option<i64>, Option<i64>) {
        let listed: Vec<i64> = prices.into_iter().flatten().collect();
        let lowest = listed.iter().copied().min();
        let highest = listed.iter().copied().max();
        let spread = match (lowest, highest) {
            (Some(low), Some(high)) if listed.len() >= 2 => high.checked_sub(low),
            _ => None,
        };
        (lowest, spread)
    }
}

/// One item of a ruleset with its variants per faction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RulesetItemDetail {
    pub row: RulesetItemRow,
    /// The listed variants in each faction's house, cheapest first (`item_variants`).
    pub variants: PerFaction<Vec<ItemRow>>,
    /// What a vendor pays for one unit: `None` when it is not known, 0 for an item vendors do
    /// not buy.
    pub vendor_price: Option<Copper>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_selection_names_the_chosen_factions() {
        let some = FactionSelection::of(&[Faction::Horde, Faction::Neutral]);
        assert_eq!(
            Faction::ALL.map(|f| some.selects(f)),
            [false, true, true],
            "horde and neutral only"
        );
        assert_eq!(FactionSelection::of(&Faction::ALL), FactionSelection::all(), "all three");
    }

    #[test]
    fn the_spread_needs_two_listing_factions() {
        let of = RulesetItemRow::lowest_and_spread;

        assert_eq!(of([None, None, None]), (None, None), "nobody lists it");
        assert_eq!(of([None, Some(700), None]), (Some(700), None), "one faction");
        assert_eq!(of([Some(90), Some(120), Some(95)]), (Some(90), Some(30)), "three");
        assert_eq!(of([None, Some(4000), Some(5000)]), (Some(4000), Some(1000)), "two");
        assert_eq!(of([Some(5), Some(5), None]), (Some(5), Some(0)), "equal prices");
        assert_eq!(of([Some(i64::MIN), Some(i64::MAX), None]).1, None, "overflow is no spread");
    }

    #[test]
    fn a_value_per_faction_is_found_by_faction_and_in_house_set_order() {
        let figures = PerFaction { alliance: 1, horde: 2, neutral: 3 };

        assert_eq!(Faction::ALL.map(|f| *figures.get(f)), [1, 2, 3], "get follows the faction");
        assert_eq!(figures.values(), [&1, &2, &3], "values keep the house set order");
        assert_eq!(figures.map(|_, v| v * 10), PerFaction { alliance: 10, horde: 20, neutral: 30 });
        assert_eq!(PerFaction::from_fn(Faction::as_str).horde, "horde", "from_fn");
    }
}
