//! The items a catalogue pass looks up: names of unresolved items, re-checks of fallback names
//! and icons. The tooltip pass has its own in [`crate::tooltips`].
//!
//! Every query lists the items without a recorded failure first, in the pass's usual order, and
//! only when that gives fewer than the limit adds the failed ones: never tried first, then the
//! oldest failure, the most recently failed last (see [`crate::lookup_failures`]). The first
//! step keeps the fast plan that stops at the limit; the second starts from the small table of
//! failures.

#![expect(
    clippy::redundant_pub_crate,
    reason = "the unreachable_pub lint forbids a bare pub in a private module, so pub(crate) is the only fit"
)]

use rauction_domain::ItemId;
use sqlx::PgPool;
use time::{Date, OffsetDateTime, UtcOffset};

use crate::error::PersistenceError;

/// What is left of `limit` after `have` rows.
pub(crate) fn left_of(limit: i64, have: usize) -> i64 {
    limit.saturating_sub(i64::try_from(have).unwrap_or(i64::MAX))
}

/// Up to `limit` items named through the fallback namespace and due a name check.
///
/// Their name was last checked before `checked_before`, the longest unchecked first. Items whose
/// re-check failed come after the others: never tried first, then the oldest failure, the most
/// recently failed last. An item checked exactly at `checked_before` is not due yet.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn items_due_for_name_check(
    pool: &PgPool,
    checked_before: OffsetDateTime,
    limit: i64,
) -> Result<Vec<ItemId>, PersistenceError> {
    let mut ids: Vec<ItemId> = sqlx::query!(
        "SELECT items.id FROM items \
         WHERE items.name_source = 'fallback' AND items.name_checked_at < $1 \
           AND NOT EXISTS (SELECT 1 FROM lookup_failures lf \
                           WHERE lf.item_id = items.id AND lf.kind = 'recheck') \
         ORDER BY items.name_checked_at, items.id LIMIT $2",
        checked_before,
        limit,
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
             WHERE lf.kind = 'recheck' AND items.name_source = 'fallback' \
               AND items.name_checked_at < $1 \
             ORDER BY lf.failed_at, items.id LIMIT $2",
            checked_before,
            rest,
        )
        .fetch_all(pool)
        .await?;
        ids.extend(failed.into_iter().map(|r| ItemId(r.id)));
    }
    Ok(ids)
}

/// The oldest `item_daily` day read to discover items that have no `items` row: the
/// day before the UTC day of `retry_before`. A discovery window of the retry period
/// plus a day means an item listed on any day since its last chance to be retried
/// is found, while older history is never read.
pub(crate) fn discovery_start(retry_before: OffsetDateTime) -> Result<Date, PersistenceError> {
    retry_before
        .to_offset(UtcOffset::UTC)
        .date()
        .previous_day()
        .ok_or(PersistenceError::OutOfRange("discovery window"))
}

/// Up to `limit` item IDs that are not resolved, ascending; ones whose lookup failed before
/// come after the others: never tried first, then the oldest failure, the most recently failed
/// last.
///
/// Not resolved means a placeholder row (empty name) whose last failed lookup is before
/// `retry_before` (a lookup that failed exactly at `retry_before` is not retried yet), listed
/// or not, or no `items` row at all for an item that has an active listing or an
/// `item_daily` row since the day before `retry_before`. That window is the retry period
/// plus a day, derived from `retry_before`, so an item listed once and not found is
/// looked at again after the retry period and the history older than that is not read.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn items_to_resolve(
    pool: &PgPool,
    retry_before: OffsetDateTime,
    limit: i64,
) -> Result<Vec<ItemId>, PersistenceError> {
    let since = discovery_start(retry_before)?;
    let mut ids: Vec<ItemId> = sqlx::query!(
        "SELECT candidates.item_id AS \"item_id!\" FROM ( \
             SELECT id AS item_id FROM items WHERE name = '' AND lookup_failed_at < $1 \
             UNION \
             SELECT ids.item_id FROM (SELECT item_id FROM listings WHERE ended_at IS NULL \
                                      UNION SELECT item_id FROM item_daily WHERE day >= $3) ids \
             WHERE NOT EXISTS (SELECT 1 FROM items WHERE items.id = ids.item_id) \
         ) candidates \
         WHERE NOT EXISTS (SELECT 1 FROM lookup_failures lf \
                           WHERE lf.item_id = candidates.item_id AND lf.kind = 'name') \
         ORDER BY candidates.item_id LIMIT $2",
        retry_before,
        limit,
        since,
    )
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|r| ItemId(r.item_id))
    .collect();
    let rest = left_of(limit, ids.len());
    if rest > 0 {
        // The same candidates, found from the failures: still a placeholder due a retry, or
        // still without a row and still listed or seen in the window.
        let failed = sqlx::query!(
            "SELECT lf.item_id FROM lookup_failures lf WHERE lf.kind = 'name' AND ( \
                 EXISTS (SELECT 1 FROM items WHERE items.id = lf.item_id AND items.name = '' \
                                                   AND items.lookup_failed_at < $1) \
                 OR (NOT EXISTS (SELECT 1 FROM items WHERE items.id = lf.item_id) \
                     AND (EXISTS (SELECT 1 FROM listings WHERE listings.item_id = lf.item_id \
                                                               AND listings.ended_at IS NULL) \
                          OR EXISTS (SELECT 1 FROM item_daily WHERE item_daily.item_id = lf.item_id \
                                                                   AND item_daily.day >= $3)))) \
             ORDER BY lf.failed_at, lf.item_id LIMIT $2",
            retry_before,
            rest,
            since,
        )
        .fetch_all(pool)
        .await?;
        ids.extend(failed.into_iter().map(|r| ItemId(r.item_id)));
    }
    Ok(ids)
}

/// Up to `limit` item IDs, ascending, that have no icon lookup yet and that users can see in lists.
///
/// Failed icon lookups come after the others: never tried first, then the oldest failure, the
/// most recently failed last.
///
/// An item without an icon qualifies when it has an active listing or an `item_daily`
/// row since the day before `retry_before`: the same discovery window as
/// [`items_to_resolve`] (the retry period plus a day, derived from the argument). An
/// item with a stored icon, or an empty one (looked up, none exists), is settled; one
/// last seen before the window is left alone until it is listed again.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn items_missing_icon(
    pool: &PgPool,
    retry_before: OffsetDateTime,
    limit: i64,
) -> Result<Vec<ItemId>, PersistenceError> {
    let since = discovery_start(retry_before)?;
    let mut ids: Vec<ItemId> = sqlx::query!(
        "SELECT items.id FROM items \
         WHERE items.icon_url IS NULL \
           AND (EXISTS (SELECT 1 FROM listings WHERE listings.item_id = items.id \
                                                    AND listings.ended_at IS NULL) \
                OR EXISTS (SELECT 1 FROM item_daily WHERE item_daily.item_id = items.id \
                                                          AND item_daily.day >= $2)) \
           AND NOT EXISTS (SELECT 1 FROM lookup_failures lf \
                           WHERE lf.item_id = items.id AND lf.kind = 'icon') \
         ORDER BY items.id LIMIT $1",
        limit,
        since,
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
             WHERE lf.kind = 'icon' AND items.icon_url IS NULL \
               AND (EXISTS (SELECT 1 FROM listings WHERE listings.item_id = items.id \
                                                        AND listings.ended_at IS NULL) \
                    OR EXISTS (SELECT 1 FROM item_daily WHERE item_daily.item_id = items.id \
                                                              AND item_daily.day >= $2)) \
             ORDER BY lf.failed_at, items.id LIMIT $1",
            rest,
            since,
        )
        .fetch_all(pool)
        .await?;
        ids.extend(failed.into_iter().map(|r| ItemId(r.id)));
    }
    Ok(ids)
}
