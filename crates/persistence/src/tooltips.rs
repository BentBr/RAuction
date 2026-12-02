//! Item tooltips: our own [`Tooltip`] as JSON, one row per item.
//!
//! A row without a body records that the item was looked up and has no tooltip. The
//! table is bounded by the `items` table (one row per item), so the prune has
//! nothing to delete here.

use rauction_domain::{
    Found, Held, ItemId, LOOKUP_RETRY_DAYS, TOOLTIP_SHAPE, Tooltip, Verdict, judge,
};
use sqlx::PgPool;
use time::{Duration, OffsetDateTime};
use tracing::warn;

use crate::candidates::{discovery_start, left_of};
use crate::error::{PersistenceError, stored_opt};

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

/// What is stored for an item, as far as a new result is compared with it. A body of an
/// older shape or one that does not decode counts as nothing, so it is always replaced.
fn stored_found(source_body: Option<serde_json::Value>, shape: i16) -> Found {
    let usable = source_body
        .filter(|_| shape >= TOOLTIP_SHAPE)
        .and_then(|body| serde_json::from_value::<Tooltip>(body).ok());
    Found::of(usable.as_ref())
}

/// The worse result a row holds back, and whether it was first seen at least the retry period
/// before `now`. Stored text that names no result is an error.
fn held_result(
    found: Option<&str>,
    first_seen: Option<OffsetDateTime>,
    now: OffsetDateTime,
) -> Result<Option<Held>, PersistenceError> {
    let Some(found) = stored_opt::<Found>("item_tooltips.downgrade_to", found)? else {
        return Ok(None);
    };
    let ripe = first_seen.is_some_and(|seen| {
        now.checked_sub(Duration::days(LOOKUP_RETRY_DAYS)).is_some_and(|due| seen <= due)
    });
    Ok(Some(Held { found, ripe }))
}

/// Store the result of one lookup: a tooltip, or `None` for "looked up, nothing there".
///
/// A result at least as good as the stored tooltip replaces the row. A worse one (a Classic
/// tooltip over a Forever one, nothing over either) leaves the stored tooltip in place and
/// only remembers when it was first seen; the same worse result replaces the tooltip when it
/// is seen again at least [`LOOKUP_RETRY_DAYS`] after that first sighting, whichever pass sees
/// it, and another worse result starts the wait over ([`judge`]). A stored body of an older
/// shape or one that does not decode is replaced by whatever comes. The row is written in the
/// current shape.
///
/// # Errors
/// [`PersistenceError::Json`] when the tooltip cannot be encoded,
/// [`PersistenceError::Sqlx`] on database failure (also an item without an `items` row),
/// [`PersistenceError::UnknownStored`] for a stored held-back result outside its set.
pub async fn upsert_tooltip(
    pool: &PgPool,
    item: ItemId,
    tooltip: Option<&Tooltip>,
    now: OffsetDateTime,
) -> Result<(), PersistenceError> {
    let body = tooltip.map(serde_json::to_value).transpose()?;
    let source = tooltip.map(|t| t.source.as_str());
    let result = Found::of(tooltip);
    let mut tx = pool.begin().await?;
    let row = sqlx::query!(
        "SELECT body, shape, downgrade_to, downgrade_seen_at FROM item_tooltips \
         WHERE item_id = $1 FOR UPDATE",
        item.0
    )
    .fetch_optional(&mut *tx)
    .await?;
    let held = match row.as_ref() {
        Some(r) => held_result(r.downgrade_to.as_deref(), r.downgrade_seen_at, now)?,
        None => None,
    };
    let stored = row.map_or(Found::Nothing, |r| stored_found(r.body, r.shape));
    match judge(stored, held, result) {
        Verdict::Replace => {
            sqlx::query!(
                "INSERT INTO item_tooltips (item_id, source, body, fetched_at, shape) \
                 VALUES ($1, $2, $3, $4, $5) \
                 ON CONFLICT (item_id) DO UPDATE SET \
                     source = EXCLUDED.source, body = EXCLUDED.body, \
                     fetched_at = EXCLUDED.fetched_at, shape = EXCLUDED.shape, \
                     downgrade_to = NULL, downgrade_seen_at = NULL",
                item.0,
                source,
                body,
                now,
                TOOLTIP_SHAPE,
            )
            .execute(&mut *tx)
            .await?;
        }
        // The same worse result seen again keeps the time it was first seen.
        Verdict::Hold if held.is_some_and(|h| h.found == result) => {}
        Verdict::Hold => {
            sqlx::query!(
                "UPDATE item_tooltips SET downgrade_to = $2, downgrade_seen_at = $3 \
                 WHERE item_id = $1",
                item.0,
                result.as_str(),
                now,
            )
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

/// Up to `limit` catalogue items whose tooltip should be fetched, ascending by ID.
///
/// Items whose last tooltip lookup failed come after the others: never tried first, then the
/// oldest failure, the most recently failed last (see [`crate::lookup_failures`]).
///
/// An item qualifies when it has a name and is actively listed or has an `item_daily`
/// row in the discovery window (the day before `bounds.retry_before`), and it has no
/// row, or a row without a tooltip fetched before `retry_before`, or a Classic
/// tooltip fetched before `classic_before`, or a Forever tooltip fetched before
/// `forever_before`, or a row whose body is of an older shape or is not an object of its
/// own source (a body that is an object of the right source but fails to decode is only
/// caught when it is read), or a row that holds a worse result seen before
/// `retry_before` (such a row is not selected by its age). Placeholders (empty name) and
/// items without an `items` row are never returned.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn items_needing_tooltip(
    pool: &PgPool,
    bounds: &TooltipBounds,
    limit: i64,
) -> Result<Vec<ItemId>, PersistenceError> {
    let since = discovery_start(bounds.retry_before)?;
    // `item_tooltip_needs_fetch` (migration 0018) is the due rule, shared by both steps.
    let mut ids: Vec<ItemId> = sqlx::query!(
        "SELECT items.id FROM items \
         LEFT JOIN item_tooltips t ON t.item_id = items.id \
         WHERE items.name <> '' \
           AND (EXISTS (SELECT 1 FROM listings WHERE listings.item_id = items.id \
                                                    AND listings.ended_at IS NULL) \
                OR EXISTS (SELECT 1 FROM item_daily WHERE item_daily.item_id = items.id \
                                                          AND item_daily.day >= $5)) \
           AND NOT EXISTS (SELECT 1 FROM lookup_failures lf \
                           WHERE lf.item_id = items.id AND lf.kind = 'tooltip') \
           AND item_tooltip_needs_fetch(t, $1, $2, $3, $6) \
         ORDER BY items.id LIMIT $4",
        bounds.retry_before,
        bounds.classic_before,
        bounds.forever_before,
        limit,
        since,
        TOOLTIP_SHAPE,
    )
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|r| ItemId(r.id))
    .collect();
    let rest = left_of(limit, ids.len());
    if rest > 0 {
        let failed = sqlx::query!(
            "SELECT items.id FROM lookup_failures lf JOIN items ON items.id = lf.item_id \
             LEFT JOIN item_tooltips t ON t.item_id = items.id \
             WHERE lf.kind = 'tooltip' AND items.name <> '' \
               AND (EXISTS (SELECT 1 FROM listings WHERE listings.item_id = items.id \
                                                        AND listings.ended_at IS NULL) \
                    OR EXISTS (SELECT 1 FROM item_daily WHERE item_daily.item_id = items.id \
                                                              AND item_daily.day >= $5)) \
               AND item_tooltip_needs_fetch(t, $1, $2, $3, $6) \
             ORDER BY lf.failed_at, items.id LIMIT $4",
            bounds.retry_before,
            bounds.classic_before,
            bounds.forever_before,
            rest,
            since,
            TOOLTIP_SHAPE,
        )
        .fetch_all(pool)
        .await?;
        ids.extend(failed.into_iter().map(|r| ItemId(r.id)));
    }
    Ok(ids)
}

/// The stored result for `item`; `None` when it was never looked up.
///
/// Also `None` when the stored body is of an older shape or does not decode (a warning is
/// logged; the next tooltip pass fetches it again), so a stored tooltip never makes a read fail.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn tooltip(
    pool: &PgPool,
    item: ItemId,
) -> Result<Option<StoredTooltip>, PersistenceError> {
    let row = sqlx::query!(
        "SELECT body, shape, fetched_at FROM item_tooltips WHERE item_id = $1",
        item.0
    )
    .fetch_optional(pool)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let Some(body) = row.body else {
        return Ok(Some(StoredTooltip { tooltip: None, fetched_at: row.fetched_at }));
    };
    if row.shape < TOOLTIP_SHAPE {
        warn!(%item, shape = row.shape, current = TOOLTIP_SHAPE, "stored tooltip is of an older shape, ignored");
        return Ok(None);
    }
    match serde_json::from_value::<Tooltip>(body) {
        Ok(tooltip) => {
            Ok(Some(StoredTooltip { tooltip: Some(tooltip), fetched_at: row.fetched_at }))
        }
        Err(error) => {
            warn!(%item, %error, "stored tooltip does not decode, ignored");
            Ok(None)
        }
    }
}
