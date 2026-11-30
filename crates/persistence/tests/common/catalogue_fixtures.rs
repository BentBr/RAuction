//! Shared by the catalogue test files: a fixed time and a catalogue item.
#![expect(unreachable_pub, reason = "test helper: pub items sit in a private test module")]

use rauction_domain::{CatalogueItem, ItemId};
use time::OffsetDateTime;
use time::macros::datetime;

pub const fn t0() -> OffsetDateTime {
    datetime!(2026-11-30 10:00 UTC)
}

pub fn item(id: i32, name: &str) -> CatalogueItem {
    CatalogueItem {
        id: ItemId(id),
        name: name.to_owned(),
        quality: "COMMON".to_owned(),
        class_id: 2,
        subclass_id: 7,
        level: 10,
        required_level: 5,
        media_id: id,
    }
}
