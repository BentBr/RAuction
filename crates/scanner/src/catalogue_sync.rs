//! The catalogue sync: item classes, every item, the listed items the search misses,
//! and icon URLs for listed items.

use std::collections::HashSet;
use std::time::Duration;

use rauction_domain::{CatalogueSource, Clock, ItemId, SourceError};
use rauction_persistence::Db;
use rauction_persistence::catalogue::{items_missing_icon, set_icon, upsert_classes, upsert_items};
use tracing::{info, warn};

use crate::error::ScannerError;
use crate::item_lookup::resolve_missing_items;
use crate::shutdown::Shutdown;

/// Icon lookups are fetched from the database in batches of this size.
const ICON_BATCH: usize = 200;

/// Sync classes, all items, the listed items the search missed, and icons.
///
/// Items go page by page (keyset by ID until an empty page); the listed items the
/// search missed are then looked up one by one, and icons are resolved for listed
/// items, at most `lookups_per_second` lookups per second. Returns the number of
/// items stored (search plus single lookups).
///
/// A shutdown request ends the sync early; everything is idempotent, so the next
/// run continues the work. A failing icon lookup is skipped for this run and
/// retried at the next one.
///
/// # Errors
/// [`ScannerError::NoProgress`] when a non-empty page does not advance the
/// highest ID, [`ScannerError::Source`] for a failing page, class or an
/// authentication failure, [`ScannerError::Persistence`] for the database.
pub async fn sync_catalogue(
    db: &Db,
    source: &dyn CatalogueSource,
    clock: &dyn Clock,
    lookups_per_second: u32,
    stop: &Shutdown,
) -> Result<u64, ScannerError> {
    if stop.is_requested() {
        return Ok(0);
    }
    upsert_classes(db, &source.classes().await?).await?;
    let pause = lookup_pause(lookups_per_second);
    let searched = sync_items(db, source, clock, stop).await?;
    let looked_up = resolve_missing_items(db, source, clock, pause, stop).await?;
    let icons = sync_icons(db, source, pause, stop).await?;
    info!(
        items = searched,
        looked_up = looked_up.found,
        unresolved = looked_up.unresolved,
        icons,
        interrupted = stop.is_requested(),
        "catalogue sync finished"
    );
    Ok(searched.saturating_add(looked_up.found))
}

async fn sync_items(
    db: &Db,
    source: &dyn CatalogueSource,
    clock: &dyn Clock,
    stop: &Shutdown,
) -> Result<u64, ScannerError> {
    let mut after = ItemId(0);
    let mut stored = 0_u64;
    while !stop.is_requested() {
        let page = source.item_page(after).await?;
        let Some(highest) = page.iter().map(|item| item.id).max() else {
            break;
        };
        if highest <= after {
            return Err(ScannerError::NoProgress { after });
        }
        stored = stored.saturating_add(upsert_items(db, &page, clock.now()).await?);
        after = highest;
    }
    Ok(stored)
}

/// The pause between two lookups for a rate in lookups per second (whole milliseconds).
fn lookup_pause(lookups_per_second: u32) -> Duration {
    Duration::from_millis(1000_u64.checked_div(u64::from(lookups_per_second)).unwrap_or(1000))
}

async fn sync_icons(
    db: &Db,
    source: &dyn CatalogueSource,
    pause: Duration,
    stop: &Shutdown,
) -> Result<u64, ScannerError> {
    let mut skipped: HashSet<ItemId> = HashSet::new();
    let mut resolved = 0_u64;
    loop {
        let limit = i64::try_from(ICON_BATCH.saturating_add(skipped.len())).unwrap_or(i64::MAX);
        let batch: Vec<ItemId> = items_missing_icon(db, limit)
            .await?
            .into_iter()
            .filter(|id| !skipped.contains(id))
            .collect();
        if batch.is_empty() {
            return Ok(resolved);
        }
        for id in batch {
            if stop.is_requested() {
                return Ok(resolved);
            }
            tokio::time::sleep(pause).await;
            match source.icon_url(id).await {
                Ok(url) => {
                    set_icon(db, id, url.as_deref()).await?;
                    resolved = resolved.saturating_add(1);
                }
                Err(SourceError::Auth) => return Err(SourceError::Auth.into()),
                Err(e) => {
                    warn!(item = %id, error = %e, "icon lookup failed, retrying at the next sync");
                    skipped.insert(id);
                }
            }
        }
    }
}
