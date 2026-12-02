//! The auction data source boundary. The Blizzard client implements it; the
//! scanner depends only on this trait.

use std::str::FromStr;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use time::OffsetDateTime;

use crate::ids::HouseId;
use crate::listing::Listing;
use crate::text_set::{UnknownText, member};

/// Which auction endpoint of a house a snapshot comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum SnapshotKind {
    /// The item auctions.
    Items,
    /// The commodity auctions.
    Commodities,
}

impl SnapshotKind {
    /// Both endpoints, in the order they are checked.
    pub const ALL: [Self; 2] = [Self::Items, Self::Commodities];

    /// The stored and wire text.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Items => "items",
            Self::Commodities => "commodities",
        }
    }
}

impl FromStr for SnapshotKind {
    type Err = UnknownText;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        member("snapshot kind", &Self::ALL, Self::as_str, text)
    }
}

/// An auction house (market) of the installation's ruleset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct House {
    pub id: HouseId,
    pub name: String,
}

/// Result of asking for a snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Snapshot {
    /// Nothing changed since the `since` instant that was passed in.
    NotModified,
    /// A new snapshot. `skipped` counts auctions that could not be parsed.
    Fresh { modified_at: OffsetDateTime, listings: Vec<Listing>, skipped: u32 },
}

/// Failure at the source boundary.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SourceError {
    #[error("http error: {0}")]
    Http(String),
    #[error("unexpected status {0}")]
    Status(u16),
    #[error("decode error: {0}")]
    Decode(String),
    #[error("authentication failed")]
    Auth,
}

impl SourceError {
    /// Whether the service itself is unavailable or throttling: a connection or timeout
    /// failure, HTTP 408, 429 or a 5xx status. Any other failure (a body that does not decode, another
    /// 4xx, an authentication failure) belongs to the one request and says nothing about the
    /// service, so a caller that backs off from a struggling service must not count it.
    #[must_use]
    pub const fn is_throttling(&self) -> bool {
        match self {
            Self::Http(_) => true,
            Self::Status(code) => *code == 408 || *code == 429 || (*code >= 500 && *code <= 599),
            Self::Decode(_) | Self::Auth => false,
        }
    }
}

#[async_trait]
pub trait AuctionSource: Send + Sync {
    /// The auction houses of the configured ruleset.
    async fn houses(&self) -> Result<Vec<House>, SourceError>;

    /// The current snapshot of one house, or [`Snapshot::NotModified`] when it
    /// is unchanged since `since`.
    async fn snapshot(
        &self,
        house: HouseId,
        kind: SnapshotKind,
        since: Option<OffsetDateTime>,
    ) -> Result<Snapshot, SourceError>;
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_errors_of_an_unavailable_or_throttling_service_count_as_throttling() {
        use super::SourceError::{Auth, Decode, Http, Status};
        for throttling in [
            Http("timeout".to_owned()),
            Status(408),
            Status(429),
            Status(500),
            Status(503),
            Status(599),
        ] {
            assert!(throttling.is_throttling(), "{throttling} throttles");
        }
        for specific in [
            Status(400),
            Status(403),
            Status(404),
            Status(499),
            Status(600),
            Decode("x".to_owned()),
            Auth,
        ] {
            assert!(!specific.is_throttling(), "{specific} is about one request");
        }
    }

    use std::future::Future;
    use std::task::{Context, Poll, Waker};

    use super::*;
    use crate::{AuctionId, Copper, ItemId, Listing, TimeLeft, Variant};

    #[derive(Debug)]
    struct Fake;

    #[async_trait::async_trait]
    impl AuctionSource for Fake {
        async fn houses(&self) -> Result<Vec<House>, SourceError> {
            Ok(vec![House { id: HouseId(2), name: "Normal".to_owned() }])
        }
        async fn snapshot(
            &self,
            _house: HouseId,
            _kind: SnapshotKind,
            since: Option<OffsetDateTime>,
        ) -> Result<Snapshot, SourceError> {
            match since {
                Some(_) => Ok(Snapshot::NotModified),
                None => Err(SourceError::Auth),
            }
        }
    }

    /// Poll a future that never awaits anything pending.
    fn ready<T>(fut: impl Future<Output = T>) -> T {
        let mut fut = std::pin::pin!(fut);
        let mut cx = Context::from_waker(Waker::noop());
        match fut.as_mut().poll(&mut cx) {
            Poll::Ready(v) => v,
            Poll::Pending => panic!("future was pending"),
        }
    }

    #[test]
    fn trait_is_object_safe_and_callable() {
        let src: Box<dyn AuctionSource> = Box::new(Fake);
        let houses = ready(src.houses()).unwrap();
        assert_eq!(houses.len(), 1, "one house");
        let t = time::macros::datetime!(2026-11-30 12:00:00 UTC);
        assert_eq!(
            ready(src.snapshot(HouseId(2), SnapshotKind::Items, Some(t))).unwrap(),
            Snapshot::NotModified,
            "since given"
        );
        assert_eq!(
            ready(src.snapshot(HouseId(2), SnapshotKind::Items, None)).unwrap_err(),
            SourceError::Auth,
            "error passes through"
        );
    }

    #[test]
    fn fresh_snapshot_carries_listings_and_skipped() {
        let l = Listing {
            auction_id: AuctionId(1),
            item_id: ItemId(2),
            variant: Variant::none(),
            quantity: 3,
            unit_price: Copper(4),
            bid: None,
            time_left: TimeLeft::Long,
        };
        let s = Snapshot::Fresh {
            modified_at: time::macros::datetime!(2026-11-30 12:00:00 UTC),
            listings: vec![l.clone()],
            skipped: 5,
        };
        assert!(
            matches!(s, Snapshot::Fresh { skipped: 5, ref listings, .. } if listings == &[l]),
            "fields kept"
        );
    }

    #[test]
    fn source_error_messages() {
        assert_eq!(SourceError::Http("boom".to_owned()).to_string(), "http error: boom", "http");
        assert_eq!(SourceError::Status(503).to_string(), "unexpected status 503", "status");
        assert_eq!(
            SourceError::Decode("bad".to_owned()).to_string(),
            "decode error: bad",
            "decode"
        );
        assert_eq!(SourceError::Auth.to_string(), "authentication failed", "auth");
    }
}
