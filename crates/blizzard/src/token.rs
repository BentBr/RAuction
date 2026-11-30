//! OAuth client-credentials token with an expiry-aware cache.

#![expect(
    clippy::redundant_pub_crate,
    reason = "the unreachable_pub lint forbids a bare pub here, so pub(crate) is the only fit"
)]

use std::fmt;
use std::sync::Arc;

use rauction_domain::{Clock, SourceError};
use reqwest::{Client, StatusCode};
use serde::Deserialize;
use time::{Duration, OffsetDateTime};
use tokio::sync::Mutex;

use crate::client::{BlizzardConfig, http_error};

/// A token is replaced once fewer than this many seconds remain.
const REFRESH_MARGIN: Duration = Duration::minutes(5);

/// A bearer token. Deliberately has no `Display` and a redacting `Debug`.
#[derive(Clone)]
pub(crate) struct AccessToken(String);

impl AccessToken {
    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for AccessToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AccessToken(***)")
    }
}

#[derive(Debug, Clone)]
struct Cached {
    token: AccessToken,
    /// From this instant on the token is replaced (expiry minus the margin).
    refresh_at: OffsetDateTime,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    expires_in: i64,
}

/// The cached token behind a mutex, so concurrent callers share one fetch.
#[derive(Debug)]
pub(crate) struct TokenCache {
    clock: Arc<dyn Clock>,
    cached: Mutex<Option<Cached>>,
}

impl TokenCache {
    pub(crate) fn new(clock: Arc<dyn Clock>) -> Self {
        Self { clock, cached: Mutex::new(None) }
    }

    /// The cached token, fetching a new one when none is cached or it is due.
    #[expect(
        clippy::significant_drop_tightening,
        reason = "the lock is held across the fetch on purpose: concurrent callers share one token request"
    )]
    pub(crate) async fn current(
        &self,
        http: &Client,
        cfg: &BlizzardConfig,
    ) -> Result<AccessToken, SourceError> {
        let mut guard = self.cached.lock().await;
        if let Some(cached) = guard.as_ref().filter(|c| self.clock.now() < c.refresh_at) {
            return Ok(cached.token.clone());
        }
        self.store(&mut guard, http, cfg).await
    }

    /// Always fetch a new token (after a 401) and cache it.
    pub(crate) async fn refresh(
        &self,
        http: &Client,
        cfg: &BlizzardConfig,
    ) -> Result<AccessToken, SourceError> {
        self.store(&mut *self.cached.lock().await, http, cfg).await
    }

    /// Fetch and cache a token while the caller holds the lock, so concurrent
    /// callers wait for one request instead of starting their own.
    async fn store(
        &self,
        slot: &mut Option<Cached>,
        http: &Client,
        cfg: &BlizzardConfig,
    ) -> Result<AccessToken, SourceError> {
        let fresh = self.fetch(http, cfg).await?;
        let token = fresh.token.clone();
        *slot = Some(fresh);
        Ok(token)
    }

    async fn fetch(&self, http: &Client, cfg: &BlizzardConfig) -> Result<Cached, SourceError> {
        let url = token_url(&cfg.oauth_url);
        let response = http
            .post(url)
            .basic_auth(&cfg.client_id, Some(&cfg.client_secret))
            .form(&[("grant_type", "client_credentials")])
            .send()
            .await
            .map_err(http_error)?;
        match response.status() {
            StatusCode::OK => {}
            StatusCode::BAD_REQUEST | StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
                return Err(SourceError::Auth);
            }
            other => return Err(SourceError::Status(other.as_u16())),
        }
        let body = response.bytes().await.map_err(http_error)?;
        // The error text is fixed: a serde message could echo the token value.
        let parsed: TokenResponse = serde_json::from_slice(&body)
            .map_err(|_| SourceError::Decode("malformed token response".to_owned()))?;
        let refresh_at = Duration::seconds(parsed.expires_in)
            .checked_sub(REFRESH_MARGIN)
            .and_then(|lifetime| self.clock.now().checked_add(lifetime))
            .ok_or_else(|| SourceError::Decode("token expiry out of range".to_owned()))?;
        Ok(Cached { token: AccessToken(parsed.access_token), refresh_at })
    }
}

/// The token endpoint for a configured OAuth URL: the base URL gets `/token`
/// appended, a URL that already ends in `/token` is used as is.
fn token_url(oauth_url: &str) -> String {
    let base = oauth_url.trim_end_matches('/');
    if base.ends_with("/token") { base.to_owned() } else { format!("{base}/token") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_url_accepts_a_base_or_the_full_endpoint() {
        for given in [
            "https://oauth.battle.net",
            "https://oauth.battle.net/",
            "https://oauth.battle.net/token",
            "https://oauth.battle.net/token/",
        ] {
            assert_eq!(token_url(given), "https://oauth.battle.net/token", "{given}");
        }
    }

    #[test]
    fn access_token_debug_is_redacted() {
        let token = AccessToken("very-secret-token".to_owned());
        assert_eq!(format!("{token:?}"), "AccessToken(***)", "redacted");
        assert_eq!(token.expose(), "very-secret-token", "still usable");
    }
}
