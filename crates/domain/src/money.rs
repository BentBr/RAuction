//! Money in integer copper and ratios in basis points. No floats.

use std::fmt;

use serde::{Deserialize, Serialize};

/// An amount of money in copper (the smallest coin). Signed so profit and
/// differences can be negative.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Copper(pub i64);

impl fmt::Display for Copper {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// A ratio in basis points: 10 000 is 100 %. Never above 100 %.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Bps(u32);

impl Bps {
    /// The basis point value that means 100 %.
    pub const FULL: u32 = 10_000;

    /// `None` when `value` is above 10 000.
    #[must_use]
    pub const fn new(value: u32) -> Option<Self> {
        if value <= Self::FULL { Some(Self(value)) } else { None }
    }

    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }
}

impl Copper {
    /// `floor(self * bps / 10_000)`, computed in `i128` so the product cannot overflow.
    ///
    /// Rounds towards negative infinity. Because `bps` is at most 100 %, the
    /// result always fits in `i64`; should the conversion ever fail anyway the
    /// result saturates to `i64::MAX` / `i64::MIN` by sign instead of wrapping.
    #[must_use]
    pub fn apply_bps(self, bps: Bps) -> Self {
        let scaled = i128::from(self.0)
            .checked_mul(i128::from(bps.0))
            .and_then(|product| product.checked_div_euclid(i128::from(Bps::FULL)));
        let value = scaled.and_then(|v| i64::try_from(v).ok()).unwrap_or(if self.0 < 0 {
            i64::MIN
        } else {
            i64::MAX
        });
        Self(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_bps_floors() {
        assert_eq!(Copper(1001).apply_bps(Bps::new(9500).unwrap()), Copper(950), "floor(950.95)");
    }

    #[test]
    fn apply_bps_full_and_zero() {
        assert_eq!(Copper(1234).apply_bps(Bps::new(10_000).unwrap()), Copper(1234), "100 percent");
        assert_eq!(Copper(1234).apply_bps(Bps::new(0).unwrap()), Copper(0), "0 percent");
    }

    #[test]
    fn apply_bps_floors_towards_negative_infinity() {
        assert_eq!(
            Copper(-1001).apply_bps(Bps::new(9500).unwrap()),
            Copper(-951),
            "floor(-950.95)"
        );
    }

    #[test]
    fn apply_bps_never_overflows() {
        let full = Bps::new(10_000).unwrap();
        assert_eq!(Copper(i64::MAX).apply_bps(full), Copper(i64::MAX), "max stays max");
        assert_eq!(Copper(i64::MIN).apply_bps(full), Copper(i64::MIN), "min stays min");
        assert_eq!(
            Copper(i64::MAX).apply_bps(Bps::new(9999).unwrap()),
            Copper(9_223_372_036_854_775_807 - 922_337_203_685_478),
            "intermediate product exceeds i64 yet the result is exact"
        );
    }

    #[test]
    fn bps_rejects_above_100_percent() {
        assert!(Bps::new(10_001).is_none(), "10_001 is rejected");
        assert_eq!(Bps::new(10_000).map(Bps::get), Some(10_000), "boundary accepted");
    }
}
