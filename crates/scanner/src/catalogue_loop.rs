//! The catalogue task: the first sync at start, then one per period.
//!
//! The search part of a sync needs no listings and runs at once. The passes on listed items (names
//! the search missed, fallback re-checks, tooltips, icons) have nothing to work on before the first
//! scan round has stored its listings, so the first sync waits for that round, for a bounded time
//! (a failing or very slow round does not hold the catalogue back); when listings are already stored
//! (a restart) it does not wait at all. A sync that found no listing is followed soon, not after
//! the whole period, by the passes on listed items only: the search is not repeated before the
//! period is over or a search failed.

use std::sync::Arc;
use std::time::Duration;

use rauction_domain::{CatalogueSource, Clock, MonotonicClock};
use rauction_persistence::Db;
use rauction_persistence::catalogue::has_active_listings;
use tokio::sync::watch;
use tracing::{error, info, warn};

use crate::catalogue_sync::{CatalogueSettings, sync_listed, sync_search};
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

/// The two clocks of the loop: the wall clock for stored times and the monotonic one for how
/// long a pass has been running.
#[derive(Debug, Clone)]
pub struct CatalogueClocks {
    pub wall: Arc<dyn Clock>,
    pub monotonic: Arc<dyn MonotonicClock>,
}

/// Sync the catalogue until `stop`. `first_round` turns true once the first scan round has
/// finished (also when it failed).
pub async fn catalogue_loop(
    db: Db,
    source: Arc<dyn CatalogueSource>,
    clocks: CatalogueClocks,
    settings: CatalogueSettings,
    timing: CatalogueTiming,
    mut first_round: watch::Receiver<bool>,
    mut stop: Shutdown,
) {
    // Listings that are stored when the loop starts (a restart) need no wait for a fresh scan
    // round. Listings that appear while the first sync runs belong to the round in progress,
    // which may not have reached every house yet: the wait ends with that round.
    let listings_at_start = has_active_listings(&db).await.unwrap_or_else(|e| {
        warn!(error = %e, "could not tell whether listings are stored, waiting for the first scan round");
        false
    });
    let mut cycle = Cycle { search_due: true, gate_open: listings_at_start };
    while !stop.is_requested() {
        let wait = sync_once(
            &db,
            &*source,
            &clocks,
            &settings,
            timing,
            &mut first_round,
            &mut cycle,
            &stop,
        )
        .await;
        tokio::select! {
            () = tokio::time::sleep(wait) => {}
            () = stop.wait() => {}
        }
    }
}

/// What carries over from one sync to the next.
struct Cycle {
    /// The search part has to run: at start, after the period and after a failed search. A repeat
    /// because no listing existed only runs the passes on listed items.
    search_due: bool,
    /// The wait for the first scan round is over (or was not needed).
    gate_open: bool,
}

/// One sync: the search when it is due, then (after the first scan round, once) the passes on
/// listed items. Returns how long to wait for the next one.
///
/// A failed search does not keep the passes on listed items from running; it is retried after
/// `retry`, and so is a failed pass.
#[expect(
    clippy::too_many_arguments,
    reason = "the loop's own state and its collaborators, passed once"
)]
async fn sync_once(
    db: &Db,
    source: &dyn CatalogueSource,
    clocks: &CatalogueClocks,
    settings: &CatalogueSettings,
    timing: CatalogueTiming,
    first_round: &mut watch::Receiver<bool>,
    cycle: &mut Cycle,
    stop: &Shutdown,
) -> Duration {
    let mut searched = 0;
    let mut failed = false;
    if cycle.search_due {
        match sync_search(db, source, &*clocks.wall, &*clocks.monotonic, stop).await {
            Ok(stored) => {
                searched = stored;
                cycle.search_due = false;
            }
            Err(e) => {
                error!(error = %e, "catalogue search failed, retrying later");
                failed = true;
            }
        }
    }
    if !cycle.gate_open {
        wait_for_first_round(first_round, timing.first_round_wait, stop).await;
        cycle.gate_open = true;
    }
    if stop.is_requested() {
        return timing.period;
    }
    match sync_listed(db, source, &*clocks.wall, &*clocks.monotonic, settings, searched, stop).await
    {
        Err(e) => {
            error!(error = %e, "catalogue sync failed, retrying later");
            timing.retry
        }
        Ok(_) if failed => timing.retry,
        Ok(listed) if listed.had_listings => {
            cycle.search_due = true;
            timing.period
        }
        Ok(_) => {
            info!("no listing yet, the passes on listed items run again soon");
            timing.soon
        }
    }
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
