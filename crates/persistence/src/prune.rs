//! Retention: the daily delete of rows older than their window.

use sqlx::PgPool;
use time::{Duration, OffsetDateTime};

use crate::error::PersistenceError;

/// Retention windows in whole days. Plain numbers: persistence does not know the
/// configuration crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retention {
    /// `scans` rows (and, by cascade, what hangs on them).
    pub scans_days: u16,
    /// Ended `listings`; active listings are never pruned.
    pub ended_listings_days: u16,
    /// `item_stats` and `sales_est`. `item_daily` is kept for ever.
    pub item_stats_days: u16,
}

/// Rows deleted by one [`prune`] run. Rows that went with a pruned scan by
/// cascade are not counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pruned {
    pub scans: u64,
    pub listings: u64,
    pub item_stats: u64,
    pub sales_est: u64,
}

fn cutoff(now: OffsetDateTime, days: u16) -> Result<OffsetDateTime, PersistenceError> {
    now.checked_sub(Duration::days(i64::from(days)))
        .ok_or(PersistenceError::OutOfRange("retention window"))
}

/// Delete everything older than its window, measured from `now`, in one
/// transaction. A row exactly on the boundary stays.
///
/// # Errors
/// [`PersistenceError::OutOfRange`] when a window reaches before the supported
/// dates, [`PersistenceError::Sqlx`] on database failure (nothing is deleted).
pub async fn prune(
    pool: &PgPool,
    now: OffsetDateTime,
    retention: &Retention,
) -> Result<Pruned, PersistenceError> {
    let stats_cutoff = cutoff(now, retention.item_stats_days)?;
    let listings_cutoff = cutoff(now, retention.ended_listings_days)?;
    let scans_cutoff = cutoff(now, retention.scans_days)?;

    let mut tx = pool.begin().await?;
    let sales_est = sqlx::query!("DELETE FROM sales_est WHERE at < $1", stats_cutoff)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    let item_stats = sqlx::query!("DELETE FROM item_stats WHERE at < $1", stats_cutoff)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    let listings = sqlx::query!(
        "DELETE FROM listings WHERE ended_at IS NOT NULL AND ended_at < $1",
        listings_cutoff
    )
    .execute(&mut *tx)
    .await?
    .rows_affected();
    let scans = sqlx::query!("DELETE FROM scans WHERE started_at < $1", scans_cutoff)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    tx.commit().await?;
    Ok(Pruned { scans, listings, item_stats, sales_est })
}
