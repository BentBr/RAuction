//! Writing a scan.
//!
//! One transaction per snapshot stores the listings, ends the ones that
//! vanished as sold (estimated) or unknown, and writes the per-item statistics
//! and daily rollup. See the design spec, "Scanner loop".

use rauction_domain::{HouseId, Listing, ScanId, SnapshotKind};
use sqlx::{PgExecutor, PgPool};
use time::OffsetDateTime;

use crate::error::PersistenceError;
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
    /// Under half of the previous snapshot; only a `rejected` scan row was written.
    Rejected { previous: u32, got: u32 },
}

/// Scan row statuses, as stored.
#[derive(Debug, Clone, Copy)]
enum Status {
    Ok,
    Failed,
    Rejected,
}

impl Status {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Failed => "failed",
            Self::Rejected => "rejected",
        }
    }
}

struct NewScan<'a> {
    house: HouseId,
    kind: SnapshotKind,
    started_at: OffsetDateTime,
    source_modified_at: Option<OffsetDateTime>,
    listing_count: i32,
    skipped_count: i32,
    status: Status,
    error: Option<&'a str>,
}

async fn insert_scan<'e>(
    executor: impl PgExecutor<'e>,
    scan: NewScan<'_>,
) -> Result<ScanId, PersistenceError> {
    let row = sqlx::query!(
        "INSERT INTO scans (house_id, kind, started_at, source_modified_at, listing_count, \
                            skipped_count, status, error) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING id",
        scan.house.0,
        scan.kind.as_str(),
        scan.started_at,
        scan.source_modified_at,
        scan.listing_count,
        scan.skipped_count,
        scan.status.as_str(),
        scan.error,
    )
    .fetch_one(executor)
    .await?;
    Ok(ScanId(row.id))
}

/// Serialise writers of one house and kind until the transaction ends, so two
/// writers of the same snapshot cannot both pass the duplicate check.
async fn lock(
    conn: &mut sqlx::PgConnection,
    house: HouseId,
    kind: SnapshotKind,
) -> Result<(), PersistenceError> {
    sqlx::query!("SELECT pg_advisory_xact_lock($1, hashtext($2))", house.0, kind.as_str())
        .execute(conn)
        .await?;
    Ok(())
}

async fn is_duplicate(
    conn: &mut sqlx::PgConnection,
    house: HouseId,
    kind: SnapshotKind,
    modified_at: OffsetDateTime,
) -> Result<bool, PersistenceError> {
    let row = sqlx::query!(
        "SELECT EXISTS (SELECT 1 FROM scans WHERE house_id = $1 AND kind = $2 \
                        AND source_modified_at = $3 AND status = 'ok') AS \"duplicate!\"",
        house.0,
        kind.as_str(),
        modified_at,
    )
    .fetch_one(conn)
    .await?;
    Ok(row.duplicate)
}

/// Listing count of the latest stored `ok` scan of this house and kind.
async fn previous_count(
    conn: &mut sqlx::PgConnection,
    house: HouseId,
    kind: SnapshotKind,
) -> Result<Option<u32>, PersistenceError> {
    let row = sqlx::query!(
        "SELECT listing_count FROM scans WHERE house_id = $1 AND kind = $2 AND status = 'ok' \
         ORDER BY source_modified_at DESC, id DESC LIMIT 1",
        house.0,
        kind.as_str(),
    )
    .fetch_optional(conn)
    .await?;
    row.map(|r| {
        u32::try_from(r.listing_count).map_err(|_| PersistenceError::OutOfRange("listing count"))
    })
    .transpose()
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
pub async fn store_snapshot(
    pool: &PgPool,
    house: HouseId,
    kind: SnapshotKind,
    started_at: OffsetDateTime,
    modified_at: OffsetDateTime,
    listings: &[Listing],
    skipped: u32,
) -> Result<ScanResult, PersistenceError> {
    let unique = stage::dedupe(listings);
    let got =
        u32::try_from(unique.len()).map_err(|_| PersistenceError::OutOfRange("listing count"))?;
    let skipped_count =
        i32::try_from(skipped).map_err(|_| PersistenceError::OutOfRange("skipped"))?;
    let listing_count =
        i32::try_from(got).map_err(|_| PersistenceError::OutOfRange("listing count"))?;

    let mut tx = pool.begin().await?;
    lock(&mut tx, house, kind).await?;
    if is_duplicate(&mut tx, house, kind, modified_at).await? {
        return Ok(ScanResult::Duplicate);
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
    if let Some(previous) = previous_count(&mut tx, house, kind).await?
        && previous >= GUARD_MIN_PREVIOUS
        && got.saturating_mul(2) < previous
    {
        let reason = format!("snapshot has {got} listings, the previous one had {previous}");
        insert_scan(&mut *tx, new(Status::Rejected, Some(&reason))).await?;
        tx.commit().await?;
        return Ok(ScanResult::Rejected { previous, got });
    }

    let scan_id = insert_scan(&mut *tx, new(Status::Ok, None)).await?;
    let scope = Scope { house, kind, scan_id, at: modified_at };
    stage::load(&mut tx, &unique).await?;
    close::record_decreases(&mut tx, scope).await?;
    close::upsert(&mut tx, scope).await?;
    let closed = close::close_missing(&mut tx, scope).await?;
    stats::write_item_stats(&mut tx, scope).await?;
    stats::recompute_daily(&mut tx, scope).await?;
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
    let scan = NewScan {
        house,
        kind,
        started_at,
        source_modified_at: None,
        listing_count: 0,
        skipped_count: 0,
        status: Status::Failed,
        error: Some(error),
    };
    insert_scan(pool, scan).await?;
    Ok(())
}
