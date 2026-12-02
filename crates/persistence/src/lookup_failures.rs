//! Failed lookups of single items.
//!
//! A pass does not start with the same failing items every time. It lists the items that
//! never failed, or that were looked up successfully since, first; the failed ones only fill up
//! what is left of the limit: the oldest failure first, the most recently failed last. The
//! daily prune removes rows older than the discovery window.

use rauction_domain::ItemId;
use sqlx::PgPool;
use time::OffsetDateTime;

use crate::error::PersistenceError;

/// The pass a failed lookup belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LookupPass {
    /// Items without a catalogue row, and placeholders.
    Name,
    /// Names that came from the fallback namespace, due a re-check.
    Recheck,
    Icon,
    Tooltip,
}

impl LookupPass {
    /// Every pass.
    pub const ALL: [Self; 4] = [Self::Name, Self::Recheck, Self::Icon, Self::Tooltip];

    /// The stored text.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Recheck => "recheck",
            Self::Icon => "icon",
            Self::Tooltip => "tooltip",
        }
    }
}

/// Remember that the lookup of `item` in `pass` failed at `now`; the row of an earlier
/// failure moves to `now`.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn record_failed(
    pool: &PgPool,
    item: ItemId,
    pass: LookupPass,
    now: OffsetDateTime,
) -> Result<(), PersistenceError> {
    sqlx::query!(
        "INSERT INTO lookup_failures (item_id, kind, failed_at) VALUES ($1, $2, $3) \
         ON CONFLICT (item_id, kind) DO UPDATE SET failed_at = EXCLUDED.failed_at",
        item.0,
        pass.as_str(),
        now,
    )
    .execute(pool)
    .await?;
    Ok(())
}

/// Forget the failure of `item` in `pass`, after the lookup got an answer.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn clear_failed(
    pool: &PgPool,
    item: ItemId,
    pass: LookupPass,
) -> Result<(), PersistenceError> {
    sqlx::query!(
        "DELETE FROM lookup_failures WHERE item_id = $1 AND kind = $2",
        item.0,
        pass.as_str()
    )
    .execute(pool)
    .await?;
    Ok(())
}
