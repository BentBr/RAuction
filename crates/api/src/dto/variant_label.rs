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
    pub stats: Vec<Stat>,
}

impl From<VariantLabel> for VariantLabelDto {
    fn from(label: VariantLabel) -> Self {
        Self { name: label.name, stats: label.stats }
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
        let label = label_of(&Variant::from_stored("b:12721")).expect("labelled");

        assert_eq!(label.name.as_deref(), Some("of the Monkey"), "name");
        assert_eq!(label.stats, vec![Stat::Agility, Stat::Stamina], "stats");
        let sent = serde_json::to_value(&label).expect("serializes");
        assert_eq!(
            sent,
            serde_json::json!({"name": "of the Monkey", "stats": ["agility", "stamina"]}),
            "name and stats only, no level"
        );
    }

    #[test]
    fn the_plain_item_and_unknown_keys_have_no_label() {
        assert_eq!(label_of(&Variant::none()), None, "plain item");
        assert_eq!(label_of(&Variant::from_stored("b:1")), None, "unknown key");
    }
}
