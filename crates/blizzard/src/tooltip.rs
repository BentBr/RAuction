//! Reads the `preview_item` of an item document into a [`Tooltip`].
//!
//! Lenient on purpose: every field is optional and a value of an unexpected shape
//! drops that field, never the whole tooltip. Text is taken as Blizzard gives it,
//! except that control characters are removed and every string is capped.

#![expect(
    clippy::redundant_pub_crate,
    reason = "the unreachable_pub lint forbids a bare pub here, so pub(crate) is the only fit"
)]

use rauction_domain::{Copper, Tooltip, TooltipSet, TooltipSource, TooltipStat};
use serde_json::Value;

/// The longest text kept, in characters.
const MAX_TEXT_CHARS: usize = 500;
/// The most entries kept of any list.
const MAX_LIST: usize = 50;

/// The tooltip of an item document; `None` when it has no `preview_item` object.
pub(crate) fn parse(document: &Value, source: TooltipSource) -> Option<Tooltip> {
    let preview = document.get("preview_item").filter(|p| p.is_object())?;
    let mut tip = Tooltip::empty(source);
    tip.binding = text(preview, &["binding", "name"]);
    tip.unique = text(preview, &["unique_equipped"]);
    tip.slot = slot(preview);
    tip.item_type = item_type(preview);
    tip.armor = text(preview, &["armor", "display", "display_string"]);
    tip.block = text(preview, &["shield_block", "display", "display_string"]);
    tip.damage = text(preview, &["weapon", "damage", "display_string"]);
    tip.speed = text(preview, &["weapon", "attack_speed", "display_string"]);
    tip.dps = text(preview, &["weapon", "dps", "display_string"]);
    tip.stats = entries(preview, &["stats"], stat);
    tip.effects = entries(preview, &["spells"], |s| text(s, &["description"]));
    tip.durability = text(preview, &["durability", "display_string"]);
    tip.requirements = requirements(preview);
    tip.sell_price = sell_price(preview);
    tip.description = text(preview, &["description"]);
    tip.set = set(preview);
    tip.container = text(preview, &["container_slots", "display_string"]);
    tip.crafting_reagent = text(preview, &["crafting_reagent"]);
    tip.starts_quest = text(preview, &["item_starts_quest", "display_string"]);
    tip.name_note = text(preview, &["name_description", "display_string"]);
    tip.reagents = reagents(preview);
    Some(tip)
}

/// The inventory slot; the game shows none for an item that is not equipped.
fn slot(preview: &Value) -> Option<String> {
    if at(preview, &["inventory_type", "type"]).and_then(Value::as_str) == Some("NON_EQUIP") {
        return None;
    }
    text(preview, &["inventory_type", "name"])
}

/// The item subclass; the game hides it for a subclass flagged as hidden.
fn item_type(preview: &Value) -> Option<String> {
    if preview.get("is_subclass_hidden").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    text(preview, &["item_subclass", "name"])
}

fn at<'a>(value: &'a Value, path: &[&str]) -> Option<&'a Value> {
    path.iter().try_fold(value, |node, key| node.get(key))
}

/// The cleaned string at `path`; `None` for another type or a blank text.
fn text(value: &Value, path: &[&str]) -> Option<String> {
    at(value, path)?.as_str().and_then(clean)
}

/// Invisible format characters that can reorder or hide text: soft hyphen, Arabic letter
/// mark, zero-width and direction marks, bidi embeddings, overrides and isolates, word
/// joiners and invisible operators, and the byte order mark.
const FORMAT_CHARS: [std::ops::RangeInclusive<char>; 8] = [
    '\u{00AD}'..='\u{00AD}',
    '\u{061C}'..='\u{061C}',
    '\u{200B}'..='\u{200F}',
    '\u{202A}'..='\u{202E}',
    '\u{2060}'..='\u{2064}',
    '\u{2066}'..='\u{2069}',
    '\u{FEFF}'..='\u{FEFF}',
    '\u{FFF9}'..='\u{FFFB}',
];

/// Tabs and line breaks become spaces, other control and format characters go, the rest is
/// trimmed and capped. A text that is blank afterwards is absent.
fn clean(raw: &str) -> Option<String> {
    let kept: String = raw
        .chars()
        .filter_map(|c| match c {
            '\n' | '\r' | '\t' => Some(' '),
            c if c.is_control() || FORMAT_CHARS.iter().any(|r| r.contains(&c)) => None,
            c => Some(c),
        })
        .collect();
    let capped: String = kept.trim().chars().take(MAX_TEXT_CHARS).collect();
    let capped = capped.trim_end().to_owned();
    (!capped.is_empty()).then_some(capped)
}

/// The usable entries of the array at `path`, in order, at most [`MAX_LIST`].
fn entries<T>(value: &Value, path: &[&str], read: impl Fn(&Value) -> Option<T>) -> Vec<T> {
    at(value, path)
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(read).take(MAX_LIST).collect())
        .unwrap_or_default()
}

fn stat(entry: &Value) -> Option<TooltipStat> {
    Some(TooltipStat {
        text: text(entry, &["display", "display_string"])?,
        equip_bonus: entry.get("is_equip_bonus").and_then(Value::as_bool).unwrap_or(false),
    })
}

/// Level, classes and skill, in that order.
fn requirements(preview: &Value) -> Vec<String> {
    ["level", "playable_classes", "skill"]
        .iter()
        .filter_map(|kind| text(preview, &["requirements", kind, "display_string"]))
        .collect()
}

fn sell_price(preview: &Value) -> Option<Copper> {
    let value = at(preview, &["sell_price", "value"])?.as_i64()?;
    (value > 0).then_some(Copper(value))
}

fn set(preview: &Value) -> Option<TooltipSet> {
    let set = preview.get("set")?;
    Some(TooltipSet {
        name: text(set, &["item_set", "name"])?,
        title: text(set, &["display_string"]),
        items: entries(set, &["items"], |i| text(i, &["item", "name"])),
        effects: entries(set, &["effects"], |e| text(e, &["display_string"])),
    })
}

/// One line per reagent (`Name`, or `Name (2)` above one); the document's own
/// summary line when it lists no usable reagent.
fn reagents(preview: &Value) -> Vec<String> {
    let listed = entries(preview, &["recipe", "reagents"], |r| {
        let name = text(r, &["reagent", "name"])?;
        match r.get("quantity").and_then(Value::as_u64) {
            Some(n) if n > 1 => Some(format!("{name} ({n})")),
            _ => Some(name),
        }
    });
    if listed.is_empty() {
        text(preview, &["recipe", "reagents_display_string"]).into_iter().collect()
    } else {
        listed
    }
}
