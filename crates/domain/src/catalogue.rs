//! The item catalogue: names, quality and category of every item, fetched from
//! the static API. Auction snapshots only carry item IDs.

use async_trait::async_trait;

use crate::ids::ItemId;
use crate::source::SourceError;

/// One catalogue entry. A missing optional field from the source is zero (or an
/// empty string); the read layer decides what to show for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogueItem {
    pub id: ItemId,
    pub name: String,
    pub quality: String,
    pub class_id: i32,
    pub subclass_id: i32,
    pub level: i32,
    pub required_level: i32,
    pub media_id: i32,
}

/// An item class with its subclasses as `(id, name)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemClass {
    pub id: i32,
    pub name: String,
    pub subclasses: Vec<(i32, String)>,
}

/// The static catalogue boundary. The Blizzard client implements it.
#[async_trait]
pub trait CatalogueSource: Send + Sync {
    /// Up to 1000 items with an ID greater than `after_id`, ascending by ID.
    /// An empty page means the catalogue is done.
    async fn item_page(&self, after_id: ItemId) -> Result<Vec<CatalogueItem>, SourceError>;

    /// One item by ID. `None` when no record of it exists (404), also in any
    /// fallback source the implementation knows. The catalogue search misses items
    /// that auctions still list, so this is how they are resolved.
    async fn item(&self, id: ItemId) -> Result<Option<CatalogueItem>, SourceError>;

    /// The item class tree.
    async fn classes(&self) -> Result<Vec<ItemClass>, SourceError>;

    /// The `https` icon URL of an item; `None` when it has no icon (404).
    async fn icon_url(&self, item: ItemId) -> Result<Option<String>, SourceError>;
}

#[cfg(test)]
mod tests {
    use std::future::Future;
    use std::task::{Context, Poll, Waker};

    use super::*;

    #[derive(Debug)]
    struct Fake;

    #[async_trait]
    impl CatalogueSource for Fake {
        async fn item_page(&self, after_id: ItemId) -> Result<Vec<CatalogueItem>, SourceError> {
            if after_id.0 > 0 {
                return Ok(vec![]);
            }
            Ok(vec![CatalogueItem {
                id: ItemId(1),
                name: "Sword".to_owned(),
                quality: "COMMON".to_owned(),
                class_id: 2,
                subclass_id: 7,
                level: 1,
                required_level: 1,
                media_id: 1,
            }])
        }
        async fn item(&self, id: ItemId) -> Result<Option<CatalogueItem>, SourceError> {
            Ok((id.0 == 1).then(|| CatalogueItem {
                id,
                name: "Sword".to_owned(),
                quality: "COMMON".to_owned(),
                class_id: 2,
                subclass_id: 7,
                level: 1,
                required_level: 1,
                media_id: 1,
            }))
        }
        async fn classes(&self) -> Result<Vec<ItemClass>, SourceError> {
            Ok(vec![ItemClass { id: 2, name: "Weapon".to_owned(), subclasses: vec![] }])
        }
        async fn icon_url(&self, _item: ItemId) -> Result<Option<String>, SourceError> {
            Err(SourceError::Auth)
        }
    }

    fn ready<T>(fut: impl Future<Output = T>) -> T {
        let mut fut = std::pin::pin!(fut);
        let mut cx = Context::from_waker(Waker::noop());
        match fut.as_mut().poll(&mut cx) {
            Poll::Ready(v) => v,
            Poll::Pending => panic!("future was pending"),
        }
    }

    #[test]
    fn trait_is_object_safe_and_callable() {
        let src: Box<dyn CatalogueSource> = Box::new(Fake);
        assert_eq!(ready(src.item_page(ItemId(0))).unwrap().len(), 1, "first page");
        assert!(ready(src.item_page(ItemId(1))).unwrap().is_empty(), "empty page ends");
        assert_eq!(
            ready(src.item(ItemId(1))).unwrap().map(|i| i.name),
            Some("Sword".to_owned()),
            "item"
        );
        assert_eq!(ready(src.item(ItemId(2))).unwrap(), None, "unknown item");
        assert_eq!(ready(src.classes()).unwrap().len(), 1, "classes");
        assert_eq!(ready(src.icon_url(ItemId(1))).unwrap_err(), SourceError::Auth, "error passes");
    }
}
