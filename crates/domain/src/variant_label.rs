//! Readable names for variant keys, from a small table of game data compiled into the binary.
//!
//! The table (`data/variant_names.tsv`, written by `scripts/variant-names.sh`) maps a bonus list id
//! to its suffix name and stat ids. Everything here is pure: the table is parsed once, a key is
//! split into its bonus list ids and unknown ids simply give nothing.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Serialize;

const TABLE_TEXT: &str = include_str!("../data/variant_names.tsv");

/// An item stat whose id is verified.
///
/// The reference to re-check the ids against is the `ItemModType` enumeration of `TrinityCore`
/// (`src/server/game/Entities/Item/ItemTemplate.h`, `ITEM_MOD_AGILITY = 3` and so on).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "openapi", schema(description = "An item stat of a variant label."))]
#[serde(rename_all = "snake_case")]
pub enum Stat {
    Agility,
    Strength,
    Intellect,
    Spirit,
    Stamina,
    DefenseRating,
    AttackPower,
    SpellHealing,
    SpellDamage,
    ManaRegeneration,
    SpellPower,
    HealthRegeneration,
    FireResistance,
    FrostResistance,
    ShadowResistance,
    NatureResistance,
    ArcaneResistance,
}

impl Stat {
    /// Every named stat, in id order.
    pub const ALL: [Self; 17] = [
        Self::Agility,
        Self::Strength,
        Self::Intellect,
        Self::Spirit,
        Self::Stamina,
        Self::DefenseRating,
        Self::AttackPower,
        Self::SpellHealing,
        Self::SpellDamage,
        Self::ManaRegeneration,
        Self::SpellPower,
        Self::HealthRegeneration,
        Self::FireResistance,
        Self::FrostResistance,
        Self::ShadowResistance,
        Self::NatureResistance,
        Self::ArcaneResistance,
    ];

    /// The stat of a game stat id; `None` for an id that is not verified.
    #[must_use]
    pub const fn from_id(id: u32) -> Option<Self> {
        Some(match id {
            3 => Self::Agility,
            4 => Self::Strength,
            5 => Self::Intellect,
            6 => Self::Spirit,
            7 => Self::Stamina,
            12 => Self::DefenseRating,
            38 => Self::AttackPower,
            41 => Self::SpellHealing,
            42 => Self::SpellDamage,
            43 => Self::ManaRegeneration,
            45 => Self::SpellPower,
            46 => Self::HealthRegeneration,
            51 => Self::FireResistance,
            52 => Self::FrostResistance,
            54 => Self::ShadowResistance,
            55 => Self::NatureResistance,
            56 => Self::ArcaneResistance,
            _ => return None,
        })
    }

    /// The wire text.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Agility => "agility",
            Self::Strength => "strength",
            Self::Intellect => "intellect",
            Self::Spirit => "spirit",
            Self::Stamina => "stamina",
            Self::DefenseRating => "defense_rating",
            Self::AttackPower => "attack_power",
            Self::SpellHealing => "spell_healing",
            Self::SpellDamage => "spell_damage",
            Self::ManaRegeneration => "mana_regeneration",
            Self::SpellPower => "spell_power",
            Self::HealthRegeneration => "health_regeneration",
            Self::FireResistance => "fire_resistance",
            Self::FrostResistance => "frost_resistance",
            Self::ShadowResistance => "shadow_resistance",
            Self::NatureResistance => "nature_resistance",
            Self::ArcaneResistance => "arcane_resistance",
        }
    }
}

/// What the table knows about a variant key. At least one part is set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariantLabel {
    /// The suffix text, such as "of the Monkey" (English).
    pub name: Option<String>,
    /// The stats of the suffix, in table order without repeats.
    pub stats: Vec<Stat>,
}

/// A line of the table that does not parse.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("variant names line {line}: {reason}")]
pub struct TableError {
    pub line: usize,
    pub reason: String,
}

#[derive(Debug, Default)]
struct Bonus {
    name: Option<String>,
    stats: Vec<Stat>,
}

#[derive(Debug, Default)]
struct Table {
    bonus: HashMap<i32, Bonus>,
}

fn fail(line: usize, reason: &str) -> TableError {
    TableError { line, reason: reason.to_owned() }
}

fn parse_bonus(line: usize, fields: &[&str], table: &mut Table) -> Result<(), TableError> {
    let [id, name, stats] = fields else {
        return Err(fail(line, "a bonus line has four tab separated fields"));
    };
    let id: i32 = id.parse().map_err(|_| fail(line, "the bonus list id is not a number"))?;
    let mut parsed = Vec::new();
    for text in stats.split(',').filter(|text| !text.is_empty()) {
        let stat = text.parse().map_err(|_| fail(line, "a stat id is not a number"))?;
        // Ids without a verified meaning are left out; the suffix name still shows.
        parsed.extend(Stat::from_id(stat).filter(|known| !parsed.contains(known)));
    }
    let name = (!name.is_empty()).then(|| (*name).to_owned());
    let entry = Bonus { name, stats: parsed };
    match table.bonus.insert(id, entry) {
        Some(_) => Err(fail(line, "the bonus list id appears twice")),
        None => Ok(()),
    }
}

fn parse_table(text: &str) -> Result<Table, TableError> {
    let mut table = Table::default();
    for (index, raw) in text.lines().enumerate() {
        let line = index.saturating_add(1);
        if raw.is_empty() || raw.starts_with('#') {
            continue;
        }
        let mut fields = raw.split('\t');
        let kind = fields.next().unwrap_or_default();
        let rest: Vec<&str> = fields.collect();
        match kind {
            "bonus" => parse_bonus(line, &rest, &mut table)?,
            _ => return Err(fail(line, "the line is not a bonus line")),
        }
    }
    Ok(table)
}

/// The bonus list ids named by a variant key. Parts that do not parse are ignored.
fn key_ids(key: &str) -> Vec<i32> {
    key.split(';')
        .filter_map(|part| part.strip_prefix("b:"))
        .flat_map(|list| list.split(',').filter_map(|id| id.parse::<i32>().ok()))
        .collect()
}

fn describe_in(table: &Table, key: &str) -> Option<VariantLabel> {
    let bonus_ids = key_ids(key);
    let known: Vec<&Bonus> = bonus_ids.iter().filter_map(|id| table.bonus.get(id)).collect();
    let name = known.iter().find_map(|bonus| bonus.name.clone());
    let mut stats: Vec<Stat> = Vec::new();
    for stat in known.iter().flat_map(|bonus| bonus.stats.iter().copied()) {
        if !stats.contains(&stat) {
            stats.push(stat);
        }
    }
    (name.is_some() || !stats.is_empty()).then_some(VariantLabel { name, stats })
}

fn bundled() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    // A table that does not parse is a build-time test failure; at run time it names nothing.
    TABLE.get_or_init(|| parse_table(TABLE_TEXT).unwrap_or_default())
}

/// The readable label of a variant key, `None` for the plain item and for keys with nothing known.
#[must_use]
pub fn describe(key: &str) -> Option<VariantLabel> {
    describe_in(bundled(), key)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label(key: &str) -> VariantLabel {
        describe(key).unwrap_or_else(|| panic!("{key} has a label"))
    }

    #[test]
    fn the_committed_table_parses_completely_with_unique_ids() {
        let table = parse_table(TABLE_TEXT).expect("every line of the committed table parses");

        assert!(table.bonus.len() > 100, "bonus rows: {}", table.bonus.len());
    }

    #[test]
    fn verified_suffixes_have_their_names_and_stats() {
        let cases = [
            ("b:12719", "of the Whale", vec![Stat::Spirit, Stat::Stamina]),
            ("b:12721", "of the Monkey", vec![Stat::Agility, Stat::Stamina]),
            ("b:12728", "of Agility", vec![Stat::Agility]),
            ("b:12718", "of the Eagle", vec![Stat::Intellect, Stat::Stamina]),
            ("b:12720", "of the Owl", vec![Stat::Intellect, Stat::Spirit]),
        ];
        for (key, name, stats) in cases {
            let found = label(key);
            assert_eq!(found.name.as_deref(), Some(name), "{key} name");
            assert_eq!(found.stats, stats, "{key} stats");
        }
    }

    #[test]
    fn a_scaling_modifier_names_nothing() {
        for key in ["m:28=5249", "m:28=5240", "m:9=5240"] {
            assert_eq!(describe(key), None, "{key}");
        }
        let found = label("b:12721;m:28=5240");
        assert_eq!(found.name.as_deref(), Some("of the Monkey"), "the suffix of an older key");
        assert_eq!(found.stats, vec![Stat::Agility, Stat::Stamina], "stats");
    }

    #[test]
    fn several_bonus_lists_use_the_first_name_and_merge_stats_once() {
        let found = label("b:1,12721,12728");

        assert_eq!(found.name.as_deref(), Some("of the Monkey"), "first known name");
        assert_eq!(found.stats, vec![Stat::Agility, Stat::Stamina], "agility is not repeated");
    }

    #[test]
    fn the_plain_item_unknown_ids_and_garbage_have_no_label() {
        for key in ["", "b:1", "m:28=1", "b:1;m:28=1", "garbage", "b:", "b:x;m:28=y", ";;", "m:28"]
        {
            assert_eq!(describe(key), None, "{key:?}");
        }
    }

    #[test]
    fn a_malformed_table_is_an_error_naming_the_line() {
        let cases = [
            ("bonus\tx\tname\t5", 1),
            ("# c\nbonus\t1\tname", 2),
            ("bonus\t1\tn\t5\nbonus\t1\tn\t5", 2),
            ("tuning\t5249\t18", 1),
            ("bonus\t1\tn\t5\ntuning\t1\t5", 2),
            ("other\t1", 1),
            ("bonus\t1\tn\tx", 1),
        ];
        for (text, line) in cases {
            let error = parse_table(text).expect_err(text);
            assert_eq!(error.line, line, "{text:?}: {error}");
        }
    }

    #[test]
    fn unverified_stat_ids_are_left_out_but_the_name_stays() {
        let table = parse_table("bonus\t7\tof Testing\t7,86\n").expect("parses");
        let found = describe_in(&table, "b:7").expect("labelled");

        assert_eq!(found.name.as_deref(), Some("of Testing"), "name");
        assert_eq!(found.stats, vec![Stat::Stamina], "only the verified stat");
    }

    #[test]
    fn every_stat_id_has_its_pinned_name() {
        let pinned = [
            (3, "agility"),
            (4, "strength"),
            (5, "intellect"),
            (6, "spirit"),
            (7, "stamina"),
            (12, "defense_rating"),
            (38, "attack_power"),
            (41, "spell_healing"),
            (42, "spell_damage"),
            (43, "mana_regeneration"),
            (45, "spell_power"),
            (46, "health_regeneration"),
            (51, "fire_resistance"),
            (52, "frost_resistance"),
            (54, "shadow_resistance"),
            (55, "nature_resistance"),
            (56, "arcane_resistance"),
        ];
        for (id, name) in pinned {
            assert_eq!(Stat::from_id(id).map(Stat::as_str), Some(name), "stat id {id}");
        }
        let named: Vec<u32> = (0..1000).filter(|id| Stat::from_id(*id).is_some()).collect();
        let expected: Vec<u32> = pinned.iter().map(|(id, _)| *id).collect();
        assert_eq!(named, expected, "no other id is named");
        assert_eq!(Stat::from_id(86), None, "unverified");
    }

    #[test]
    fn the_list_of_all_stats_is_complete_and_without_repeats() {
        let from_ids: Vec<Stat> = (0..1000).filter_map(Stat::from_id).collect();

        assert_eq!(Stat::ALL.to_vec(), from_ids, "every named stat, in id order");
    }

    #[test]
    fn no_bundled_name_is_the_developer_placeholder() {
        let table = parse_table(TABLE_TEXT).expect("parses");
        let names: Vec<&str> = table.bonus.values().filter_map(|b| b.name.as_deref()).collect();

        assert!(!names.is_empty(), "the table has names");
        assert!(!names.contains(&"Test"), "a developer row is in the table");
    }
}
