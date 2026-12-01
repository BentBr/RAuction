//! The API binary: reads the environment, checks the installation, serves HTTP.
//!
//! `rauction-api --get <path>` instead asks the running API of this container for
//! `path` and prints the body (exit code 0 on 200); `--healthcheck` does the same
//! for `/api/v1/health` without output. The compose healthcheck uses it.

use std::io::Write;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use actix_web::HttpServer;
use anyhow::Context;
use rauction_api::{AppState, build_app, probe, tracing_setup};
use rauction_config::{ApiSettings, DatabaseSettings, DealSettings, InstallationSettings};
use rauction_domain::{Clock, HouseSet, SystemClock};
use rauction_persistence::{ConnectOptions, Db, verify_installation};
use tracing::{error, info};

const HEALTH_PATH: &str = "/api/v1/health";

fn main() -> ExitCode {
    tracing_setup::init_tracing();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let outcome = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [] => actix_web::rt::System::new().block_on(serve()).map(|()| ExitCode::SUCCESS),
        ["--healthcheck"] => ask(HEALTH_PATH, false),
        ["--get", path] => ask(path, true),
        _ => Err(anyhow::anyhow!("usage: rauction-api [--healthcheck | --get <path>]")),
    };
    outcome.unwrap_or_else(|failure| {
        error!(error = %format!("{failure:#}"), "the API stopped");
        ExitCode::FAILURE
    })
}

/// Ask the API of this container for `path`.
fn ask(path: &str, print: bool) -> anyhow::Result<ExitCode> {
    let api = ApiSettings::from_env().context("reading the API settings")?;
    let reply = probe::get(&probe::loopback(&api.bind)?, path).context("asking the API")?;
    if print {
        let mut out = std::io::stdout().lock();
        writeln!(out, "{}", reply.body).context("writing the answer")?;
    }
    Ok(if reply.status == 200 { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

#[expect(
    clippy::future_not_send,
    reason = "the actix server is not Send; it runs on the current-thread system runtime"
)]
async fn serve() -> anyhow::Result<()> {
    let database = DatabaseSettings::from_env().context("reading the database settings")?;
    let installation =
        InstallationSettings::from_env().context("reading the installation settings")?;
    let api = ApiSettings::from_env().context("reading the API settings")?;
    let deals = DealSettings::from_env().context("reading the deal settings")?;

    let options = ConnectOptions {
        statement_timeout: Some(Duration::from_millis(api.db_statement_timeout_ms)),
    };
    // The API only reads: every connection refuses writes, whatever the role may do.
    let db = Db::connect_read_only(&database.url, &options)
        .await
        .context("connecting to the database")?;
    verify_installation(&db, &installation.region).await.context("checking the installation")?;

    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let house_sets = installation
        .house_sets
        .iter()
        .map(|set| HouseSet::from_ids(&set.key, set.houses()))
        .collect();
    let state = AppState::new(db, clock, deals)
        .with_house_sets(house_sets)
        .with_scan_interval_seconds(
            i64::try_from(api.scan_interval_seconds)
                .context("SCAN_INTERVAL_SECONDS does not fit a duration")?,
        )
        .with_expected_period_seconds(
            i64::try_from(api.expected_period_seconds)
                .context("SCAN_EXPECTED_PERIOD_SECONDS does not fit a duration")?,
        );
    let origins = api.cors_origin_list();
    info!(
        bind = %api.bind, statement_timeout_ms = api.db_statement_timeout_ms, region = %installation.region,
        cors_origins = origins.len(), "api started"
    );
    HttpServer::new(move || build_app(state.clone(), &origins))
        .bind(&api.bind)
        .with_context(|| format!("binding {}", api.bind))?
        .run()
        .await
        .context("serving")?;
    Ok(())
}
