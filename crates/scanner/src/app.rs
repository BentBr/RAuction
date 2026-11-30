//! Wiring: configuration, database, Blizzard client, the scan loop, the catalogue
//! task and signal handling.

use std::sync::Arc;
use std::time::Duration;

use rauction_blizzard::BlizzardClient;
use rauction_config::ScanSettings;
use rauction_domain::{AuctionSource, Clock, SystemClock};
use rauction_persistence::{Db, ensure_installation};
use time::Date;
use tokio::signal::unix::{SignalKind, signal};
use tracing::{error, info};

use crate::catalogue_sync::sync_catalogue;
use crate::error::ScannerError;
use crate::prune::{prune, prune_due};
use crate::runner::Scanner;
use crate::scan::ScanReport;
use crate::settings::{Settings, blizzard_config, schedule};
use crate::shutdown::{Shutdown, ShutdownTrigger};

/// The catalogue is synced again after this long.
const CATALOGUE_PERIOD: Duration = Duration::from_hours(24);
/// A failed catalogue sync is retried after this long.
const CATALOGUE_RETRY: Duration = Duration::from_hours(1);

/// Run until SIGTERM or SIGINT: the scan loop here, the catalogue sync in its
/// own task so it never delays a scan.
///
/// # Errors
/// Startup failures: database, installation mismatch, HTTP client, settings, signals.
pub async fn run(settings: Settings) -> Result<(), ScannerError> {
    let db = Db::connect(&settings.database.url).await?;
    ensure_installation(&db, &settings.blizzard.region, settings.blizzard.ruleset_id).await?;
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let client =
        Arc::new(BlizzardClient::new(blizzard_config(&settings.blizzard), Arc::clone(&clock))?);
    let cadence = schedule(&settings.scan)?;

    let (trigger, stop) = Shutdown::channel();
    listen_for_shutdown(trigger)?;
    info!(
        region = %settings.blizzard.region, ruleset = settings.blizzard.ruleset_id,
        "scanner started"
    );

    let catalogue = tokio::spawn(catalogue_loop(
        db.clone(),
        Arc::clone(&client),
        Arc::clone(&clock),
        settings.scan.item_lookups_per_second,
        stop.clone(),
    ));

    let source: Arc<dyn AuctionSource> = client;
    let mut scanner = Scanner::new(source, Arc::clone(&clock), cadence);
    scan_loop(&db, &mut scanner, &*clock, &settings.scan, stop).await;

    if let Err(e) = catalogue.await {
        error!(error = %e, "the catalogue task ended abnormally");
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
    scan: &ScanSettings,
    mut stop: Shutdown,
) {
    let mut last_pruned: Option<Date> = None;
    while !stop.is_requested() {
        let started = clock.now();
        let report = scanner.run_due(db, &stop).await;
        if report != ScanReport::default() {
            let elapsed = clock.now().unix_timestamp().saturating_sub(started.unix_timestamp());
            info!(
                stored = report.stored, unchanged = report.unchanged, failed = report.failed,
                rejected = report.rejected, elapsed_secs = elapsed,
                next_check = ?scanner.next_wake(), "scan round"
            );
        }
        if prune_due(last_pruned, clock.now()) {
            match prune(db, clock, scan).await {
                Ok(pruned) => {
                    last_pruned = Some(clock.now().date());
                    info!(
                        scans = pruned.scans,
                        listings = pruned.listings,
                        item_stats = pruned.item_stats,
                        sales_est = pruned.sales_est,
                        "pruned"
                    );
                }
                Err(e) => error!(error = %e, "prune failed, retrying next round"),
            }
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
    mut stop: Shutdown,
) {
    while !stop.is_requested() {
        let wait = match sync_catalogue(&db, &*client, &*clock, lookups_per_second, &stop).await {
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
