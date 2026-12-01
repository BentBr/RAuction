//! The log lines of a stored snapshot: one info line with what was written and how long it
//! took, the time of each step at debug.

#![expect(
    clippy::redundant_pub_crate,
    reason = "the unreachable_pub lint forbids a bare pub here, so pub(crate) is the only fit"
)]

use std::time::Duration;

use rauction_persistence::{ScanResult, Written};
use tracing::{debug, info};

use crate::scan::Endpoint;

fn ms(d: Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

/// Log a stored snapshot of `endpoint` with `listings` listings and `skipped` skipped auctions.
/// Any other result logs nothing here.
pub(crate) fn log_stored(endpoint: Endpoint, listings: usize, skipped: u32, result: &ScanResult) {
    let ScanResult::Stored { sold_est, unknown, written, timings: t, .. } = *result else {
        return;
    };
    let (house, kind) = (endpoint.house, endpoint.kind.as_str());
    let Written { inserted, updated, unchanged } = written;
    info!(
        %house, kind, listings, skipped, inserted, updated, unchanged,
        closed = sold_est.saturating_add(unknown), sold_est, unknown,
        elapsed_ms = ms(t.total()), "stored snapshot"
    );
    debug!(
        %house, kind, guards_ms = ms(t.guards), stage_ms = ms(t.stage),
        decreases_ms = ms(t.decreases), retract_ms = ms(t.retract), update_ms = ms(t.update),
        insert_ms = ms(t.insert), close_ms = ms(t.close), item_stats_ms = ms(t.item_stats),
        daily_ms = ms(t.daily), touch_ms = ms(t.touch), commit_ms = ms(t.commit),
        "stored snapshot, time per step"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn milliseconds_saturate_instead_of_wrapping() {
        assert_eq!(ms(Duration::from_millis(1234)), 1234, "plain value");
        assert_eq!(ms(Duration::MAX), u64::MAX, "saturates");
    }
}
