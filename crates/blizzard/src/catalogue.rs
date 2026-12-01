//! `CatalogueSource` for the Blizzard client: item search, classes and icons.

use async_trait::async_trait;
use rauction_domain::{
    CatalogueItem, CatalogueSource, ItemClass, ItemId, NameSource, ResolvedItem, SourceError,
    Tooltip, TooltipSource,
};
use reqwest::StatusCode;
use serde::Deserialize;
use serde_json::Value;

use crate::auctions::{decode, item_id, require_ok};
use crate::client::{BlizzardClient, http_error};
use crate::tooltip;
use crate::wire::{
    ClassDetail, ClassIndex, ItemSearch, Media, MediaAsset, SearchItem, WireName, pick_name,
};

/// The largest page the search allows.
const PAGE_SIZE: &str = "1000";

#[async_trait]
impl CatalogueSource for BlizzardClient {
    async fn item_page(&self, after_id: ItemId) -> Result<Vec<CatalogueItem>, SourceError> {
        // Keyset by ID: page numbers are capped, an ID range is not.
        let first = after_id.0.saturating_add(1);
        let range = format!("[{first},]");
        let query = [("orderby", "id"), ("_pageSize", PAGE_SIZE), ("id", range.as_str())];
        let response = self.get_static("/data/wow/search/item", &query).await?;
        require_ok(&response)?;
        let page: ItemSearch = decode(&response.bytes().await.map_err(http_error)?)?;
        // A server that ignores the range would return the same page forever: only
        // records after the cursor count, so the caller sees an empty page instead.
        Ok(page
            .results
            .into_iter()
            .filter_map(|r| catalogue_item(r.data, self.locale()))
            .filter(|item| item.id > after_id)
            .collect())
    }

    async fn item(&self, id: ItemId) -> Result<Option<ResolvedItem>, SourceError> {
        let Some((source, document)) = self.item_document(id).await? else {
            return Ok(None);
        };
        // The ID asked for is the one stored, whatever the body repeats.
        let mut record =
            SearchItem::deserialize(&document).map_err(|e| SourceError::Decode(e.to_string()))?;
        record.id = Some(i64::from(id.0));
        let tooltip = tooltip::parse(&document, tooltip_source(source));
        Ok(catalogue_item(record, self.locale()).map(|item| ResolvedItem { item, source, tooltip }))
    }

    async fn tooltip(&self, id: ItemId) -> Result<Option<Tooltip>, SourceError> {
        Ok(self
            .item_document(id)
            .await?
            .and_then(|(source, document)| tooltip::parse(&document, tooltip_source(source))))
    }

    async fn classes(&self) -> Result<Vec<ItemClass>, SourceError> {
        let locale = [("locale", self.locale())];
        let response = self.get_static("/data/wow/item-class/index", &locale).await?;
        require_ok(&response)?;
        let index: ClassIndex = decode(&response.bytes().await.map_err(http_error)?)?;
        let mut classes = Vec::with_capacity(index.item_classes.len());
        for class in index.item_classes {
            let detail = self.class_detail(class.id).await?;
            classes.push(ItemClass {
                id: class.id,
                name: class.name,
                subclasses: detail.item_subclasses.into_iter().map(|s| (s.id, s.name)).collect(),
            });
        }
        Ok(classes)
    }

    async fn icon_url(&self, item: ItemId) -> Result<Option<String>, SourceError> {
        let route = format!("/data/wow/media/item/{item}");
        let response = self.get_static(&route, &[("locale", self.locale())]).await?;
        if response.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        require_ok(&response)?;
        let media: Media = decode(&response.bytes().await.map_err(http_error)?)?;
        Ok(media.assets.into_iter().find_map(icon_of))
    }
}

impl BlizzardClient {
    /// The item document of the first namespace that has one (the catalogue's
    /// namespace first), with the source its answer counts as. `None` when every
    /// namespace answers 404 or the ID cannot be an item.
    async fn item_document(&self, id: ItemId) -> Result<Option<(NameSource, Value)>, SourceError> {
        if item_id(i64::from(id.0)).is_none() {
            return Ok(None);
        }
        let route = format!("/data/wow/item/{id}");
        let query = [("locale", self.locale())];
        for (source, namespace) in self.item_namespaces() {
            let response = self.get_in_namespace(namespace, &route, &query).await?;
            if response.status() == StatusCode::NOT_FOUND {
                continue;
            }
            require_ok(&response)?;
            return Ok(Some((source, decode(&response.bytes().await.map_err(http_error)?)?)));
        }
        Ok(None)
    }

    async fn class_detail(&self, class_id: i32) -> Result<ClassDetail, SourceError> {
        let route = format!("/data/wow/item-class/{class_id}");
        let response = self.get_static(&route, &[("locale", self.locale())]).await?;
        require_ok(&response)?;
        decode(&response.bytes().await.map_err(http_error)?)
    }
}

/// The tooltip source of the namespace that answered.
const fn tooltip_source(source: NameSource) -> TooltipSource {
    match source {
        NameSource::Catalogue => TooltipSource::Forever,
        NameSource::Fallback => TooltipSource::Classic,
    }
}

/// `None` (record skipped) without an ID.
fn catalogue_item(data: SearchItem, locale: &str) -> Option<CatalogueItem> {
    Some(CatalogueItem {
        id: ItemId(item_id(data.id?)?),
        name: item_name(data.name, locale),
        quality: data.quality.and_then(|q| q.kind).unwrap_or_default(),
        class_id: data.item_class.and_then(|c| c.id).unwrap_or_default(),
        subclass_id: data.item_subclass.and_then(|c| c.id).unwrap_or_default(),
        level: data.level.unwrap_or_default(),
        required_level: data.required_level.unwrap_or_default(),
        media_id: data.media.and_then(|m| m.id).unwrap_or_default(),
    })
}

/// Plain text as is; per locale: the configured locale, then `en_US`; else empty
/// (the read layer shows `Item #<id>`).
fn item_name(name: Option<WireName>, locale: &str) -> String {
    match name {
        Some(WireName::Plain(text)) => text,
        Some(WireName::Localized(names)) => pick_name(&names, locale).cloned().unwrap_or_default(),
        None => String::new(),
    }
}

/// The icon asset's URL, only when it is `https` (it ends up in an `<img src>`).
fn icon_of(asset: MediaAsset) -> Option<String> {
    if asset.key != "icon" {
        return None;
    }
    asset.value.filter(|url| url.strip_prefix("https://").is_some_and(|rest| !rest.is_empty()))
}
