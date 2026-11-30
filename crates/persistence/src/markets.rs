//! Markets: the auction houses of the installation's ruleset.

use rauction_domain::{House, HouseId, SnapshotKind};
use sqlx::PgPool;
use time::OffsetDateTime;

use crate::error::PersistenceError;

/// One stored market with its scan bookkeeping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarketRow {
    pub house_id: HouseId,
    pub name: String,
    pub items_checked_at: Option<OffsetDateTime>,
    pub items_modified_at: Option<OffsetDateTime>,
    pub commodities_checked_at: Option<OffsetDateTime>,
    pub commodities_modified_at: Option<OffsetDateTime>,
}

/// Insert new houses and rename known ones; check and modified times are kept.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn upsert(pool: &PgPool, houses: &[House]) -> Result<(), PersistenceError> {
    let ids: Vec<i32> = houses.iter().map(|h| h.id.0).collect();
    let names: Vec<String> = houses.iter().map(|h| h.name.clone()).collect();
    sqlx::query!(
        "INSERT INTO markets (house_id, name) \
         SELECT * FROM UNNEST($1::int4[], $2::text[]) \
         ON CONFLICT (house_id) DO UPDATE SET name = EXCLUDED.name",
        &ids,
        &names,
    )
    .execute(pool)
    .await?;
    Ok(())
}

/// All markets ordered by house ID.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn list(pool: &PgPool) -> Result<Vec<MarketRow>, PersistenceError> {
    let rows = sqlx::query!(
        "SELECT house_id, name, items_checked_at, items_modified_at, \
                commodities_checked_at, commodities_modified_at \
         FROM markets ORDER BY house_id"
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| MarketRow {
            house_id: HouseId(r.house_id),
            name: r.name,
            items_checked_at: r.items_checked_at,
            items_modified_at: r.items_modified_at,
            commodities_checked_at: r.commodities_checked_at,
            commodities_modified_at: r.commodities_modified_at,
        })
        .collect())
}

/// Record that `kind` of this house was checked at `now` (also on a 304).
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn touch_checked(
    pool: &PgPool,
    house: HouseId,
    kind: SnapshotKind,
    now: OffsetDateTime,
) -> Result<(), PersistenceError> {
    match kind {
        SnapshotKind::Items => {
            sqlx::query!(
                "UPDATE markets SET items_checked_at = $2 WHERE house_id = $1",
                house.0,
                now,
            )
            .execute(pool)
            .await?;
        }
        SnapshotKind::Commodities => {
            sqlx::query!(
                "UPDATE markets SET commodities_checked_at = $2 WHERE house_id = $1",
                house.0,
                now,
            )
            .execute(pool)
            .await?;
        }
    }
    Ok(())
}
