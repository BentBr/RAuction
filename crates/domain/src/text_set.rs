//! Fixed value sets and their text.
//!
//! An enum that is stored or served has one text per member (`as_str`) and lists its members in
//! `ALL`; reading a text back looks it up in that list, so no second spelling exists. Wire enums
//! derive serde with `rename_all = "snake_case"`; values Blizzard owns (`TimeLeft`) keep
//! Blizzard's `SCREAMING_SNAKE_CASE`. Where an enum has both, serde and `as_str` agree.

use thiserror::Error;

/// Text that is no member of a fixed value set.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("unknown {set} `{text}`")]
pub struct UnknownText {
    /// What the set holds, such as `scan status`.
    pub set: &'static str,
    pub text: String,
}

/// The member of `all` whose text is `text`.
///
/// # Errors
/// [`UnknownText`] when no member has that text; never a default.
pub fn member<T: Copy>(
    set: &'static str,
    all: &[T],
    text_of: impl Fn(T) -> &'static str,
    text: &str,
) -> Result<T, UnknownText> {
    all.iter()
        .copied()
        .find(|candidate| text_of(*candidate) == text)
        .ok_or_else(|| UnknownText { set, text: text.to_owned() })
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::fmt::Debug;
    use std::str::FromStr;

    use serde::Serialize;

    use super::*;
    use crate::tooltip::Found;
    use crate::{
        Faction, ListingOutcome, NameSource, ScanStatus, SnapshotKind, Stat, TimeLeft,
        TooltipSource,
    };

    /// Every member has its own text.
    fn distinct<T: Copy>(set: &str, all: &[T], text_of: impl Fn(T) -> &'static str) {
        let texts: HashSet<&str> = all.iter().map(|m| text_of(*m)).collect();
        assert_eq!(texts.len(), all.len(), "{set}: two members share a text");
    }

    /// Serde writes exactly `as_str` for every member.
    fn serde_agrees<T: Copy + Serialize>(
        set: &str,
        all: &[T],
        text_of: impl Fn(T) -> &'static str,
    ) {
        for member in all {
            let written = serde_json::to_value(member).unwrap();
            assert_eq!(written, serde_json::json!(text_of(*member)), "{set}");
        }
        distinct(set, all, text_of);
    }

    /// Parsing reads back every member and refuses anything else.
    fn parses<T>(set: &str, all: &[T], text_of: impl Fn(T) -> &'static str)
    where
        T: Copy + Debug + PartialEq + FromStr,
        T::Err: Debug,
    {
        for member in all {
            assert_eq!(text_of(*member).parse::<T>().unwrap(), *member, "{set}");
        }
        assert!("".parse::<T>().is_err(), "{set}: empty text is an error, not a default");
        assert!("no such value".parse::<T>().is_err(), "{set}: unknown text");
    }

    #[test]
    fn serde_and_as_str_agree_for_every_member() {
        serde_agrees("faction", &Faction::ALL, Faction::as_str);
        serde_agrees("tooltip source", &TooltipSource::ALL, TooltipSource::as_str);
        serde_agrees("stat", &Stat::ALL, Stat::as_str);
        serde_agrees("scan status", &ScanStatus::ALL, ScanStatus::as_str);
        serde_agrees("snapshot kind", &SnapshotKind::ALL, SnapshotKind::as_str);
        serde_agrees("time left", &TimeLeft::ALL, TimeLeft::as_str);
    }

    #[test]
    fn stored_text_parses_back_and_unknown_text_is_an_error() {
        parses("faction", &Faction::ALL, Faction::as_str);
        parses("tooltip source", &TooltipSource::ALL, TooltipSource::as_str);
        parses("scan status", &ScanStatus::ALL, ScanStatus::as_str);
        parses("snapshot kind", &SnapshotKind::ALL, SnapshotKind::as_str);
        parses("time left", &TimeLeft::ALL, TimeLeft::as_str);
        parses("lookup result", &Found::ALL, Found::as_str);
    }

    #[test]
    fn enums_that_are_only_stored_have_distinct_texts() {
        distinct("listing outcome", &ListingOutcome::ALL, ListingOutcome::as_str);
        distinct("name source", &NameSource::ALL, NameSource::as_str);
        distinct("lookup result", &Found::ALL, Found::as_str);
    }

    #[test]
    fn unknown_text_names_the_set_and_the_text() {
        let error = member("scan status", &ScanStatus::ALL, ScanStatus::as_str, "OK").unwrap_err();
        assert_eq!(error.to_string(), "unknown scan status `OK`", "case sensitive, named");
    }
}
