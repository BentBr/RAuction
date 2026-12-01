//! One check of one endpoint (a house and a snapshot kind) and one pass over all of them.

#![expect(
    clippy::redundant_pub_crate,
    reason = "the unreachable_pub lint forbids a bare pub here, so pub(crate) is the only fit"
)]

use rauction_domain::{
    AuctionSource, Clock, HouseId, NOT_MODIFIED_WITHOUT_SNAPSHOT, STORAGE_FAILURE_PREFIX, Snapshot,
    SnapshotKind, SourceError,
};
use rauction_persistence::{Db, MarketRow, ScanResult, markets, record_failure, store_snapshot};
use time::OffsetDateTime;
use tracing::{error, info, warn};

use crate::error::ScannerError;

/// Both snapshot kinds, in scan order.
pub(crate) const KINDS: [SnapshotKind; 2] = [SnapshotKind::Items, SnapshotKind::Commodities];

/// One thing to check: the item auctions or the commodity auctions of a house.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Endpoint {
    pub house: HouseId,
    pub kind: SnapshotKind,
}

/// What a check of one endpoint came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Stored,
    /// Not modified, already stored, or older than what is stored.
    Unchanged,
    Rejected,
    Failed,
}

/// A check's outcome and the newest source time known for the endpoint
/// afterwards. A rejected snapshot counts: it is remembered so that it is not
/// downloaded again while it stays the current one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Checked {
    pub outcome: Outcome,
    pub seen: Option<OffsetDateTime>,
}

/// Counts of the outcomes of a set of checks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScanReport {
    pub stored: u32,
    pub unchanged: u32,
    pub failed: u32,
    pub rejected: u32,
}

impl ScanReport {
    pub const fn count(&mut self, outcome: Outcome) {
        let slot = match outcome {
            Outcome::Stored => &mut self.stored,
            Outcome::Unchanged => &mut self.unchanged,
            Outcome::Failed => &mut self.failed,
            Outcome::Rejected => &mut self.rejected,
        };
        *slot = slot.saturating_add(1);
    }
}

/// The stored `Last-Modified` of one endpoint.
#[must_use]
pub(crate) const fn modified_at(row: &MarketRow, kind: SnapshotKind) -> Option<OffsetDateTime> {
    match kind {
        SnapshotKind::Items => row.items_modified_at,
        SnapshotKind::Commodities => row.commodities_modified_at,
    }
}

/// Ask the source for `endpoint` and write the answer.
///
/// `since` goes out as `If-Modified-Since`. Every failure is recorded and
/// returned as [`Outcome::Failed`]; nothing here stops the caller from going on
/// with the next endpoint.
pub async fn check_endpoint(
    db: &Db,
    source: &dyn AuctionSource,
    clock: &dyn Clock,
    endpoint: Endpoint,
    since: Option<OffsetDateTime>,
) -> Checked {
    let started_at = clock.now();
    let Endpoint { house, kind } = endpoint;
    let unchanged = |outcome| Checked { outcome, seen: since };
    match source.snapshot(house, kind, since).await {
        Ok(Snapshot::NotModified) if since.is_some() => {
            touch(db, endpoint, started_at, since).await
        }
        Ok(Snapshot::NotModified) => {
            record(db, endpoint, started_at, NOT_MODIFIED_WITHOUT_SNAPSHOT, since).await
        }
        Ok(Snapshot::Fresh { modified_at, listings, skipped }) => {
            let seen = Some(since.map_or(modified_at, |s| s.max(modified_at)));
            let stored =
                store_snapshot(db, house, kind, started_at, modified_at, &listings, skipped).await;
            match stored {
                Ok(ScanResult::Stored { sold_est, unknown, .. }) => {
                    info!(
                        %house, kind = kind.as_str(), listings = listings.len(), skipped,
                        sold_est, unknown, "stored snapshot"
                    );
                    Checked { outcome: Outcome::Stored, seen }
                }
                Ok(ScanResult::Duplicate | ScanResult::Stale) => {
                    touch(db, endpoint, started_at, seen).await
                }
                Ok(ScanResult::Rejected { previous, got }) => {
                    warn!(%house, kind = kind.as_str(), previous, got, "rejected a much smaller snapshot");
                    let touched = touch(db, endpoint, started_at, seen).await;
                    Checked { outcome: Outcome::Rejected, seen: touched.seen }
                }
                Err(e) => {
                    let message = format!("{STORAGE_FAILURE_PREFIX} {e}");
                    record(db, endpoint, started_at, &message, since).await
                }
            }
        }
        Err(e) => {
            log_source_error(endpoint, &e);
            let checked = record(db, endpoint, started_at, &e.to_string(), since).await;
            unchanged(checked.outcome)
        }
    }
}

fn log_source_error(endpoint: Endpoint, e: &SourceError) {
    let (house, kind) = (endpoint.house, endpoint.kind.as_str());
    match e {
        SourceError::Auth => error!(%house, kind, "Blizzard rejected our credentials"),
        SourceError::Http(_) | SourceError::Status(_) | SourceError::Decode(_) => {
            warn!(%house, kind, error = %e, "could not fetch the snapshot");
        }
    }
}

/// Set the endpoint's checked time. A database failure turns into a failure.
async fn touch(
    db: &Db,
    endpoint: Endpoint,
    at: OffsetDateTime,
    seen: Option<OffsetDateTime>,
) -> Checked {
    match markets::touch_checked(db, endpoint.house, endpoint.kind, at).await {
        Ok(()) => Checked { outcome: Outcome::Unchanged, seen },
        Err(e) => {
            error!(house = %endpoint.house, error = %e, "could not set the checked time");
            Checked { outcome: Outcome::Failed, seen }
        }
    }
}

/// Write a `failed` scan row and report the failure.
async fn record(
    db: &Db,
    endpoint: Endpoint,
    started_at: OffsetDateTime,
    message: &str,
    seen: Option<OffsetDateTime>,
) -> Checked {
    if let Err(e) = record_failure(db, endpoint.house, endpoint.kind, started_at, message).await {
        error!(house = %endpoint.house, error = %e, "could not record the failed scan");
    }
    Checked { outcome: Outcome::Failed, seen }
}

/// Fetch the house index and upsert it into `markets`.
///
/// # Errors
/// The source or the database failing.
pub(crate) async fn refresh_houses(
    db: &Db,
    source: &dyn AuctionSource,
) -> Result<Vec<HouseId>, ScannerError> {
    let houses = source.houses().await?;
    markets::upsert(db, &houses).await?;
    Ok(houses.into_iter().map(|h| h.id).collect())
}

/// The houses to scan and whether they come from a fresh index.
#[derive(Debug)]
pub(crate) struct Houses {
    pub(crate) ids: Vec<HouseId>,
    /// False when the index could not be fetched and the stored markets stand in.
    pub(crate) refreshed: bool,
}

/// The houses to scan: the index when it can be fetched, otherwise the stored markets.
pub(crate) async fn known_houses(db: &Db, source: &dyn AuctionSource) -> Houses {
    match refresh_houses(db, source).await {
        Ok(ids) => Houses { ids, refreshed: true },
        Err(e) => {
            warn!(error = %e, "could not refresh the house index, using the stored markets");
            let ids = match markets::list(db).await {
                Ok(rows) => rows.into_iter().map(|r| r.house_id).collect(),
                Err(list_error) => {
                    error!(error = %list_error, "could not read the stored markets");
                    Vec::new()
                }
            };
            Houses { ids, refreshed: false }
        }
    }
}

/// Check every endpoint of every house once, house by house and kind by kind.
pub async fn scan_once(db: &Db, source: &dyn AuctionSource, clock: &dyn Clock) -> ScanReport {
    let houses = known_houses(db, source).await.ids;
    let rows = match markets::list(db).await {
        Ok(rows) => rows,
        Err(e) => {
            error!(error = %e, "could not read the stored markets");
            return ScanReport { failed: 1, ..ScanReport::default() };
        }
    };
    let mut report = ScanReport::default();
    for house in houses {
        for kind in KINDS {
            let since =
                rows.iter().find(|r| r.house_id == house).and_then(|r| modified_at(r, kind));
            let checked = check_endpoint(db, source, clock, Endpoint { house, kind }, since).await;
            report.count(checked.outcome);
        }
    }
    report
}
