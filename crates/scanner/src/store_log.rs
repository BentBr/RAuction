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
    use std::io::Write;
    use std::sync::{Arc, Mutex};

    use rauction_domain::{HouseId, ScanId, SnapshotKind};
    use rauction_persistence::StoreTimings;

    use super::*;

    /// Everything logged at debug and above while `f` runs, without colours.
    fn captured(f: impl FnOnce()) -> String {
        #[derive(Clone, Default)]
        struct Sink(Arc<Mutex<Vec<u8>>>);
        impl Write for Sink {
            fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                self.0
                    .lock()
                    .map_err(|_| std::io::Error::other("poisoned"))?
                    .extend_from_slice(buf);
                Ok(buf.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let sink = Sink::default();
        let writer = sink.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::DEBUG)
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .finish();
        tracing::subscriber::with_default(subscriber, f);
        let bytes = sink.0.lock().unwrap().clone();
        String::from_utf8(bytes).unwrap()
    }

    const ENDPOINT: Endpoint = Endpoint { house: HouseId(110), kind: SnapshotKind::Items };

    #[test]
    fn a_stored_snapshot_logs_its_counts_and_the_time_of_each_step() {
        let timings = StoreTimings {
            update: Duration::from_millis(30),
            daily: Duration::from_millis(12),
            ..StoreTimings::default()
        };
        let stored = ScanResult::Stored {
            scan_id: ScanId(1),
            sold_est: 4,
            unknown: 5,
            written: Written { inserted: 3, updated: 2, unchanged: 95 },
            timings,
        };

        let out = captured(|| log_stored(ENDPOINT, 100, 1, &stored));

        let info = out.lines().find(|l| l.contains("stored snapshot house")).unwrap();
        for field in [
            "house=110",
            "kind=\"items\"",
            "listings=100",
            "skipped=1",
            "inserted=3",
            "updated=2",
            "unchanged=95",
            "closed=9",
            "elapsed_ms=42",
        ] {
            assert!(info.contains(field), "info line has {field}: {info}");
        }
        let steps = out.lines().find(|l| l.contains("time per step")).unwrap();
        assert!(steps.contains("DEBUG"), "the steps are a debug line: {steps}");
        assert!(steps.contains("update_ms=30") && steps.contains("daily_ms=12"), "{steps}");
    }

    #[test]
    fn a_result_that_stored_nothing_logs_nothing_here() {
        let out = captured(|| log_stored(ENDPOINT, 100, 0, &ScanResult::Duplicate));
        assert!(out.is_empty(), "nothing logged: {out}");
    }

    #[test]
    fn milliseconds_saturate_instead_of_wrapping() {
        assert_eq!(ms(Duration::from_millis(1234)), 1234, "plain value");
        assert_eq!(ms(Duration::MAX), u64::MAX, "saturates");
    }
}
