use sqlx::PgPool;

use crate::error::PersistenceError;

/// Make sure this database serves exactly `region`.
///
/// Stores the region when the database is new. Idempotent for the same region. The rulesets
/// of a region are all scanned into the same database, so nothing about them is stored.
///
/// # Errors
/// [`PersistenceError::InstallationMismatch`] when a different region is stored,
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn ensure_installation(pool: &PgPool, region: &str) -> Result<(), PersistenceError> {
    let mut tx = pool.begin().await?;
    sqlx::query!(
        "INSERT INTO installation (region) VALUES ($1) ON CONFLICT (only_row) DO NOTHING",
        region,
    )
    .execute(&mut *tx)
    .await?;
    let stored = sqlx::query!("SELECT region FROM installation").fetch_one(&mut *tx).await?;
    tx.commit().await?;

    if stored.region == region {
        return Ok(());
    }
    Err(PersistenceError::InstallationMismatch {
        stored: stored.region,
        configured: region.to_owned(),
    })
}
