//! The statements of one snapshot write, split by phase. Everything here runs
//! on the connection of the transaction opened in `scan_writer`.
//!
//! The listings of a snapshot are staged in a temp table (`scan_listing`) that
//! only exists inside that transaction. The `query!` macros check statements
//! against the schema at compile time and cannot see a temp table, so the
//! statements that read it are plain `sqlx::query` calls with static SQL; the
//! ones that touch only real tables stay macros.

#![expect(
    clippy::redundant_pub_crate,
    reason = "unreachable_pub demands pub(crate) for items of a private module; the two lints contradict each other"
)]

use rauction_domain::{HouseId, ScanId, SnapshotKind};
use time::OffsetDateTime;

pub(crate) mod close;
pub(crate) mod rows;
pub(crate) mod stage;
pub(crate) mod stats;

/// What every phase needs to know about the snapshot being written.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Scope {
    pub(crate) house: HouseId,
    pub(crate) kind: SnapshotKind,
    pub(crate) scan_id: ScanId,
    /// The source's `Last-Modified`: the instant all rows of this snapshot are stamped with.
    pub(crate) at: OffsetDateTime,
    /// See `StoreOptions::stats_since`.
    pub(crate) stats_since: Option<OffsetDateTime>,
    /// The source time of the newest stored `ok` snapshot of this house and kind before this
    /// one: the last time every still active listing was listed.
    pub(crate) previous: Option<OffsetDateTime>,
}
