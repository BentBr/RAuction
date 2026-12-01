//! A single auction listing and its small value types.

use std::fmt;
use std::str::FromStr;

use thiserror::Error;

use crate::ids::{AuctionId, ItemId};
use crate::money::Copper;
use crate::variant::Variant;

/// Blizzard's coarse time-left bucket of an auction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TimeLeft {
    Short,
    Medium,
    Long,
    VeryLong,
}

/// Unknown `time_left` text. Never defaulted: a new bucket must be handled.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("unknown time left {0:?}")]
pub struct ParseTimeLeftError(String);

impl TimeLeft {
    /// Minimum seconds an auction in this bucket is guaranteed to still run.
    #[must_use]
    pub const fn min_remaining_secs(self) -> i64 {
        match self {
            Self::Short => 0,
            Self::Medium => 1800,
            Self::Long => 7200,
            Self::VeryLong => 43_200,
        }
    }

    /// The text Blizzard uses.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Short => "SHORT",
            Self::Medium => "MEDIUM",
            Self::Long => "LONG",
            Self::VeryLong => "VERY_LONG",
        }
    }
}

impl fmt::Display for TimeLeft {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for TimeLeft {
    type Err = ParseTimeLeftError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "SHORT" => Ok(Self::Short),
            "MEDIUM" => Ok(Self::Medium),
            "LONG" => Ok(Self::Long),
            "VERY_LONG" => Ok(Self::VeryLong),
            other => Err(ParseTimeLeftError(other.to_owned())),
        }
    }
}

/// Which auction endpoint a snapshot comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SnapshotKind {
    Items,
    Commodities,
}

impl SnapshotKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Items => "items",
            Self::Commodities => "commodities",
        }
    }
}

/// One auction as seen in a snapshot. `unit_price` is the buyout per unit; the Blizzard client
/// only produces listings with a positive one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing {
    pub auction_id: AuctionId,
    pub item_id: ItemId,
    pub variant: Variant,
    pub quantity: u32,
    pub unit_price: Copper,
    pub bid: Option<Copper>,
    pub time_left: TimeLeft,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_left_parses_and_displays_every_bucket() {
        for (text, value) in [
            ("SHORT", TimeLeft::Short),
            ("MEDIUM", TimeLeft::Medium),
            ("LONG", TimeLeft::Long),
            ("VERY_LONG", TimeLeft::VeryLong),
        ] {
            assert_eq!(text.parse::<TimeLeft>().unwrap(), value, "parse {text}");
            assert_eq!(value.to_string(), text, "display {text}");
        }
    }

    #[test]
    fn time_left_rejects_unknown_text() {
        let err = "NOPE".parse::<TimeLeft>().unwrap_err();
        assert_eq!(err.to_string(), "unknown time left \"NOPE\"", "message names the input");
        assert!("short".parse::<TimeLeft>().is_err(), "case sensitive");
        assert!("".parse::<TimeLeft>().is_err(), "empty is an error, not a default");
    }

    #[test]
    fn time_left_minimums() {
        assert_eq!(TimeLeft::Short.min_remaining_secs(), 0, "short");
        assert_eq!(TimeLeft::Medium.min_remaining_secs(), 1800, "medium");
        assert_eq!(TimeLeft::Long.min_remaining_secs(), 7200, "long");
        assert_eq!(TimeLeft::VeryLong.min_remaining_secs(), 43_200, "very long");
    }

    #[test]
    fn snapshot_kind_text() {
        assert_eq!(SnapshotKind::Items.as_str(), "items", "items");
        assert_eq!(SnapshotKind::Commodities.as_str(), "commodities", "commodities");
    }
}
