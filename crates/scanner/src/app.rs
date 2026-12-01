//! Wiring: configuration, database, Blizzard client, the scan loop, the catalogue
//! task and signal handling.

use std::sync::Arc;

use rauction_blizzard::BlizzardClient;
use rauction_domain::{
    AuctionSource, CatalogueSource, Clock, MonotonicClock, Schedule, SystemClock, SystemMonotonic,
};
use rauction_persistence::{Db, ensure_installation};
use time::Duration;
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::watch;
use tracing::{debug, error, info};

use crate::catalogue_loop::{CatalogueClocks, CatalogueTiming, catalogue_loop};
use crate::catalogue_sync::CatalogueSettings;
use crate::error::ScannerError;
use crate::prune::{PruneLimits, prune_loop};
use crate::round_log::{RoundLog, RoundLogger};
use crate::runner::Scanner;
use crate::settings::{Settings, blizzard_config, house_sets, schedule};
use crate::shutdown::{Shutdown, ShutdownTrigger};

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

    // Both background tasks wait for the first scan round: the prune and the passes on listed
    // items have nothing to work on before it has stored its listings.
    let (round_done, first_round) = watch::channel(false);
    let monotonic: Arc<dyn MonotonicClock> = Arc::new(SystemMonotonic::new());
    let client_for_catalogue = Arc::clone(&client);
    let catalogue_source: Arc<dyn CatalogueSource> = client_for_catalogue;
    let catalogue = tokio::spawn(catalogue_loop(
        db.clone(),
        catalogue_source,
        CatalogueClocks { wall: Arc::clone(&clock), monotonic: Arc::clone(&monotonic) },
        CatalogueSettings {
            lookups_per_second: settings.scan.item_lookups_per_second,
            recheck_days: settings.scan.item_fallback_recheck_days,
            tooltip_recheck_days: settings.scan.item_tooltip_recheck_days,
        },
        CatalogueTiming::DEFAULT,
        first_round.clone(),
        stop.clone(),
    ));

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
            .with_stats_retention_days(settings.scan.retention_item_stats_days)
            .with_timer(monotonic);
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
    let mut logger = RoundLogger::default();
    while !stop.is_requested() {
        let started = clock.now();
        let report = scanner.run_due(db, &stop).await;
        round_done.send_replace(true);
        let elapsed = clock.now().unix_timestamp().saturating_sub(started.unix_timestamp());
        match logger.decide(&report, clock.now(), scanner.oldest_publication()) {
            RoundLog::Info => info!(
                stored = report.stored, unchanged = report.unchanged, failed = report.failed,
                rejected = report.rejected, elapsed_secs = elapsed,
                next_check = ?scanner.next_wake(), "scan round"
            ),
            RoundLog::Debug => debug!(
                unchanged = report.unchanged, elapsed_secs = elapsed,
                next_check = ?scanner.next_wake(), "scan round, nothing new"
            ),
            RoundLog::Summary { checks, oldest_publication_age } => info!(
                checks,
                oldest_publication_age_secs = oldest_publication_age.map(Duration::whole_seconds),
                next_expected_publication = ?scanner.next_expected_publication(),
                "{checks} checks since the last summary, all unchanged"
            ),
        }
        tokio::select! {
            () = tokio::time::sleep(scanner.sleep_for()) => {}
            () = stop.wait() => {}
        }
    }
}
