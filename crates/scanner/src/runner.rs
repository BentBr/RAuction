//! The update-aware loop: a next-check time per endpoint, driven by the hot-window schedule.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration as StdDuration;

use rauction_domain::{
    AuctionSource, Clock, HouseId, HouseSet, MonotonicClock, Schedule, SnapshotKind, assignments,
    next_check, next_expected,
};
use rauction_persistence::{Db, markets};
use time::{Duration, OffsetDateTime};
use tracing::{debug, error, info};

use crate::scan::{CheckOutcome, Endpoint, ScanReport, check_endpoint, known_houses, modified_at};
use crate::shutdown::Shutdown;
use crate::store::StoreSetup;

/// The house index is fetched again after this long.
const HOUSES_REFRESH: Duration = Duration::hours(1);

#[derive(Debug, Clone, Copy)]
struct EndpointState {
    /// Newest source time known: the stored one, or a rejected snapshot's.
    seen: Option<OffsetDateTime>,
    next_check: OffsetDateTime,
}

/// Scans the endpoints that are due and remembers when each is due next.
pub struct Scanner {
    source: Arc<dyn AuctionSource>,
    clock: Arc<dyn Clock>,
    schedule: Schedule,
    sets: Vec<HouseSet>,
    houses: Vec<HouseId>,
    /// When the house index is fetched next; `None` before the first fetch.
    houses_due: Option<OffsetDateTime>,
    /// Whether the houses no set names were logged already.
    announced: bool,
    states: HashMap<Endpoint, EndpointState>,
    /// The statistics retention and the timer of every snapshot write.
    store: StoreSetup,
}

impl std::fmt::Debug for Scanner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Scanner")
            .field("schedule", &self.schedule)
            .field("houses", &self.houses)
            .field("endpoints", &self.states.len())
            .finish_non_exhaustive()
    }
}

impl Scanner {
    #[must_use]
    pub fn new(
        source: Arc<dyn AuctionSource>,
        clock: Arc<dyn Clock>,
        schedule: Schedule,
        sets: Vec<HouseSet>,
    ) -> Self {
        Self {
            source,
            clock,
            schedule,
            sets,
            houses: Vec::new(),
            houses_due: None,
            announced: false,
            states: HashMap::new(),
            store: StoreSetup::default(),
        }
    }

    /// The retention of the per-scan statistics in days, handed to every snapshot write.
    #[must_use]
    pub const fn with_stats_retention_days(mut self, days: u16) -> Self {
        self.store.stats_days = Some(days);
        self
    }

    /// The clock the steps of every snapshot write are timed with (default: the system's).
    #[must_use]
    pub fn with_timer(mut self, timer: Arc<dyn MonotonicClock>) -> Self {
        self.store.timer = timer;
        self
    }

    /// The earliest next-check time (an endpoint's, or the next house index
    /// fetch), if anything is scheduled.
    #[must_use]
    pub fn next_wake(&self) -> Option<OffsetDateTime> {
        self.states.values().map(|s| s.next_check).chain(self.houses_due).min()
    }

    /// The earliest time one of the endpoints is expected to publish next: the newest source time
    /// known plus the expected period, moved forward by whole periods while that lies in the past.
    /// `None` before any endpoint has published.
    #[must_use]
    pub fn next_expected_publication(&self) -> Option<OffsetDateTime> {
        let now = self.clock.now();
        self.states
            .values()
            .filter_map(|s| next_expected(s.seen, now, self.schedule.period_secs))
            .min()
    }

    /// The oldest of the newest publication times known per endpoint: the staleness of the
    /// house that has gone longest without new data. `None` before any endpoint has published.
    #[must_use]
    pub fn oldest_publication(&self) -> Option<OffsetDateTime> {
        self.states.values().filter_map(|s| s.seen).min()
    }

    /// How long the loop may sleep: until the earliest next check, at least one
    /// second (also when nothing is scheduled yet).
    #[must_use]
    pub fn sleep_for(&self) -> StdDuration {
        let secs = self.next_wake().map_or(1, |wake| {
            wake.unix_timestamp().saturating_sub(self.clock.now().unix_timestamp())
        });
        StdDuration::from_secs(u64::try_from(secs).unwrap_or(1).max(1))
    }

    /// Check every endpoint that is due, house by house. A shutdown request is
    /// honoured between houses: the house in progress is finished.
    ///
    /// Houses go in the order of the configured sets (`BNET_HOUSE_SETS`, first set first), the
    /// items and then the commodities of a house one after the other. The due endpoints are
    /// taken once at the start and all of them are checked before the next round looks again,
    /// so a house that publishes while a long round runs waits at most for the end of that
    /// round, whatever its place in the order.
    pub async fn run_due(&mut self, db: &Db, stop: &Shutdown) -> ScanReport {
        self.sync_houses(db).await;
        let now = self.clock.now();
        let mut due: Vec<Endpoint> =
            self.states.iter().filter(|(_, s)| s.next_check <= now).map(|(e, _)| *e).collect();
        let configured = assignments(&self.sets);
        due.sort_by_key(|e| {
            let place = configured.iter().position(|a| a.house == e.house).unwrap_or(usize::MAX);
            (place, e.house, e.kind == SnapshotKind::Commodities)
        });

        let mut report = ScanReport::default();
        let mut current: Option<HouseId> = None;
        for endpoint in due {
            if current != Some(endpoint.house) && stop.is_requested() {
                break;
            }
            current = Some(endpoint.house);
            let outcome = self.check(db, endpoint).await;
            report.count(outcome);
        }
        report
    }

    async fn check(&mut self, db: &Db, endpoint: Endpoint) -> CheckOutcome {
        let seen = self.states.get(&endpoint).and_then(|s| s.seen);
        let checked =
            check_endpoint(db, &*self.source, &*self.clock, endpoint, seen, &self.store).await;
        let now = self.clock.now();
        let next = self.next_after(checked.outcome, checked.seen, now);
        debug!(
            house = %endpoint.house, kind = endpoint.kind.as_str(), ?checked.outcome,
            seen = ?checked.seen, next_check = %next, "checked endpoint"
        );
        self.states.insert(endpoint, EndpointState { seen: checked.seen, next_check: next });
        checked.outcome
    }

    /// An endpoint with nothing stored waits a whole interval, whether it failed or the house
    /// has never published: "no snapshot yet" means "check now", which must not turn a
    /// persistent failure or an empty house into a loop.
    fn next_after(
        &self,
        outcome: CheckOutcome,
        seen: Option<OffsetDateTime>,
        now: OffsetDateTime,
    ) -> OffsetDateTime {
        if seen.is_none() && matches!(outcome, CheckOutcome::Failed | CheckOutcome::Unchanged) {
            return now.checked_add(Duration::seconds(self.schedule.interval_secs)).unwrap_or(now);
        }
        next_check(seen, now, &self.schedule)
    }

    /// Log once, after the first index fetch that worked, which houses of the index are not
    /// scanned.
    fn announce_unconfigured(&mut self, refreshed: bool, unconfigured: &[HouseId]) {
        if let Some(houses) = take_announcement(&mut self.announced, refreshed, unconfigured) {
            info!(houses = %houses, "houses of the index that no set names are not scanned");
        }
    }

    /// Bring the endpoint states in line with the house index and the stored
    /// markets: new endpoints are seeded from their stored `Last-Modified`,
    /// endpoints of vanished houses are dropped.
    async fn sync_houses(&mut self, db: &Db) {
        let now = self.clock.now();
        if self.houses_due.is_none_or(|at| at <= now) {
            let known = known_houses(db, &*self.source, &self.sets).await;
            self.announce_unconfigured(known.refreshed, &known.unconfigured);
            // A failed fetch is retried after one interval, not on the next round.
            let wait = if known.refreshed {
                HOUSES_REFRESH
            } else {
                Duration::seconds(self.schedule.interval_secs)
            };
            self.houses_due = Some(now.checked_add(wait).unwrap_or(now));
            if !known.ids.is_empty() {
                self.houses = known.ids;
            }
        }
        let rows = match markets::list(db).await {
            Ok(rows) => rows,
            Err(e) => {
                error!(error = %e, "could not read the stored markets");
                return;
            }
        };
        let houses = self.houses.clone();
        self.states.retain(|endpoint, _| houses.contains(&endpoint.house));
        for house in houses {
            for kind in SnapshotKind::ALL {
                let endpoint = Endpoint { house, kind };
                if self.states.contains_key(&endpoint) {
                    continue;
                }
                let seen =
                    rows.iter().find(|r| r.house_id == house).and_then(|r| modified_at(r, kind));
                let next = next_check(seen, now, &self.schedule);
                self.states.insert(endpoint, EndpointState { seen, next_check: next });
            }
        }
    }
}

/// The houses to announce, once: `None` when they were announced already, when the index could
/// not be fetched (the flag stays unset, so the line is not lost) or when there are none.
fn take_announcement(
    announced: &mut bool,
    refreshed: bool,
    unconfigured: &[HouseId],
) -> Option<String> {
    if *announced || !refreshed {
        return None;
    }
    *announced = true;
    (!unconfigured.is_empty())
        .then(|| unconfigured.iter().map(ToString::to_string).collect::<Vec<_>>().join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_unconfigured_houses_are_announced_once_after_the_first_working_index() {
        let mut announced = false;
        let houses = [HouseId(112), HouseId(115)];

        assert_eq!(take_announcement(&mut announced, false, &[]), None, "index down at start");
        assert!(!announced, "the flag is not spent by a failed fetch");
        assert_eq!(
            take_announcement(&mut announced, true, &houses).as_deref(),
            Some("112,115"),
            "announced when the index works"
        );
        assert_eq!(take_announcement(&mut announced, true, &houses), None, "only once");
    }

    #[test]
    fn nothing_is_announced_when_every_house_is_named_but_the_flag_is_spent() {
        let mut announced = false;

        assert_eq!(take_announcement(&mut announced, true, &[]), None, "nothing to say");
        assert!(announced, "a working index counts as announced");
    }
}
