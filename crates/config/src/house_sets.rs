//! `BNET_HOUSE_SETS`: which numbered auction houses belong to which ruleset.

use crate::common::ConfigError;

/// One ruleset and its three auction houses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HouseSetting {
    /// Lowercase `[a-z0-9-]+`, unique among the sets.
    pub key: String,
    pub alliance: i32,
    pub horde: i32,
    /// The neutral (Blackwater) house.
    pub neutral: i32,
}

impl HouseSetting {
    /// The house IDs in the order alliance, horde, neutral.
    #[must_use]
    pub const fn houses(&self) -> [i32; 3] {
        [self.alliance, self.horde, self.neutral]
    }
}

/// Parse `key:alliance,horde,neutral;key:...`.
///
/// Whitespace around keys and numbers is ignored and one trailing `;` is allowed.
///
/// # Errors
/// [`ConfigError::Validation`] for an empty list, a key that is not lowercase `[a-z0-9-]+` or
/// appears twice, a set without exactly three house IDs, an ID that is not a positive number,
/// or a house ID that appears more than once anywhere in the list.
pub fn parse_house_sets(text: &str) -> Result<Vec<HouseSetting>, ConfigError> {
    let entries: Vec<&str> =
        text.trim().strip_suffix(';').unwrap_or_else(|| text.trim()).split(';').collect();
    let mut sets: Vec<HouseSetting> = Vec::with_capacity(entries.len());
    for entry in entries {
        let set = parse_entry(entry)?;
        if sets.iter().any(|s| s.key == set.key) {
            return Err(invalid(&format!("ruleset key `{}` appears twice", set.key)));
        }
        for house in set.houses() {
            if sets.iter().any(|s| s.houses().contains(&house)) || count(&set, house) > 1 {
                return Err(invalid(&format!("house ID {house} appears more than once")));
            }
        }
        sets.push(set);
    }
    Ok(sets)
}

fn count(set: &HouseSetting, house: i32) -> usize {
    set.houses().iter().filter(|h| **h == house).count()
}

fn invalid(message: &str) -> ConfigError {
    ConfigError::Validation(format!("BNET_HOUSE_SETS: {message}"))
}

fn parse_entry(entry: &str) -> Result<HouseSetting, ConfigError> {
    let (key, ids) = entry.split_once(':').ok_or_else(|| {
        invalid(&format!("`{}` is not `key:alliance,horde,neutral`", entry.trim()))
    })?;
    let key = key.trim();
    if key.is_empty()
        || !key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(invalid(&format!("key `{key}` must be lowercase letters, digits and `-`")));
    }
    let parsed: Vec<i32> = ids
        .split(',')
        .map(|id| match id.trim().parse::<i32>() {
            Ok(value) if value > 0 => Ok(value),
            _ => Err(invalid(&format!("`{}` in `{key}` is not a positive house ID", id.trim()))),
        })
        .collect::<Result<_, _>>()?;
    match parsed.as_slice() {
        [alliance, horde, neutral] => Ok(HouseSetting {
            key: key.to_owned(),
            alliance: *alliance,
            horde: *horde,
            neutral: *neutral,
        }),
        other => {
            Err(invalid(&format!("`{key}` needs exactly three house IDs, got {}", other.len())))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn err(text: &str) -> String {
        match parse_house_sets(text) {
            Err(ConfigError::Validation(message)) => message,
            other => panic!("expected a validation error for {text:?}, got {other:?}"),
        }
    }

    #[test]
    fn one_set_is_parsed_with_whitespace_and_a_trailing_semicolon() {
        let sets = parse_house_sets(" pvp : 1, 2 ,3 ; ").unwrap();
        assert_eq!(sets.len(), 1, "one set");
        assert_eq!((sets[0].key.as_str(), sets[0].houses()), ("pvp", [1, 2, 3]));
    }

    #[test]
    fn an_empty_list_a_missing_colon_and_an_empty_key_are_rejected() {
        assert!(err("").contains("not `key"), "empty");
        assert!(err("pvp=1,2,3").contains("not `key"), "no colon");
        assert!(err(":1,2,3").contains("key ``"), "no key");
    }

    #[test]
    fn keys_must_be_lowercase_letters_digits_and_dashes() {
        for key in ["PvP", "pvp_x", "pv p", "pvp!", "pvp.1"] {
            assert!(err(&format!("{key}:1,2,3")).contains("lowercase"), "{key}");
        }
        assert!(parse_house_sets("a-1-b:1,2,3").is_ok(), "digits and dashes are fine");
    }

    #[test]
    fn a_key_must_be_unique() {
        assert!(err("pvp:1,2,3;pvp:4,5,6").contains("twice"), "duplicate key");
    }

    #[test]
    fn exactly_three_positive_house_ids_per_set() {
        assert!(err("pvp:1,2").contains("exactly three"), "two");
        assert!(err("pvp:1,2,3,4").contains("exactly three"), "four");
        assert!(err("pvp:1,2,").contains("not a positive"), "empty id");
        assert!(err("pvp:1,x,3").contains("not a positive"), "not a number");
        assert!(err("pvp:1,0,3").contains("not a positive"), "zero");
        assert!(err("pvp:1,-2,3").contains("not a positive"), "negative");
        assert!(err("pvp:1,2,99999999999").contains("not a positive"), "too large");
    }

    #[test]
    fn a_house_id_may_appear_only_once_in_the_whole_list() {
        assert!(err("pvp:1,1,3").contains("more than once"), "twice in one set");
        assert!(err("pvp:1,2,3;normal:4,5,3").contains("more than once"), "across sets");
    }
}
