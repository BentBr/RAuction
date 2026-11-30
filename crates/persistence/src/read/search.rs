//! The user's search text as a bound `ILIKE` pattern and an optional item ID.

/// What a search term matches: names containing it, and maybe one item ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Search {
    /// `%text%` with `%`, `_` and `\` escaped, for `ILIKE` with the default escape.
    pub pattern: String,
    /// Set when the term is a bare number or `Item #<number>`.
    pub item_id: Option<i32>,
}

/// `None` for an empty (or blank) term, which narrows nothing.
pub(super) fn parse(term: &str) -> Option<Search> {
    let term = term.trim();
    if term.is_empty() {
        return None;
    }
    Some(Search { pattern: contains_pattern(term), item_id: item_id_of(term) })
}

fn contains_pattern(term: &str) -> String {
    let mut pattern = String::with_capacity(term.len().saturating_add(2));
    pattern.push('%');
    for c in term.chars() {
        if matches!(c, '%' | '_' | '\\') {
            pattern.push('\\');
        }
        pattern.push(c);
    }
    pattern.push('%');
    pattern
}

/// `123`, `#123`, `item 123`, `Item #123` (any case) give 123.
fn item_id_of(term: &str) -> Option<i32> {
    let lower = term.to_lowercase();
    let rest = lower.strip_prefix("item").unwrap_or(&lower).trim_start();
    let digits = rest.strip_prefix('#').unwrap_or(rest).trim_start();
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_terms_narrow_nothing() {
        assert_eq!(parse(""), None, "empty");
        assert_eq!(parse("   "), None, "blank");
    }

    #[test]
    fn like_wildcards_are_escaped() {
        assert_eq!(parse("100%_a\\b").map(|s| s.pattern), Some("%100\\%\\_a\\\\b%".to_owned()));
    }

    #[test]
    fn numbers_and_item_references_match_an_id() {
        for term in ["123", " 123 ", "#123", "Item #123", "item#123", "ITEM 123"] {
            assert_eq!(parse(term).and_then(|s| s.item_id), Some(123), "{term}");
        }
        for term in ["item", "12a", "Linen Cloth", "99999999999", "item #"] {
            assert_eq!(parse(term).and_then(|s| s.item_id), None, "{term}");
        }
    }
}
