//! Wiring: configuration, database, Blizzard client, the scan loop, the catalogue
//! task and signal handling.

use std::sync::Arc;
use std::time::Duration;

use rauction_blizzard::BlizzardClient;
use rauction_domain::{AuctionSource, Clock, Schedule, SystemClock};
use rauction_persistence::{Db, ensure_installation};
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::watch;
use tracing::{error, info};

use crate::catalogue_sync::sync_catalogue;
use crate::error::ScannerError;
use crate::prune::{PruneLimits, prune_loop};
use crate::runner::Scanner;
use crate::scan::ScanReport;
use crate::settings::{Settings, blizzard_config, house_sets, schedule};
use crate::shutdown::{Shutdown, ShutdownTrigger};

/// The catalogue is synced again after this long.
const CATALOGUE_PERIOD: Duration = Duration::from_hours(24);
/// A failed catalogue sync is retried after this long.
const CATALOGUE_RETRY: Duration = Duration::from_hours(1);

/// Run until SIGTERM or SIGINT: the scan loop here, the catalogue sync in its
/// own task so it never delays a scan.
///
/// The signal handlers are installed before anything else, so a signal that arrives while the
/// scanner is still connecting stops it cleanly instead of killing it half-way.
///
/// # Errors
/// Startup failures: database, installation mismatch, HTTP client, settings, signals.
pub async fn run(settings: Settings) -> Result<(), ScannerError> {
    let (trigger, stop) = Shutdown::channel();
    listen_for_shutdown(trigger)?;
    serve(settings, stop).await
}

/// What the scan loop needs, once start-up is done.
struct Started {
    db: Db,
    client: Arc<BlizzardClient>,
    clock: Arc<dyn Clock>,
    cadence: Schedule,
}

/// Connect, check the installation and build the Blizzard client.
async fn start(settings: &Settings) -> Result<Started, ScannerError> {
    let db = Db::connect(&settings.database.url).await?;
    ensure_installation(&db, &settings.blizzard.region).await?;
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let client =
        Arc::new(BlizzardClient::new(blizzard_config(&settings.blizzard), Arc::clone(&clock))?);
    let cadence = schedule(&settings.scan)?;
    Ok(Started { db, client, clock, cadence })
}

/// [`run`] with the shutdown observer given: scan until `stop` fires. A request that comes
/// while start-up is still running ends the scanner without scanning anything.
///
/// # Errors
/// Startup failures: database, installation mismatch, HTTP client, settings.
pub async fn serve(settings: Settings, mut stop: Shutdown) -> Result<(), ScannerError> {
    let started = tokio::select! {
        started = start(&settings) => started?,
        () = stop.wait() => {
            info!("shutdown requested during start-up, scanner stopped");
            return Ok(());
        }
    };
    let Started { db, client, clock, cadence } = started;
    info!(
        region = %settings.blizzard.region, "scanner started"
    );

    let catalogue = tokio::spawn(catalogue_loop(
        db.clone(),
        Arc::clone(&client),
        Arc::clone(&clock),
        settings.scan.item_lookups_per_second,
        settings.scan.item_fallback_recheck_days,
        settings.scan.item_tooltip_recheck_days,
        stop.clone(),
    ));

    // The prune waits for the first scan round, then runs beside the scan loop.
    let (round_done, first_round) = watch::channel(false);
    let prune = tokio::spawn(prune_loop(
        db.clone(),
        Arc::clone(&clock),
        settings.scan.clone(),
        PruneLimits::DEFAULT,
        first_round,
        stop.clone(),
    ));

    let source: Arc<dyn AuctionSource> = client;
    let mut scanner =
        Scanner::new(source, Arc::clone(&clock), cadence, house_sets(&settings.installation))
            .with_stats_retention_days(settings.scan.retention_item_stats_days);
    scan_loop(&db, &mut scanner, &*clock, &round_done, stop).await;

    if let Err(e) = catalogue.await {
        error!(error = %e, "the catalogue task ended abnormally");
    }
    if let Err(e) = prune.await {
        error!(error = %e, "the prune task ended abnormally");
    }
    info!("scanner stopped");
    Ok(())
}

fn listen_for_shutdown(trigger: ShutdownTrigger) -> Result<(), ScannerError> {
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    tokio::spawn(async move {
        tokio::select! {
            _ = terminate.recv() => info!("SIGTERM received, finishing the current house"),
            _ = interrupt.recv() => info!("SIGINT received, finishing the current house"),
        }
        trigger.trigger();
    });
    Ok(())
}

async fn scan_loop(
    db: &Db,
    scanner: &mut Scanner,
    clock: &dyn Clock,
    round_done: &watch::Sender<bool>,
    mut stop: Shutdown,
) {
    while !stop.is_requested() {
        let started = clock.now();
        let report = scanner.run_due(db, &stop).await;
        round_done.send_replace(true);
        if report != ScanReport::default() {
            let elapsed = clock.now().unix_timestamp().saturating_sub(started.unix_timestamp());
            info!(
                stored = report.stored, unchanged = report.unchanged, failed = report.failed,
                rejected = report.rejected, elapsed_secs = elapsed,
                next_check = ?scanner.next_wake(), "scan round"
            );
        }
        tokio::select! {
            () = tokio::time::sleep(scanner.sleep_for()) => {}
            () = stop.wait() => {}
        }
    }
}

async fn catalogue_loop(
    db: Db,
    client: Arc<BlizzardClient>,
    clock: Arc<dyn Clock>,
    lookups_per_second: u32,
    recheck_days: u16,
    tooltip_recheck_days: u16,
    mut stop: Shutdown,
) {
    while !stop.is_requested() {
        let sync = sync_catalogue(
            &db,
            &*client,
            &*clock,
            lookups_per_second,
            recheck_days,
            tooltip_recheck_days,
            &stop,
        );
        let wait = match sync.await {
            Ok(_) => CATALOGUE_PERIOD,
            Err(e) => {
                error!(error = %e, "catalogue sync failed, retrying later");
                CATALOGUE_RETRY
            }
        };
        tokio::select! {
            () = tokio::time::sleep(wait) => {}
            () = stop.wait() => {}
        }
    }
}
