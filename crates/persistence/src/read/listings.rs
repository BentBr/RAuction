//! The active listings of one item and variant.

use rauction_domain::views::{ListingRow, Page};
use rauction_domain::{HouseId, ItemId, Variant};

use crate::error::{PersistenceError, stored};
use crate::pool::Db;

/// One page of the active listings of `item` and `variant` in `house`, cheapest
/// unit price first (ties by auction ID), and the number of active listings.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure, [`PersistenceError::UnknownStored`] for a
/// stored time left outside its set.
pub async fn current_listings(
    db: &Db,
    house: HouseId,
    item: ItemId,
    variant: &Variant,
    page: Page,
) -> Result<(Vec<ListingRow>, i64), PersistenceError> {
    let total = sqlx::query_scalar!(
        "SELECT count(*) AS \"total!\" FROM listings \
         WHERE house_id = $1 AND item_id = $2 AND variant = $3 AND ended_at IS NULL",
        house.0,
        item.0,
        variant.as_str(),
    )
    .fetch_one(&**db)
    .await?;
    if total == 0 {
        return Ok((Vec::new(), 0));
    }
    let rows = sqlx::query!(
        "SELECT unit_price, quantity, bid, time_left, first_seen_at FROM listings \
         WHERE house_id = $1 AND item_id = $2 AND variant = $3 AND ended_at IS NULL \
         ORDER BY unit_price, auction_id LIMIT $4 OFFSET $5",
        house.0,
        item.0,
        variant.as_str(),
        page.limit(),
        page.offset(),
    )
    .fetch_all(&**db)
    .await?
    .into_iter()
    .map(|r| {
        Ok(ListingRow {
            unit_price: r.unit_price,
            quantity: r.quantity,
            bid: r.bid,
            time_left: stored("listings.time_left", &r.time_left)?,
            first_seen_at: r.first_seen_at,
        })
    })
    .collect::<Result<Vec<_>, PersistenceError>>()?;
    Ok((rows, total))
}
