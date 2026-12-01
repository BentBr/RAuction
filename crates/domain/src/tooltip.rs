//! The in-game style tooltip of an item: display-ready text parts and nothing
//! source specific in their shape. Text is shown as the source gives it.

use serde::{Deserialize, Serialize};

use crate::money::Copper;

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
    pub max_stack: Option<u32>,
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
            max_stack: None,
            source,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
