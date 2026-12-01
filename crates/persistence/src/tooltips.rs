//! Item tooltips: our own [`Tooltip`] as JSON, one row per item.
//!
//! A row without a body records that the item was looked up and has no tooltip. The
//! table is bounded by the `items` table (one row per item), so the prune has
//! nothing to delete here.

use rauction_domain::{ItemId, Tooltip};
use sqlx::PgPool;
use time::OffsetDateTime;

use crate::catalogue::discovery_start;
use crate::error::PersistenceError;

/// When each kind of stored row comes due again: a row fetched before the matching
/// time is old. A row fetched exactly at the time is not due yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooltipBounds {
    /// Rows without a tooltip. Also derives the discovery window of the items
    /// considered (the retry period plus a day), like the name and icon passes.
    pub retry_before: OffsetDateTime,
    /// Tooltips that came from the Classic fallback.
    pub classic_before: OffsetDateTime,
    /// Tooltips that came from Forever.
    pub forever_before: OffsetDateTime,
}

/// A stored lookup result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredTooltip {
    /// `None` when the item was looked up and has no tooltip.
    pub tooltip: Option<Tooltip>,
    pub fetched_at: OffsetDateTime,
}

/// Store the result of one lookup, replacing what was there: a tooltip, or `None`
/// for "looked up, nothing there".
///
/// # Errors
/// [`PersistenceError::Json`] when the tooltip cannot be encoded,
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn upsert_tooltip(
    pool: &PgPool,
    item: ItemId,
    tooltip: Option<&Tooltip>,
    now: OffsetDateTime,
) -> Result<(), PersistenceError> {
    let body = tooltip.map(serde_json::to_value).transpose()?;
    let source = tooltip.map(|t| t.source.as_str());
    sqlx::query!(
        "INSERT INTO item_tooltips (item_id, source, body, fetched_at) VALUES ($1, $2, $3, $4) \
         ON CONFLICT (item_id) DO UPDATE SET \
             source = EXCLUDED.source, body = EXCLUDED.body, fetched_at = EXCLUDED.fetched_at",
        item.0,
        source,
        body,
        now,
    )
    .execute(pool)
    .await?;
    Ok(())
}

/// Up to `limit` catalogue items, ascending by ID, whose tooltip should be fetched.
///
/// An item qualifies when it has a name and is actively listed or has an `item_daily`
/// row in the discovery window (the day before `bounds.retry_before`), and it has no
/// row, or a row without a tooltip fetched before `retry_before`, or a Classic
/// tooltip fetched before `classic_before`, or a Forever tooltip fetched before
/// `forever_before`. Placeholders (empty name) and items without an `items` row are
/// never returned.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn items_needing_tooltip(
    pool: &PgPool,
    bounds: &TooltipBounds,
    limit: i64,
) -> Result<Vec<ItemId>, PersistenceError> {
    let since = discovery_start(bounds.retry_before)?;
    let rows = sqlx::query!(
        "SELECT items.id FROM items \
         LEFT JOIN item_tooltips t ON t.item_id = items.id \
         WHERE items.name <> '' \
           AND items.id IN (SELECT item_id FROM listings WHERE ended_at IS NULL \
                            UNION SELECT item_id FROM item_daily WHERE day >= $5) \
           AND (t.item_id IS NULL \
                OR (t.source IS NULL AND t.fetched_at < $1) \
                OR (t.source = 'classic' AND t.fetched_at < $2) \
                OR (t.source = 'forever' AND t.fetched_at < $3)) \
         ORDER BY items.id LIMIT $4",
        bounds.retry_before,
        bounds.classic_before,
        bounds.forever_before,
        limit,
        since,
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(|r| ItemId(r.id)).collect())
}

/// The stored result for `item`; `None` when it was never looked up.
///
/// # Errors
/// [`PersistenceError::Json`] when the stored body does not match [`Tooltip`],
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn tooltip(
    pool: &PgPool,
    item: ItemId,
) -> Result<Option<StoredTooltip>, PersistenceError> {
    let row = sqlx::query!("SELECT body, fetched_at FROM item_tooltips WHERE item_id = $1", item.0)
        .fetch_optional(pool)
        .await?;
    row.map(|r| {
        Ok(StoredTooltip {
            tooltip: r.body.map(serde_json::from_value).transpose()?,
            fetched_at: r.fetched_at,
        })
    })
    .transpose()
}
