//! One item of a ruleset.

use rauction_domain::views::{
    FactionFigures, ItemRow, PerFaction, RulesetItemDetail, RulesetItemRow,
};
use rauction_domain::{HouseId, ItemId};
use time::Date;

use super::items::{item_row, item_variants};
use super::rulesets::ruleset_houses;
use crate::error::PersistenceError;
use crate::pool::Db;

/// One item of the ruleset `ruleset`: its figures in each faction's house and, per faction,
/// the listed variants cheapest first.
///
/// The figures and variants are those of [`item_row`] and [`item_variants`] for each house, so
/// a catalogue item nobody sells has no price and one priceless variant everywhere. The item is
/// known when any of the ruleset's houses knows it; `None` for an unknown item or ruleset.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn ruleset_item(
    db: &Db,
    ruleset: &str,
    item: ItemId,
    today: Date,
) -> Result<Option<RulesetItemDetail>, PersistenceError> {
    let Some(houses) = ruleset_houses(db, ruleset).await? else {
        return Ok(None);
    };
    let alliance = of_house(db, houses.alliance, item, today).await?;
    let horde = of_house(db, houses.horde, item, today).await?;
    let neutral = of_house(db, houses.neutral, item, today).await?;
    let found = PerFaction { alliance, horde, neutral };
    let Some(described) = found.values().into_iter().find_map(|(row, _)| row.as_ref()) else {
        return Ok(None);
    };
    let figures = found.map(|faction, (row, _)| {
        let house_id = *houses.get(faction);
        row.as_ref().map_or(
            FactionFigures { house_id, min_price: None, quantity: 0, sold_per_day: 0 },
            |row| FactionFigures {
                house_id,
                min_price: row.min_price,
                quantity: row.quantity,
                sold_per_day: row.sold_per_day,
            },
        )
    });
    let (lowest_price, spread) = RulesetItemRow::lowest_and_spread([
        figures.alliance.min_price,
        figures.horde.min_price,
        figures.neutral.min_price,
    ]);
    let row = RulesetItemRow {
        item_id: described.item_id,
        name: described.name.clone(),
        quality: described.quality.clone(),
        class_id: described.class_id,
        subclass_id: described.subclass_id,
        icon_url: described.icon_url.clone(),
        lowest_price,
        spread,
        factions: figures,
    };
    let variants = found.map(|_, (_, variants)| variants.clone());
    Ok(Some(RulesetItemDetail { row, variants }))
}

/// The item row and variants in one faction's house; nothing without a house.
async fn of_house(
    db: &Db,
    house: Option<HouseId>,
    item: ItemId,
    today: Date,
) -> Result<(Option<ItemRow>, Vec<ItemRow>), PersistenceError> {
    match house {
        Some(house) => Ok((
            item_row(db, house, item, today).await?,
            item_variants(db, house, item, today).await?,
        )),
        None => Ok((None, Vec::new())),
    }
}
