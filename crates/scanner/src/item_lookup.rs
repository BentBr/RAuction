//! Items that auctions list but the catalogue search does not return.

#![expect(
    clippy::redundant_pub_crate,
    reason = "the unreachable_pub lint forbids a bare pub here, so pub(crate) is the only fit"
)]

use std::collections::HashSet;
use std::time::Duration;

use rauction_domain::{CatalogueSource, Clock, ItemId, SourceError};
use rauction_persistence::Db;
use rauction_persistence::catalogue::{items_to_resolve, record_lookup_failed, upsert_items};
use time::OffsetDateTime;
use tracing::warn;

use crate::error::ScannerError;
use crate::shutdown::Shutdown;

/// Item IDs are fetched from the database in batches of this size.
const BATCH: usize = 200;
/// An item no source knows is asked for again after this long.
const RETRY_AFTER: time::Duration = time::Duration::days(7);

/// What one pass over the unresolved items did.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Resolved {
    /// Items a source knew, now stored with their data.
    pub(crate) found: u64,
    /// Items no source knew, now empty placeholders until the retry period is over.
    pub(crate) unresolved: u64,
}

/// Look up every listed item that has no catalogue row (or whose placeholder is
/// due for a retry), one by one, `pause` apart.
///
/// A found item is stored; an item that no source knows becomes a placeholder with
/// the failure time, so the icon lookup still runs for it and it is asked for again
/// only after seven days. A transient failure is skipped for this run and leaves no
/// trace, so the next sync tries again. A stop request ends the pass early.
pub(crate) async fn resolve_missing_items(
    db: &Db,
    source: &dyn CatalogueSource,
    clock: &dyn Clock,
    pause: Duration,
    stop: &Shutdown,
) -> Result<Resolved, ScannerError> {
    let mut skipped: HashSet<ItemId> = HashSet::new();
    let mut resolved = Resolved::default();
    loop {
        let retry_before =
            clock.now().checked_sub(RETRY_AFTER).unwrap_or(OffsetDateTime::UNIX_EPOCH);
        let limit = i64::try_from(BATCH.saturating_add(skipped.len())).unwrap_or(i64::MAX);
        let batch: Vec<ItemId> = items_to_resolve(db, retry_before, limit)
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
            match source.item(id).await {
                Ok(Some(item)) => {
                    upsert_items(db, &[item], clock.now()).await?;
                    resolved.found = resolved.found.saturating_add(1);
                }
                Ok(None) => {
                    record_lookup_failed(db, id, clock.now()).await?;
                    resolved.unresolved = resolved.unresolved.saturating_add(1);
                }
                Err(SourceError::Auth) => return Err(SourceError::Auth.into()),
                Err(e) => {
                    warn!(item = %id, error = %e, "item lookup failed, retrying at the next sync");
                    skipped.insert(id);
                }
            }
        }
    }
}
