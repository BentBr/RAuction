//! The item catalogue: items, classes and icon URLs.

use rauction_domain::{CatalogueItem, ItemClass, ItemId, NameSource, ResolvedItem};
use sqlx::PgPool;
use time::{Date, OffsetDateTime, UtcOffset};

use crate::error::PersistenceError;

/// Insert or update items found by the catalogue search and return the rows written.
///
/// They are stored as `catalogue` items, so an item that Forever starts listing
/// switches from the fallback name to Forever's. See [`upsert_items_from`].
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn upsert_items(
    pool: &PgPool,
    items: &[CatalogueItem],
    now: OffsetDateTime,
) -> Result<u64, PersistenceError> {
    upsert_items_from(pool, items, NameSource::Catalogue, now).await
}

/// Store an item found by a single lookup, with the namespace that named it.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn upsert_resolved_item(
    pool: &PgPool,
    resolved: &ResolvedItem,
    now: OffsetDateTime,
) -> Result<(), PersistenceError> {
    upsert_items_from(pool, std::slice::from_ref(&resolved.item), resolved.source, now).await?;
    Ok(())
}

/// Insert or update catalogue items named by `source` and return the rows written.
///
/// `synced_at` and `name_checked_at` become `now`, and the name source is
/// recorded. The icon URL is never touched, so a re-sync keeps icons that were
/// already resolved. An empty `name` or `quality` never overwrites a stored
/// non-empty one (a locale hiccup must not blank an item). When an ID appears
/// twice in `items`, the last one wins.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn upsert_items_from(
    pool: &PgPool,
    items: &[CatalogueItem],
    source: NameSource,
    now: OffsetDateTime,
) -> Result<u64, PersistenceError> {
    if items.is_empty() {
        return Ok(0);
    }
    // One row per ID: ON CONFLICT cannot touch the same row twice in a statement.
    let mut unique: Vec<&CatalogueItem> = Vec::with_capacity(items.len());
    for item in items.iter().rev() {
        if !unique.iter().any(|seen| seen.id == item.id) {
            unique.push(item);
        }
    }
    let ids: Vec<i32> = unique.iter().map(|i| i.id.0).collect();
    let names: Vec<String> = unique.iter().map(|i| i.name.clone()).collect();
    let qualities: Vec<String> = unique.iter().map(|i| i.quality.clone()).collect();
    let classes: Vec<i32> = unique.iter().map(|i| i.class_id).collect();
    let subclasses: Vec<i32> = unique.iter().map(|i| i.subclass_id).collect();
    let levels: Vec<i32> = unique.iter().map(|i| i.level).collect();
    let required: Vec<i32> = unique.iter().map(|i| i.required_level).collect();
    let media: Vec<i32> = unique.iter().map(|i| i.media_id).collect();
    let result = sqlx::query!(
        "INSERT INTO items \
             (id, name, quality, class_id, subclass_id, level, required_level, media_id, \
              synced_at, name_source, name_checked_at) \
         SELECT id, name, quality, class_id, subclass_id, level, required_level, media_id, \
                $9, $10, $9 \
         FROM UNNEST($1::int4[], $2::text[], $3::text[], $4::int4[], $5::int4[], $6::int4[], \
                     $7::int4[], $8::int4[]) \
              AS t(id, name, quality, class_id, subclass_id, level, required_level, media_id) \
         ON CONFLICT (id) DO UPDATE SET \
             name = COALESCE(NULLIF(EXCLUDED.name, ''), items.name), \
             quality = COALESCE(NULLIF(EXCLUDED.quality, ''), items.quality), \
             class_id = EXCLUDED.class_id, \
             subclass_id = EXCLUDED.subclass_id, level = EXCLUDED.level, \
             required_level = EXCLUDED.required_level, media_id = EXCLUDED.media_id, \
             synced_at = EXCLUDED.synced_at, lookup_failed_at = NULL, \
             name_source = EXCLUDED.name_source, name_checked_at = EXCLUDED.name_checked_at",
        &ids,
        &names,
        &qualities,
        &classes,
        &subclasses,
        &levels,
        &required,
        &media,
        now,
        source.as_str(),
    )
    .execute(pool)
    .await?;
    Ok(result.rows_affected())
}

/// Up to `limit` items named through the fallback namespace and due a name check.
///
/// Their name was last checked before `checked_before`, the longest unchecked first (items whose
/// re-check failed come after the others, see [`crate::lookup_failures`]). An item checked
/// exactly at `checked_before` is not due yet.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn items_due_for_name_check(
    pool: &PgPool,
    checked_before: OffsetDateTime,
    limit: i64,
) -> Result<Vec<ItemId>, PersistenceError> {
    let rows = sqlx::query!(
        "SELECT items.id FROM items \
         LEFT JOIN lookup_failures lf ON lf.item_id = items.id AND lf.kind = 'recheck' \
         WHERE items.name_source = 'fallback' AND items.name_checked_at < $1 \
         ORDER BY lf.failed_at NULLS FIRST, items.name_checked_at, items.id LIMIT $2",
        checked_before,
        limit,
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(|r| ItemId(r.id)).collect())
}

/// Remember that a re-check found no record of `item` in any namespace: only the
/// check time moves. The stored name and source stay, a name is never blanked.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn record_name_checked(
    pool: &PgPool,
    item: ItemId,
    now: OffsetDateTime,
) -> Result<(), PersistenceError> {
    sqlx::query!("UPDATE items SET name_checked_at = $2 WHERE id = $1", item.0, now)
        .execute(pool)
        .await?;
    Ok(())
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
/// come after the others (see [`crate::lookup_failures`]).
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
    let rows = sqlx::query!(
        "SELECT candidates.item_id AS \"item_id!\" FROM ( \
             SELECT id AS item_id FROM items WHERE name = '' AND lookup_failed_at < $1 \
             UNION \
             SELECT ids.item_id FROM (SELECT item_id FROM listings WHERE ended_at IS NULL \
                                      UNION SELECT item_id FROM item_daily WHERE day >= $3) ids \
             WHERE NOT EXISTS (SELECT 1 FROM items WHERE items.id = ids.item_id) \
         ) candidates \
         LEFT JOIN lookup_failures lf ON lf.item_id = candidates.item_id AND lf.kind = 'name' \
         ORDER BY lf.failed_at NULLS FIRST, candidates.item_id LIMIT $2",
        retry_before,
        limit,
        since,
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(|r| ItemId(r.item_id)).collect())
}

/// Remember that no source knows `item`: store an empty placeholder row, or move
/// the failure time of the placeholder that is already there.
///
/// The placeholder's class and subclass are -1, outside every real category
/// (class 0 is Consumable). A row that has a name is not touched.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn record_lookup_failed(
    pool: &PgPool,
    item: ItemId,
    now: OffsetDateTime,
) -> Result<(), PersistenceError> {
    sqlx::query!(
        "INSERT INTO items (id, name, quality, class_id, subclass_id, level, required_level, \
                            synced_at, lookup_failed_at) \
         VALUES ($1, '', '', -1, -1, 0, 0, $2, $2) \
         ON CONFLICT (id) DO UPDATE SET lookup_failed_at = EXCLUDED.lookup_failed_at \
         WHERE items.name = ''",
        item.0,
        now,
    )
    .execute(pool)
    .await?;
    Ok(())
}

/// Insert or rename classes and their subclasses in one transaction. Rows that
/// are no longer in `classes` are kept.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn upsert_classes(pool: &PgPool, classes: &[ItemClass]) -> Result<(), PersistenceError> {
    let class_ids: Vec<i32> = classes.iter().map(|c| c.id).collect();
    let class_names: Vec<String> = classes.iter().map(|c| c.name.clone()).collect();
    let mut sub_classes: Vec<i32> = Vec::new();
    let mut sub_ids: Vec<i32> = Vec::new();
    let mut sub_names: Vec<String> = Vec::new();
    for class in classes {
        for (id, name) in &class.subclasses {
            sub_classes.push(class.id);
            sub_ids.push(*id);
            sub_names.push(name.clone());
        }
    }
    let mut tx = pool.begin().await?;
    sqlx::query!(
        "INSERT INTO item_classes (id, name) \
         SELECT * FROM UNNEST($1::int4[], $2::text[]) \
         ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name",
        &class_ids,
        &class_names,
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO item_subclasses (class_id, id, name) \
         SELECT * FROM UNNEST($1::int4[], $2::int4[], $3::text[]) \
         ON CONFLICT (class_id, id) DO UPDATE SET name = EXCLUDED.name",
        &sub_classes,
        &sub_ids,
        &sub_names,
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Up to `limit` item IDs, ascending (failed icon lookups last, see
/// [`crate::lookup_failures`]), that have no icon lookup yet and that users can
/// see in lists.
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
    let rows = sqlx::query!(
        "SELECT items.id FROM items \
         LEFT JOIN lookup_failures lf ON lf.item_id = items.id AND lf.kind = 'icon' \
         WHERE items.icon_url IS NULL \
           AND items.id IN (SELECT item_id FROM listings WHERE ended_at IS NULL \
                            UNION SELECT item_id FROM item_daily WHERE day >= $2) \
         ORDER BY lf.failed_at NULLS FIRST, items.id LIMIT $1",
        limit,
        since,
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(|r| ItemId(r.id)).collect())
}

/// Whether any listing is active: the scanner has stored a snapshot and the passes that work
/// on listed items have something to look at.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn has_active_listings(pool: &PgPool) -> Result<bool, PersistenceError> {
    let any = sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM listings WHERE ended_at IS NULL) AS \"any!\""
    )
    .fetch_one(pool)
    .await?;
    Ok(any)
}

/// Store the icon URL of an item. `None` stores an empty string: the item was
/// looked up and has no icon, so it is not looked up again.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn set_icon(
    pool: &PgPool,
    item: ItemId,
    url: Option<&str>,
) -> Result<(), PersistenceError> {
    sqlx::query!("UPDATE items SET icon_url = $2 WHERE id = $1", item.0, url.unwrap_or_default())
        .execute(pool)
        .await?;
    Ok(())
}
