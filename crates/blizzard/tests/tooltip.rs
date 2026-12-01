//! Item tooltips read from the item document, against a wiremock server.

#![expect(clippy::unwrap_used, reason = "test helper outside #[test] fns: unwrap is the assertion")]

mod common;

use common::{client, mount_token};
use rauction_domain::{
    CatalogueSource, Copper, ItemId, NameSource, SourceError, Tooltip, TooltipSource,
};
use serde_json::json;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const FOREVER: &str = "static-forever-eu";
const CLASSIC: &str = "static-classic1x-eu";

const FOREVER_ARMOR: &str = include_str!("fixtures/item_forever_armor.json");
const CLASSIC_WEAPON: &str = include_str!("fixtures/item_classic_weapon.json");
const CLASSIC_SHIELD: &str = include_str!("fixtures/item_classic_shield.json");
const CLASSIC_SET: &str = include_str!("fixtures/item_classic_set.json");
const FOREVER_RECIPE: &str = include_str!("fixtures/item_forever_recipe.json");
const FOREVER_QUEST: &str = include_str!("fixtures/item_forever_quest.json");
const FOREVER_TRINKET: &str = include_str!("fixtures/item_forever_trinket.json");
const CLASSIC_TRINKET: &str = include_str!("fixtures/item_classic_trinket.json");

async fn server() -> MockServer {
    let server = MockServer::start().await;
    mount_token(&server, "tok-1", 86_399, 1).await;
    server
}

/// Answer the item route of `namespace` with `status` and `body`.
async fn mount_item(server: &MockServer, namespace: &str, id: i32, status: u16, body: &str) {
    Mock::given(method("GET"))
        .and(path(format!("/data/wow/item/{id}")))
        .and(query_param("namespace", namespace))
        .respond_with(ResponseTemplate::new(status).set_body_string(body))
        .mount(server)
        .await;
}

async fn only_in(server: &MockServer, namespace: &str, id: i32, body: &str) {
    let other = if namespace == FOREVER { CLASSIC } else { FOREVER };
    mount_item(server, namespace, id, 200, body).await;
    mount_item(server, other, id, 404, r#"{"code":404}"#).await;
}

async fn tooltip_of(server: &MockServer, id: i32) -> Option<Tooltip> {
    let (client, _clock) = client(server);
    client.tooltip(ItemId(id)).await.unwrap()
}

/// A Forever document whose `preview_item` is `preview`.
fn doc_with(preview: &serde_json::Value) -> String {
    json!({ "id": 7, "name": "Odd", "preview_item": preview }).to_string()
}

#[tokio::test]
async fn an_armor_piece_reads_its_display_text_from_forever() {
    let server = server().await;
    only_in(&server, FOREVER, 250_543, FOREVER_ARMOR).await;

    let tip = tooltip_of(&server, 250_543).await.unwrap();

    assert_eq!(tip.source, TooltipSource::Forever, "source");
    assert_eq!(tip.slot.as_deref(), Some("Head"), "slot");
    assert_eq!(tip.item_type.as_deref(), Some("Plate"), "type");
    assert_eq!(tip.binding.as_deref(), Some("Binds when equipped"), "binding");
    assert_eq!(tip.armor.as_deref(), Some("376 Armor"), "armor");
    let stats: Vec<_> = tip.stats.iter().map(|s| (s.text.as_str(), s.equip_bonus)).collect();
    assert_eq!(stats, [("+14 Strength", false), ("+15 Spell Power", true)], "stats");
    assert_eq!(tip.requirements, ["Requires Level 43"], "requirements");
    assert_eq!(tip.durability.as_deref(), Some("Durability 70 / 70"), "durability");
    assert_eq!(tip.sell_price, Some(Copper(10_255)), "sell price");
}

#[tokio::test]
async fn a_weapon_found_only_in_classic_is_marked_classic_with_damage_speed_and_dps() {
    let server = server().await;
    only_in(&server, CLASSIC, 2084, CLASSIC_WEAPON).await;

    let tip = tooltip_of(&server, 2084).await.unwrap();

    assert_eq!(tip.source, TooltipSource::Classic, "fallback namespace");
    assert_eq!(tip.slot.as_deref(), Some("Two-Hand"), "slot");
    assert_eq!(tip.item_type.as_deref(), Some("Sword"), "type");
    assert_eq!(tip.damage.as_deref(), Some("52 - 79 Damage"), "damage");
    assert_eq!(tip.speed.as_deref(), Some("Speed 3.20"), "speed");
    assert_eq!(tip.dps.as_deref(), Some("(20.5 damage per second)"), "dps");
    assert_eq!(tip.sell_price, Some(Copper(5709)), "sell price");
}

#[tokio::test]
async fn a_shield_has_armor_and_block() {
    let server = server().await;
    only_in(&server, CLASSIC, 14_902, CLASSIC_SHIELD).await;

    let tip = tooltip_of(&server, 14_902).await.unwrap();

    assert_eq!(tip.armor.as_deref(), Some("1051 Armor"), "armor");
    assert_eq!(tip.block.as_deref(), Some("17 Block"), "block");
    assert_eq!(tip.slot.as_deref(), Some("Off Hand"), "slot");
}

#[tokio::test]
async fn a_set_piece_carries_the_set_name_title_items_and_bonuses() {
    let server = server().await;
    only_in(&server, CLASSIC, 16_697, CLASSIC_SET).await;

    let set = tooltip_of(&server, 16_697).await.unwrap().set.unwrap();

    assert_eq!(set.name, "Vestments of the Devout", "name");
    assert_eq!(set.title.as_deref(), Some("Vestments of the Devout (0/8)"), "title");
    assert_eq!(set.items.len(), 8, "items");
    assert_eq!(set.items.first().map(String::as_str), Some("Devout Belt"), "first item");
    assert_eq!(set.effects.len(), 4, "bonuses");
    assert_eq!(set.effects.first().map(String::as_str), Some("(2) Set: +200 Armor."), "first");
}

#[tokio::test]
async fn a_recipe_lists_its_skill_requirement_and_reagents() {
    let server = server().await;
    only_in(&server, FOREVER, 728, FOREVER_RECIPE).await;

    let tip = tooltip_of(&server, 728).await.unwrap();

    assert_eq!(tip.requirements, ["Requires Cooking (75)"], "skill requirement");
    assert_eq!(tip.slot, None, "a non-equippable item shows no slot line");
    assert_eq!(tip.item_type, None, "a hidden subclass shows no type line");
    assert_eq!(
        tip.reagents,
        ["Stringy Vulture Meat", "Murloc Eye", "Goretusk Snout"],
        "reagents without a quantity above one carry no number"
    );
    assert_eq!(tip.description.as_deref(), Some("Teaches you how to cook Westfall Stew."));
}

#[tokio::test]
async fn a_quest_starter_has_the_quest_line_and_the_name_note() {
    let server = server().await;
    only_in(&server, FOREVER, 264_117, FOREVER_QUEST).await;

    let tip = tooltip_of(&server, 264_117).await.unwrap();

    assert_eq!(tip.starts_quest.as_deref(), Some("This Item Begins a Quest"), "quest");
    assert_eq!(tip.name_note.as_deref(), Some("Artisan"), "name note");
    assert_eq!(tip.requirements, ["Requires Level 10"], "requirements");
}

#[tokio::test]
async fn forever_wins_when_both_namespaces_have_the_document() {
    let server = server().await;
    mount_item(&server, FOREVER, 5079, 200, FOREVER_TRINKET).await;
    mount_item(&server, CLASSIC, 5079, 200, CLASSIC_TRINKET).await;

    let tip = tooltip_of(&server, 5079).await.unwrap();

    assert_eq!(tip.source, TooltipSource::Forever, "Forever wins");
    assert_eq!(tip.sell_price, Some(Copper(4411)), "Forever's number, not Classic's 4642");
    assert_eq!(tip.unique.as_deref(), Some("Unique-Equipped"), "unique");
    assert_eq!(
        tip.effects,
        [
            "Use: Increases time between target's attacks by 20% and reduces their movement speed by 40% for 15 sec. (7 Min Cooldown)"
        ],
        "Forever's effect text"
    );
}

#[tokio::test]
async fn a_document_without_preview_item_has_no_tooltip_but_the_item_still_resolves() {
    let server = server().await;
    only_in(&server, FOREVER, 7, r#"{"id":7,"name":"Plain","level":1}"#).await;
    let (client, _clock) = client(&server);

    assert_eq!(client.tooltip(ItemId(7)).await.unwrap(), None, "no tooltip data");
    let resolved = client.item(ItemId(7)).await.unwrap().unwrap();
    assert_eq!(resolved.item.name, "Plain", "the name lookup is unaffected");
    assert_eq!(resolved.tooltip, None, "nothing to store");
}

#[tokio::test]
async fn a_404_in_every_namespace_is_no_tooltip() {
    let server = server().await;
    mount_item(&server, FOREVER, 9, 404, "{}").await;
    mount_item(&server, CLASSIC, 9, 404, "{}").await;

    assert_eq!(tooltip_of(&server, 9).await, None, "unknown item");
}

#[tokio::test]
async fn a_failing_request_is_an_error_not_a_miss() {
    let server = server().await;
    mount_item(&server, FOREVER, 9, 503, "{}").await;

    let (client, _clock) = client(&server);

    assert_eq!(client.tooltip(ItemId(9)).await.unwrap_err(), SourceError::Status(503), "503");
}

#[tokio::test]
async fn the_name_lookup_returns_the_tooltip_of_the_same_response() {
    let server = server().await;
    Mock::given(method("GET"))
        .and(path("/data/wow/item/250543"))
        .and(query_param("namespace", FOREVER))
        .respond_with(ResponseTemplate::new(200).set_body_string(FOREVER_ARMOR))
        .expect(1)
        .mount(&server)
        .await;
    let (client, _clock) = client(&server);

    let resolved = client.item(ItemId(250_543)).await.unwrap().unwrap();

    assert_eq!(resolved.source, NameSource::Catalogue, "source");
    assert_eq!(resolved.item.name, "Shining Mithril Helm", "name");
    assert_eq!(resolved.tooltip.unwrap().armor.as_deref(), Some("376 Armor"), "tooltip");
}

#[tokio::test]
async fn garbage_in_one_field_drops_that_field_only() {
    let server = server().await;
    let preview = json!({
        "binding": { "name": 5 },
        "armor": "lots",
        "stats": "none",
        "weapon": { "damage": { "display_string": "1 - 2 Damage" }, "dps": [] },
        "spells": [ 3, { "description": "Use: heals" }, { "description": { "x": 1 } } ],
        "requirements": { "level": { "display_string": "Requires Level 5" }, "skill": 9 },
        "sell_price": { "value": "free" },
        "set": { "items": [] },
        "recipe": { "reagents": [ { "reagent": { "name": "Salt" }, "quantity": 2 }, "x" ] },
        "durability": { "display_string": "Durability 5 / 5" },
    });
    only_in(&server, FOREVER, 7, &doc_with(&preview)).await;

    let tip = tooltip_of(&server, 7).await.unwrap();

    assert_eq!(tip.binding, None, "binding of the wrong shape");
    assert_eq!(tip.armor, None, "armor of the wrong shape");
    assert!(tip.stats.is_empty(), "stats of the wrong shape");
    assert_eq!(tip.damage.as_deref(), Some("1 - 2 Damage"), "a sibling field survives");
    assert_eq!(tip.dps, None, "dps of the wrong shape");
    assert_eq!(tip.effects, ["Use: heals"], "only the usable spell entries");
    assert_eq!(tip.requirements, ["Requires Level 5"], "only the usable requirement");
    assert_eq!(tip.sell_price, None, "price of the wrong shape");
    assert_eq!(tip.set, None, "a set without a name");
    assert_eq!(tip.reagents, ["Salt (2)"], "a reagent with a quantity above one");
    assert_eq!(tip.durability.as_deref(), Some("Durability 5 / 5"), "unrelated field");
}

#[tokio::test]
async fn a_preview_that_is_not_an_object_gives_no_tooltip() {
    let server = server().await;
    only_in(&server, FOREVER, 7, &doc_with(&json!("text"))).await;

    assert_eq!(tooltip_of(&server, 7).await, None, "wrong shape");
}

#[tokio::test]
async fn text_loses_control_characters_and_is_capped() {
    let server = server().await;
    let long = "x".repeat(900);
    let preview = json!({
        "description": "Line one\nline\ttwo\u{0007}\u{0000}!",
        "unique_equipped": long,
        "durability": { "display_string": "  \u{0001}  " },
    });
    only_in(&server, FOREVER, 7, &doc_with(&preview)).await;

    let tip = tooltip_of(&server, 7).await.unwrap();

    assert_eq!(tip.description.as_deref(), Some("Line one line two!"), "controls handled");
    assert_eq!(tip.unique.map(|u| u.chars().count()), Some(500), "capped at 500 characters");
    assert_eq!(tip.durability, None, "blank after cleaning is absent");
}

#[tokio::test]
async fn the_type_line_is_kept_unless_the_subclass_is_hidden_and_the_slot_unless_non_equip() {
    let server = server().await;
    let shown = json!({
        "inventory_type": { "type": "NON_EQUIP", "name": "Non-equippable" },
        "item_subclass": { "name": "Cooking" },
        "is_subclass_hidden": false,
    });
    only_in(&server, FOREVER, 7, &doc_with(&shown)).await;

    let tip = tooltip_of(&server, 7).await.unwrap();

    assert_eq!(tip.item_type.as_deref(), Some("Cooking"), "the subclass is not hidden");
    assert_eq!(tip.slot, None, "NON_EQUIP hides the slot");
}

#[tokio::test]
async fn format_characters_are_removed_with_the_control_characters() {
    let server = server().await;
    let preview = json!({
        "description": "a\u{202E}b\u{200B}c\u{FEFF}d\u{2066}e\u{200F}f\u{2069}g",
        "binding": { "name": "\u{200B}\u{202A}" },
    });
    only_in(&server, FOREVER, 7, &doc_with(&preview)).await;

    let tip = tooltip_of(&server, 7).await.unwrap();

    assert_eq!(tip.description.as_deref(), Some("abcdefg"), "bidi and zero-width characters");
    assert_eq!(tip.binding, None, "nothing left after cleaning");
}
