//! The user's search text as a bound `ILIKE` pattern and an optional item ID.

/// Longest search term, in characters; more is cut.
const MAX_TERM_CHARS: usize = 100;

/// What a search term matches: names containing it, and maybe one item ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Search {
    /// `%text%` with `%`, `_` and `\` escaped, for `ILIKE` with the default escape.
    pub pattern: String,
    /// Set when the term is a bare number or `Item #<number>`.
    pub item_id: Option<i32>,
}

/// `None` for an empty (or blank) term, which narrows nothing. NUL bytes are
/// dropped (Postgres text cannot hold them), the term is trimmed and then cut
/// to [`MAX_TERM_CHARS`] characters.
pub(super) fn parse(text: &str) -> Option<Search> {
    let cleaned: String = text.chars().filter(|c| *c != '\0').collect();
    let term: String = cleaned.trim().chars().take(MAX_TERM_CHARS).collect();
    if term.is_empty() {
        return None;
    }
    Some(Search { pattern: contains_pattern(&term), item_id: item_id_of(&term) })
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

    #[test]
    fn nul_bytes_are_dropped() {
        let search = parse("Ir\0on\0").unwrap();
        assert_eq!(search.pattern, "%Iron%", "no NUL reaches the database");
        assert_eq!(parse("\0\0"), None, "only NULs is blank");
        assert_eq!(
            parse("1\x002\x003").and_then(|s| s.item_id),
            Some(123),
            "ID detection sees the clean text"
        );
    }

    #[test]
    fn the_term_is_trimmed_before_it_is_cut() {
        let padded = format!("{}Iron", " ".repeat(98));
        assert_eq!(parse(&padded).map(|s| s.pattern), Some("%Iron%".to_owned()), "word kept");
    }

    #[test]
    fn long_terms_are_cut_not_rejected() {
        let search = parse(&"é".repeat(500)).unwrap();
        assert_eq!(
            search.pattern.chars().count(),
            MAX_TERM_CHARS + 2,
            "100 characters between the percent signs"
        );
        assert_eq!(
            parse(&format!("{}{}", "a".repeat(99), "%b")).unwrap().pattern.chars().count(),
            99 + 2 + 2,
            "cut after counting, escaping comes after"
        );
    }
}
