//! A scripted [`CatalogueSource`]: a catalogue of items `1..=total` in pages, scripted
//! icons and single lookups, and a record of the calls.
#![expect(
    clippy::unwrap_used,
    unreachable_pub,
    reason = "test helper: unwrap is the assertion, pub items sit in a private test module"
)]

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use async_trait::async_trait;
use rauction_domain::{
    CatalogueItem, CatalogueSource, ItemClass, ItemId, NameSource, ResolvedItem, SourceError,
    Tooltip,
};
use rauction_scanner::ShutdownTrigger;

pub fn item(id: i32) -> CatalogueItem {
    CatalogueItem {
        id: ItemId(id),
        name: format!("Item {id}"),
        quality: "COMMON".to_owned(),
        class_id: 2,
        subclass_id: 7,
        level: 1,
        required_level: 1,
        media_id: id,
    }
}

/// A catalogue of items `1..=total`, served in pages of `page_size`, with scripted icons.
#[derive(Debug)]
pub struct FakeCatalogue {
    pub total: i32,
    pub page_size: usize,
    /// Return the first page again and again, ignoring the cursor.
    pub stuck: bool,
    /// Every search page fails with this error while set.
    pub page_error: Mutex<Option<SourceError>>,
    /// Every search page takes this long to answer.
    pub page_delay: std::time::Duration,
    pub page_calls: Mutex<Vec<i32>>,
    pub icon_failures: HashSet<i32>,
    pub icon_none: HashSet<i32>,
    pub icon_calls: Mutex<Vec<i32>>,
    /// Items outside the search that a single lookup finds in the catalogue namespace.
    pub resolvable: HashSet<i32>,
    /// Items outside the search that a single lookup finds only in the fallback
    /// namespace (the catalogue namespace is asked first and has no record).
    pub fallback_named: HashSet<i32>,
    /// Every single lookup fails with an authentication error.
    pub item_auth_fails: bool,
    /// Single lookups that fail with a transient error.
    pub item_failures: HashSet<i32>,
    /// Single lookups that fail with this error (checked before `item_failures`).
    pub item_errors: HashMap<i32, SourceError>,
    pub item_calls: Mutex<Vec<i32>>,
    /// The tooltip of an item, served by `tooltip` and returned with a single lookup; an
    /// item without an entry has none (a miss).
    pub tooltips: HashMap<i32, Tooltip>,
    /// Tooltip lookups that fail with a transient error.
    pub tooltip_failures: HashSet<i32>,
    /// Every tooltip lookup fails with an authentication error.
    pub tooltip_auth_fails: bool,
    /// Requested at the first tooltip lookup, so a pass is interrupted after it.
    pub stop_at_first_tooltip: Option<ShutdownTrigger>,
    /// Tooltip lookups that fail with this error.
    pub tooltip_errors: HashMap<i32, SourceError>,
    /// Icon lookups that fail with this error.
    pub icon_errors: HashMap<i32, SourceError>,
    pub tooltip_calls: Mutex<Vec<i32>>,
}

impl FakeCatalogue {
    pub fn new(total: i32) -> Self {
        Self {
            total,
            page_size: 1000,
            stuck: false,
            page_error: Mutex::new(None),
            page_delay: std::time::Duration::ZERO,
            page_calls: Mutex::new(Vec::new()),
            icon_failures: HashSet::new(),
            icon_none: HashSet::new(),
            icon_calls: Mutex::new(Vec::new()),
            resolvable: HashSet::new(),
            fallback_named: HashSet::new(),
            item_auth_fails: false,
            item_failures: HashSet::new(),
            item_errors: HashMap::new(),
            item_calls: Mutex::new(Vec::new()),
            tooltips: HashMap::new(),
            tooltip_failures: HashSet::new(),
            tooltip_auth_fails: false,
            stop_at_first_tooltip: None,
            tooltip_errors: HashMap::new(),
            icon_errors: HashMap::new(),
            tooltip_calls: Mutex::new(Vec::new()),
        }
    }
}

#[async_trait]
impl CatalogueSource for FakeCatalogue {
    async fn item_page(&self, after_id: ItemId) -> Result<Vec<CatalogueItem>, SourceError> {
        self.page_calls.lock().unwrap().push(after_id.0);
        tokio::time::sleep(self.page_delay).await;
        let error = self.page_error.lock().unwrap().clone();
        if let Some(error) = error {
            return Err(error);
        }
        let after = if self.stuck { 0 } else { after_id.0 };
        Ok(((after + 1)..=self.total).take(self.page_size).map(item).collect())
    }

    async fn item(&self, id: ItemId) -> Result<Option<ResolvedItem>, SourceError> {
        self.item_calls.lock().unwrap().push(id.0);
        if self.item_auth_fails {
            return Err(SourceError::Auth);
        }
        if let Some(error) = self.item_errors.get(&id.0) {
            return Err(error.clone());
        }
        if self.item_failures.contains(&id.0) {
            return Err(SourceError::Status(429));
        }
        if self.resolvable.contains(&id.0) {
            return Ok(Some(ResolvedItem {
                item: item(id.0),
                source: NameSource::Catalogue,
                tooltip: self.tooltips.get(&id.0).cloned(),
            }));
        }
        Ok(self.fallback_named.contains(&id.0).then(|| ResolvedItem {
            item: CatalogueItem { name: format!("Classic {}", id.0), ..item(id.0) },
            source: NameSource::Fallback,
            tooltip: self.tooltips.get(&id.0).cloned(),
        }))
    }

    async fn tooltip(&self, id: ItemId) -> Result<Option<Tooltip>, SourceError> {
        self.tooltip_calls.lock().unwrap().push(id.0);
        if let Some(trigger) = &self.stop_at_first_tooltip {
            trigger.trigger();
        }
        if self.tooltip_auth_fails {
            return Err(SourceError::Auth);
        }
        if let Some(error) = self.tooltip_errors.get(&id.0) {
            return Err(error.clone());
        }
        if self.tooltip_failures.contains(&id.0) {
            return Err(SourceError::Status(429));
        }
        Ok(self.tooltips.get(&id.0).cloned())
    }

    async fn classes(&self) -> Result<Vec<ItemClass>, SourceError> {
        Ok(vec![ItemClass {
            id: 2,
            name: "Weapon".to_owned(),
            subclasses: vec![(7, "Sword".to_owned())],
        }])
    }

    async fn icon_url(&self, id: ItemId) -> Result<Option<String>, SourceError> {
        self.icon_calls.lock().unwrap().push(id.0);
        if let Some(error) = self.icon_errors.get(&id.0) {
            return Err(error.clone());
        }
        if self.icon_failures.contains(&id.0) {
            return Err(SourceError::Status(429));
        }
        if self.icon_none.contains(&id.0) {
            return Ok(None);
        }
        Ok(Some(format!("https://example.test/{}.jpg", id.0)))
    }
}
