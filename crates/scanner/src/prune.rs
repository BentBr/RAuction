//! Daily retention: when to prune and how the settings map onto the delete.

use rauction_config::ScanSettings;
use rauction_domain::Clock;
use rauction_persistence::Db;
use rauction_persistence::prune::{Pruned, Retention, prune as prune_rows};
use time::{Date, OffsetDateTime};

use crate::error::ScannerError;

/// Delete everything past its retention window, measured from the clock's now.
///
/// # Errors
/// [`ScannerError::Persistence`] on a database failure; nothing is deleted then.
pub async fn prune(
    db: &Db,
    clock: &dyn Clock,
    settings: &ScanSettings,
) -> Result<Pruned, ScannerError> {
    let retention = Retention {
        scans_days: settings.retention_scans_days,
        ended_listings_days: settings.retention_ended_listings_days,
        item_stats_days: settings.retention_item_stats_days,
    };
    Ok(prune_rows(db, clock.now(), &retention).await?)
}

/// True on the first round of each UTC day: `last_pruned` is the UTC day of the
/// last successful prune.
#[must_use]
pub fn prune_due(last_pruned: Option<Date>, now: OffsetDateTime) -> bool {
    last_pruned != Some(now.to_offset(time::UtcOffset::UTC).date())
}
