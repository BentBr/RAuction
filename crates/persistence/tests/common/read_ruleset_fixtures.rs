//! Rulesets for the read query tests: two rulesets of three houses each.
#![expect(
    clippy::unwrap_used,
    unreachable_pub,
    reason = "test helpers outside #[test] fns: unwrap is the assertion; pub items sit in a private test module"
)]

use rauction_domain::{Faction, House, HouseAssignment, HouseId, HouseSet, assignments};
use rauction_persistence::markets;

use crate::common::TestDb;

pub const PVP: [HouseId; 3] = [HouseId(110), HouseId(113), HouseId(116)];
pub const NORMAL: [HouseId; 3] = [HouseId(111), HouseId(114), HouseId(117)];

/// Store the six houses of `pvp` and `normal` and assign them (Alliance, Horde, Blackwater).
pub async fn seed_rulesets(db: &TestDb) {
    let sets = [HouseSet::new("pvp", 110, 113, 116), HouseSet::new("normal", 111, 114, 117)];
    seed_sets(db, &sets).await;
}

pub async fn seed_sets(db: &TestDb, sets: &[HouseSet]) {
    let assigned = assignments(sets);
    let houses: Vec<House> = assigned
        .iter()
        .map(|a: &HouseAssignment| House {
            id: a.house,
            name: match a.faction {
                Faction::Alliance => "Alliance Auction House".to_owned(),
                Faction::Horde => "Horde Auction House".to_owned(),
                Faction::Neutral => "Blackwater Auction House".to_owned(),
            },
        })
        .collect();
    markets::upsert(&db.pool, &houses).await.unwrap();
    markets::assign_sets(&db.pool, &assigned).await.unwrap();
}
