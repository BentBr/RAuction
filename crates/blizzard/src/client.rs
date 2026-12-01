//! The client type, its configuration and the authenticated GET.

#![expect(
    clippy::redundant_pub_crate,
    reason = "the unreachable_pub lint forbids a bare pub here, so pub(crate) is the only fit"
)]

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use rauction_domain::{Clock, NameSource, SourceError};
use reqwest::header::IF_MODIFIED_SINCE;
use reqwest::{Client, Response, StatusCode};
use time::macros::format_description;
use time::{OffsetDateTime, PrimitiveDateTime, UtcOffset};

use crate::token::TokenCache;

/// Snapshots are tens of MB; generous, but bounded.
const REQUEST_TIMEOUT: Duration = Duration::from_mins(2);

/// HTTP-date as sent in `Last-Modified` / `If-Modified-Since`.
const HTTP_DATE: &[time::format_description::BorrowedFormatItem<'static>] = format_description!(
    "[weekday repr:short], [day] [month repr:short] [year] [hour]:[minute]:[second] GMT"
);

/// The same date as Blizzard sends it, with the day not zero padded (`Tue, 1 Dec 2026 ...`).
/// Only for parsing: a padded day parses too.
const HTTP_DATE_UNPADDED: &[time::format_description::BorrowedFormatItem<'static>] = format_description!(
    "[weekday repr:short], [day padding:none] [month repr:short] [year] [hour]:[minute]:[second] GMT"
);

/// Connection settings. Plain data owned by this crate; the scanner maps its
/// settings onto it.
#[derive(Clone)]
pub struct BlizzardConfig {
    pub client_id: String,
    pub client_secret: String,
    /// Base URL of the OAuth server; the token is requested at `{oauth_url}/token`.
    pub oauth_url: String,
    pub api_url: String,
    pub namespace_dynamic: String,
    pub namespace_static: String,
    /// Static namespace asked for an item the main one has no record of; empty
    /// disables the fallback.
    pub namespace_item_fallback: String,
    pub locale: String,
    pub ruleset_id: i32,
}

impl fmt::Debug for BlizzardConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BlizzardConfig")
            .field("client_id", &self.client_id)
            .field("client_secret", &"***")
            .field("oauth_url", &self.oauth_url)
            .field("api_url", &self.api_url)
            .field("namespace_dynamic", &self.namespace_dynamic)
            .field("namespace_static", &self.namespace_static)
            .field("namespace_item_fallback", &self.namespace_item_fallback)
            .field("locale", &self.locale)
            .field("ruleset_id", &self.ruleset_id)
            .finish()
    }
}

/// The Blizzard Game Data API client.
#[derive(Debug)]
pub struct BlizzardClient {
    http: Client,
    cfg: BlizzardConfig,
    tokens: TokenCache,
}

impl BlizzardClient {
    /// Build the client. The clock decides when the cached token expires.
    ///
    /// # Errors
    /// [`SourceError::Http`] when the HTTP client cannot be constructed.
    pub fn new(cfg: BlizzardConfig, clock: Arc<dyn Clock>) -> Result<Self, SourceError> {
        let http =
            Client::builder().gzip(true).timeout(REQUEST_TIMEOUT).build().map_err(http_error)?;
        Ok(Self { http, cfg, tokens: TokenCache::new(clock) })
    }

    /// `/data/wow/ruleset/{id}/auctions` plus `suffix` (the house index needs a trailing slash).
    pub(crate) fn auctions_path(&self, suffix: &str) -> String {
        format!("/data/wow/ruleset/{}/auctions{suffix}", self.cfg.ruleset_id)
    }

    /// The configured locale (`en_US`, `de_DE`, ...).
    pub(crate) fn locale(&self) -> &str {
        &self.cfg.locale
    }

    /// GET a dynamic-namespace route with the bearer token. A 401 fetches a new
    /// token and retries once; a second 401 is [`SourceError::Auth`]. No other retries.
    pub(crate) async fn get(
        &self,
        path: &str,
        since: Option<OffsetDateTime>,
    ) -> Result<Response, SourceError> {
        self.get_in(&self.cfg.namespace_dynamic, path, &[], since).await
    }

    /// GET a static-namespace route (`query` is added next to the namespace), with
    /// the same token and 401 handling as [`Self::get`].
    pub(crate) async fn get_static(
        &self,
        path: &str,
        query: &[(&str, &str)],
    ) -> Result<Response, SourceError> {
        self.get_in(&self.cfg.namespace_static, path, query, None).await
    }

    /// The static namespaces that may know an item, main first, each with the
    /// source its answer counts as.
    pub(crate) fn item_namespaces(&self) -> impl Iterator<Item = (NameSource, &str)> {
        let fallback = Some(self.cfg.namespace_item_fallback.as_str())
            .filter(|ns| !ns.is_empty())
            .map(|ns| (NameSource::Fallback, ns));
        std::iter::once((NameSource::Catalogue, self.cfg.namespace_static.as_str())).chain(fallback)
    }

    /// GET a route in an explicit static namespace, with the same token and 401
    /// handling as [`Self::get_static`].
    pub(crate) async fn get_in_namespace(
        &self,
        namespace: &str,
        path: &str,
        query: &[(&str, &str)],
    ) -> Result<Response, SourceError> {
        self.get_in(namespace, path, query, None).await
    }

    async fn get_in(
        &self,
        namespace: &str,
        path: &str,
        query: &[(&str, &str)],
        since: Option<OffsetDateTime>,
    ) -> Result<Response, SourceError> {
        let request = Request { namespace, path, query, since };
        let first = self.send(&request, false).await?;
        if first.status() != StatusCode::UNAUTHORIZED {
            return Ok(first);
        }
        let second = self.send(&request, true).await?;
        if second.status() == StatusCode::UNAUTHORIZED {
            return Err(SourceError::Auth);
        }
        Ok(second)
    }

    async fn send(
        &self,
        request: &Request<'_>,
        force_new_token: bool,
    ) -> Result<Response, SourceError> {
        let token = if force_new_token {
            self.tokens.refresh(&self.http, &self.cfg).await?
        } else {
            self.tokens.current(&self.http, &self.cfg).await?
        };
        let url = format!("{}{}", self.cfg.api_url.trim_end_matches('/'), request.path);
        let mut builder = self
            .http
            .get(url)
            .query(&[("namespace", request.namespace)])
            .query(request.query)
            .bearer_auth(token.expose());
        if let Some(since) = request.since {
            builder = builder.header(IF_MODIFIED_SINCE, format_http_date(since)?);
        }
        builder.send().await.map_err(http_error)
    }
}

/// One GET: where, in which namespace, with which extra query and `If-Modified-Since`.
struct Request<'a> {
    namespace: &'a str,
    path: &'a str,
    query: &'a [(&'a str, &'a str)],
    since: Option<OffsetDateTime>,
}

/// Map a transport error without its URL; the message never holds credentials.
pub(crate) fn http_error(err: reqwest::Error) -> SourceError {
    SourceError::Http(err.without_url().to_string())
}

/// `Mon, 30 Nov 2026 19:23:05 GMT`.
pub(crate) fn format_http_date(at: OffsetDateTime) -> Result<String, SourceError> {
    at.to_offset(UtcOffset::UTC)
        .format(HTTP_DATE)
        .map_err(|e| SourceError::Decode(format!("cannot format If-Modified-Since: {e}")))
}

/// Parse an HTTP-date such as `Mon, 30 Nov 2026 19:23:05 GMT`.
pub(crate) fn parse_http_date(text: &str) -> Result<OffsetDateTime, SourceError> {
    PrimitiveDateTime::parse(text, HTTP_DATE_UNPADDED)
        .map(PrimitiveDateTime::assume_utc)
        .map_err(|e| SourceError::Decode(format!("bad Last-Modified {text:?}: {e}")))
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;

    #[test]
    fn a_zero_padded_day_still_parses() {
        let parsed = parse_http_date("Tue, 01 Dec 2026 01:21:46 GMT").unwrap();
        assert_eq!(parsed, datetime!(2026-12-01 01:21:46 UTC), "the standard form");
        let two_digits = parse_http_date("Mon, 30 Nov 2026 19:23:05 GMT").unwrap();
        assert_eq!(two_digits, datetime!(2026-11-30 19:23:05 UTC), "a two digit day");
    }

    #[test]
    fn a_single_digit_day_without_zero_padding_parses() {
        let parsed = parse_http_date("Tue, 1 Dec 2026 01:21:46 GMT").unwrap();
        assert_eq!(parsed, datetime!(2026-12-01 01:21:46 UTC), "Blizzard sends the day unpadded");
        assert_eq!(
            format_http_date(parsed).unwrap(),
            "Tue, 01 Dec 2026 01:21:46 GMT",
            "we send the standard two digits"
        );
    }

    #[test]
    fn http_date_round_trips_the_exact_blizzard_string() {
        let text = "Mon, 30 Nov 2026 19:23:05 GMT";
        let parsed = parse_http_date(text).unwrap();
        assert_eq!(parsed, datetime!(2026-11-30 19:23:05 UTC), "parsed");
        assert_eq!(format_http_date(parsed).unwrap(), text, "formatted back identically");
    }

    #[test]
    fn http_date_formats_non_utc_offsets_as_utc() {
        let local = datetime!(2026-11-30 20:23:05 +1);
        assert_eq!(format_http_date(local).unwrap(), "Mon, 30 Nov 2026 19:23:05 GMT", "utc");
    }

    #[test]
    fn garbage_is_a_decode_error() {
        assert!(matches!(parse_http_date("yesterday"), Err(SourceError::Decode(_))), "decode");
    }
}
