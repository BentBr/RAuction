//! Single item lookups: items that auctions list but the catalogue search does not
//! return, and names that came from the fallback namespace and are due a re-check.

#![expect(
    clippy::redundant_pub_crate,
    reason = "the unreachable_pub lint forbids a bare pub here, so pub(crate) is the only fit"
)]

use std::collections::HashSet;
use std::time::Duration;

use rauction_domain::{CatalogueSource, Clock, ItemId, MonotonicClock, SourceError, Tooltip};
use rauction_persistence::Db;
use rauction_persistence::catalogue::{
    items_due_for_name_check, items_to_resolve, record_lookup_failed, record_name_checked,
    upsert_resolved_item,
};
use rauction_persistence::lookup_failures::{LookupPass, clear_failed, record_failed};
use rauction_persistence::tooltips::upsert_tooltip;
use time::OffsetDateTime;
use tracing::warn;

use crate::error::ScannerError;
use crate::progress::Progress;
use crate::shutdown::Shutdown;

/// Item IDs are fetched from the database in batches of this size.
pub(crate) const BATCH: usize = 200;
/// An item no source knows is asked for again after this long.
const RETRY_AFTER: time::Duration = time::Duration::days(rauction_domain::LOOKUP_RETRY_DAYS);

/// A pass ends for this sync after this many failed requests in a row that say the service
/// is unavailable or throttling ([`SourceError::is_throttling`]: connection and timeout errors,
/// HTTP 408, 429 and 5xx): Blizzard answering with one of them
/// would otherwise be asked thousands more times. An error of one item leaves this count alone.
pub(crate) const MAX_CONSECUTIVE_FAILURES: u32 = 5;

/// A pass also ends for this sync after this many errors of single items in a row (a body that
/// does not decode, a 4xx): a changed response format or a blanket refusal would otherwise walk
/// through every candidate and write a failure row for each. An answer, also "not found", starts
/// both counts over.
pub(crate) const MAX_CONSECUTIVE_ITEM_ERRORS: u32 = 100;

/// The lookups of one pass: records which items failed (so the next candidate list asks them
/// last) and decides when the pass has to stop.
#[derive(Debug)]
pub(crate) struct Attempts {
    lookup: LookupPass,
    pass: &'static str,
    throttled: u32,
    item_errors: u32,
}

impl Attempts {
    pub(crate) const fn new(lookup: LookupPass, pass: &'static str) -> Self {
        Self { lookup, pass, throttled: 0, item_errors: 0 }
    }

    /// The lookup of `item` got an answer (also "not found"): forget an earlier failure.
    pub(crate) async fn answered(&mut self, db: &Db, item: ItemId) -> Result<(), ScannerError> {
        self.throttled = 0;
        self.item_errors = 0;
        clear_failed(db, item, self.lookup).await?;
        Ok(())
    }

    /// The lookup of `item` failed with `error`: record it, and say whether the pass should
    /// stop (and log why) because the service keeps failing or every item draws an error.
    pub(crate) async fn failed(
        &mut self,
        db: &Db,
        item: ItemId,
        error: &SourceError,
        now: OffsetDateTime,
    ) -> Result<bool, ScannerError> {
        record_failed(db, item, self.lookup, now).await?;
        let stop = if error.is_throttling() {
            self.throttled = self.throttled.saturating_add(1);
            let stop = self.throttled >= MAX_CONSECUTIVE_FAILURES;
            if stop {
                warn!(
                    pass = self.pass,
                    failures = self.throttled,
                    "pass stopped for this sync: the service keeps failing or throttling"
                );
            }
            stop
        } else {
            self.item_errors = self.item_errors.saturating_add(1);
            let stop = self.item_errors >= MAX_CONSECUTIVE_ITEM_ERRORS;
            if stop {
                warn!(
                    pass = self.pass,
                    errors = self.item_errors,
                    "pass stopped for this sync: item after item answers with an error of its own, \
                     a changed response format or a refusal for every request?"
                );
            }
            stop
        };
        Ok(stop)
    }
}

/// Store the tooltip a lookup found (or its absence) and forget a failed tooltip lookup of the
/// item: the stored result is newer than that failure.
pub(crate) async fn store_tooltip(
    db: &Db,
    item: ItemId,
    tooltip: Option<&Tooltip>,
    now: OffsetDateTime,
) -> Result<(), ScannerError> {
    upsert_tooltip(db, item, tooltip, now).await?;
    clear_failed(db, item, LookupPass::Tooltip).await?;
    Ok(())
}

/// The time before which a failed lookup is due again. The same value bounds the
/// discovery window of the name and icon passes (this period plus a day).
pub(crate) fn retry_before(now: OffsetDateTime) -> OffsetDateTime {
    now.checked_sub(RETRY_AFTER).unwrap_or(OffsetDateTime::UNIX_EPOCH)
}

/// The time `days` days before `now`; the start of time when that is out of range.
pub(crate) fn days_before(now: OffsetDateTime, days: u16) -> OffsetDateTime {
    now.checked_sub(time::Duration::days(i64::from(days))).unwrap_or(OffsetDateTime::UNIX_EPOCH)
}

/// Which items a pass looks up.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Pass {
    /// Items without a catalogue row that were listed within the discovery window (the retry
    /// period plus a day), and every placeholder due for a retry, listed or not.
    Missing,
    /// Items named through the fallback namespace, checked longer ago than this
    /// many days.
    Recheck { days: u16 },
}

impl Pass {
    /// The stored pass its failed lookups are recorded under.
    const fn lookup(self) -> LookupPass {
        match self {
            Self::Missing => LookupPass::Name,
            Self::Recheck { .. } => LookupPass::Recheck,
        }
    }

    /// The name the log lines use.
    const fn label(self) -> &'static str {
        match self {
            Self::Missing => "name",
            Self::Recheck { .. } => "name re-check",
        }
    }
}

/// What one pass over the items did.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Resolved {
    /// Items a source knew, now stored with their data.
    pub(crate) found: u64,
    /// Items no source knew: placeholders until the retry period is over for
    /// [`Pass::Missing`], an unchanged name with a new check time for [`Pass::Recheck`].
    pub(crate) unresolved: u64,
}

/// Look up the items of `pass` one by one, `pause` apart.
///
/// The catalogue namespace is asked first and the fallback second (inside
/// [`CatalogueSource::item`]). A found item is stored with the namespace that
/// named it, so a catalogue hit switches a fallback item to the catalogue. For
/// [`Pass::Missing`] an item that no source knows becomes a placeholder with the
/// failure time, so the icon lookup still runs for it and it is asked for again
/// only after seven days; for [`Pass::Recheck`] it keeps its name and only the
/// check time moves. A transient failure is skipped for this run and leaves no
/// trace, so the next sync tries again. A stop request ends the pass early. The
/// tooltip of the fetched document is stored with the item (a document without
/// tooltip data records a miss), so the tooltip pass does not ask for it again; an item no
/// source knows gets a recorded miss too. The pass ends for this sync after
/// [`MAX_CONSECUTIVE_FAILURES`] failed requests in a row.
pub(crate) async fn run_pass(
    db: &Db,
    source: &dyn CatalogueSource,
    clock: &dyn Clock,
    monotonic: &dyn MonotonicClock,
    pause: Duration,
    stop: &Shutdown,
    pass: Pass,
) -> Result<Resolved, ScannerError> {
    let mut skipped: HashSet<ItemId> = HashSet::new();
    let mut attempts = Attempts::new(pass.lookup(), pass.label());
    let mut resolved = Resolved::default();
    let mut progress = Progress::start(pass.label(), monotonic);
    loop {
        let limit = i64::try_from(BATCH.saturating_add(skipped.len())).unwrap_or(i64::MAX);
        let batch: Vec<ItemId> = due(db, clock.now(), pass, limit)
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
            progress.advance(1);
            match source.item(id).await {
                Ok(Some(item)) => {
                    attempts.answered(db, id).await?;
                    upsert_resolved_item(db, &item, clock.now()).await?;
                    store_tooltip(db, id, item.tooltip.as_ref(), clock.now()).await?;
                    resolved.found = resolved.found.saturating_add(1);
                }
                Ok(None) => {
                    attempts.answered(db, id).await?;
                    not_found(db, pass, id, clock.now()).await?;
                    resolved.unresolved = resolved.unresolved.saturating_add(1);
                }
                Err(SourceError::Auth) => return Err(SourceError::Auth.into()),
                Err(e) => {
                    warn!(item = %id, error = %e, "item lookup failed, retrying at the next sync");
                    skipped.insert(id);
                    if attempts.failed(db, id, &e, clock.now()).await? {
                        return Ok(resolved);
                    }
                }
            }
        }
    }
}

async fn due(
    db: &Db,
    now: OffsetDateTime,
    pass: Pass,
    limit: i64,
) -> Result<Vec<ItemId>, ScannerError> {
    let ids = match pass {
        Pass::Missing => items_to_resolve(db, retry_before(now), limit).await?,
        Pass::Recheck { days } => {
            items_due_for_name_check(db, days_before(now, days), limit).await?
        }
    };
    Ok(ids)
}

async fn not_found(
    db: &Db,
    pass: Pass,
    id: ItemId,
    now: OffsetDateTime,
) -> Result<(), ScannerError> {
    match pass {
        Pass::Missing => record_lookup_failed(db, id, now).await?,
        Pass::Recheck { .. } => record_name_checked(db, id, now).await?,
    }
    // The same answer says there is no tooltip either: a recorded miss, so the API can tell
    // "looked up, nothing there" from "not fetched yet" (a stored better tooltip is kept).
    store_tooltip(db, id, None, now).await?;
    Ok(())
}
