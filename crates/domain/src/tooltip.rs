//! The in-game style tooltip of an item: display-ready text parts and nothing
//! source specific in their shape. Text is shown as the source gives it.

use serde::{Deserialize, Serialize};

use crate::money::Copper;

/// The shape version of a stored tooltip.
///
/// Raise it whenever [`Tooltip`] changes in a way
/// that makes an older stored body wrong or incomplete: rows stored with a lower version
/// are read as "no tooltip" and fetched again by the next pass.
pub const TOOLTIP_SHAPE: i16 = 1;

/// Which data set a tooltip was read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TooltipSource {
    /// The live game's own data.
    Forever,
    /// The Classic fallback data; numbers may differ from the live game.
    Classic,
}

impl TooltipSource {
    /// The stored and served spelling.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Forever => "forever",
            Self::Classic => "classic",
        }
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

/// What one lookup found, ordered from worst to best.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Found {
    /// No document, or a document without tooltip data.
    Nothing,
    Classic,
    Forever,
}

impl Found {
    /// The stored spelling of a result that can be held back (see [`judge`]).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Nothing => "nothing",
            Self::Classic => "classic",
            Self::Forever => "forever",
        }
    }

    /// Reads the stored spelling; `None` for any other text.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "nothing" => Some(Self::Nothing),
            "classic" => Some(Self::Classic),
            "forever" => Some(Self::Forever),
            _ => None,
        }
    }

    /// What a lookup result is.
    #[must_use]
    pub const fn of(result: Option<&Tooltip>) -> Self {
        match result {
            None => Self::Nothing,
            Some(tip) => match tip.source {
                TooltipSource::Forever => Self::Forever,
                TooltipSource::Classic => Self::Classic,
            },
        }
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
        use Found::{Classic, Forever, Nothing};
        let held = |found, ripe| Some(Held { found, ripe });
        assert_eq!(judge(Nothing, None, Nothing), Verdict::Replace, "nothing over nothing");
        assert_eq!(judge(Classic, None, Forever), Verdict::Replace, "an upgrade");
        assert_eq!(judge(Forever, None, Forever), Verdict::Replace, "the same");
        assert_eq!(judge(Forever, None, Classic), Verdict::Hold, "a first downgrade");
        assert_eq!(judge(Forever, None, Nothing), Verdict::Hold, "a first miss");
        assert_eq!(judge(Forever, held(Classic, false), Classic), Verdict::Hold, "too soon");
        assert_eq!(judge(Forever, held(Classic, true), Classic), Verdict::Replace, "confirmed");
        assert_eq!(judge(Forever, held(Classic, true), Nothing), Verdict::Hold, "another result");
        assert_eq!(
            judge(Classic, held(Nothing, true), Nothing),
            Verdict::Replace,
            "miss confirmed"
        );
    }

    #[test]
    fn found_names_round_trip_and_follow_the_result() {
        for found in [Found::Nothing, Found::Classic, Found::Forever] {
            assert_eq!(Found::parse(found.as_str()), Some(found), "round trip");
        }
        assert_eq!(Found::parse("other"), None, "unknown text");
        assert_eq!(Found::of(None), Found::Nothing, "no tooltip");
        let classic = Tooltip::empty(TooltipSource::Classic);
        assert_eq!(Found::of(Some(&classic)), Found::Classic, "classic");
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
