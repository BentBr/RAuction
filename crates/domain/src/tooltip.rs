//! The in-game style tooltip of an item: display-ready text parts and nothing
//! source specific in their shape. Text is shown as the source gives it.

use std::cmp::Ordering;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::money::Copper;
use crate::text_set::{UnknownText, member};

/// The shape version of a stored tooltip.
///
/// Raise it whenever [`Tooltip`] changes in a way
/// that makes an older stored body wrong or incomplete: rows stored with a lower version
/// are read as "no tooltip" and fetched again by the next pass.
pub const TOOLTIP_SHAPE: i16 = 1;

/// Where a tooltip's text and numbers come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum TooltipSource {
    /// The live game's own data.
    Forever,
    /// The Classic fallback data, used when the live data has no record of the item. Its
    /// numbers may differ from the live game's.
    Classic,
}

impl TooltipSource {
    /// Both sources, the live game's first.
    pub const ALL: [Self; 2] = [Self::Forever, Self::Classic];

    /// The stored and wire text.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Forever => "forever",
            Self::Classic => "classic",
        }
    }
}

impl FromStr for TooltipSource {
    type Err = UnknownText;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        member("tooltip source", &Self::ALL, Self::as_str, text)
    }
}

/// One stat line, for example `+14 Strength`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TooltipStat {
    pub text: String,
    /// An effect that applies when the item is equipped (shown green in game).
    pub equip_bonus: bool,
}

/// The set an item belongs to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TooltipSet {
    pub name: String,
    /// The header line, for example `Vestments of the Devout (0/8)`.
    pub title: Option<String>,
    /// The names of the set's items.
    #[serde(default)]
    pub items: Vec<String>,
    /// The set bonuses, one line each.
    #[serde(default)]
    pub effects: Vec<String>,
}

/// Every part is optional or empty when the source has nothing for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tooltip {
    pub binding: Option<String>,
    pub unique: Option<String>,
    pub slot: Option<String>,
    pub item_type: Option<String>,
    pub armor: Option<String>,
    pub block: Option<String>,
    pub damage: Option<String>,
    pub speed: Option<String>,
    pub dps: Option<String>,
    #[serde(default)]
    pub stats: Vec<TooltipStat>,
    /// The spell descriptions (use, equip and chance-on-hit lines).
    #[serde(default)]
    pub effects: Vec<String>,
    pub durability: Option<String>,
    /// Level, classes and skill, in that order, those the item has.
    #[serde(default)]
    pub requirements: Vec<String>,
    pub sell_price: Option<Copper>,
    pub description: Option<String>,
    pub set: Option<TooltipSet>,
    pub container: Option<String>,
    pub crafting_reagent: Option<String>,
    pub starts_quest: Option<String>,
    pub name_note: Option<String>,
    #[serde(default)]
    pub reagents: Vec<String>,
    pub source: TooltipSource,
}

impl Tooltip {
    /// A tooltip with nothing on it yet.
    #[must_use]
    pub const fn empty(source: TooltipSource) -> Self {
        Self {
            binding: None,
            unique: None,
            slot: None,
            item_type: None,
            armor: None,
            block: None,
            damage: None,
            speed: None,
            dps: None,
            stats: Vec::new(),
            effects: Vec::new(),
            durability: None,
            requirements: Vec::new(),
            sell_price: None,
            description: None,
            set: None,
            container: None,
            crafting_reagent: None,
            starts_quest: None,
            name_note: None,
            reagents: Vec::new(),
            source,
        }
    }
}

/// What one lookup found. Ordered from worst to best: nothing, a Classic tooltip, a Forever one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Found {
    /// No document, or a document without tooltip data.
    Nothing,
    /// A tooltip of that source.
    Tooltip(TooltipSource),
}

impl Found {
    /// Every result, worst first.
    pub const ALL: [Self; 3] = [
        Self::Nothing,
        Self::Tooltip(TooltipSource::Classic),
        Self::Tooltip(TooltipSource::Forever),
    ];

    /// The results that can be worse than a stored one, and so can be held back (see
    /// [`judge`]): everything but the best.
    pub const HELD_BACK: [Self; 2] = [Self::Nothing, Self::Tooltip(TooltipSource::Classic)];

    /// The stored text: `nothing`, or the text of the tooltip's source.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Nothing => "nothing",
            Self::Tooltip(source) => source.as_str(),
        }
    }

    /// What a lookup result is.
    #[must_use]
    pub const fn of(result: Option<&Tooltip>) -> Self {
        match result {
            None => Self::Nothing,
            Some(tip) => Self::Tooltip(tip.source),
        }
    }

    /// The position in the order worst to best.
    const fn rank(self) -> u8 {
        match self {
            Self::Nothing => 0,
            Self::Tooltip(TooltipSource::Classic) => 1,
            Self::Tooltip(TooltipSource::Forever) => 2,
        }
    }
}

impl Ord for Found {
    fn cmp(&self, other: &Self) -> Ordering {
        self.rank().cmp(&other.rank())
    }
}

impl PartialOrd for Found {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl FromStr for Found {
    type Err = UnknownText;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        member("lookup result", &Self::ALL, Self::as_str, text)
    }
}

/// What to do with a lookup result next to what is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Store the result.
    Replace,
    /// Keep the stored tooltip and remember that this worse result was seen once.
    Hold,
}

/// A worse result a re-check found before, and whether it was first seen long enough ago.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Held {
    pub found: Found,
    /// The retry period has passed since `found` was first seen.
    pub ripe: bool,
}

/// Whether a lookup result replaces the stored tooltip.
///
/// A re-check must not downgrade a stored tooltip on a brief outage of the better
/// source: a result at least as good as the stored one replaces it, a worse one only
/// when the same worse result was first seen at least the retry period ago (`held`).
/// Another worse result does not confirm the held one, so results that alternate never
/// replace the stored tooltip.
#[must_use]
pub fn judge(stored: Found, held: Option<Held>, result: Found) -> Verdict {
    let confirmed = held.is_some_and(|h| h.found == result && h.ripe);
    if result >= stored || confirmed { Verdict::Replace } else { Verdict::Hold }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_better_or_equal_result_replaces_and_a_worse_one_must_be_confirmed_after_the_period() {
        use Found::Nothing;
        const CLASSIC: Found = Found::Tooltip(TooltipSource::Classic);
        const FOREVER: Found = Found::Tooltip(TooltipSource::Forever);
        let held = |found, ripe| Some(Held { found, ripe });
        assert_eq!(judge(Nothing, None, Nothing), Verdict::Replace, "nothing over nothing");
        assert_eq!(judge(CLASSIC, None, FOREVER), Verdict::Replace, "an upgrade");
        assert_eq!(judge(FOREVER, None, FOREVER), Verdict::Replace, "the same");
        assert_eq!(judge(FOREVER, None, CLASSIC), Verdict::Hold, "a first downgrade");
        assert_eq!(judge(FOREVER, None, Nothing), Verdict::Hold, "a first miss");
        assert_eq!(judge(FOREVER, held(CLASSIC, false), CLASSIC), Verdict::Hold, "too soon");
        assert_eq!(judge(FOREVER, held(CLASSIC, true), CLASSIC), Verdict::Replace, "confirmed");
        assert_eq!(judge(FOREVER, held(CLASSIC, true), Nothing), Verdict::Hold, "another result");
        assert_eq!(
            judge(CLASSIC, held(Nothing, true), Nothing),
            Verdict::Replace,
            "miss confirmed"
        );
    }

    #[test]
    fn found_names_round_trip_and_follow_the_result() {
        let texts: Vec<&str> = Found::ALL.iter().map(|found| found.as_str()).collect();
        assert_eq!(texts, ["nothing", "classic", "forever"], "the stored texts, worst first");
        assert!(Found::ALL.is_sorted(), "ALL is ordered worst to best");
        for found in Found::ALL {
            assert_eq!(found.as_str().parse::<Found>(), Ok(found), "round trip");
        }
        assert!("other".parse::<Found>().is_err(), "unknown text");
        assert_eq!(Found::of(None), Found::Nothing, "no tooltip");
        for source in TooltipSource::ALL {
            let tip = Tooltip::empty(source);
            assert_eq!(Found::of(Some(&tip)), Found::Tooltip(source), "{source:?}");
        }
        let best = Found::ALL.into_iter().max();
        let held: Vec<Found> = Found::ALL.into_iter().filter(|f| Some(*f) != best).collect();
        assert_eq!(held, Found::HELD_BACK, "everything but the best can be held back");
    }

    #[test]
    fn the_source_has_the_stored_spelling() {
        assert_eq!(TooltipSource::Forever.as_str(), "forever", "forever");
        assert_eq!(TooltipSource::Classic.as_str(), "classic", "classic");
    }

    #[test]
    fn a_tooltip_survives_json_and_reads_a_body_missing_the_lists() {
        let mut tip = Tooltip::empty(TooltipSource::Classic);
        tip.sell_price = Some(Copper(10_255));
        tip.stats.push(TooltipStat { text: "+14 Strength".to_owned(), equip_bonus: false });
        let json = serde_json::to_string(&tip).unwrap();
        assert!(json.contains("\"source\":\"classic\""), "lowercase source in {json}");
        assert_eq!(serde_json::from_str::<Tooltip>(&json).unwrap(), tip, "round trip");

        let sparse: Tooltip = serde_json::from_str(r#"{"source":"forever"}"#).unwrap();
        assert_eq!(sparse, Tooltip::empty(TooltipSource::Forever), "missing parts are empty");
    }
}
