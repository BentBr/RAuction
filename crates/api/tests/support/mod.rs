//! Shared scaffolding of the handler tests: the app state over a per-test database and a
//! fixed clock. Request helpers are in `http.rs`, market seeding in `seed.rs`; a test file
//! includes only what it uses.
#![expect(
    clippy::unwrap_used,
    unreachable_pub,
    reason = "test scaffolding: setup failures abort the test, items are shared as a module"
)]

use std::sync::Arc;

use rauction_api::AppState;
use rauction_config::DealSettings;
use rauction_domain::FixedClock;

use crate::common::TestDb;

/// The clock every handler reads: the time the seeding fixtures start at.
pub fn fixed_clock() -> FixedClock {
    FixedClock::new(crate::fixtures::t0())
}

/// The settings of a default installation (`DEALS_*` defaults).
pub fn deal_settings() -> DealSettings {
    DealSettings::from_map(&std::collections::HashMap::new()).unwrap()
}

/// The state handlers see over `db`, reading `clock`: on the read-only handle, like the API.
pub fn app_state(db: &TestDb, clock: &FixedClock) -> AppState {
    AppState::new(db.read_only.clone(), Arc::new(clock.clone()), deal_settings())
}
