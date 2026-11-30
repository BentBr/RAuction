use sqlx::PgPool;

use crate::error::{InstallationKey, PersistenceError};

/// Make sure this database serves exactly `region` and `ruleset_id`.
///
/// Stores the pair when the database is new. Idempotent for the same pair.
///
/// # Errors
/// [`PersistenceError::InstallationMismatch`] when a different pair is stored,
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn ensure_installation(
    pool: &PgPool,
    region: &str,
    ruleset_id: i32,
) -> Result<(), PersistenceError> {
    let mut tx = pool.begin().await?;
    sqlx::query!(
        "INSERT INTO installation (region, ruleset_id) VALUES ($1, $2) \
         ON CONFLICT (only_row) DO NOTHING",
        region,
        ruleset_id,
    )
    .execute(&mut *tx)
    .await?;
    let stored =
        sqlx::query!("SELECT region, ruleset_id FROM installation").fetch_one(&mut *tx).await?;
    tx.commit().await?;

    if stored.region == region && stored.ruleset_id == ruleset_id {
        return Ok(());
    }
    Err(PersistenceError::InstallationMismatch {
        stored: InstallationKey { region: stored.region, ruleset_id: stored.ruleset_id },
        configured: InstallationKey { region: region.to_owned(), ruleset_id },
    })
}
