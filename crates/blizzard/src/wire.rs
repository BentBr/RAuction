//! Typed mirrors of the Blizzard JSON. Snapshots are tens of MB, so these are
//! deserialised directly and never through a generic JSON tree.

#![expect(
    clippy::redundant_pub_crate,
    reason = "the unreachable_pub lint forbids a bare pub here, so pub(crate) is the only fit"
)]

use std::fmt;

use rauction_domain::TimeLeft;
use serde::Deserialize;
use serde::de::{self, Deserializer, Visitor};

#[derive(Debug, Deserialize)]
pub(crate) struct HouseIndex {
    pub(crate) auctions: Vec<WireHouse>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct WireHouse {
    pub(crate) id: i32,
    pub(crate) name: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ItemAuctions {
    pub(crate) auctions: Vec<ItemAuction>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ItemAuction {
    pub(crate) id: i64,
    pub(crate) item: WireItem,
    pub(crate) buyout: Option<i64>,
    pub(crate) bid: Option<i64>,
    pub(crate) quantity: u32,
    #[serde(deserialize_with = "time_left")]
    pub(crate) time_left: TimeLeft,
}

#[derive(Debug, Deserialize)]
pub(crate) struct WireItem {
    pub(crate) id: i32,
    #[serde(default)]
    pub(crate) bonus_lists: Vec<i32>,
    #[serde(default)]
    pub(crate) modifiers: Vec<WireModifier>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct WireModifier {
    #[serde(rename = "type")]
    pub(crate) kind: i32,
    pub(crate) value: i32,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CommodityAuctions {
    pub(crate) auctions: Vec<CommodityAuction>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CommodityAuction {
    pub(crate) id: i64,
    pub(crate) item: CommodityItem,
    pub(crate) unit_price: Option<i64>,
    pub(crate) quantity: u32,
    #[serde(deserialize_with = "time_left")]
    pub(crate) time_left: TimeLeft,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CommodityItem {
    pub(crate) id: i32,
}

struct TimeLeftVisitor;

impl Visitor<'_> for TimeLeftVisitor {
    type Value = TimeLeft;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SHORT, MEDIUM, LONG or VERY_LONG")
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<TimeLeft, E> {
        value.parse().map_err(E::custom)
    }
}

/// Unknown buckets fail the whole body: they must be handled, never defaulted.
fn time_left<'de, D: Deserializer<'de>>(deserializer: D) -> Result<TimeLeft, D::Error> {
    deserializer.deserialize_str(TimeLeftVisitor)
}
