//! The variant key for listings of the same item ID that differ in value.
//!
//! Random suffixes and bonus lists make one item ID worth very different
//! amounts. Statistics and deals are keyed by
//! item ID plus variant so a cheap variant never looks like a bargain on an
//! expensive one.

/// Canonical text key, empty when the item has no variant data.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Variant(String);

impl Variant {
    /// The empty key (commodities and plain items).
    #[must_use]
    pub const fn none() -> Self {
        Self(String::new())
    }

    /// Build the key from bonus lists and `(type, value)` modifier pairs.
    ///
    /// Both are sorted numerically, so input order is irrelevant, and a bonus list id given
    /// more than once counts once. Format:
    /// `b:5,12742`, `m:28=5238`, or both joined with `;` (`b:7;m:9=2,28=1`).
    #[must_use]
    pub fn from_parts(bonus_lists: &[i32], modifiers: &[(i32, i32)]) -> Self {
        let mut bonus = bonus_lists.to_vec();
        bonus.sort_unstable();
        bonus.dedup();
        let mut mods = modifiers.to_vec();
        mods.sort_unstable();

        let mut parts = Vec::with_capacity(2);
        if !bonus.is_empty() {
            let list: Vec<String> = bonus.iter().map(ToString::to_string).collect();
            parts.push(format!("b:{}", list.join(",")));
        }
        if !mods.is_empty() {
            let list: Vec<String> =
                mods.iter().map(|(kind, value)| format!("{kind}={value}")).collect();
            parts.push(format!("m:{}", list.join(",")));
        }
        Self(parts.join(";"))
    }

    /// Wrap a key read back from storage.
    ///
    /// The string is trusted to already be in canonical form (it was written
    /// from [`Variant::as_str`]); it is not parsed or re-sorted.
    #[must_use]
    pub fn from_stored(stored: &str) -> Self {
        Self(stored.to_owned())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variant_keys() {
        assert_eq!(Variant::from_parts(&[], &[]).as_str(), "", "none");
        assert_eq!(Variant::from_parts(&[12742, 5], &[]).as_str(), "b:5,12742", "sorted bonus");
        assert_eq!(Variant::from_parts(&[], &[(28, 5238)]).as_str(), "m:28=5238", "modifier");
        assert_eq!(
            Variant::from_parts(&[7], &[(28, 1), (9, 2)]).as_str(),
            "b:7;m:9=2,28=1",
            "both parts, modifiers sorted"
        );
    }

    #[test]
    fn from_stored_round_trips_every_shape() {
        for key in ["", "b:5,12742", "m:28=5238", "b:7;m:9=2,28=1"] {
            let variant = Variant::from_stored(key);
            assert_eq!(variant.as_str(), key, "text is kept verbatim");
        }
        let built = Variant::from_parts(&[7], &[(28, 1), (9, 2)]);
        assert_eq!(Variant::from_stored(built.as_str()), built, "round trip of a built key");
    }

    #[test]
    fn none_is_empty_and_equals_empty_parts() {
        assert_eq!(Variant::none().as_str(), "", "empty key");
        assert_eq!(Variant::none(), Variant::from_parts(&[], &[]), "same value");
    }

    #[test]
    fn input_order_does_not_matter() {
        assert_eq!(
            Variant::from_parts(&[3, 1, 2], &[(5, 1), (4, 9)]),
            Variant::from_parts(&[1, 2, 3], &[(4, 9), (5, 1)]),
            "order independent"
        );
    }

    #[test]
    fn duplicate_bonus_ids_count_once() {
        let deduplicated = Variant::from_parts(&[5, 12742], &[(28, 1)]);

        assert_eq!(
            Variant::from_parts(&[12742, 5, 5, 12742, 5], &[(28, 1)]),
            deduplicated,
            "the same key as from the deduplicated list"
        );
        assert_eq!(deduplicated.as_str(), "b:5,12742;m:28=1", "and a plain key");
        assert_eq!(Variant::from_parts(&[7, 7], &[]).as_str(), "b:7", "only duplicates");
    }

    #[test]
    fn modifiers_sort_by_value_when_types_tie() {
        assert_eq!(
            Variant::from_parts(&[], &[(1, 9), (1, 2)]).as_str(),
            "m:1=2,1=9",
            "tie broken by value"
        );
    }

    #[test]
    fn negative_numbers_sort_numerically() {
        assert_eq!(Variant::from_parts(&[10, -3], &[]).as_str(), "b:-3,10", "numeric, not textual");
    }
}
