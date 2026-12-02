//! The scan log of a house.

use rauction_domain::views::{Page, ScanRow};
use rauction_domain::{HouseId, ScanId};
use time::OffsetDateTime;

use crate::error::{PersistenceError, stored};
use crate::pool::Db;

/// A `scans` row as stored, before its kind and status are read.
struct StoredScan {
    id: i64,
    kind: String,
    started_at: OffsetDateTime,
    source_modified_at: Option<OffsetDateTime>,
    listing_count: i32,
    skipped_count: i32,
    status: String,
    error: Option<String>,
}

impl TryFrom<StoredScan> for ScanRow {
    type Error = PersistenceError;

    fn try_from(scan: StoredScan) -> Result<Self, PersistenceError> {
        Ok(Self {
            id: ScanId(scan.id),
            kind: stored("scans.kind", &scan.kind)?,
            started_at: scan.started_at,
            source_modified_at: scan.source_modified_at,
            listing_count: scan.listing_count,
            skipped_count: scan.skipped_count,
            status: stored("scans.status", &scan.status)?,
            error: scan.error,
        })
    }
}

/// The newest `limit` scans of `house` of any kind and status, newest first.
/// A negative `limit` gives none.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure, [`PersistenceError::UnknownStored`] for a
/// stored kind or status outside its set.
pub async fn recent_scans(
    db: &Db,
    house: HouseId,
    limit: i64,
) -> Result<Vec<ScanRow>, PersistenceError> {
    sqlx::query_as!(
        StoredScan,
        "SELECT id, kind, started_at, source_modified_at, listing_count, skipped_count, \
                status, error \
         FROM scans WHERE house_id = $1 ORDER BY started_at DESC, id DESC LIMIT $2",
        house.0,
        limit.max(0),
    )
    .fetch_all(&**db)
    .await?
    .into_iter()
    .map(ScanRow::try_from)
    .collect()
}

/// One page of the scans of `house` of any kind and status, newest first, and
/// the number of scans stored for it.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure, [`PersistenceError::UnknownStored`] for a
/// stored kind or status outside its set.
pub async fn scan_log(
    db: &Db,
    house: HouseId,
    page: Page,
) -> Result<(Vec<ScanRow>, i64), PersistenceError> {
    let total = sqlx::query_scalar!(
        "SELECT count(*) AS \"total!\" FROM scans WHERE house_id = $1",
        house.0
    )
    .fetch_one(&**db)
    .await?;
    let rows = sqlx::query_as!(
        StoredScan,
        "SELECT id, kind, started_at, source_modified_at, listing_count, skipped_count, \
                status, error \
         FROM scans WHERE house_id = $1 ORDER BY started_at DESC, id DESC LIMIT $2 OFFSET $3",
        house.0,
        page.limit(),
        page.offset(),
    )
    .fetch_all(&**db)
    .await?
    .into_iter()
    .map(ScanRow::try_from)
    .collect::<Result<Vec<_>, _>>()?;
    Ok((rows, total))
}
