//! Rulesets and factions.
//!
//! Blizzard lists fifteen numbered auction houses that are really five game rulesets
//! with one Alliance, one Horde and one neutral (Blackwater) house each. A [`HouseSet`]
//! names the three houses of one ruleset; users pick a ruleset, never a numbered house.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::ids::HouseId;

/// The faction an auction house serves within its ruleset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Faction {
    /// Stormwind, Ironforge and Darnassus.
    Alliance,
    /// Orgrimmar, Undercity and Thunder Bluff.
    Horde,
    /// The neutral (Blackwater) houses: Booty Bay, Gadgetzan and Everlook.
    Neutral,
}

impl Faction {
    /// Every faction, in the order of a house set: alliance, horde, neutral.
    pub const ALL: [Self; 3] = [Self::Alliance, Self::Horde, Self::Neutral];

    /// The stored and wire text: `alliance`, `horde` or `neutral`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Alliance => "alliance",
            Self::Horde => "horde",
            Self::Neutral => "neutral",
        }
    }
}

impl fmt::Display for Faction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The text is not `alliance`, `horde` or `neutral`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown faction `{0}`")]
pub struct ParseFactionError(pub String);

impl FromStr for Faction {
    type Err = ParseFactionError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|faction| faction.as_str() == text)
            .ok_or_else(|| ParseFactionError(text.to_owned()))
    }
}

/// One ruleset: a key and its three houses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HouseSet {
    /// Lowercase `[a-z0-9-]+`.
    pub key: String,
    pub alliance: HouseId,
    pub horde: HouseId,
    pub neutral: HouseId,
}

impl HouseSet {
    #[must_use]
    pub fn new(key: &str, alliance: i32, horde: i32, neutral: i32) -> Self {
        Self {
            key: key.to_owned(),
            alliance: HouseId(alliance),
            horde: HouseId(horde),
            neutral: HouseId(neutral),
        }
    }

    /// A set from its key and house IDs in the order alliance, horde, neutral.
    #[must_use]
    pub fn from_ids(key: &str, houses: [i32; 3]) -> Self {
        let [alliance, horde, neutral] = houses;
        Self::new(key, alliance, horde, neutral)
    }

    /// The house of `faction`.
    #[must_use]
    pub const fn house(&self, faction: Faction) -> HouseId {
        match faction {
            Faction::Alliance => self.alliance,
            Faction::Horde => self.horde,
            Faction::Neutral => self.neutral,
        }
    }

    /// The name users see: `PvP`, `Normal`, `Roleplay`, `Roleplay PvP`, `Hardcore`; any other key as given.
    #[must_use]
    pub fn display_name(&self) -> String {
        match self.key.as_str() {
            "pvp" => "PvP".to_owned(),
            "normal" => "Normal".to_owned(),
            "roleplay" => "Roleplay".to_owned(),
            "roleplay-pvp" => "Roleplay PvP".to_owned(),
            "hardcore" => "Hardcore".to_owned(),
            other => other.to_owned(),
        }
    }
}

/// A configured house and where it belongs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HouseAssignment {
    pub house: HouseId,
    pub ruleset: String,
    pub faction: Faction,
}

/// Every configured house with its ruleset and faction, in configuration order.
#[must_use]
pub fn assignments(sets: &[HouseSet]) -> Vec<HouseAssignment> {
    sets.iter()
        .flat_map(|set| {
            Faction::ALL.into_iter().map(|faction| HouseAssignment {
                house: set.house(faction),
                ruleset: set.key.clone(),
                faction,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_faction_round_trips_through_its_text() {
        for faction in Faction::ALL {
            assert_eq!(faction.as_str().parse::<Faction>(), Ok(faction), "{faction}");
        }
        assert_eq!("Horde".parse::<Faction>(), Err(ParseFactionError("Horde".to_owned())));
    }

    #[test]
    fn known_keys_have_display_names_and_others_show_as_given() {
        for (key, name) in [
            ("pvp", "PvP"),
            ("normal", "Normal"),
            ("roleplay", "Roleplay"),
            ("roleplay-pvp", "Roleplay PvP"),
            ("hardcore", "Hardcore"),
            ("hardcore-x", "hardcore-x"),
        ] {
            assert_eq!(HouseSet::new(key, 1, 2, 3).display_name(), name, "{key}");
        }
    }

    #[test]
    fn assignments_list_alliance_horde_neutral_per_set_in_order() {
        let sets = [HouseSet::new("pvp", 110, 113, 116), HouseSet::new("normal", 111, 114, 117)];

        let listed = assignments(&sets);
        let all: Vec<(i32, &str, Faction)> =
            listed.iter().map(|a| (a.house.0, a.ruleset.as_str(), a.faction)).collect();

        assert_eq!(
            all,
            vec![
                (110, "pvp", Faction::Alliance),
                (113, "pvp", Faction::Horde),
                (116, "pvp", Faction::Neutral),
                (111, "normal", Faction::Alliance),
                (114, "normal", Faction::Horde),
                (117, "normal", Faction::Neutral),
            ]
        );
        assert_eq!(sets[0].house(Faction::Horde), HouseId(113), "house by faction");
    }
}
