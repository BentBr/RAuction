//! Catalogue rows for the read query tests.
#![expect(
    clippy::unwrap_used,
    unreachable_pub,
    reason = "test helpers outside #[test] fns: unwrap is the assertion; pub items sit in a private test module"
)]

use rauction_domain::{CatalogueItem, ItemClass, ItemId};
use rauction_persistence::catalogue::{upsert_classes, upsert_items};
use time::OffsetDateTime;
use time::macros::datetime;

use crate::common::TestDb;

const fn synced_at() -> OffsetDateTime {
    datetime!(2026-11-30 10:00 UTC)
}

/// A catalogue item with the fields the list filters on.
pub fn catalogue_item(
    id: i32,
    name: &str,
    quality: &str,
    class_id: i32,
    subclass_id: i32,
    required_level: i32,
) -> CatalogueItem {
    CatalogueItem {
        id: ItemId(id),
        name: name.to_owned(),
        quality: quality.to_owned(),
        class_id,
        subclass_id,
        level: required_level + 10,
        required_level,
        media_id: id,
    }
}

pub async fn seed_catalogue(db: &TestDb, items: &[CatalogueItem]) {
    upsert_items(&db.pool, items, synced_at()).await.unwrap();
}

/// Classes 0 Consumable (subclass 1 Potion), 2 Weapon (subclass 7 Sword, 8 Axe).
pub async fn seed_classes(db: &TestDb) {
    let classes = [
        ItemClass {
            id: 0,
            name: "Consumable".to_owned(),
            subclasses: vec![(1, "Potion".to_owned())],
        },
        ItemClass {
            id: 2,
            name: "Weapon".to_owned(),
            subclasses: vec![(7, "Sword".to_owned()), (8, "Axe".to_owned())],
        },
        ItemClass { id: 9, name: "Recipe".to_owned(), subclasses: Vec::new() },
    ];
    upsert_classes(&db.pool, &classes).await.unwrap();
}
