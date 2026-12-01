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
    same_region(stored.region, region)
}

/// Check, without writing, that this database serves `region` (for a process whose connections
/// are read-only).
///
/// A database that stores no region yet passes: the scanner stores it when it starts.
///
/// # Errors
/// [`PersistenceError::InstallationMismatch`] when a different region is stored,
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn verify_installation(pool: &PgPool, region: &str) -> Result<(), PersistenceError> {
    let stored = sqlx::query!("SELECT region FROM installation").fetch_optional(pool).await?;
    stored.map_or(Ok(()), |row| same_region(row.region, region))
}

fn same_region(stored: String, configured: &str) -> Result<(), PersistenceError> {
    if stored == configured {
        return Ok(());
    }
    Err(PersistenceError::InstallationMismatch { stored, configured: configured.to_owned() })
}
