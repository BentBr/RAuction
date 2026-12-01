use rauction_domain::views::ItemTooltipView;
use rauction_domain::{ItemId, Tooltip, TooltipSet, TooltipSource, TooltipStat};
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::items::display_name;

/// Where a tooltip's text and numbers come from.
#[derive(Debug, Clone, Copy, Serialize, ToSchema, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TooltipSourceDto {
    /// The live game's own data.
    Forever,
    /// The Classic fallback data, used when the live data has no record of the item. Its
    /// numbers may differ from the live game's.
    Classic,
}

impl From<TooltipSource> for TooltipSourceDto {
    fn from(source: TooltipSource) -> Self {
        match source {
            TooltipSource::Forever => Self::Forever,
            TooltipSource::Classic => Self::Classic,
        }
    }
}

/// One stat line of a tooltip.
#[derive(Debug, Serialize, ToSchema, PartialEq, Eq)]
pub struct TooltipStatDto {
    /// The line as shown in game, for example `+14 Strength`.
    pub text: String,
    /// An effect that applies when the item is equipped (green in game).
    pub equip_bonus: bool,
}

impl From<&TooltipStat> for TooltipStatDto {
    fn from(stat: &TooltipStat) -> Self {
        Self { text: stat.text.clone(), equip_bonus: stat.equip_bonus }
    }
}

/// The set an item belongs to.
#[derive(Debug, Serialize, ToSchema, PartialEq, Eq)]
pub struct TooltipSetDto {
    pub name: String,
    /// The header line, for example `Vestments of the Devout (0/8)`.
    #[schema(required = true)]
    pub title: Option<String>,
    /// The names of the set's items.
    pub items: Vec<String>,
    /// The set bonuses, one line each.
    pub effects: Vec<String>,
}

impl From<&TooltipSet> for TooltipSetDto {
    fn from(set: &TooltipSet) -> Self {
        Self {
            name: set.name.clone(),
            title: set.title.clone(),
            items: set.items.clone(),
            effects: set.effects.clone(),
        }
    }
}

/// The in-game style tooltip of an item: display-ready text as the source gives it. Every
/// text may be `null` and every list empty when the source has nothing for it.
#[derive(Debug, Serialize, ToSchema, PartialEq, Eq)]
pub struct TooltipDto {
    /// For example `Binds when equipped`.
    #[schema(required = true)]
    pub binding: Option<String>,
    /// For example `Unique-Equipped`.
    #[schema(required = true)]
    pub unique: Option<String>,
    /// The inventory slot, for example `Head` or `Two-Hand`.
    #[schema(required = true)]
    pub slot: Option<String>,
    /// The item subclass, for example `Plate` or `Sword`.
    #[schema(required = true)]
    pub item_type: Option<String>,
    /// For example `376 Armor`.
    #[schema(required = true)]
    pub armor: Option<String>,
    /// For example `17 Block`.
    #[schema(required = true)]
    pub block: Option<String>,
    /// For example `52 - 79 Damage`.
    #[schema(required = true)]
    pub damage: Option<String>,
    /// For example `Speed 3.20`.
    #[schema(required = true)]
    pub speed: Option<String>,
    /// For example `(20.5 damage per second)`.
    #[schema(required = true)]
    pub dps: Option<String>,
    pub stats: Vec<TooltipStatDto>,
    /// The spell descriptions: use, equip and chance-on-hit lines.
    pub effects: Vec<String>,
    /// For example `Durability 70 / 70`.
    #[schema(required = true)]
    pub durability: Option<String>,
    /// Required level, classes and skill, in that order, those the item has.
    pub requirements: Vec<String>,
    /// The vendor sell price in copper.
    #[schema(required = true)]
    pub sell_price: Option<i64>,
    #[schema(required = true)]
    pub description: Option<String>,
    #[schema(required = true)]
    pub set: Option<TooltipSetDto>,
    /// For example `6 Slot Bag`.
    #[schema(required = true)]
    pub container: Option<String>,
    /// `Crafting Reagent` for a crafting reagent.
    #[schema(required = true)]
    pub crafting_reagent: Option<String>,
    /// For example `This Item Begins a Quest`.
    #[schema(required = true)]
    pub starts_quest: Option<String>,
    /// A note shown next to the name, for example `Artisan`.
    #[schema(required = true)]
    pub name_note: Option<String>,
    /// The reagents of a recipe, one line each, with the quantity when above one.
    pub reagents: Vec<String>,
    /// The stack size of a stackable item, when the source gives one.
    #[schema(required = true)]
    pub max_stack: Option<u32>,
    pub source: TooltipSourceDto,
}

impl From<&Tooltip> for TooltipDto {
    fn from(tip: &Tooltip) -> Self {
        Self {
            binding: tip.binding.clone(),
            unique: tip.unique.clone(),
            slot: tip.slot.clone(),
            item_type: tip.item_type.clone(),
            armor: tip.armor.clone(),
            block: tip.block.clone(),
            damage: tip.damage.clone(),
            speed: tip.speed.clone(),
            dps: tip.dps.clone(),
            stats: tip.stats.iter().map(TooltipStatDto::from).collect(),
            effects: tip.effects.clone(),
            durability: tip.durability.clone(),
            requirements: tip.requirements.clone(),
            sell_price: tip.sell_price.map(|price| price.0),
            description: tip.description.clone(),
            set: tip.set.as_ref().map(TooltipSetDto::from),
            container: tip.container.clone(),
            crafting_reagent: tip.crafting_reagent.clone(),
            starts_quest: tip.starts_quest.clone(),
            name_note: tip.name_note.clone(),
            reagents: tip.reagents.clone(),
            max_stack: tip.max_stack,
            source: tip.source.into(),
        }
    }
}

/// An item with its tooltip.
#[derive(Debug, Serialize, ToSchema)]
pub struct ItemTooltipDto {
    pub item_id: i32,
    /// The catalogue name, or `Item #<id>` when the catalogue does not know the item.
    pub name: String,
    /// `COMMON`, `UNCOMMON`, `RARE`, `EPIC`, ... as the catalogue spells it.
    #[schema(required = true)]
    pub quality: Option<String>,
    /// The item level; 0 when the catalogue has no data for the item.
    pub level: i32,
    /// The level needed to use the item; 0 when none or unknown.
    pub required_level: i32,
    #[schema(required = true)]
    pub icon_url: Option<String>,
    #[schema(required = true)]
    pub class_id: Option<i32>,
    #[schema(required = true)]
    pub subclass_id: Option<i32>,
    /// `null` when the item has no stored tooltip: not fetched yet, or the sources have none.
    #[schema(required = true)]
    pub tooltip: Option<TooltipDto>,
    /// The source of the tooltip, repeated here; `null` without a tooltip.
    #[schema(required = true)]
    pub source: Option<TooltipSourceDto>,
    /// When the stored result was fetched; `null` when the item was never looked up.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true, value_type = Option<String>, format = DateTime)]
    pub fetched_at: Option<OffsetDateTime>,
}

impl From<ItemTooltipView> for ItemTooltipDto {
    fn from(view: ItemTooltipView) -> Self {
        let tooltip = view.tooltip.as_ref().map(TooltipDto::from);
        Self {
            item_id: view.item_id.0,
            name: display_name(ItemId(view.item_id.0), &view.name),
            quality: view.quality,
            level: view.level,
            required_level: view.required_level,
            icon_url: view.icon_url,
            class_id: view.class_id,
            subclass_id: view.subclass_id,
            source: tooltip.as_ref().map(|tip| tip.source),
            tooltip,
            fetched_at: view.fetched_at,
        }
    }
}
