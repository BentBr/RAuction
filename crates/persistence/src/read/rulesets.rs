//! The configured rulesets with their markets.

use rauction_domain::views::{PerFaction, RulesetHouses, RulesetRow};
use rauction_domain::{Faction, HouseId};

use super::overview::overview;
use crate::error::{PersistenceError, stored};
use crate::pool::Db;

/// Every ruleset a configured set names, with its stored markets.
///
/// Rulesets are ordered by key and each one's markets by faction (alliance, horde, neutral);
/// a market's figures are those of [`markets_overview`](super::markets_overview). A house that
/// no set names belongs to no ruleset. The configuration order is the caller's to restore.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn rulesets(db: &Db) -> Result<Vec<RulesetRow>, PersistenceError> {
    let mut markets = overview(db, true).await?;
    markets.sort_by(|a, b| {
        (&a.ruleset, a.faction, a.house_id).cmp(&(&b.ruleset, b.faction, b.house_id))
    });
    let mut rows: Vec<RulesetRow> = Vec::new();
    for market in markets {
        let Some(key) = market.ruleset.clone() else { continue };
        match rows.last_mut() {
            Some(row) if row.key == key => row.markets.push(market),
            _ => rows.push(RulesetRow { key, markets: vec![market] }),
        }
    }
    Ok(rows)
}

/// The houses of the ruleset `ruleset` by faction; `None` for a key no stored market names.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure, [`PersistenceError::UnknownStored`] for a
/// stored faction outside its set.
pub async fn ruleset_houses(
    db: &Db,
    ruleset: &str,
) -> Result<Option<RulesetHouses>, PersistenceError> {
    let rows = sqlx::query!(
        "SELECT house_id, faction AS \"faction!\" FROM markets \
         WHERE ruleset = $1 AND faction IS NOT NULL ORDER BY house_id",
        ruleset,
    )
    .fetch_all(&**db)
    .await?;
    if rows.is_empty() {
        return Ok(None);
    }
    let houses = rows
        .iter()
        .map(|r| Ok((stored::<Faction>("markets.faction", &r.faction)?, HouseId(r.house_id))))
        .collect::<Result<Vec<_>, PersistenceError>>()?;
    let house_of =
        |wanted: Faction| houses.iter().find(|(faction, _)| *faction == wanted).map(|(_, h)| *h);
    Ok(Some(PerFaction::from_fn(house_of)))
}
