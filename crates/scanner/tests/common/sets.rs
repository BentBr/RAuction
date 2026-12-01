//! House sets for the scanner tests.
#![expect(
    clippy::arithmetic_side_effects,
    unreachable_pub,
    reason = "test helper: the padding counter cannot overflow; pub items sit in a private test module"
)]

use rauction_domain::HouseSet;

/// First house ID that is padded in to complete a set; no test source lists it.
const PADDING: i32 = 900_000;

/// Sets that name exactly `houses` (in groups of three, one set per group). The last group is
/// completed with padding houses the fake source does not list, so they are skipped as missing.
pub fn sets_for(houses: &[i32]) -> Vec<HouseSet> {
    let mut padding = PADDING;
    houses
        .chunks(3)
        .enumerate()
        .map(|(index, group)| {
            let mut ids = [0_i32; 3];
            for (slot, id) in ids.iter_mut().enumerate() {
                *id = group.get(slot).copied().unwrap_or_else(|| {
                    padding += 1;
                    padding
                });
            }
            HouseSet::new(&format!("set-{index}"), ids[0], ids[1], ids[2])
        })
        .collect()
}
