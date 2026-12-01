//! The item tooltip route's read: the item's identity and its stored tooltip.

use rauction_domain::ItemId;
use rauction_domain::views::ItemTooltipView;

use crate::error::PersistenceError;
use crate::pool::Db;
use crate::tooltips::tooltip;

/// The item with its stored tooltip; `None` for an item nothing knows.
///
/// An item is known when it has a catalogue row (a placeholder counts), a listing of any
/// age in any house, or a daily statistics row. Fields the catalogue does not have are
/// empty (name, quality, icon, category) or 0 (levels). A placeholder's class and subclass
/// (-1) read as none.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure, [`PersistenceError::Json`] when the
/// stored body does not match the tooltip type.
pub async fn item_tooltip(
    db: &Db,
    item: ItemId,
) -> Result<Option<ItemTooltipView>, PersistenceError> {
    let row = sqlx::query!(
        "SELECT items.name AS \"name?\", NULLIF(items.quality, '') AS quality, \
                items.level AS \"level?\", items.required_level AS \"required_level?\", \
                NULLIF(items.icon_url, '') AS icon_url, \
                NULLIF(items.class_id, -1) AS class_id, \
                NULLIF(items.subclass_id, -1) AS subclass_id, \
                (items.id IS NOT NULL \
                 OR EXISTS (SELECT 1 FROM listings WHERE item_id = $1) \
                 OR EXISTS (SELECT 1 FROM item_daily WHERE item_id = $1)) AS \"known!\" \
         FROM (SELECT $1::int4 AS id) wanted \
         LEFT JOIN items ON items.id = wanted.id",
        item.0,
    )
    .fetch_one(&**db)
    .await?;
    if !row.known {
        return Ok(None);
    }
    let stored = tooltip(db, item).await?;
    Ok(Some(ItemTooltipView {
        item_id: item,
        name: row.name.unwrap_or_default(),
        quality: row.quality,
        level: row.level.unwrap_or_default(),
        required_level: row.required_level.unwrap_or_default(),
        icon_url: row.icon_url,
        class_id: row.class_id,
        subclass_id: row.subclass_id,
        fetched_at: stored.as_ref().map(|s| s.fetched_at),
        tooltip: stored.and_then(|s| s.tooltip),
    }))
}
