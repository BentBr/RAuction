//! Writing a scan.
//!
//! One transaction per snapshot stores the listings, ends the ones that
//! vanished as sold (estimated) or unknown, and writes the per-item statistics
//! and daily rollup.

use rauction_domain::{HouseId, Listing, ScanId, SnapshotKind};
use sqlx::PgPool;
use time::OffsetDateTime;

use crate::error::PersistenceError;
use crate::scan_sql::rows::{self, History, NewScan, Status};
use crate::scan_sql::{Scope, close, stage, stats};

/// A previous snapshot with at least this many listings arms the size guard.
const GUARD_MIN_PREVIOUS: u32 = 1000;

/// What happened to a snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanResult {
    /// Stored. `sold_est` and `unknown` count the listings this snapshot ended.
    Stored { scan_id: ScanId, sold_est: u32, unknown: u32 },
    /// A snapshot with this `modified_at` is already stored; nothing was written.
    Duplicate,
    /// Older than the newest stored snapshot; nothing was written.
    Stale,
    /// Under half of the previous snapshot; only a `rejected` scan row was written.
    Rejected { previous: u32, got: u32 },
}

/// The size guard: `Some(previous)` when this snapshot must be rejected.
///
/// Armed when the newest `ok` scan had at least [`GUARD_MIN_PREVIOUS`] listings
/// and this snapshot has under half of them, or when this snapshot is empty and
/// the newest `ok` scan was not (a missing `auctions` key parses as zero
/// listings, so an empty snapshot can be a glitch for a house of any size). A rejected snapshot that is
/// already stored, with an older source time than this one, means a second
/// independent snapshot is also small: the shrink is real and the guard
/// stands down. The same snapshot offered again stays rejected.
fn shrink_rejected(history: &History, modified_at: OffsetDateTime, got: u32) -> Option<u32> {
    let ok = history.newest_ok?;
    let emptied = got == 0 && ok.listing_count > 0;
    let halved = ok.listing_count >= GUARD_MIN_PREVIOUS && got.saturating_mul(2) < ok.listing_count;
    let small = emptied || halved;
    let confirmed = history
        .newest_rejected
        .is_some_and(|rejected| rejected > ok.modified_at && rejected < modified_at);
    (small && !confirmed).then_some(ok.listing_count)
}

/// Store one snapshot of `kind` for `house` in a single transaction.
///
/// `modified_at` is the source's `Last-Modified`; every row of the snapshot is
/// stamped with it. `started_at` is when the scan began. `skipped` counts
/// auctions the caller could not parse. A repeated auction ID inside
/// `listings` keeps its last occurrence.
///
/// # Errors
/// [`PersistenceError::OutOfRange`] when a value does not fit its column,
/// [`PersistenceError::Sqlx`] on database failure. Either way nothing is written.
///
/// Every day counts as still inside the statistics retention (see [`store_snapshot_with`]).
pub async fn store_snapshot(
    pool: &PgPool,
    house: HouseId,
    kind: SnapshotKind,
    started_at: OffsetDateTime,
    modified_at: OffsetDateTime,
    listings: &[Listing],
    skipped: u32,
) -> Result<ScanResult, PersistenceError> {
    let options = StoreOptions { skipped, stats_since: None };
    store_snapshot_with(pool, house, kind, started_at, modified_at, listings, &options).await
}

/// What a snapshot write needs besides the listings.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StoreOptions {
    /// Auctions the caller could not parse and skipped.
    pub skipped: u32,
    /// The oldest instant the per-scan statistics are still kept from (now minus the
    /// statistics retention). A retraction recomputes or removes the daily row of a day only
    /// when that day is after the UTC day of this instant; the rows of older days (whose
    /// statistics may be pruned) stay as they are. `None`: every day counts as inside.
    pub stats_since: Option<OffsetDateTime>,
}

/// [`store_snapshot`] with `options`.
///
/// # Errors
/// As [`store_snapshot`].
pub async fn store_snapshot_with(
    pool: &PgPool,
    house: HouseId,
    kind: SnapshotKind,
    started_at: OffsetDateTime,
    modified_at: OffsetDateTime,
    listings: &[Listing],
    options: &StoreOptions,
) -> Result<ScanResult, PersistenceError> {
    let skipped = options.skipped;
    let unique = stage::dedupe(listings);
    let got =
        u32::try_from(unique.len()).map_err(|_| PersistenceError::OutOfRange("listing count"))?;
    let skipped_count =
        i32::try_from(skipped).map_err(|_| PersistenceError::OutOfRange("skipped"))?;
    let listing_count =
        i32::try_from(got).map_err(|_| PersistenceError::OutOfRange("listing count"))?;

    let mut tx = pool.begin().await?;
    rows::lock(&mut tx, house, kind).await?;
    let history = rows::history(&mut tx, house, kind, modified_at).await?;
    if history.same_ok {
        return Ok(ScanResult::Duplicate);
    }
    if history.newest_ok.is_some_and(|ok| modified_at < ok.modified_at) {
        return Ok(ScanResult::Stale);
    }

    let new = |status, error| NewScan {
        house,
        kind,
        started_at,
        source_modified_at: Some(modified_at),
        listing_count,
        skipped_count,
        status,
        error,
    };
    if let Some(previous) = shrink_rejected(&history, modified_at, got) {
        if !history.same_rejected {
            let reason = format!("snapshot has {got} listings, the previous one had {previous}");
            rows::insert_scan(&mut *tx, new(Status::Rejected, Some(&reason))).await?;
            tx.commit().await?;
        }
        return Ok(ScanResult::Rejected { previous, got });
    }

    let scan_id = rows::insert_scan(&mut *tx, new(Status::Ok, None)).await?;
    let scope = Scope { house, kind, scan_id, at: modified_at, stats_since: options.stats_since };
    stage::load(&mut tx, &unique).await?;
    close::record_decreases(&mut tx, scope).await?;
    let retracted = close::retract_phantom_sales(&mut tx, scope).await?;
    close::upsert(&mut tx, scope).await?;
    let closed = close::close_missing(&mut tx, scope).await?;
    stats::write_item_stats(&mut tx, scope).await?;
    stats::recompute_daily(&mut tx, scope, &retracted).await?;
    stats::touch_market(&mut tx, scope, started_at).await?;
    tx.commit().await?;

    Ok(ScanResult::Stored { scan_id, sold_est: closed.sold_est, unknown: closed.unknown })
}

/// Record a failed scan attempt. Ends and changes nothing else.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn record_failure(
    pool: &PgPool,
    house: HouseId,
    kind: SnapshotKind,
    started_at: OffsetDateTime,
    error: &str,
) -> Result<(), PersistenceError> {
    let scan = NewScan::failed(house, kind, started_at, error);
    rows::insert_scan(pool, scan).await?;
    Ok(())
}
