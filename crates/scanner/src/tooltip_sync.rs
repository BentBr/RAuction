//! The tooltip pass of the catalogue sync: fetches the tooltips of listed items that
//! have none or whose stored result is old.

#![expect(
    clippy::redundant_pub_crate,
    reason = "the unreachable_pub lint forbids a bare pub here, so pub(crate) is the only fit"
)]

use std::collections::HashSet;
use std::time::Duration;

use rauction_domain::{CatalogueSource, Clock, ItemId, SourceError};
use rauction_persistence::Db;
use rauction_persistence::lookup_failures::LookupKind;
use rauction_persistence::tooltips::{TooltipBounds, items_needing_tooltip, upsert_tooltip};
use tracing::{info, warn};

use crate::error::ScannerError;
use crate::item_lookup::{Attempts, BATCH, MAX_CONSECUTIVE_FAILURES, days_before, retry_before};
use crate::shutdown::Shutdown;

/// After how many days a stored tooltip is fetched again, by where it came from.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TooltipPeriods {
    /// A tooltip from the fallback namespace.
    pub(crate) classic_days: u16,
    /// A tooltip from the main namespace.
    pub(crate) forever_days: u16,
}

/// What one pass did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct TooltipCounts {
    pub(crate) looked_up: u64,
    /// Lookups that found a tooltip.
    pub(crate) stored: u64,
    /// Lookups that found no tooltip (recorded, retried after the retry period).
    pub(crate) missed: u64,
    /// Lookups that failed and left no trace, retried at the next sync.
    pub(crate) failed: u64,
}

/// Fetch the tooltips that are due, `pause` apart, and log one summary line.
///
/// Items whose lookup found a tooltip store it; items no namespace has a tooltip for
/// store a miss. A transient failure stores nothing and the item is skipped for the
/// rest of the pass. A stop request ends the pass at the next item, and so do
/// [`MAX_CONSECUTIVE_FAILURES`] failed requests in a row.
///
/// # Errors
/// [`ScannerError::Source`] for an authentication failure, [`ScannerError::Persistence`]
/// for the database.
pub(crate) async fn run_tooltip_pass(
    db: &Db,
    source: &dyn CatalogueSource,
    clock: &dyn Clock,
    pause: Duration,
    stop: &Shutdown,
    periods: TooltipPeriods,
) -> Result<TooltipCounts, ScannerError> {
    let mut skipped: HashSet<ItemId> = HashSet::new();
    let mut attempts = Attempts::new(LookupKind::Tooltip);
    let mut counts = TooltipCounts::default();
    let mut throttled = false;
    'batches: loop {
        let now = clock.now();
        let bounds = TooltipBounds {
            retry_before: retry_before(now),
            classic_before: days_before(now, periods.classic_days),
            forever_before: days_before(now, periods.forever_days),
        };
        let limit = i64::try_from(BATCH.saturating_add(skipped.len())).unwrap_or(i64::MAX);
        let batch: Vec<ItemId> = items_needing_tooltip(db, &bounds, limit)
            .await?
            .into_iter()
            .filter(|id| !skipped.contains(id))
            .collect();
        if batch.is_empty() {
            break;
        }
        for id in batch {
            if stop.is_requested() {
                break 'batches;
            }
            tokio::time::sleep(pause).await;
            counts.looked_up = counts.looked_up.saturating_add(1);
            match source.tooltip(id).await {
                Ok(found) => {
                    attempts.answered(db, id).await?;
                    upsert_tooltip(db, id, found.as_ref(), clock.now()).await?;
                    let counter =
                        if found.is_some() { &mut counts.stored } else { &mut counts.missed };
                    *counter = counter.saturating_add(1);
                }
                Err(SourceError::Auth) => return Err(SourceError::Auth.into()),
                Err(e) => {
                    warn!(item = %id, error = %e, "tooltip lookup failed, retrying at the next sync");
                    counts.failed = counts.failed.saturating_add(1);
                    skipped.insert(id);
                    if attempts.failed(db, id, &e, clock.now()).await? {
                        warn!(
                            failures = MAX_CONSECUTIVE_FAILURES,
                            "item tooltip pass stopped for this sync: the requests keep failing"
                        );
                        throttled = true;
                        break 'batches;
                    }
                }
            }
        }
    }
    info!(
        looked_up = counts.looked_up,
        stored = counts.stored,
        missed = counts.missed,
        failed = counts.failed,
        interrupted = stop.is_requested(),
        stopped_by_failures = throttled,
        "item tooltip pass finished"
    );
    Ok(counts)
}
