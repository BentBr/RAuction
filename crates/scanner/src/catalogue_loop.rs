//! The catalogue task: the first sync at start, then one per period.
//!
//! The search part of a sync needs no listings and runs at once. The passes on listed items (names
//! the search missed, fallback re-checks, tooltips, icons) have nothing to work on before the first
//! scan round has stored its listings, so the first sync waits for that round, for a bounded time
//! (a failing or very slow round does not hold the catalogue back). A sync that found no listing at
//! all is repeated soon instead of after the whole period.

use std::sync::Arc;
use std::time::Duration;

use rauction_domain::{CatalogueSource, Clock};
use rauction_persistence::Db;
use tokio::sync::watch;
use tracing::{error, info, warn};

use crate::catalogue_sync::{CatalogueSettings, ListedSync, sync_listed, sync_search};
use crate::error::ScannerError;
use crate::shutdown::Shutdown;

/// When the catalogue is synced again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatalogueTiming {
    /// After a sync that had listings to work on.
    pub period: Duration,
    /// After a failed sync.
    pub retry: Duration,
    /// After a sync that found no listing at all: the first scan round has not stored any yet.
    pub soon: Duration,
    /// The longest the first sync waits for the first scan round before it runs the passes on
    /// listed items anyway.
    pub first_round_wait: Duration,
}

impl CatalogueTiming {
    /// A day, an hour, ten minutes and half an hour.
    pub const DEFAULT: Self = Self {
        period: Duration::from_hours(24),
        retry: Duration::from_hours(1),
        soon: Duration::from_mins(10),
        first_round_wait: Duration::from_mins(30),
    };
}

/// Sync the catalogue until `stop`. `first_round` turns true once the first scan round has
/// finished (also when it failed).
pub async fn catalogue_loop(
    db: Db,
    source: Arc<dyn CatalogueSource>,
    clock: Arc<dyn Clock>,
    settings: CatalogueSettings,
    timing: CatalogueTiming,
    mut first_round: watch::Receiver<bool>,
    mut stop: Shutdown,
) {
    let mut gate_open = false;
    while !stop.is_requested() {
        let synced = sync_once(
            &db,
            &*source,
            &*clock,
            &settings,
            timing,
            &mut first_round,
            &mut gate_open,
            &stop,
        )
        .await;
        let wait = match synced {
            Ok(listed) if listed.had_listings => timing.period,
            Ok(_) => {
                info!("no listing yet, the catalogue is synced again soon");
                timing.soon
            }
            Err(e) => {
                error!(error = %e, "catalogue sync failed, retrying later");
                timing.retry
            }
        };
        tokio::select! {
            () = tokio::time::sleep(wait) => {}
            () = stop.wait() => {}
        }
    }
}

/// One sync: the search, then (after the first scan round, once) the passes on listed items.
#[expect(
    clippy::too_many_arguments,
    reason = "the loop's own state and its collaborators, passed once"
)]
async fn sync_once(
    db: &Db,
    source: &dyn CatalogueSource,
    clock: &dyn Clock,
    settings: &CatalogueSettings,
    timing: CatalogueTiming,
    first_round: &mut watch::Receiver<bool>,
    gate_open: &mut bool,
    stop: &Shutdown,
) -> Result<ListedSync, ScannerError> {
    let searched = sync_search(db, source, clock, stop).await?;
    if !*gate_open {
        wait_for_first_round(first_round, timing.first_round_wait, stop).await;
        *gate_open = true;
    }
    if stop.is_requested() {
        return Ok(ListedSync { found: 0, had_listings: true });
    }
    sync_listed(db, source, clock, settings, searched, stop).await
}

/// Wait until the first scan round is done, `limit` has passed or `stop` is requested.
async fn wait_for_first_round(
    first_round: &mut watch::Receiver<bool>,
    limit: Duration,
    stop: &Shutdown,
) {
    let mut stop = stop.clone();
    let done = async { first_round.wait_for(|done| *done).await.is_ok() };
    tokio::select! {
        waited = tokio::time::timeout(limit, done) => {
            if waited.is_err() {
                warn!(
                    waited_secs = limit.as_secs(),
                    "the first scan round has not finished, running the passes on listed items anyway"
                );
            }
        }
        () = stop.wait() => {}
    }
}
