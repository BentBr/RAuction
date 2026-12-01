//! `AuctionSource` for the Blizzard client: the house index and snapshots.

#![expect(
    clippy::redundant_pub_crate,
    reason = "the unreachable_pub lint forbids a bare pub here, so pub(crate) is the only fit"
)]

use async_trait::async_trait;
use rauction_domain::{
    AuctionId, AuctionSource, Copper, House, HouseId, ItemId, Listing, Snapshot, SnapshotKind,
    SourceError, Variant,
};
use reqwest::header::{HeaderMap, LAST_MODIFIED};
use reqwest::{Response, StatusCode};
use serde::de::DeserializeOwned;
use time::OffsetDateTime;

use crate::client::{BlizzardClient, http_error, parse_http_date};
use crate::wire::{
    CommodityAuction, CommodityAuctions, HouseIndex, ItemAuction, ItemAuctions, WireName, pick_name,
};

#[async_trait]
impl AuctionSource for BlizzardClient {
    async fn houses(&self) -> Result<Vec<House>, SourceError> {
        let response = self.get(&self.auctions_path("/"), None).await?;
        require_ok(&response)?;
        let index: HouseIndex = decode(&response.bytes().await.map_err(http_error)?)?;
        Ok(index
            .auctions
            .into_iter()
            .map(|house| House {
                id: HouseId(house.id),
                name: house_name(house.name, house.id, self.locale()),
            })
            .collect())
    }

    async fn snapshot(
        &self,
        house: HouseId,
        kind: SnapshotKind,
        since: Option<OffsetDateTime>,
    ) -> Result<Snapshot, SourceError> {
        let suffix = match kind {
            SnapshotKind::Items => format!("/{house}"),
            SnapshotKind::Commodities => format!("/{house}/commodities"),
        };
        let response = self.get(&self.auctions_path(&suffix), since).await?;
        if response.status() == StatusCode::NOT_MODIFIED {
            return Ok(Snapshot::NotModified);
        }
        require_ok(&response)?;
        let modified_at = last_modified(response.headers())?;
        let body = response.bytes().await.map_err(http_error)?;
        // Tens of MB of JSON: parse on a blocking thread so the async workers stay free.
        let (listings, skipped) = tokio::task::spawn_blocking(move || parse_snapshot(kind, &body))
            .await
            .map_err(|e| SourceError::Decode(format!("snapshot parser stopped: {e}")))??;
        Ok(Snapshot::Fresh { modified_at, listings, skipped })
    }
}

fn parse_snapshot(kind: SnapshotKind, body: &[u8]) -> Result<(Vec<Listing>, u32), SourceError> {
    Ok(match kind {
        SnapshotKind::Items => {
            collect_listings(&decode::<ItemAuctions>(body)?.auctions, item_listing)
        }
        SnapshotKind::Commodities => {
            collect_listings(&decode::<CommodityAuctions>(body)?.auctions, commodity_listing)
        }
    })
}

/// The configured locale, then `en_US`, then the first locale code, else a placeholder.
fn house_name(name: WireName, id: i32, locale: &str) -> String {
    match name {
        WireName::Plain(text) => text,
        WireName::Localized(names) => pick_name(&names, locale)
            .or_else(|| names.iter().min_by_key(|(code, _)| code.as_str()).map(|(_, text)| text))
            .cloned()
            .unwrap_or_else(|| format!("House {id}")),
    }
}

pub(crate) fn require_ok(response: &Response) -> Result<(), SourceError> {
    match response.status() {
        StatusCode::OK => Ok(()),
        other => Err(SourceError::Status(other.as_u16())),
    }
}

pub(crate) fn decode<T: DeserializeOwned>(body: &[u8]) -> Result<T, SourceError> {
    serde_json::from_slice(body).map_err(|e| SourceError::Decode(e.to_string()))
}

fn last_modified(headers: &HeaderMap) -> Result<OffsetDateTime, SourceError> {
    let value = headers
        .get(LAST_MODIFIED)
        .ok_or_else(|| SourceError::Decode("response has no Last-Modified header".to_owned()))?;
    let text =
        value.to_str().map_err(|_| SourceError::Decode("Last-Modified is not text".to_owned()))?;
    parse_http_date(text)
}

/// Convert every auction; the ones `convert` rejects are counted as skipped.
fn collect_listings<A>(
    auctions: &[A],
    convert: impl Fn(&A) -> Option<Listing>,
) -> (Vec<Listing>, u32) {
    let mut listings = Vec::with_capacity(auctions.len());
    let mut skipped = 0_u32;
    for auction in auctions {
        match convert(auction) {
            Some(listing) => listings.push(listing),
            None => skipped = skipped.saturating_add(1),
        }
    }
    (listings, skipped)
}

/// An item ID is a positive `i32`; anything else is not an item we can store.
pub(crate) fn item_id(wire: i64) -> Option<i32> {
    i32::try_from(wire).ok().filter(|id| *id > 0)
}

/// `None` for bid-only auctions (no buyout), quantity 0, a unit price of zero (a buyout of 0
/// or a stack whose buyout floors to 0 per unit; it would become the item's minimum and
/// median) and bonus or modifier values outside `i32`.
fn item_listing(auction: &ItemAuction) -> Option<Listing> {
    let buyout = auction.buyout?;
    let unit_price = buyout.checked_div(i64::from(auction.quantity)).filter(|p| *p > 0)?;
    let modifiers: Vec<(i32, i32)> = auction
        .item
        .modifiers
        .iter()
        .map(|m| Some((i32::try_from(m.kind).ok()?, i32::try_from(m.value).ok()?)))
        .collect::<Option<_>>()?;
    let bonus_lists: Vec<i32> =
        auction.item.bonus_lists.iter().map(|b| i32::try_from(*b).ok()).collect::<Option<_>>()?;
    Some(Listing {
        auction_id: AuctionId(auction.id),
        item_id: ItemId(item_id(auction.item.id)?),
        variant: Variant::from_parts(&bonus_lists, &modifiers),
        quantity: auction.quantity,
        unit_price: Copper(unit_price),
        bid: auction.bid.map(Copper),
        time_left: auction.time_left,
    })
}

/// `None` without a unit price, with a unit price of zero or below, or with quantity 0.
fn commodity_listing(auction: &CommodityAuction) -> Option<Listing> {
    let unit_price = auction.unit_price.filter(|p| *p > 0)?;
    if auction.quantity == 0 {
        return None;
    }
    Some(Listing {
        auction_id: AuctionId(auction.id),
        item_id: ItemId(item_id(auction.item.id)?),
        variant: Variant::none(),
        quantity: auction.quantity,
        unit_price: Copper(unit_price),
        bid: None,
        time_left: auction.time_left,
    })
}
