//! The variant key for listings of the same item ID that differ in value.
//!
//! Random suffixes make one item ID worth very different amounts ("of the Whale" and
//! "of the Monkey" are different items in the game's auction house). Statistics and deals are
//! keyed by item ID plus variant so a cheap variant never looks like a bargain on an expensive
//! one.
//!
//! The key is the suffix identity: it is built from the auction's bonus list ids only. The
//! auction's modifiers are not part of it. The only modifier the auctions carry is type 28, a
//! content tuning (scaling) id, and the game lists auctions that differ only in it as one entry,
//! so they are one variant here too.

/// Canonical text key, empty when the item has no bonus lists.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Variant(String);

impl Variant {
    /// The empty key (commodities and plain items).
    #[must_use]
    pub const fn none() -> Self {
        Self(String::new())
    }

    /// Build the key from the bonus list ids of an auction.
    ///
    /// The ids are sorted numerically, so input order is irrelevant, and an id given more than
    /// once counts once. Format: `b:5,12742`; empty without ids.
    #[must_use]
    pub fn from_bonus_lists(bonus_lists: &[i32]) -> Self {
        let mut bonus = bonus_lists.to_vec();
        bonus.sort_unstable();
        bonus.dedup();
        if bonus.is_empty() {
            return Self::none();
        }
        let list: Vec<String> = bonus.iter().map(ToString::to_string).collect();
        Self(format!("b:{}", list.join(",")))
    }

    /// Wrap a key read back from storage.
    ///
    /// The string is trusted to already be in canonical form (it was written
    /// from [`Variant::as_str`]); it is not parsed or re-sorted.
    #[must_use]
    pub fn from_stored(stored: &str) -> Self {
        Self(stored.to_owned())
    }

    /// The key in the current form for a key given as text, also one in an older form.
    ///
    /// Keys used to carry the modifiers as well (`b:12719;m:28=5249`, `m:28=7566`); such a key
    /// gives the key of its bonus lists (`b:12719`, the plain item). A key in the current form
    /// stays as it is. Text that is not a key in any form (no `b:` or `m:` parts of integers) is
    /// kept verbatim, so it names no variant rather than the plain item.
    ///
    /// The bonus list ids are rebuilt, so an unsorted or repeated list (`b:12742,5,5`) comes out
    /// canonical, where the database's one-off rewrite (`variant_suffix_key`, migration 0021)
    /// only strips the modifier part and keeps the rest as stored. No stored key has such a
    /// shape (every one was written from a built key), so both agree on all stored keys.
    #[must_use]
    pub fn normalized(text: &str) -> Self {
        key_bonus_lists(text)
            .map_or_else(|| Self::from_stored(text), |bonus| Self::from_bonus_lists(&bonus))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The bonus list ids of a key in any stored form; `None` when the text is not such a key.
fn key_bonus_lists(text: &str) -> Option<Vec<i32>> {
    let mut bonus = Vec::new();
    if text.is_empty() {
        return Some(bonus);
    }
    for part in text.split(';') {
        if let Some(list) = part.strip_prefix("b:") {
            for id in list.split(',') {
                bonus.push(id.parse::<i32>().ok()?);
            }
        } else {
            // Modifier pairs (`m:28=5249`) are checked and left out of the key.
            for pair in part.strip_prefix("m:")?.split(',') {
                let (kind, value) = pair.split_once('=')?;
                kind.parse::<i32>().ok()?;
                value.parse::<i32>().ok()?;
            }
        }
    }
    Some(bonus)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_come_from_the_bonus_lists_only() {
        assert_eq!(Variant::from_bonus_lists(&[]).as_str(), "", "none");
        assert_eq!(Variant::from_bonus_lists(&[12742, 5]).as_str(), "b:5,12742", "sorted bonus");
        assert_eq!(Variant::from_bonus_lists(&[12719]).as_str(), "b:12719", "one suffix");
    }

    #[test]
    fn from_stored_round_trips_every_shape() {
        for key in ["", "b:5,12742", "b:7"] {
            let variant = Variant::from_stored(key);
            assert_eq!(variant.as_str(), key, "text is kept verbatim");
        }
        let built = Variant::from_bonus_lists(&[7, 3]);
        assert_eq!(Variant::from_stored(built.as_str()), built, "round trip of a built key");
    }

    #[test]
    fn none_is_empty_and_equals_empty_parts() {
        assert_eq!(Variant::none().as_str(), "", "empty key");
        assert_eq!(Variant::none(), Variant::from_bonus_lists(&[]), "same value");
    }

    #[test]
    fn input_order_does_not_matter() {
        assert_eq!(
            Variant::from_bonus_lists(&[3, 1, 2]),
            Variant::from_bonus_lists(&[1, 2, 3]),
            "order independent"
        );
    }

    #[test]
    fn duplicate_bonus_ids_count_once() {
        let deduplicated = Variant::from_bonus_lists(&[5, 12742]);

        assert_eq!(
            Variant::from_bonus_lists(&[12742, 5, 5, 12742, 5]),
            deduplicated,
            "the same key as from the deduplicated list"
        );
        assert_eq!(deduplicated.as_str(), "b:5,12742", "and a plain key");
        assert_eq!(Variant::from_bonus_lists(&[7, 7]).as_str(), "b:7", "only duplicates");
    }

    #[test]
    fn negative_numbers_sort_numerically() {
        assert_eq!(
            Variant::from_bonus_lists(&[10, -3]).as_str(),
            "b:-3,10",
            "numeric, not textual"
        );
    }

    #[test]
    fn an_old_key_with_the_scaling_modifier_becomes_its_suffix_key() {
        let cases = [
            ("m:28=7566", ""),
            ("m:28=5248", ""),
            ("b:12719;m:28=5249", "b:12719"),
            ("b:5,12742;m:28=1", "b:5,12742"),
            ("b:7;m:9=2,28=1", "b:7"),
            ("m:-1=-2", ""),
        ];
        for (old, new) in cases {
            assert_eq!(Variant::normalized(old).as_str(), new, "{old}");
        }
    }

    #[test]
    fn auctions_differing_only_in_the_scaling_modifier_share_the_key() {
        let keys: Vec<Variant> = ["", "m:28=7566", "m:28=5248", "m:28=5251", "m:28=7569"]
            .into_iter()
            .map(Variant::normalized)
            .collect();

        assert!(keys.iter().all(|key| *key == Variant::none()), "one plain variant: {keys:?}");
    }

    #[test]
    fn normalising_a_current_key_changes_nothing() {
        for key in ["", "b:5,12742", "b:-3,10", "b:12719"] {
            assert_eq!(Variant::normalized(key).as_str(), key, "{key}");
        }
    }

    #[test]
    fn normalising_rebuilds_an_unsorted_or_repeated_list() {
        assert_eq!(Variant::normalized("b:12742,5,5").as_str(), "b:5,12742", "canonical form");
    }

    #[test]
    fn text_that_is_no_key_is_kept_verbatim() {
        for text in ["garbage", "b:", "b:x", "m:28", "m:28=y", ";;", "b:1;x:2", "b:1;", "m:="] {
            assert_eq!(Variant::normalized(text).as_str(), text, "{text:?}");
        }
    }
}
