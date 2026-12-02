//! Markets: the configured auction houses, each with its ruleset and faction.

use rauction_domain::{Faction, House, HouseAssignment, HouseId, SnapshotKind};
use sqlx::PgPool;
use time::OffsetDateTime;

use crate::error::{PersistenceError, stored_opt};

/// One stored market with its scan bookkeeping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarketRow {
    pub house_id: HouseId,
    pub name: String,
    /// The configured ruleset key; `None` for a house no configured set names.
    pub ruleset: Option<String>,
    /// The faction of the house within its ruleset; `None` together with `ruleset`.
    pub faction: Option<Faction>,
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

/// Set the ruleset and faction of every configured house and clear them on every other market.
///
/// A house that is configured but not stored yet is skipped (it gets them when it is upserted
/// and this runs again). One transaction, so readers never see a half-assigned set.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn assign_sets(
    pool: &PgPool,
    assignments: &[HouseAssignment],
) -> Result<(), PersistenceError> {
    let houses: Vec<i32> = assignments.iter().map(|a| a.house.0).collect();
    let rulesets: Vec<String> = assignments.iter().map(|a| a.ruleset.clone()).collect();
    let factions: Vec<String> = assignments.iter().map(|a| a.faction.as_str().to_owned()).collect();
    let mut tx = pool.begin().await?;
    sqlx::query!(
        "UPDATE markets SET ruleset = NULL, faction = NULL \
         WHERE (ruleset IS NOT NULL OR faction IS NOT NULL) AND house_id <> ALL($1::int4[])",
        &houses,
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE markets m SET ruleset = a.ruleset, faction = a.faction \
         FROM UNNEST($1::int4[], $2::text[], $3::text[]) AS a(house_id, ruleset, faction) \
         WHERE m.house_id = a.house_id",
        &houses,
        &rulesets,
        &factions,
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// All markets ordered by house ID.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure, [`PersistenceError::UnknownStored`] for a
/// stored faction outside its set.
pub async fn list(pool: &PgPool) -> Result<Vec<MarketRow>, PersistenceError> {
    let rows = sqlx::query!(
        "SELECT house_id, name, ruleset, faction, items_checked_at, items_modified_at, \
                commodities_checked_at, commodities_modified_at \
         FROM markets ORDER BY house_id"
    )
    .fetch_all(pool)
    .await?;
    rows.into_iter()
        .map(|r| {
            Ok(MarketRow {
                house_id: HouseId(r.house_id),
                name: r.name,
                ruleset: r.ruleset,
                faction: stored_opt("markets.faction", r.faction.as_deref())?,
                items_checked_at: r.items_checked_at,
                items_modified_at: r.items_modified_at,
                commodities_checked_at: r.commodities_checked_at,
                commodities_modified_at: r.commodities_modified_at,
            })
        })
        .collect()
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
