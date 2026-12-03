//! The auction house fee rates of a market, from the settings.

use rauction_config::DealSettings;
use rauction_domain::{Bps, DepositRate, Faction, FeeRates, ah_cut_for, deposit_rate_for};

use crate::error::ApiError;

/// The cut and the deposit rate of a market of `faction`.
///
/// The neutral houses take `AH_CUT_NEUTRAL_BPS` and `AH_DEPOSIT_NEUTRAL_BPS`, every other
/// market (also one without a faction) `AH_CUT_BPS` and `AH_DEPOSIT_BPS`.
///
/// # Errors
/// [`ApiError::Misconfigured`] when a configured cut is above 100 % or a deposit rate above
/// 300 %, whichever faction is asked for.
pub fn fee_rates(settings: &DealSettings, faction: Option<Faction>) -> Result<FeeRates, ApiError> {
    let cut = |value: u32| Bps::new(value).ok_or(ApiError::Misconfigured);
    let deposit = |value: u32| DepositRate::new(value).ok_or(ApiError::Misconfigured);
    Ok(FeeRates {
        cut: ah_cut_for(faction, cut(settings.ah_cut_bps)?, cut(settings.ah_cut_neutral_bps)?),
        deposit: deposit_rate_for(
            faction,
            deposit(settings.ah_deposit_bps)?,
            deposit(settings.ah_deposit_neutral_bps)?,
        ),
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn defaults() -> DealSettings {
        DealSettings::from_map(&HashMap::new()).unwrap()
    }

    #[test]
    fn the_rates_follow_the_market_faction() {
        let of = |faction| {
            let rates = fee_rates(&defaults(), faction).unwrap();
            (rates.cut.get(), rates.deposit.get())
        };
        assert_eq!(of(Some(Faction::Neutral)), (1500, 10_000), "neutral");
        assert_eq!(of(Some(Faction::Alliance)), (500, 2000), "alliance");
        assert_eq!(of(Some(Faction::Horde)), (500, 2000), "horde");
        assert_eq!(of(None), (500, 2000), "no faction");
    }

    #[test]
    fn a_rate_outside_its_range_is_a_server_fault_for_any_market() {
        for broken in [
            DealSettings { ah_cut_bps: 10_001, ..defaults() },
            DealSettings { ah_cut_neutral_bps: 10_001, ..defaults() },
            DealSettings { ah_deposit_bps: 30_001, ..defaults() },
            DealSettings { ah_deposit_neutral_bps: 30_001, ..defaults() },
        ] {
            for faction in [None, Some(Faction::Neutral)] {
                assert!(
                    matches!(fee_rates(&broken, faction), Err(ApiError::Misconfigured)),
                    "{broken:?} for {faction:?}"
                );
            }
        }
    }
}
