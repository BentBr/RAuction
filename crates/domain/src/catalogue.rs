//! The item catalogue: names, quality and category of every item, fetched from
//! the static API. Auction snapshots only carry item IDs.

use async_trait::async_trait;

use crate::ids::ItemId;
use crate::source::SourceError;
use crate::tooltip::Tooltip;

/// The retry period in days.
///
/// An item no source knows, and a tooltip lookup that found nothing, is asked for again after
/// this many days; a worse result of a re-check must be seen again this long after it was first
/// seen before it replaces a stored tooltip.
pub const LOOKUP_RETRY_DAYS: i64 = 7;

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

/// Which namespace named an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameSource {
    /// The catalogue's own namespace (the Forever data).
    Catalogue,
    /// The fallback namespace, asked for items the catalogue has no record of.
    Fallback,
}

impl NameSource {
    /// Every source.
    pub const ALL: [Self; 2] = [Self::Catalogue, Self::Fallback];

    /// The stored text.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Catalogue => "catalogue",
            Self::Fallback => "fallback",
        }
    }
}

/// An item found by a single lookup, with the namespace that answered and the
/// tooltip of the same document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedItem {
    pub item: CatalogueItem,
    pub source: NameSource,
    /// `None` when the document has no tooltip data.
    pub tooltip: Option<Tooltip>,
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

    /// One item by ID, from the catalogue's namespace first and the fallback
    /// second; the result says which one answered. `None` when neither has a
    /// record (404). The catalogue search misses items that auctions still list,
    /// so this is how they are resolved.
    async fn item(&self, id: ItemId) -> Result<Option<ResolvedItem>, SourceError>;

    /// The tooltip of one item from the same lookup order as [`Self::item`]: the
    /// catalogue's namespace first, so a Forever document always wins over a
    /// Classic one. `None` when no document exists (404) or the document has no
    /// tooltip data.
    async fn tooltip(&self, id: ItemId) -> Result<Option<Tooltip>, SourceError>;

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
        async fn item(&self, id: ItemId) -> Result<Option<ResolvedItem>, SourceError> {
            Ok((id.0 == 1).then(|| ResolvedItem {
                item: CatalogueItem {
                    id,
                    name: "Sword".to_owned(),
                    quality: "COMMON".to_owned(),
                    class_id: 2,
                    subclass_id: 7,
                    level: 1,
                    required_level: 1,
                    media_id: 1,
                },
                source: NameSource::Fallback,
                tooltip: None,
            }))
        }
        async fn tooltip(&self, _id: ItemId) -> Result<Option<Tooltip>, SourceError> {
            Ok(None)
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
            ready(src.item(ItemId(1))).unwrap().map(|r| (r.item.name, r.source)),
            Some(("Sword".to_owned(), NameSource::Fallback)),
            "item with its source"
        );
        assert_eq!(ready(src.item(ItemId(2))).unwrap(), None, "unknown item");
        assert_eq!(ready(src.classes()).unwrap().len(), 1, "classes");
        assert_eq!(ready(src.icon_url(ItemId(1))).unwrap_err(), SourceError::Auth, "error passes");
    }

    #[test]
    fn name_source_has_the_stored_spelling() {
        assert_eq!(NameSource::Catalogue.as_str(), "catalogue", "catalogue");
        assert_eq!(NameSource::Fallback.as_str(), "fallback", "fallback");
    }
}
