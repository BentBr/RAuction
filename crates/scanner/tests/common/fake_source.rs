//! A scripted [`AuctionSource`]: answers per house and kind, in order, and records the calls.
#![expect(
    clippy::unwrap_used,
    unreachable_pub,
    reason = "test helper: unwrap is the assertion, pub items sit in a private test module"
)]

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

use async_trait::async_trait;
use rauction_domain::{AuctionSource, House, HouseId, Snapshot, SnapshotKind, SourceError};
use rauction_scanner::ShutdownTrigger;
use time::OffsetDateTime;

use crate::fixtures::{fresh, fresh_commodities};

/// One request the fake received.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub house: HouseId,
    pub kind: SnapshotKind,
    pub since: Option<OffsetDateTime>,
}

#[derive(Debug, Default)]
struct State {
    houses: Option<Result<Vec<House>, SourceError>>,
    scripts: HashMap<(HouseId, SnapshotKind), VecDeque<Result<Snapshot, SourceError>>>,
    calls: Vec<Call>,
    trigger_on_first_snapshot: Option<ShutdownTrigger>,
}

/// An [`AuctionSource`] that answers from a script, per house and kind, in order.
#[derive(Debug, Default)]
pub struct FakeSource {
    state: Mutex<State>,
}

impl FakeSource {
    pub fn new(houses: &[i32]) -> Self {
        let source = Self::default();
        source.set_houses(houses);
        source
    }

    pub fn set_houses(&self, houses: &[i32]) {
        let list = houses.iter().map(|id| House { id: HouseId(*id), name: format!("House {id}") });
        self.state.lock().unwrap().houses = Some(Ok(list.collect()));
    }

    pub fn fail_houses(&self, error: SourceError) {
        self.state.lock().unwrap().houses = Some(Err(error));
    }

    /// Queue one answer for `(house, kind)`.
    pub fn script(&self, house: i32, kind: SnapshotKind, answer: Result<Snapshot, SourceError>) {
        let mut state = self.state.lock().unwrap();
        state.scripts.entry((HouseId(house), kind)).or_default().push_back(answer);
    }

    /// Queue the same answer for both kinds of every listed house.
    pub fn script_all(&self, houses: &[i32], answer: &Result<Snapshot, SourceError>) {
        for house in houses {
            self.script(*house, SnapshotKind::Items, answer.clone());
            self.script(*house, SnapshotKind::Commodities, answer.clone());
        }
    }

    /// Queue a fresh snapshot at `modified_at` for both kinds of every listed house.
    pub fn script_fresh_all(&self, houses: &[i32], modified_at: OffsetDateTime) {
        for house in houses {
            self.script(*house, SnapshotKind::Items, fresh(modified_at));
            self.script(*house, SnapshotKind::Commodities, fresh_commodities(modified_at));
        }
    }

    pub fn calls(&self) -> Vec<Call> {
        self.state.lock().unwrap().calls.clone()
    }

    pub fn clear_calls(&self) {
        self.state.lock().unwrap().calls.clear();
    }

    /// Request shutdown as soon as the first snapshot is asked for.
    pub fn trigger_shutdown_on_first_snapshot(&self, trigger: ShutdownTrigger) {
        self.state.lock().unwrap().trigger_on_first_snapshot = Some(trigger);
    }
}

#[async_trait]
impl AuctionSource for FakeSource {
    async fn houses(&self) -> Result<Vec<House>, SourceError> {
        self.state
            .lock()
            .unwrap()
            .houses
            .clone()
            .unwrap_or_else(|| Err(SourceError::Decode("houses not scripted".to_owned())))
    }

    async fn snapshot(
        &self,
        house: HouseId,
        kind: SnapshotKind,
        since: Option<OffsetDateTime>,
    ) -> Result<Snapshot, SourceError> {
        let mut state = self.state.lock().unwrap();
        state.calls.push(Call { house, kind, since });
        if let Some(trigger) = state.trigger_on_first_snapshot.take() {
            trigger.trigger();
        }
        state
            .scripts
            .get_mut(&(house, kind))
            .and_then(VecDeque::pop_front)
            .unwrap_or_else(|| Err(SourceError::Decode("call not scripted".to_owned())))
    }
}
