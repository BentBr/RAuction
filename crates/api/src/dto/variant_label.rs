use rauction_domain::{Stat, Variant, VariantLabel};
use serde::Serialize;
use utoipa::ToSchema;

/// A readable description of a variant key, from the game client data tables (English).
#[derive(Debug, Serialize, ToSchema, PartialEq, Eq)]
pub struct VariantLabelDto {
    /// The suffix text, such as `of the Monkey`; `null` when the table has no name for the key.
    #[schema(required = true)]
    pub name: Option<String>,
    /// The stats of the suffix; stats without a verified meaning are left out, so the list can
    /// be empty.
    pub stats: Vec<StatDto>,
    /// The level the item is scaled to; `null` when the key has no known scaling.
    #[schema(required = true)]
    pub level: Option<u8>,
}

/// An item stat of a variant label.
#[derive(Debug, Clone, Copy, Serialize, ToSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StatDto {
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

impl From<Stat> for StatDto {
    fn from(stat: Stat) -> Self {
        match stat {
            Stat::Agility => Self::Agility,
            Stat::Strength => Self::Strength,
            Stat::Intellect => Self::Intellect,
            Stat::Spirit => Self::Spirit,
            Stat::Stamina => Self::Stamina,
            Stat::DefenseRating => Self::DefenseRating,
            Stat::AttackPower => Self::AttackPower,
            Stat::SpellHealing => Self::SpellHealing,
            Stat::SpellDamage => Self::SpellDamage,
            Stat::ManaRegeneration => Self::ManaRegeneration,
            Stat::SpellPower => Self::SpellPower,
            Stat::HealthRegeneration => Self::HealthRegeneration,
            Stat::FireResistance => Self::FireResistance,
            Stat::FrostResistance => Self::FrostResistance,
            Stat::ShadowResistance => Self::ShadowResistance,
            Stat::NatureResistance => Self::NatureResistance,
            Stat::ArcaneResistance => Self::ArcaneResistance,
        }
    }
}

impl From<VariantLabel> for VariantLabelDto {
    fn from(label: VariantLabel) -> Self {
        Self {
            name: label.name,
            stats: label.stats.into_iter().map(StatDto::from).collect(),
            level: label.level,
        }
    }
}

/// The label of a variant key; `None` for the plain item and for keys the table does not know.
#[must_use]
pub(super) fn label_of(variant: &Variant) -> Option<VariantLabelDto> {
    rauction_domain::describe(variant.as_str()).map(VariantLabelDto::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_known_key_becomes_the_wire_object() {
        let label = label_of(&Variant::from_stored("b:12721;m:28=5240")).expect("labelled");

        assert_eq!(label.name.as_deref(), Some("of the Monkey"), "name");
        assert_eq!(label.stats, vec![StatDto::Agility, StatDto::Stamina], "stats");
        assert_eq!(label.level, Some(16), "level");
    }

    #[test]
    fn every_stat_is_sent_under_its_domain_name() {
        for stat in Stat::ALL {
            let sent = serde_json::to_value(StatDto::from(stat)).expect("serializes");

            assert_eq!(sent, serde_json::json!(stat.key()), "{stat:?}");
        }
    }

    #[test]
    fn the_plain_item_and_unknown_keys_have_no_label() {
        assert_eq!(label_of(&Variant::none()), None, "plain item");
        assert_eq!(label_of(&Variant::from_stored("b:1")), None, "unknown key");
    }
}
