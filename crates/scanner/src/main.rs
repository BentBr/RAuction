//! The scanner binary: reads the environment, then runs until SIGTERM.

use anyhow::Context;
use rauction_scanner::{Settings, run};

/// Log filter when `RUST_LOG` is not set. sqlx warns about every statement over
/// a second, and loading a big snapshot legitimately takes longer: that stays out
/// of the default log.
const DEFAULT_LOG_FILTER: &str = "info,sqlx::query=error";

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(DEFAULT_LOG_FILTER)),
        )
        .init();

    let settings = Settings::from_env().context("reading the configuration")?;
    run(settings).await.context("running the scanner")?;
    Ok(())
}
