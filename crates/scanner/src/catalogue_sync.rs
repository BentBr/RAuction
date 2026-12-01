//! The catalogue sync: item classes, every item, the listed items the search misses,
//! a periodic re-check of fallback names, and icon URLs for items without one that are
//! listed or were seen in the discovery window.

use std::collections::HashSet;
use std::time::Duration;

use rauction_domain::{CatalogueSource, Clock, ItemId, SourceError};
use rauction_persistence::Db;
use rauction_persistence::catalogue::{items_missing_icon, set_icon, upsert_classes, upsert_items};
use rauction_persistence::lookup_failures::LookupKind;
use tracing::{info, warn};

use crate::error::ScannerError;
use crate::item_lookup::{Attempts, MAX_CONSECUTIVE_FAILURES, Pass, retry_before, run_pass};
use crate::shutdown::Shutdown;
use crate::tooltip_sync::{TooltipPeriods, run_tooltip_pass};

/// Icon lookups are fetched from the database in batches of this size.
const ICON_BATCH: usize = 200;

/// Sync classes, all items, the listed items the search missed, the fallback names
/// that are due a re-check, item tooltips, and icons.
///
/// Items go page by page (keyset by ID until an empty page); the listed items the
/// search missed are then looked up one by one. Items whose name came from the
/// fallback namespace and was last checked more than `recheck_days` days ago are
/// looked up again, oldest first (the catalogue namespace first, so an item Forever
/// has learned about switches to Forever's name). Icons are resolved for items
/// without one that have an active listing or a daily row within the discovery window
/// (the retry period of 7 days plus a day), never for the rest of the catalogue. At most `lookups_per_second` items are looked up per second; an item
/// that falls through to the fallback namespace costs two requests. Returns the
/// number of items stored (search plus single lookups of missing items).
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
    recheck_days: u16,
    tooltip_recheck_days: u16,
    stop: &Shutdown,
) -> Result<u64, ScannerError> {
    if stop.is_requested() {
        return Ok(0);
    }
    upsert_classes(db, &source.classes().await?).await?;
    let pause = lookup_pause(lookups_per_second);
    let searched = sync_items(db, source, clock, stop).await?;
    let looked_up = run_pass(db, source, clock, pause, stop, Pass::Missing).await?;
    let rechecked =
        run_pass(db, source, clock, pause, stop, Pass::Recheck { days: recheck_days }).await?;
    let periods = TooltipPeriods { classic_days: recheck_days, forever_days: tooltip_recheck_days };
    run_tooltip_pass(db, source, clock, pause, stop, periods).await?;
    let icons = sync_icons(db, source, clock, pause, stop).await?;
    info!(
        items = searched,
        looked_up = looked_up.found,
        unresolved = looked_up.unresolved,
        rechecked = rechecked.found.saturating_add(rechecked.unresolved),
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

/// The pause between two lookups for a rate in lookups per second: one second
/// divided by the rate, to the nanosecond. A rate of zero (rejected by the
/// settings) pauses a whole second.
fn lookup_pause(lookups_per_second: u32) -> Duration {
    Duration::from_secs(1).checked_div(lookups_per_second).unwrap_or(Duration::from_secs(1))
}

async fn sync_icons(
    db: &Db,
    source: &dyn CatalogueSource,
    clock: &dyn Clock,
    pause: Duration,
    stop: &Shutdown,
) -> Result<u64, ScannerError> {
    let mut skipped: HashSet<ItemId> = HashSet::new();
    let mut attempts = Attempts::new(LookupKind::Icon);
    let mut resolved = 0_u64;
    loop {
        let limit = i64::try_from(ICON_BATCH.saturating_add(skipped.len())).unwrap_or(i64::MAX);
        let batch: Vec<ItemId> = items_missing_icon(db, retry_before(clock.now()), limit)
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
                    attempts.answered(db, id).await?;
                    set_icon(db, id, url.as_deref()).await?;
                    resolved = resolved.saturating_add(1);
                }
                Err(SourceError::Auth) => return Err(SourceError::Auth.into()),
                Err(e) => {
                    warn!(item = %id, error = %e, "icon lookup failed, retrying at the next sync");
                    skipped.insert(id);
                    if attempts.failed(db, id, &e, clock.now()).await? {
                        warn!(
                            failures = MAX_CONSECUTIVE_FAILURES,
                            "icon pass stopped for this sync: the requests keep failing"
                        );
                        return Ok(resolved);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pause_is_one_second_over_the_rate_without_millisecond_rounding() {
        assert_eq!(lookup_pause(1), Duration::from_secs(1), "one per second");
        assert_eq!(lookup_pause(10), Duration::from_millis(100), "ten per second");
        assert_eq!(lookup_pause(3), Duration::from_nanos(333_333_333), "three: not 333 ms");
        assert_eq!(lookup_pause(7), Duration::from_nanos(142_857_142), "seven: not 142 ms");
        assert_eq!(lookup_pause(1000), Duration::from_millis(1), "the highest rate");
        assert_eq!(lookup_pause(0), Duration::from_secs(1), "zero falls back to a second");
    }
}
