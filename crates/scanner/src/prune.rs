//! Retention in the background: deleting in bounded batches, once per UTC day.

use std::sync::Arc;
use std::time::Duration;

use rauction_config::ScanSettings;
use rauction_domain::Clock;
use rauction_persistence::Db;
use rauction_persistence::prune::{Pruned, Retention, prune_batch};
use time::{Date, OffsetDateTime, UtcOffset};
use tokio::sync::watch;
use tracing::{error, info};

use crate::error::ScannerError;
use crate::shutdown::Shutdown;

/// How a prune paces itself, so it never starves the scan loop of the database.
#[derive(Debug, Clone, Copy)]
pub struct PruneLimits {
    /// Rows deleted per table and statement.
    pub batch_rows: i64,
    /// Pause between batches.
    pub pause: Duration,
    /// How often the background task looks at the clock for a new UTC day.
    pub check_every: Duration,
}

impl PruneLimits {
    pub const DEFAULT: Self = Self {
        batch_rows: 10_000,
        pause: Duration::from_millis(250),
        check_every: Duration::from_mins(5),
    };
}

/// The outcome of one [`prune`].
#[derive(Debug, Clone, Copy)]
pub struct PruneRun {
    pub pruned: Pruned,
    /// False when a stop request ended it before everything old was deleted.
    pub completed: bool,
}

/// Delete everything past its retention window, batch by batch.
///
/// Windows are measured from the clock's now. Each batch commits on its own and a
/// pause follows it. A stop request ends the run at the next batch boundary; a
/// later run continues.
///
/// # Errors
/// [`ScannerError::Persistence`] on a database failure (committed batches stay).
pub async fn prune(
    db: &Db,
    clock: &dyn Clock,
    settings: &ScanSettings,
    limits: &PruneLimits,
    stop: &Shutdown,
) -> Result<PruneRun, ScannerError> {
    let retention = Retention {
        scans_days: settings.retention_scans_days,
        ended_listings_days: settings.retention_ended_listings_days,
        item_stats_days: settings.retention_item_stats_days,
        item_daily_days: settings.retention_item_daily_days,
    };
    let mut waiting = stop.clone();
    let mut total = Pruned::default();
    loop {
        if stop.is_requested() {
            return Ok(PruneRun { pruned: total, completed: false });
        }
        let batch = prune_batch(db, clock.now(), &retention, limits.batch_rows).await?;
        total = total.then(batch);
        if !batch.more {
            return Ok(PruneRun { pruned: total, completed: true });
        }
        tokio::select! {
            () = tokio::time::sleep(limits.pause) => {}
            () = waiting.wait() => {}
        }
    }
}

/// True on the first check of each UTC day: `last_pruned` is the UTC day of the
/// last completed prune.
#[must_use]
pub fn prune_due(last_pruned: Option<Date>, now: OffsetDateTime) -> bool {
    last_pruned != Some(now.to_offset(UtcOffset::UTC).date())
}

/// The prune task: waits until the first scan round has completed, then prunes
/// once per UTC day until `stop`. Runs beside the scan loop, never inside it.
pub async fn prune_loop(
    db: Db,
    clock: Arc<dyn Clock>,
    settings: ScanSettings,
    limits: PruneLimits,
    mut first_round: watch::Receiver<bool>,
    mut stop: Shutdown,
) {
    let first = async { first_round.wait_for(|done| *done).await.is_ok() };
    tokio::select! {
        started = first => if !started { return },
        () = stop.wait() => return,
    }
    let mut last_pruned: Option<Date> = None;
    while !stop.is_requested() {
        let now = clock.now();
        if prune_due(last_pruned, now) {
            match prune(&db, &*clock, &settings, &limits, &stop).await {
                Ok(run) => {
                    info!(
                        scans = run.pruned.scans,
                        listings = run.pruned.listings,
                        item_stats = run.pruned.item_stats,
                        sales_est = run.pruned.sales_est,
                        item_daily = run.pruned.item_daily,
                        lookup_failures = run.pruned.lookup_failures,
                        completed = run.completed,
                        "pruned"
                    );
                    if run.completed {
                        last_pruned = Some(now.to_offset(UtcOffset::UTC).date());
                    }
                }
                Err(e) => error!(error = %e, "prune failed, retrying later"),
            }
        }
        tokio::select! {
            () = tokio::time::sleep(limits.check_every) => {}
            () = stop.wait() => {}
        }
    }
}
