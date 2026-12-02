use rauction_domain::views::{HistoryPoint, ItemRow, ListingRow, SalesPoint};
use rauction_domain::{ItemId, TimeLeft};
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::variant_label::{VariantLabelDto, label_of};

/// The shown name of an item: the catalogue name, or `Item #<id>` when it has none.
#[must_use]
pub fn display_name(item: ItemId, name: &str) -> String {
    if name.trim().is_empty() { format!("Item #{item}") } else { name.to_owned() }
}

/// One row of the item list: an item with figures over all its variants.
#[derive(Debug, Serialize, ToSchema)]
pub struct ItemDto {
    pub item_id: i32,
    /// The catalogue name, or `Item #<id>` when the catalogue does not know the item.
    pub name: String,
    /// `COMMON`, `UNCOMMON`, `RARE`, `EPIC`, ... as the catalogue spells it.
    #[schema(required = true)]
    pub quality: Option<String>,
    #[schema(required = true)]
    pub class_id: Option<i32>,
    #[schema(required = true)]
    pub subclass_id: Option<i32>,
    #[schema(required = true)]
    pub icon_url: Option<String>,
    /// The variant holding the lowest price; empty for the plain item.
    pub cheapest_variant: String,
    /// What the cheapest variant's key means; `null` for the plain item and for keys the
    /// bundled game data does not know.
    #[schema(required = true)]
    pub cheapest_variant_label: Option<VariantLabelDto>,
    /// The lowest unit price over all variants, in copper; `null` when nobody sells it.
    #[schema(required = true)]
    pub min_price: Option<i64>,
    /// Units listed over ALL variants of the item, not only the cheapest one.
    pub quantity: i64,
    /// Estimated units sold per day over ALL variants: the units sold over the last 14
    /// complete UTC days, divided by the number of those days on which the house has any
    /// data (not the days this item was listed), floored once. It can be higher than the
    /// sum of the floored variant figures. Today's partial day never counts, so a house
    /// with no complete day of data reports 0. Sales are estimated, not observed.
    pub estimated_sold_per_day: i64,
}

impl From<ItemRow> for ItemDto {
    fn from(row: ItemRow) -> Self {
        Self {
            item_id: row.item_id.0,
            name: display_name(row.item_id, &row.name),
            quality: row.quality,
            class_id: row.class_id,
            subclass_id: row.subclass_id,
            icon_url: row.icon_url,
            cheapest_variant: row.variant.as_str().to_owned(),
            cheapest_variant_label: label_of(&row.variant),
            min_price: row.min_price,
            quantity: row.quantity,
            estimated_sold_per_day: row.sold_per_day,
        }
    }
}

/// One variant of an item: what the game lists as one entry (the same item ID with one
/// suffix). Auctions that differ only in their scaling (content tuning) are one variant.
#[derive(Debug, Serialize, ToSchema)]
pub struct VariantDto {
    /// Variant key: the sorted bonus list ids of the suffix as `b:5,12742`; empty for the
    /// plain item.
    pub variant: String,
    /// What the key means (suffix name and stats); `null` for the plain item and
    /// for keys the bundled game data does not know. The raw key stays the identifier.
    #[schema(required = true)]
    pub variant_label: Option<VariantLabelDto>,
    /// The lowest unit price of this variant in copper; `null` when nobody sells it.
    #[schema(required = true)]
    pub min_price: Option<i64>,
    /// Units listed of this variant.
    pub quantity: i64,
    /// Estimated units sold per day of this variant alone: the units sold over the last 14
    /// complete UTC days divided by the number of those days on which the house has any
    /// data (not the days this variant was listed), floored. 0 when the house has no
    /// complete day yet. Sales are estimated, not observed.
    pub estimated_sold_per_day: i64,
}

impl From<&ItemRow> for VariantDto {
    fn from(row: &ItemRow) -> Self {
        Self {
            variant: row.variant.as_str().to_owned(),
            variant_label: label_of(&row.variant),
            min_price: row.min_price,
            quantity: row.quantity,
            estimated_sold_per_day: row.sold_per_day,
        }
    }
}

/// An item with its variants.
#[derive(Debug, Serialize, ToSchema)]
pub struct ItemDetailDto {
    pub item_id: i32,
    pub name: String,
    #[schema(required = true)]
    pub quality: Option<String>,
    #[schema(required = true)]
    pub class_id: Option<i32>,
    #[schema(required = true)]
    pub subclass_id: Option<i32>,
    #[schema(required = true)]
    pub icon_url: Option<String>,
    /// The lowest unit price over all variants, in copper; `null` when nobody sells it.
    #[schema(required = true)]
    pub min_price: Option<i64>,
    /// Units listed over all variants.
    pub quantity: i64,
    /// Estimated units sold per day over ALL variants, the same figure as the item list's
    /// row: the units sold over the last 14 complete UTC days divided by the number of
    /// those days on which the house has any data, floored once (so it can be higher than
    /// the sum of the floored variant figures). 0 when the house has no complete day yet.
    /// Sales are estimated.
    pub estimated_sold_per_day: i64,
    /// The variants, cheapest first; items nobody sells have one priceless entry.
    pub variants: Vec<VariantDto>,
}

impl ItemDetailDto {
    /// `None` when `rows` (the item's variant rows) is empty. `item` is the item's own row
    /// of the list, which carries the item-level sold per day.
    #[must_use]
    pub fn from_variants(rows: &[ItemRow], item: Option<&ItemRow>) -> Option<Self> {
        let first = rows.first()?;
        Some(Self {
            item_id: first.item_id.0,
            name: display_name(first.item_id, &first.name),
            quality: first.quality.clone(),
            class_id: first.class_id,
            subclass_id: first.subclass_id,
            icon_url: first.icon_url.clone(),
            min_price: rows.iter().filter_map(|r| r.min_price).min(),
            quantity: rows.iter().fold(0_i64, |sum, r| sum.saturating_add(r.quantity)),
            estimated_sold_per_day: item.map_or(0, |row| row.sold_per_day),
            variants: rows.iter().map(VariantDto::from).collect(),
        })
    }
}

/// One active listing.
#[derive(Debug, Serialize, ToSchema)]
pub struct ListingDto {
    /// Price per unit in copper.
    pub unit_price: i64,
    pub quantity: i32,
    /// The current bid in copper, when the auction has one.
    #[schema(required = true)]
    pub bid: Option<i64>,
    /// `SHORT` (under 30 minutes), `MEDIUM` (30 minutes to 2 hours), `LONG` (2 to 12 hours) or
    /// `VERY_LONG` (over 12 hours).
    pub time_left: TimeLeft,
    #[serde(with = "time::serde::rfc3339")]
    pub first_seen_at: OffsetDateTime,
}

impl From<ListingRow> for ListingDto {
    fn from(row: ListingRow) -> Self {
        Self {
            unit_price: row.unit_price,
            quantity: row.quantity,
            bid: row.bid,
            time_left: row.time_left,
            first_seen_at: row.first_seen_at,
        }
    }
}

/// One point of the price history.
#[derive(Debug, Serialize, ToSchema)]
pub struct HistoryPointDto {
    /// The time of the scan, or midnight UTC of the day for the daily range.
    #[serde(with = "time::serde::rfc3339")]
    pub at: OffsetDateTime,
    /// The lowest unit price in copper.
    pub min_price: i64,
    pub median_price: i64,
    /// Units listed (the day's average for the daily range).
    pub quantity: i64,
}

impl From<HistoryPoint> for HistoryPointDto {
    fn from(point: HistoryPoint) -> Self {
        Self {
            at: point.at,
            min_price: point.min_price,
            median_price: point.median_price,
            quantity: point.quantity,
        }
    }
}

/// One point of the sales history.
#[derive(Debug, Serialize, ToSchema)]
pub struct SalesPointDto {
    /// The time of the scan (the `at` of the scan's price point), or midnight UTC of the day
    /// for the daily range.
    #[serde(with = "time::serde::rfc3339")]
    pub at: OffsetDateTime,
    /// Estimated units sold in that scan, or on that day for the daily range. Sales are
    /// estimated, not observed.
    pub estimated_sold: i64,
}

impl From<SalesPoint> for SalesPointDto {
    fn from(point: SalesPoint) -> Self {
        Self { at: point.at, estimated_sold: point.sold_qty }
    }
}

#[cfg(test)]
mod tests {
    use rauction_domain::Variant;

    use super::*;

    fn row(variant: &str, price: Option<i64>, quantity: i64) -> ItemRow {
        ItemRow {
            item_id: ItemId(7),
            variant: Variant::from_stored(variant),
            name: String::new(),
            quality: None,
            class_id: None,
            subclass_id: None,
            icon_url: None,
            min_price: price,
            quantity,
            sold_per_day: 1,
        }
    }

    #[test]
    fn an_empty_name_is_item_hash_id() {
        assert_eq!(display_name(ItemId(19019), ""), "Item #19019");
        assert_eq!(display_name(ItemId(19019), "  "), "Item #19019");
        assert_eq!(display_name(ItemId(1), "Linen Cloth"), "Linen Cloth");
    }

    #[test]
    fn the_detail_totals_come_from_the_variants() {
        let rows = [row("", Some(500), 3), row("b:1", Some(200), 4), row("b:2", None, 0)];
        let item = ItemRow { sold_per_day: 9, ..row("", Some(200), 7) };
        let detail = ItemDetailDto::from_variants(&rows, Some(&item)).unwrap();
        assert_eq!(
            detail.estimated_sold_per_day, 9,
            "the item-level figure, not a sum of variants"
        );
        assert_eq!((detail.min_price, detail.quantity), (Some(200), 7), "lowest and summed");
        assert_eq!(detail.variants.len(), 3, "every variant");
        assert_eq!(detail.name, "Item #7", "placeholder name");
        assert!(ItemDetailDto::from_variants(&[], None).is_none(), "no rows is no item");
    }
}
