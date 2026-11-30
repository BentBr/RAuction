//! Retention: deleting rows older than their window, in bounded batches.
//!
//! The first run after a long time can have millions of rows to delete. One
//! statement per table and batch keeps each transaction short, so the WAL and
//! the locks stay small and the caller can pause or stop between batches.

use sqlx::PgPool;
use time::{Duration, OffsetDateTime};

use crate::error::PersistenceError;

/// Retention windows in whole days. Plain numbers: persistence does not know the
/// configuration crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retention {
    /// `scans` rows. Their statistics and sales are deleted earlier (by their own
    /// window), so a scan's cascade is small as long as this is at least `item_stats_days`.
    pub scans_days: u16,
    /// Ended `listings`; active listings are never pruned.
    pub ended_listings_days: u16,
    /// `item_stats` and `sales_est`. `item_daily` is kept for ever.
    pub item_stats_days: u16,
}

/// Rows deleted by one [`prune_batch`]. Rows that went with a pruned scan by
/// cascade are not counted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pruned {
    pub scans: u64,
    pub listings: u64,
    pub item_stats: u64,
    pub sales_est: u64,
    /// True when some table delivered a full batch, so there may be more to delete.
    pub more: bool,
}

impl Pruned {
    /// Rows deleted in all tables.
    #[must_use]
    pub const fn total(&self) -> u64 {
        self.scans
            .saturating_add(self.listings)
            .saturating_add(self.item_stats)
            .saturating_add(self.sales_est)
    }

    /// Add the counts of a later batch; `more` is that batch's.
    #[must_use]
    pub const fn then(self, next: Self) -> Self {
        Self {
            scans: self.scans.saturating_add(next.scans),
            listings: self.listings.saturating_add(next.listings),
            item_stats: self.item_stats.saturating_add(next.item_stats),
            sales_est: self.sales_est.saturating_add(next.sales_est),
            more: next.more,
        }
    }
}

fn cutoff(now: OffsetDateTime, days: u16) -> Result<OffsetDateTime, PersistenceError> {
    now.checked_sub(Duration::days(i64::from(days)))
        .ok_or(PersistenceError::OutOfRange("retention window"))
}

/// Delete one bounded batch of expired rows.
///
/// Up to `limit` rows older than their window go from each table, oldest first,
/// measured from `now`. Every statement commits on its own. A row exactly on the
/// boundary stays. Call again while [`Pruned::more`] is true.
///
/// # Errors
/// [`PersistenceError::OutOfRange`] when a window reaches before the supported
/// dates or `limit` is not positive, [`PersistenceError::Sqlx`] on database failure
/// (batches already committed stay deleted).
pub async fn prune_batch(
    pool: &PgPool,
    now: OffsetDateTime,
    retention: &Retention,
    limit: i64,
) -> Result<Pruned, PersistenceError> {
    let full = u64::try_from(limit)
        .ok()
        .filter(|rows| *rows > 0)
        .ok_or(PersistenceError::OutOfRange("batch size"))?;
    let stats_cutoff = cutoff(now, retention.item_stats_days)?;
    let listings_cutoff = cutoff(now, retention.ended_listings_days)?;
    let scans_cutoff = cutoff(now, retention.scans_days)?;

    let sales_est = sqlx::query!(
        "DELETE FROM sales_est WHERE id IN \
         (SELECT id FROM sales_est WHERE at < $1 ORDER BY at, id LIMIT $2)",
        stats_cutoff,
        limit
    )
    .execute(pool)
    .await?
    .rows_affected();
    let item_stats = sqlx::query!(
        "DELETE FROM item_stats WHERE ctid IN \
         (SELECT ctid FROM item_stats WHERE at < $1 ORDER BY at LIMIT $2)",
        stats_cutoff,
        limit
    )
    .execute(pool)
    .await?
    .rows_affected();
    let listings = sqlx::query!(
        "DELETE FROM listings WHERE (house_id, auction_id) IN \
         (SELECT house_id, auction_id FROM listings \
          WHERE ended_at IS NOT NULL AND ended_at < $1 ORDER BY ended_at LIMIT $2)",
        listings_cutoff,
        limit
    )
    .execute(pool)
    .await?
    .rows_affected();
    let scans = sqlx::query!(
        "DELETE FROM scans WHERE id IN \
         (SELECT id FROM scans WHERE started_at < $1 ORDER BY started_at LIMIT $2)",
        scans_cutoff,
        limit
    )
    .execute(pool)
    .await?
    .rows_affected();

    let more = [scans, listings, item_stats, sales_est].iter().any(|rows| *rows >= full);
    Ok(Pruned { scans, listings, item_stats, sales_est, more })
}
