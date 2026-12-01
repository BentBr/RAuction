//! Retention: deleting rows older than their window, in bounded batches.
//!
//! The first run after a long time can have millions of rows to delete. One
//! statement per table and batch keeps each transaction short, so the WAL and
//! the locks stay small and the caller can pause or stop between batches.

use rauction_domain::LOOKUP_RETRY_DAYS;
use sqlx::PgPool;
use time::{Duration, OffsetDateTime, UtcOffset};

use crate::error::PersistenceError;

/// Retention windows in whole days. Plain numbers: persistence does not know the
/// configuration crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retention {
    /// `scans` rows. A scan past this window loses its statistics and sales in
    /// bounded batches (whatever their own age) and is deleted once it has none,
    /// so the `ON DELETE CASCADE` of those tables never has bulk work to do.
    pub scans_days: u16,
    /// Ended `listings`; active listings are never pruned.
    pub ended_listings_days: u16,
    /// `item_stats` and `sales_est`.
    pub item_stats_days: u16,
    /// `item_daily`, by its UTC day.
    pub item_daily_days: u16,
}

/// Rows deleted by one [`prune_batch`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pruned {
    pub scans: u64,
    pub listings: u64,
    pub item_stats: u64,
    pub sales_est: u64,
    pub item_daily: u64,
    /// `lookup_failures` rows older than the discovery window (the retry period plus a day).
    pub lookup_failures: u64,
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
            .saturating_add(self.item_daily)
            .saturating_add(self.lookup_failures)
    }

    /// Add the counts of a later batch; `more` is that batch's.
    #[must_use]
    pub const fn then(self, next: Self) -> Self {
        Self {
            scans: self.scans.saturating_add(next.scans),
            listings: self.listings.saturating_add(next.listings),
            item_stats: self.item_stats.saturating_add(next.item_stats),
            sales_est: self.sales_est.saturating_add(next.sales_est),
            item_daily: self.item_daily.saturating_add(next.item_daily),
            lookup_failures: self.lookup_failures.saturating_add(next.lookup_failures),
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
/// measured from `now`. Statistics and sales of a scan past the scans window go
/// too, within the same limit; a scan is deleted only when none are left. The newest
/// `ok` scan of each house and kind keeps its statistics, so it is never deleted. Daily
/// rows older than their window (by UTC day) go as well, and so do failed lookups older than
/// the discovery window. Every
/// statement commits on its own. A row exactly on the boundary stays. Call again
/// while [`Pruned::more`] is true.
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

    let (sales_est, item_stats) = delete_children(pool, stats_cutoff, scans_cutoff, limit).await?;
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
         (SELECT id FROM scans \
          WHERE started_at < $1 \
            AND NOT EXISTS (SELECT 1 FROM item_stats WHERE item_stats.scan_id = scans.id) \
            AND NOT EXISTS (SELECT 1 FROM sales_est WHERE sales_est.scan_id = scans.id) \
          ORDER BY started_at LIMIT $2)",
        scans_cutoff,
        limit
    )
    .execute(pool)
    .await?
    .rows_affected();

    let item_daily = delete_daily(pool, now, retention.item_daily_days, limit).await?;

    let lookup_failures = delete_lookup_failures(pool, now, limit).await?;

    let more = [scans, listings, item_stats, sales_est, item_daily, lookup_failures]
        .iter()
        .any(|rows| *rows >= full);
    Ok(Pruned { scans, listings, item_stats, sales_est, item_daily, lookup_failures, more })
}

/// Delete one bounded batch of failed lookups older than the discovery window (the retry period
/// plus a day), oldest first: an item that failed that long ago and is still a candidate is simply
/// asked again like one never tried. A row exactly on the boundary stays.
async fn delete_lookup_failures(
    pool: &PgPool,
    now: OffsetDateTime,
    limit: i64,
) -> Result<u64, PersistenceError> {
    let window_days = u16::try_from(LOOKUP_RETRY_DAYS.saturating_add(1))
        .map_err(|_| PersistenceError::OutOfRange("discovery window"))?;
    let before = cutoff(now, window_days)?;
    Ok(sqlx::query!(
        "DELETE FROM lookup_failures WHERE (item_id, kind) IN \
         (SELECT item_id, kind FROM lookup_failures WHERE failed_at < $1 \
          ORDER BY failed_at, item_id LIMIT $2)",
        before,
        limit
    )
    .execute(pool)
    .await?
    .rows_affected())
}

/// Delete one bounded batch of `item_daily` rows older than the window, oldest
/// day first. The window is counted in UTC days: a row on the boundary day stays.
async fn delete_daily(
    pool: &PgPool,
    now: OffsetDateTime,
    days: u16,
    limit: i64,
) -> Result<u64, PersistenceError> {
    let day_cutoff = cutoff(now, days)?.to_offset(UtcOffset::UTC).date();
    Ok(sqlx::query!(
        "DELETE FROM item_daily WHERE ctid IN \
         (SELECT ctid FROM item_daily WHERE day < $1 ORDER BY day LIMIT $2)",
        day_cutoff,
        limit
    )
    .execute(pool)
    .await?
    .rows_affected())
}

/// Delete one bounded batch of `sales_est` and of `item_stats` rows; returns the
/// counts in that order.
///
/// The newest `ok` scan of each house and kind (the one the item lists read their current
/// prices from) never loses its statistics, however old it is. Rows older than the
/// statistics window go first. What is left of the batch
/// removes rows of scans that are past the scans window, whatever their own age,
/// so that a scan is empty by the time it is deleted. Each table loses at most
/// `limit` rows in total.
async fn delete_children(
    pool: &PgPool,
    stats_cutoff: OffsetDateTime,
    scans_cutoff: OffsetDateTime,
    limit: i64,
) -> Result<(u64, u64), PersistenceError> {
    let aged_sales = sqlx::query!(
        "DELETE FROM sales_est WHERE id IN \
         (SELECT id FROM sales_est WHERE at < $1 ORDER BY at, id LIMIT $2)",
        stats_cutoff,
        limit
    )
    .execute(pool)
    .await?
    .rows_affected();
    let aged_stats = sqlx::query!(
        "DELETE FROM item_stats WHERE ctid IN \
         (SELECT ctid FROM item_stats WHERE at < $1 \
            AND scan_id NOT IN (SELECT DISTINCT ON (house_id, kind) id FROM scans \
                                WHERE status = 'ok' \
                                ORDER BY house_id, kind, source_modified_at DESC NULLS LAST) \
          ORDER BY at LIMIT $2)",
        stats_cutoff,
        limit
    )
    .execute(pool)
    .await?
    .rows_affected();
    let sales_left = remaining(limit, aged_sales);
    let stats_left = remaining(limit, aged_stats);
    let orphaned_sales = sqlx::query!(
        "DELETE FROM sales_est WHERE ctid IN \
         (SELECT child.row_id FROM scans, \
                 LATERAL (SELECT ctid AS row_id FROM sales_est WHERE scan_id = scans.id \
                          LIMIT $2) child \
          WHERE scans.started_at < $1 ORDER BY scans.started_at LIMIT $2)",
        scans_cutoff,
        sales_left
    )
    .execute(pool)
    .await?
    .rows_affected();
    let orphaned_stats = sqlx::query!(
        "DELETE FROM item_stats WHERE ctid IN \
         (SELECT child.row_id FROM scans, \
                 LATERAL (SELECT ctid AS row_id FROM item_stats WHERE scan_id = scans.id \
                          LIMIT $2) child \
          WHERE scans.started_at < $1 \
            AND scans.id NOT IN (SELECT DISTINCT ON (house_id, kind) id FROM scans \
                                 WHERE status = 'ok' \
                                 ORDER BY house_id, kind, source_modified_at DESC NULLS LAST) \
          ORDER BY scans.started_at LIMIT $2)",
        scans_cutoff,
        stats_left
    )
    .execute(pool)
    .await?
    .rows_affected();
    Ok((aged_sales.saturating_add(orphaned_sales), aged_stats.saturating_add(orphaned_stats)))
}

/// What is left of a batch of `limit` rows after `deleted` went.
fn remaining(limit: i64, deleted: u64) -> i64 {
    i64::try_from(deleted).ok().and_then(|done| limit.checked_sub(done)).unwrap_or(0).max(0)
}
