//! Rebuild chosen `item_daily` rows from the stored statistics and sales, with the statement a
//! stored snapshot uses for its own keys.

use rauction_domain::{HouseId, ItemId, ScanId, SnapshotKind, Variant};
use sqlx::PgPool;
use time::{Date, OffsetDateTime, Time};

use crate::error::PersistenceError;
use crate::scan_sql::Scope;
use crate::scan_sql::close::Retracted;
use crate::scan_sql::stats::recompute_daily;

/// One daily row: the UTC day, the item and the variant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DailyKey {
    pub day: Date,
    pub item: ItemId,
    pub variant: Variant,
}

/// Recompute the daily rows of `keys` in `house` as storing a snapshot does.
///
/// Each row is rebuilt (never incremented) from every `item_stats` and `sales_est` row of its
/// day, with the writer's own statement; a key with neither statistics nor sales that day loses
/// its row. One transaction. Nothing in the binaries calls it: the tests of the variant key
/// migration compare its result with the rows the migration rebuilt (integration tests can only
/// reach public items).
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn rebuild_daily(
    pool: &PgPool,
    house: HouseId,
    keys: &[DailyKey],
) -> Result<(), PersistenceError> {
    let retracted: Vec<Retracted> = keys
        .iter()
        .map(|key| Retracted {
            at: OffsetDateTime::new_utc(key.day, Time::MIDNIGHT),
            item_id: key.item.0,
            variant: key.variant.as_str().to_owned(),
        })
        .collect();
    // No scan has ID 0 (the IDs start at 1), so the given keys are the only targets.
    let scope = Scope {
        house,
        kind: SnapshotKind::Items,
        scan_id: ScanId(0),
        at: OffsetDateTime::UNIX_EPOCH,
        stats_since: None,
        previous: None,
    };
    let mut tx = pool.begin().await?;
    recompute_daily(&mut tx, scope, &retracted).await?;
    tx.commit().await?;
    Ok(())
}
