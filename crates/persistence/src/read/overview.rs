//! Queries about the houses as a whole: the markets overview, the newest scan
//! of a house, the scan log and the names of items.

use rauction_domain::views::{ItemLabel, MarketOverview, Page, ScanRow, ScannerActivity};
use rauction_domain::{HouseId, ItemId, ScanId};

use crate::error::PersistenceError;
use crate::pool::Db;

/// Every market by house ID with the listing counts of its newest stored `ok`
/// scan per kind (0 without one) and the recorded check and modified times.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn markets_overview(db: &Db) -> Result<Vec<MarketOverview>, PersistenceError> {
    overview(db, false).await
}

/// [`markets_overview`], optionally only the markets a configured set names.
pub(super) async fn overview(
    db: &Db,
    assigned_only: bool,
) -> Result<Vec<MarketOverview>, PersistenceError> {
    let rows = sqlx::query!(
        "SELECT m.house_id, m.name, m.ruleset, m.faction, m.items_checked_at, m.items_modified_at, \
                m.commodities_checked_at, m.commodities_modified_at, \
                COALESCE((SELECT s.listing_count FROM scans s \
                          WHERE s.house_id = m.house_id AND s.kind = 'items' AND s.status = 'ok' \
                          ORDER BY s.source_modified_at DESC NULLS LAST LIMIT 1), 0) \
                    AS \"items_listing_count!\", \
                COALESCE((SELECT s.listing_count FROM scans s \
                          WHERE s.house_id = m.house_id AND s.kind = 'commodities' \
                            AND s.status = 'ok' \
                          ORDER BY s.source_modified_at DESC NULLS LAST LIMIT 1), 0) \
                    AS \"commodities_listing_count!\" \
         FROM markets m WHERE NOT $1::bool OR m.ruleset IS NOT NULL ORDER BY m.house_id",
        assigned_only,
    )
    .fetch_all(&**db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| MarketOverview {
            house_id: HouseId(r.house_id),
            name: r.name,
            ruleset: r.ruleset,
            faction: r.faction.and_then(|f| f.parse().ok()),
            items_listing_count: r.items_listing_count,
            commodities_listing_count: r.commodities_listing_count,
            items_checked_at: r.items_checked_at,
            items_modified_at: r.items_modified_at,
            commodities_checked_at: r.commodities_checked_at,
            commodities_modified_at: r.commodities_modified_at,
        })
        .collect())
}

/// The newest stored `ok` scan of `house` of either kind; `None` before the
/// first one. It changes whenever the house's data does, and never for a
/// failed or rejected scan.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn newest_ok_scan(db: &Db, house: HouseId) -> Result<Option<ScanId>, PersistenceError> {
    let newest = sqlx::query_scalar!(
        "SELECT max(id) FROM scans WHERE house_id = $1 AND status = 'ok'",
        house.0,
    )
    .fetch_one(&**db)
    .await?;
    Ok(newest.map(ScanId))
}

/// Round-trip probe of the database: one trivial statement.
///
/// # Errors
/// [`PersistenceError::Sqlx`] when the database cannot be reached or does not answer.
pub async fn ping(db: &Db) -> Result<(), PersistenceError> {
    sqlx::query_scalar!("SELECT 1 AS \"one!\"").fetch_one(&**db).await?;
    Ok(())
}

/// When the scanner last did something: the newest checked time over all markets and both
/// kinds, and the newest `ok` scan start.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn scanner_activity(db: &Db) -> Result<ScannerActivity, PersistenceError> {
    let row = sqlx::query!(
        "SELECT (SELECT GREATEST(max(items_checked_at), max(commodities_checked_at)) \
                 FROM markets) AS last_checked_at, \
                (SELECT max(started_at) FROM scans WHERE status = 'ok') AS last_scan_at"
    )
    .fetch_one(&**db)
    .await?;
    Ok(ScannerActivity { last_checked_at: row.last_checked_at, last_scan_at: row.last_scan_at })
}

/// One page of the scans of `house` of any kind and status, newest first, and
/// the number of scans stored for it.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn scan_log(
    db: &Db,
    house: HouseId,
    page: Page,
) -> Result<(Vec<ScanRow>, i64), PersistenceError> {
    let total = sqlx::query_scalar!(
        "SELECT count(*) AS \"total!\" FROM scans WHERE house_id = $1",
        house.0
    )
    .fetch_one(&**db)
    .await?;
    let rows = sqlx::query!(
        "SELECT id, kind, started_at, source_modified_at, listing_count, skipped_count, \
                status, error \
         FROM scans WHERE house_id = $1 ORDER BY started_at DESC, id DESC LIMIT $2 OFFSET $3",
        house.0,
        page.limit(),
        page.offset(),
    )
    .fetch_all(&**db)
    .await?;
    let rows = rows
        .into_iter()
        .map(|r| ScanRow {
            id: ScanId(r.id),
            kind: r.kind,
            started_at: r.started_at,
            source_modified_at: r.source_modified_at,
            listing_count: r.listing_count,
            skipped_count: r.skipped_count,
            status: r.status,
            error: r.error,
        })
        .collect();
    Ok((rows, total))
}

/// The catalogue names of `items` by item ID. An item with no catalogue row
/// is left out; a placeholder row has an empty name.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn item_labels(db: &Db, items: &[ItemId]) -> Result<Vec<ItemLabel>, PersistenceError> {
    let ids: Vec<i32> = items.iter().map(|i| i.0).collect();
    let rows = sqlx::query!(
        "SELECT id, name, NULLIF(quality, '') AS quality, NULLIF(icon_url, '') AS icon_url \
         FROM items WHERE id = ANY($1::int4[]) ORDER BY id",
        &ids,
    )
    .fetch_all(&**db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| ItemLabel {
            item_id: ItemId(r.id),
            name: r.name,
            quality: r.quality,
            icon_url: r.icon_url,
        })
        .collect())
}

/// Whether `item` is known in `house`: it has a catalogue row (a placeholder
/// counts), a listing of any age in the house, or a daily statistics row there.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn item_exists(db: &Db, house: HouseId, item: ItemId) -> Result<bool, PersistenceError> {
    let known = sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM items WHERE id = $2) \
             OR EXISTS (SELECT 1 FROM listings WHERE house_id = $1 AND item_id = $2) \
             OR EXISTS (SELECT 1 FROM item_daily WHERE house_id = $1 AND item_id = $2) \
             AS \"known!\"",
        house.0,
        item.0,
    )
    .fetch_one(&**db)
    .await?;
    Ok(known)
}
