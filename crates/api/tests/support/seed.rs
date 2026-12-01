//! Registering markets the way the scanner does.
#![expect(
    clippy::unwrap_used,
    unreachable_pub,
    reason = "test helper: setup failures abort the test, items are shared as a module"
)]

use rauction_domain::{House, HouseId};
use rauction_persistence::markets;

use crate::common::TestDb;

/// Register the markets `(house, name)` the way the scanner does.
pub async fn add_markets(db: &TestDb, houses: &[(i32, &str)]) {
    let houses: Vec<House> =
        houses.iter().map(|&(id, name)| House { id: HouseId(id), name: name.to_owned() }).collect();
    markets::upsert(&db.pool, &houses).await.unwrap();
}
