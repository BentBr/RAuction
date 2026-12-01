//! Query strings: parsed, range-checked and turned into domain values before a
//! handler runs, so a malformed value is always a 400 that names the parameter.

mod deals;
mod items;
mod rulesets;
mod series;

use std::future::{Ready, ready};

use actix_web::dev::Payload;
use actix_web::{FromRequest, HttpRequest, web};
pub use deals::{DealsQuery, DealsRequest};
pub use items::{ItemsQuery, ItemsRequest, SortColumn};
use rauction_domain::views::{MAX_PAGE_SIZE, Page};
pub use rulesets::{
    RulesetDealsQuery, RulesetDealsRequest, RulesetItemsQuery, RulesetItemsRequest,
    RulesetSortColumn,
};
use serde::de::DeserializeOwned;
pub use series::{HistoryQuery, HistoryRequest, ListingsQuery, ListingsRequest, RangeParam};

use crate::error::ApiError;

/// Rows per page when `size` is not given.
pub const DEFAULT_PAGE_SIZE: u32 = 50;
/// Longest text value (search, quality, variant) in characters.
pub const MAX_TEXT_CHARS: usize = 200;
/// Longest raw query string in bytes; far above any valid request.
const MAX_QUERY_BYTES: usize = 4096;

/// A query struct that checks itself.
pub trait QueryParams: DeserializeOwned {
    /// The checked request handlers work with.
    type Request;

    /// # Errors
    /// [`ApiError::Invalid`] naming the offending parameter.
    fn validate(self) -> Result<Self::Request, ApiError>;
}

/// Extractor: the validated request of query struct `Q`.
#[derive(Debug)]
pub struct Checked<Q: QueryParams>(pub Q::Request);

impl<Q: QueryParams> FromRequest for Checked<Q> {
    type Error = ApiError;
    type Future = Ready<Result<Self, ApiError>>;

    fn from_request(req: &HttpRequest, _payload: &mut Payload) -> Self::Future {
        ready(parse::<Q>(req.query_string()).and_then(Q::validate).map(Self))
    }
}

fn parse<Q: QueryParams>(query: &str) -> Result<Q, ApiError> {
    if query.len() > MAX_QUERY_BYTES {
        return Err(ApiError::invalid("query", "the query string is too long"));
    }
    web::Query::<Q>::from_query(query).map(web::Query::into_inner).map_err(|e| {
        offender::<Q>(query).unwrap_or_else(|| ApiError::invalid("query", e.to_string()))
    })
}

/// The error of the first `name=value` pair that does not parse on its own, so the
/// 400 names the parameter (the parser's own message does not).
fn offender<Q: QueryParams>(query: &str) -> Option<ApiError> {
    query.split('&').filter(|pair| !pair.is_empty()).find_map(|pair| {
        let error = web::Query::<Q>::from_query(pair).err()?;
        let name = pair.split_once('=').map_or(pair, |(name, _)| name);
        let plain = !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '_');
        Some(ApiError::invalid(if plain { name } else { "query" }, error.to_string()))
    })
}

/// `page` counts from 1; `size` is 1 to 100.
fn page(page: Option<u32>, size: Option<u32>) -> Result<Page, ApiError> {
    let page = page.unwrap_or(1);
    if page < 1 {
        return Err(ApiError::invalid("page", "must be at least 1"));
    }
    let size = size.unwrap_or(DEFAULT_PAGE_SIZE);
    if !(1..=MAX_PAGE_SIZE).contains(&size) {
        return Err(ApiError::invalid("size", format!("must be between 1 and {MAX_PAGE_SIZE}")));
    }
    Ok(Page { page, size })
}

/// Query string of the plain paged lists: `page` and `size` only.
#[derive(Debug, serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PageQuery {
    /// Page, counting from 1 (default 1).
    #[param(minimum = 1, default = 1)]
    pub page: Option<u32>,
    /// Rows per page, 1 to 100 (default 50).
    #[param(minimum = 1, maximum = 100, default = 50)]
    pub size: Option<u32>,
}

impl QueryParams for PageQuery {
    type Request = Page;

    fn validate(self) -> Result<Page, ApiError> {
        page(self.page, self.size)
    }
}

/// A text value of at most [`MAX_TEXT_CHARS`] characters without control characters
/// (the database cannot store a NUL byte, and the others have no place in a name or key).
fn text(name: &str, value: Option<String>) -> Result<Option<String>, ApiError> {
    match value {
        Some(v) if v.chars().count() > MAX_TEXT_CHARS => {
            Err(ApiError::invalid(name, format!("must be at most {MAX_TEXT_CHARS} characters")))
        }
        Some(v) if v.chars().any(char::is_control) => {
            Err(ApiError::invalid(name, "must not contain control characters"))
        }
        other => Ok(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_defaults_and_bounds() {
        assert_eq!(page(None, None).unwrap(), Page { page: 1, size: 50 }, "defaults");
        assert_eq!(page(Some(3), Some(100)).unwrap(), Page { page: 3, size: 100 }, "maximum");
        for (p, s, param) in
            [(Some(0), None, "page"), (None, Some(0), "size"), (None, Some(101), "size")]
        {
            let error = page(p, s).unwrap_err();
            assert!(
                matches!(&error, ApiError::Invalid { param: got, .. } if got == param),
                "{error}"
            );
        }
    }

    #[derive(Debug, serde::Deserialize)]
    struct Probe {
        n: Option<u8>,
        flag: Option<bool>,
        mode: Option<Mode>,
    }

    #[derive(Debug, serde::Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum Mode {
        Fast,
    }

    impl QueryParams for Probe {
        type Request = Self;

        fn validate(self) -> Result<Self, ApiError> {
            Ok(self)
        }
    }

    #[test]
    fn a_value_that_does_not_parse_names_its_parameter() {
        for (query, param) in [
            ("n=300", "n"),
            ("flag=maybe", "flag"),
            ("mode=bogus", "mode"),
            ("n=1&mode=zz", "mode"),
        ] {
            let error = parse::<Probe>(query).unwrap_err();
            assert!(
                matches!(&error, ApiError::Invalid { param: got, .. } if got == param),
                "{query}: {error}"
            );
        }
        let odd = parse::<Probe>("N%00=1&n=x").unwrap_err();
        assert!(matches!(&odd, ApiError::Invalid { param, .. } if param == "n"), "{odd}");
        let parsed = parse::<Probe>("n=7&flag=true&mode=fast").unwrap();
        assert_eq!(
            (parsed.n, parsed.flag, matches!(parsed.mode, Some(Mode::Fast))),
            (Some(7), Some(true), true)
        );
    }

    #[test]
    fn text_is_capped_in_characters_not_bytes() {
        let ok = "é".repeat(MAX_TEXT_CHARS);
        assert_eq!(text("search", Some(ok.clone())).unwrap(), Some(ok), "200 characters");
        assert!(text("search", Some("x".repeat(MAX_TEXT_CHARS + 1))).is_err(), "201 characters");
        assert_eq!(text("search", None).unwrap(), None, "absent");
        for bad in ["a\0b", "tab\there", "line\nbreak", "\u{7f}"] {
            assert!(text("variant", Some(bad.to_owned())).is_err(), "{bad:?}");
        }
        assert_eq!(text("search", Some("Item #3".to_owned())).unwrap().as_deref(), Some("Item #3"));
    }
}
