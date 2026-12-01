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
    pub(crate) name: WireName,
}

/// A house name: plain text, or one text per locale (what the API sends when no
/// `locale` is requested).
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub(crate) enum WireName {
    Plain(String),
    Localized(LocaleNames),
}

#[derive(Debug, Deserialize)]
pub(crate) struct ItemAuctions {
    /// An empty house has no `auctions` key at all.
    #[serde(default)]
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
    /// Wide on purpose: a value outside the positive `i32` range skips the auction.
    pub(crate) id: i64,
    /// Wide on purpose: a value outside `i32` skips the auction.
    #[serde(default)]
    pub(crate) bonus_lists: Vec<i64>,
    #[serde(default)]
    pub(crate) modifiers: Vec<WireModifier>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct WireModifier {
    /// Wide on purpose: a type or value outside `i32` skips the auction, not the snapshot.
    #[serde(rename = "type")]
    pub(crate) kind: i64,
    pub(crate) value: i64,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CommodityAuctions {
    /// An empty house has no `auctions` key at all.
    #[serde(default)]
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
    /// Wide on purpose: a value outside the positive `i32` range skips the auction.
    pub(crate) id: i64,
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

/// The fallback locale every name exists in.
const FALLBACK_LOCALE: &str = "en_US";

/// The name in `locale`, else in `en_US`.
pub(crate) fn pick_name<'a>(names: &'a LocaleNames, locale: &str) -> Option<&'a String> {
    names.get(locale).or_else(|| names.get(FALLBACK_LOCALE))
}

/// Item classes and subclasses are the one place where Blizzard writes a signed
/// 32-bit value as unsigned: `-1` arrives as `4294967295`. Values that fit
/// neither reading are `None`. Never use this for item, media or level values.
fn class_i32_from_wire(value: i64) -> Option<i32> {
    i32::try_from(value)
        .ok()
        .or_else(|| u32::try_from(value).ok().map(|bits| i32::from_ne_bytes(bits.to_ne_bytes())))
}

/// A class or subclass ID (see [`class_i32_from_wire`]).
fn class_id<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i32, D::Error> {
    let value = i64::deserialize(deserializer)?;
    class_i32_from_wire(value)
        .ok_or_else(|| de::Error::custom(format!("{value} does not fit 32 bits")))
}

/// An optional class or subclass ID; a value that fits no reading is missing.
fn opt_class_id<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<i32>, D::Error> {
    Ok(Option::<i64>::deserialize(deserializer)?.and_then(class_i32_from_wire))
}

/// An optional plain `i32`: a value outside the range is missing, never reinterpreted.
fn strict_opt_i32<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<i32>, D::Error> {
    Ok(Option::<i64>::deserialize(deserializer)?.and_then(|v| i32::try_from(v).ok()))
}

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
    /// Wide on purpose: a value outside the positive `i32` range skips the record.
    pub(crate) id: Option<i64>,
    /// One text per locale in the search, plain text in a single item (given a locale).
    #[serde(default)]
    pub(crate) name: Option<WireName>,
    #[serde(default, deserialize_with = "strict_opt_i32")]
    pub(crate) level: Option<i32>,
    #[serde(default, deserialize_with = "strict_opt_i32")]
    pub(crate) required_level: Option<i32>,
    pub(crate) item_class: Option<ClassRef>,
    pub(crate) item_subclass: Option<ClassRef>,
    pub(crate) quality: Option<Quality>,
    pub(crate) media: Option<MediaRef>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ClassRef {
    #[serde(default, deserialize_with = "opt_class_id")]
    pub(crate) id: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct MediaRef {
    #[serde(default, deserialize_with = "strict_opt_i32")]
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
    #[serde(deserialize_with = "class_id")]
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
