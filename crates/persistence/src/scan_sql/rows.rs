//! Scan rows and the lookups the guards of `store_snapshot` are built on.

use rauction_domain::{HouseId, ScanId, SnapshotKind};
use sqlx::{PgConnection, PgExecutor};
use time::OffsetDateTime;

use crate::error::PersistenceError;

/// Scan row statuses, as stored.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Status {
    Ok,
    Failed,
    Rejected,
}

impl Status {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Failed => "failed",
            Self::Rejected => "rejected",
        }
    }
}

pub(crate) struct NewScan<'a> {
    pub(crate) house: HouseId,
    pub(crate) kind: SnapshotKind,
    pub(crate) started_at: OffsetDateTime,
    pub(crate) source_modified_at: Option<OffsetDateTime>,
    pub(crate) listing_count: i32,
    pub(crate) skipped_count: i32,
    pub(crate) status: Status,
    pub(crate) error: Option<&'a str>,
}

/// The newest stored `ok` scan of a house and kind.
#[derive(Debug, Clone, Copy)]
pub(crate) struct NewestOk {
    pub(crate) modified_at: OffsetDateTime,
    pub(crate) listing_count: u32,
}

/// What `store_snapshot` needs to know about earlier scans of a house and kind.
#[derive(Debug, Clone, Copy)]
pub(crate) struct History {
    pub(crate) newest_ok: Option<NewestOk>,
    /// Source time of the newest `rejected` scan.
    pub(crate) newest_rejected: Option<OffsetDateTime>,
    /// A `rejected` scan with exactly the snapshot's source time exists.
    pub(crate) same_rejected: bool,
    /// An `ok` scan with exactly the snapshot's source time exists.
    pub(crate) same_ok: bool,
}

pub(crate) async fn insert_scan<'e>(
    executor: impl PgExecutor<'e>,
    scan: NewScan<'_>,
) -> Result<ScanId, PersistenceError> {
    let row = sqlx::query!(
        "INSERT INTO scans (house_id, kind, started_at, source_modified_at, listing_count, \
                            skipped_count, status, error) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING id",
        scan.house.0,
        scan.kind.as_str(),
        scan.started_at,
        scan.source_modified_at,
        scan.listing_count,
        scan.skipped_count,
        scan.status.as_str(),
        scan.error,
    )
    .fetch_one(executor)
    .await?;
    Ok(ScanId(row.id))
}

/// Serialise writers of one house and kind until the transaction ends, so two
/// writers of the same snapshot cannot both pass the duplicate check.
pub(crate) async fn lock(
    conn: &mut PgConnection,
    house: HouseId,
    kind: SnapshotKind,
) -> Result<(), PersistenceError> {
    sqlx::query!("SELECT pg_advisory_xact_lock($1, hashtext($2))", house.0, kind.as_str())
        .execute(conn)
        .await?;
    Ok(())
}

/// Earlier scans of this house and kind relevant to a snapshot modified at `modified_at`.
pub(crate) async fn history(
    conn: &mut PgConnection,
    house: HouseId,
    kind: SnapshotKind,
    modified_at: OffsetDateTime,
) -> Result<History, PersistenceError> {
    let newest = sqlx::query!(
        "SELECT source_modified_at AS \"modified_at!\", listing_count FROM scans \
         WHERE house_id = $1 AND kind = $2 AND status = 'ok' \
         ORDER BY source_modified_at DESC, id DESC LIMIT 1",
        house.0,
        kind.as_str(),
    )
    .fetch_optional(&mut *conn)
    .await?;
    let newest_ok = newest
        .map(|r| {
            let listing_count = u32::try_from(r.listing_count)
                .map_err(|_| PersistenceError::OutOfRange("listing count"))?;
            Ok::<_, PersistenceError>(NewestOk { modified_at: r.modified_at, listing_count })
        })
        .transpose()?;
    let flags = sqlx::query!(
        "SELECT max(source_modified_at) FILTER (WHERE status = 'rejected') AS newest_rejected, \
                coalesce(bool_or(status = 'rejected' AND source_modified_at = $3), false) \
                    AS \"same_rejected!\", \
                coalesce(bool_or(status = 'ok' AND source_modified_at = $3), false) \
                    AS \"same_ok!\" \
         FROM scans WHERE house_id = $1 AND kind = $2",
        house.0,
        kind.as_str(),
        modified_at,
    )
    .fetch_one(conn)
    .await?;
    Ok(History {
        newest_ok,
        newest_rejected: flags.newest_rejected,
        same_rejected: flags.same_rejected,
        same_ok: flags.same_ok,
    })
}

impl NewScan<'_> {
    pub(crate) const fn failed(
        house: HouseId,
        kind: SnapshotKind,
        started_at: OffsetDateTime,
        error: &str,
    ) -> NewScan<'_> {
        NewScan {
            house,
            kind,
            started_at,
            source_modified_at: None,
            listing_count: 0,
            skipped_count: 0,
            status: Status::Failed,
            error: Some(error),
        }
    }
}
