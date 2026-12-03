//! One item of a ruleset.

use rauction_domain::views::{
    FactionFigures, ItemRow, PerFaction, RulesetItemDetail, RulesetItemRow,
};
use rauction_domain::{Copper, HouseId, ItemId, TOOLTIP_SHAPE};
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
/// `vendor_price` is what a vendor pays for one unit ([`vendor_price`]).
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
    let vendor_price = vendor_price(db, item).await?;
    Ok(Some(RulesetItemDetail { row, variants, vendor_price }))
}

/// What a vendor pays for one unit of `item`: the sell price of its stored tooltip.
///
/// `None` when it is not known (never looked up, looked up without a tooltip, or a stored body
/// of an older shape); 0 when the tooltip has no sell price, so vendors do not buy the item.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn vendor_price(db: &Db, item: ItemId) -> Result<Option<Copper>, PersistenceError> {
    let price = sqlx::query_scalar!(
        "SELECT item_vendor_price(t, $2) FROM item_tooltips t WHERE t.item_id = $1",
        item.0,
        TOOLTIP_SHAPE,
    )
    .fetch_optional(&**db)
    .await?;
    Ok(price.flatten().map(Copper))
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
