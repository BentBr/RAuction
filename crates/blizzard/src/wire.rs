//! Typed mirrors of the Blizzard JSON. Snapshots are tens of MB, so these are
//! deserialised directly and never through a generic JSON tree.

#![expect(
    clippy::redundant_pub_crate,
    reason = "the unreachable_pub lint forbids a bare pub here, so pub(crate) is the only fit"
)]

use std::collections::HashMap;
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

/// A name per locale, e.g. `{"en_US": "Sword", "de_DE": "Schwert"}`.
pub(crate) type LocaleNames = HashMap<String, String>;

#[derive(Debug, Deserialize)]
pub(crate) struct ItemSearch {
    pub(crate) results: Vec<SearchResult>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct SearchResult {
    pub(crate) data: SearchItem,
}

/// Only the `id` is needed to keep a record; everything else is optional so one
/// odd record cannot fail a page of 1000.
#[derive(Debug, Deserialize)]
pub(crate) struct SearchItem {
    pub(crate) id: Option<i32>,
    #[serde(default)]
    pub(crate) name: LocaleNames,
    pub(crate) level: Option<i32>,
    pub(crate) required_level: Option<i32>,
    pub(crate) item_class: Option<IdRef>,
    pub(crate) item_subclass: Option<IdRef>,
    pub(crate) quality: Option<Quality>,
    pub(crate) media: Option<IdRef>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct IdRef {
    pub(crate) id: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Quality {
    #[serde(rename = "type")]
    pub(crate) kind: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ClassIndex {
    pub(crate) item_classes: Vec<WireClass>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct WireClass {
    pub(crate) id: i32,
    pub(crate) name: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ClassDetail {
    #[serde(default)]
    pub(crate) item_subclasses: Vec<WireClass>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Media {
    #[serde(default)]
    pub(crate) assets: Vec<MediaAsset>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct MediaAsset {
    pub(crate) key: String,
    pub(crate) value: Option<String>,
}
