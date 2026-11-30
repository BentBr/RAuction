//! Applies `migrations/` to the database in `DATABASE_URL` and exits.

use anyhow::Context;
use rauction_config::DatabaseSettings;
use rauction_persistence::connect;

static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("../../migrations");

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let settings = DatabaseSettings::from_env().context("reading DATABASE_URL")?;
    let pool = connect(&settings.url).await.context("connecting to the database")?;
    MIGRATOR.run(&pool).await.context("applying migrations")?;
    tracing::info!(migrations = MIGRATOR.iter().count(), "migrations applied");
    Ok(())
}
