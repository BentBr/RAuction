//! One check of one endpoint (a house and a snapshot kind) and one pass over all of them.

#![expect(
    clippy::redundant_pub_crate,
    reason = "the unreachable_pub lint forbids a bare pub here, so pub(crate) is the only fit"
)]

use std::sync::Arc;

use rauction_domain::{
    AuctionSource, Clock, House, HouseAssignment, HouseId, HouseSet, NOT_MODIFIED_WITHOUT_SNAPSHOT,
    STORAGE_FAILURE_PREFIX, Snapshot, SnapshotKind, SourceError, assignments,
};
use rauction_persistence::{
    Db, MarketRow, ScanResult, StoreOptions, markets, record_failure, store_snapshot_with,
};
use time::OffsetDateTime;
use tracing::{debug, error, warn};

use crate::error::ScannerError;
use crate::store::{StoreSetup, log_stored};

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
/// `since` goes out as `If-Modified-Since`; `store` says how a fresh snapshot is written. Every
/// failure is recorded and returned as [`Outcome::Failed`]; nothing here stops the caller from
/// going on with the next endpoint.
pub async fn check_endpoint(
    db: &Db,
    source: &dyn AuctionSource,
    clock: &dyn Clock,
    endpoint: Endpoint,
    since: Option<OffsetDateTime>,
    store: &StoreSetup,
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
            let stats_since = store
                .stats_days
                .and_then(|days| started_at.checked_sub(time::Duration::days(i64::from(days))));
            let options = StoreOptions { skipped, stats_since, timer: Arc::clone(&store.timer) };
            let stored =
                store_snapshot_with(db, house, kind, started_at, modified_at, &listings, &options)
                    .await;
            match stored {
                Ok(stored @ ScanResult::Stored { .. }) => {
                    log_stored(endpoint, listings.len(), skipped, &stored);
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
        // A house that never published answers 404 for its snapshots: nothing to store and no
        // fault, so only the checked time moves and no scan row is written.
        Err(SourceError::Status(404)) if since.is_none() => {
            debug!(%house, kind = kind.as_str(), "no snapshot published yet");
            touch(db, endpoint, started_at, None).await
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

/// The houses of Blizzard's index sorted by what the configuration names.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct IndexSplit {
    /// The configured houses the index lists, in configuration order.
    pub(crate) scanned: Vec<House>,
    /// Houses the index lists that no set names: not scanned.
    pub(crate) unconfigured: Vec<HouseId>,
    /// Configured houses the index does not list: skipped.
    pub(crate) missing: Vec<HouseId>,
}

/// Sort the `index` against the configured `assigned` houses.
pub(crate) fn split_index(index: &[House], assigned: &[HouseAssignment]) -> IndexSplit {
    let mut split = IndexSplit::default();
    for assignment in assigned {
        match index.iter().find(|h| h.id == assignment.house) {
            Some(house) => split.scanned.push(house.clone()),
            None => split.missing.push(assignment.house),
        }
    }
    split.unconfigured =
        index.iter().filter(|h| !assigned.iter().any(|a| a.house == h.id)).map(|h| h.id).collect();
    split
}

/// Fetch the house index, store the configured houses it lists and give them their ruleset and
/// faction (houses no set names lose theirs).
///
/// # Errors
/// The source or the database failing.
pub(crate) async fn refresh_houses(
    db: &Db,
    source: &dyn AuctionSource,
    sets: &[HouseSet],
) -> Result<IndexSplit, ScannerError> {
    let assigned = assignments(sets);
    let split = split_index(&source.houses().await?, &assigned);
    markets::upsert(db, &split.scanned).await?;
    markets::assign_sets(db, &assigned).await?;
    Ok(split)
}

/// The houses to scan and whether they come from a fresh index.
#[derive(Debug)]
pub(crate) struct Houses {
    pub(crate) ids: Vec<HouseId>,
    /// False when the index could not be fetched and the stored markets stand in.
    pub(crate) refreshed: bool,
    /// Houses of a fresh index that no set names.
    pub(crate) unconfigured: Vec<HouseId>,
}

/// The houses to scan, in configuration order: the configured houses of the index when it can be
/// fetched, otherwise the stored markets the configuration names.
pub(crate) async fn known_houses(db: &Db, source: &dyn AuctionSource, sets: &[HouseSet]) -> Houses {
    match refresh_houses(db, source, sets).await {
        Ok(split) => {
            for house in &split.missing {
                warn!(%house, "a configured house is not in the house index, skipping it");
            }
            Houses {
                ids: split.scanned.into_iter().map(|h| h.id).collect(),
                refreshed: true,
                unconfigured: split.unconfigured,
            }
        }
        Err(e) => {
            warn!(error = %e, "could not refresh the house index, using the stored markets");
            let assigned = assignments(sets);
            if let Err(assign_error) = markets::assign_sets(db, &assigned).await {
                error!(error = %assign_error, "could not set the ruleset and faction of the markets");
            }
            let ids = match markets::list(db).await {
                Ok(rows) => assigned
                    .iter()
                    .map(|a| a.house)
                    .filter(|house| rows.iter().any(|r| r.house_id == *house))
                    .collect(),
                Err(list_error) => {
                    error!(error = %list_error, "could not read the stored markets");
                    Vec::new()
                }
            };
            Houses { ids, refreshed: false, unconfigured: Vec::new() }
        }
    }
}

/// Check every endpoint of every house once, house by house and kind by kind.
pub async fn scan_once(
    db: &Db,
    source: &dyn AuctionSource,
    clock: &dyn Clock,
    sets: &[HouseSet],
) -> ScanReport {
    let houses = known_houses(db, source, sets).await.ids;
    let rows = match markets::list(db).await {
        Ok(rows) => rows,
        Err(e) => {
            error!(error = %e, "could not read the stored markets");
            return ScanReport { failed: 1, ..ScanReport::default() };
        }
    };
    let mut report = ScanReport::default();
    let store = StoreSetup::default();
    for house in houses {
        for kind in KINDS {
            let since =
                rows.iter().find(|r| r.house_id == house).and_then(|r| modified_at(r, kind));
            let endpoint = Endpoint { house, kind };
            let checked = check_endpoint(db, source, clock, endpoint, since, &store).await;
            report.count(checked.outcome);
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use rauction_domain::HouseSet;

    use super::*;

    fn index(ids: &[i32]) -> Vec<House> {
        ids.iter().map(|id| House { id: HouseId(*id), name: format!("House {id}") }).collect()
    }

    #[test]
    fn the_index_splits_into_scanned_unconfigured_and_missing_houses() {
        let assigned = assignments(&[HouseSet::new("pvp", 110, 113, 116)]);

        let split = split_index(&index(&[112, 116, 110, 115]), &assigned);

        let scanned: Vec<i32> = split.scanned.iter().map(|h| h.id.0).collect();
        assert_eq!(scanned, vec![110, 116], "configured and listed, in configuration order");
        assert_eq!(split.missing, vec![HouseId(113)], "configured but not listed");
        assert_eq!(split.unconfigured, vec![HouseId(112), HouseId(115)], "listed but not named");
    }

    #[test]
    fn an_empty_configuration_scans_nothing_and_an_empty_index_misses_everything() {
        assert!(split_index(&index(&[110]), &[]).scanned.is_empty(), "nothing configured");
        let assigned = assignments(&[HouseSet::new("pvp", 1, 2, 3)]);
        let split = split_index(&[], &assigned);
        assert_eq!(split.missing.len(), 3, "all three are missing");
        assert!(split.unconfigured.is_empty(), "nothing unconfigured");
    }
}
