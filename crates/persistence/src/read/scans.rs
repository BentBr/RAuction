//! The scan log of a house.

use rauction_domain::views::ScanRow;
use rauction_domain::{HouseId, ScanId};

use crate::error::PersistenceError;
use crate::pool::Db;

/// The newest `limit` scans of `house` of any kind and status, newest first.
/// A negative `limit` gives none.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn recent_scans(
    db: &Db,
    house: HouseId,
    limit: i64,
) -> Result<Vec<ScanRow>, PersistenceError> {
    let rows = sqlx::query!(
        "SELECT id, kind, started_at, source_modified_at, listing_count, skipped_count, \
                status, error \
         FROM scans WHERE house_id = $1 ORDER BY started_at DESC, id DESC LIMIT $2",
        house.0,
        limit.max(0),
    )
    .fetch_all(&**db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| ScanRow {
            id: ScanId(r.id),
            kind: r.kind,
            started_at: r.started_at,
            source_modified_at: r.source_modified_at,
            listing_count: r.listing_count,
            skipped_count: r.skipped_count,
            status: r.status,
            error: r.error,
        })
        .collect())
}
