//! Catalogue routes (item search, classes, icons) against a wiremock server.

#![expect(clippy::unwrap_used, reason = "test helper outside #[test] fns: unwrap is the assertion")]

mod common;

use std::sync::Arc;

use common::{client, config, mount_token};
use rauction_blizzard::BlizzardClient;
use rauction_domain::{CatalogueSource, FixedClock, ItemId, SourceError};
use time::macros::datetime;
use wiremock::matchers::{bearer_token, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const SEARCH: &str = include_str!("fixtures/item_search.json");
const CLASSES: &str = include_str!("fixtures/item_classes.json");
const CLASS_7: &str = include_str!("fixtures/item_class_7.json");
const MEDIA: &str = include_str!("fixtures/media.json");

async fn server_with_token() -> MockServer {
    let server = MockServer::start().await;
    mount_token(&server, "tok-1", 86_399, 1).await;
    server
}

fn json(body: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_string(body)
}

/// Mount the item search for one `id=` range value.
async fn mount_search(server: &MockServer, id_param: &str, template: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/data/wow/search/item"))
        .and(query_param("namespace", "static-forever-eu"))
        .and(query_param("orderby", "id"))
        .and(query_param("_pageSize", "1000"))
        .and(query_param("id", id_param))
        .and(bearer_token("tok-1"))
        .respond_with(template)
        .mount(server)
        .await;
}

async fn mount_static(server: &MockServer, route: &str, template: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path(route))
        .and(query_param("namespace", "static-forever-eu"))
        .and(query_param("locale", "en_US"))
        .and(bearer_token("tok-1"))
        .respond_with(template)
        .mount(server)
        .await;
}

fn client_with_locale(server: &MockServer, locale: &str) -> BlizzardClient {
    let mut cfg = config(server);
    locale.clone_into(&mut cfg.locale);
    let clock = FixedClock::new(datetime!(2026-11-30 12:00:00 UTC));
    BlizzardClient::new(cfg, Arc::new(clock)).unwrap()
}

#[tokio::test]
async fn item_page_maps_the_fixture_with_the_locale_name() {
    let server = server_with_token().await;
    mount_search(&server, "[1,]", json(SEARCH)).await;
    let client = client_with_locale(&server, "de_DE");

    let items = client.item_page(ItemId(0)).await.unwrap();

    assert_eq!(items.len(), 3, "the record without an id is skipped");
    let sword = items.first().unwrap();
    assert_eq!(sword.id, ItemId(25), "id");
    assert_eq!(sword.name, "Abgetragenes Kurzschwert", "de_DE name");
    assert_eq!(sword.quality, "COMMON", "quality type");
    assert_eq!((sword.class_id, sword.subclass_id), (2, 7), "class and subclass");
    assert_eq!((sword.level, sword.required_level), (2, 1), "levels");
    assert_eq!(sword.media_id, 25, "media id");
}

#[tokio::test]
async fn item_page_falls_back_to_en_us_when_the_locale_is_missing() {
    let server = server_with_token().await;
    mount_search(&server, "[1,]", json(SEARCH)).await;
    let client = client_with_locale(&server, "de_DE");

    let items = client.item_page(ItemId(0)).await.unwrap();

    let odd = items.iter().find(|i| i.id == ItemId(99_999)).unwrap();
    assert_eq!(odd.name, "Odd Thing", "en_US fallback");
    assert_eq!(odd.quality, "", "missing quality is empty, not a failure");
    assert_eq!(
        (odd.class_id, odd.subclass_id, odd.level, odd.required_level, odd.media_id),
        (0, 0, 0, 0, 0),
        "everything optional defaults to zero"
    );
}

#[tokio::test]
async fn item_page_starts_at_id_one_after_zero() {
    let server = server_with_token().await;
    mount_search(&server, "[1,]", json(SEARCH)).await;
    let (client, _clock) = client(&server);

    let items = client.item_page(ItemId(0)).await.unwrap();
    assert_eq!(items.first().unwrap().name, "Worn Shortsword", "en_US name");
}

#[tokio::test]
async fn item_page_drops_records_that_do_not_advance_past_the_cursor() {
    let server = server_with_token().await;
    // A server that ignores the id range and returns the same page again.
    mount_search(&server, "[2590,]", json(SEARCH)).await;
    let (client, _clock) = client(&server);

    let items = client.item_page(ItemId(2589)).await.unwrap();

    let ids: Vec<i32> = items.iter().map(|i| i.id.0).collect();
    assert_eq!(ids, vec![99_999], "25 and 2589 are not after the cursor");
}

#[tokio::test]
async fn item_page_with_no_results_is_empty() {
    let server = server_with_token().await;
    let empty = json(r#"{"page":1,"pageSize":1000,"maxPageSize":1000,"pageCount":0,"results":[]}"#);
    mount_search(&server, "[5000,]", empty).await;
    let (client, _clock) = client(&server);

    assert!(client.item_page(ItemId(4999)).await.unwrap().is_empty(), "done");
}

#[tokio::test]
async fn item_page_maps_errors() {
    let server = server_with_token().await;
    mount_search(&server, "[1,]", ResponseTemplate::new(503)).await;
    mount_search(&server, "[2,]", json("{\"results\": [")).await;
    let (client, _clock) = client(&server);

    assert_eq!(client.item_page(ItemId(0)).await.unwrap_err(), SourceError::Status(503), "503");
    assert!(
        matches!(client.item_page(ItemId(1)).await, Err(SourceError::Decode(_))),
        "truncated body is a decode error"
    );
}

#[tokio::test]
async fn classes_fetches_the_index_and_every_classes_subclasses() {
    let server = server_with_token().await;
    mount_static(&server, "/data/wow/item-class/index", json(CLASSES)).await;
    mount_static(&server, "/data/wow/item-class/0", json(r#"{"item_subclasses":[]}"#)).await;
    mount_static(
        &server,
        "/data/wow/item-class/2",
        json(r#"{"item_subclasses":[{"id":7,"name":"Sword"}]}"#),
    )
    .await;
    mount_static(&server, "/data/wow/item-class/7", json(CLASS_7)).await;
    let (client, _clock) = client(&server);

    let classes = client.classes().await.unwrap();

    let ids: Vec<i32> = classes.iter().map(|c| c.id).collect();
    assert_eq!(ids, vec![0, 2, 7], "index order");
    let names: Vec<&str> = classes.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, vec!["Consumable", "Weapon", "Trade Goods"], "names");
    assert!(classes.first().unwrap().subclasses.is_empty(), "no subclasses");
    assert_eq!(classes[1].subclasses, vec![(7, "Sword".to_owned())], "weapon");
    assert_eq!(
        classes[2].subclasses,
        vec![(5, "Cloth".to_owned()), (8, "Other".to_owned())],
        "trade goods"
    );
}

#[tokio::test]
async fn a_subclass_id_sent_as_unsigned_32_bit_is_read_as_minus_one() {
    let server = server_with_token().await;
    let index = r#"{"item_classes":[{"id":0,"name":"Consumable"}]}"#;
    let detail =
        r#"{"item_subclasses":[{"id":4294967295,"name":"NewItem"},{"id":1,"name":"Potion"}]}"#;
    mount_static(&server, "/data/wow/item-class/index", json(index)).await;
    mount_static(&server, "/data/wow/item-class/0", json(detail)).await;
    let (client, _clock) = client(&server);

    let classes = client.classes().await.unwrap();

    assert_eq!(
        classes.first().unwrap().subclasses,
        vec![(-1, "NewItem".to_owned()), (1, "Potion".to_owned())],
        "4294967295 is -1"
    );
}

#[tokio::test]
async fn only_class_fields_read_unsigned_32_bit_values_as_negative() {
    let server = server_with_token().await;
    let page = r#"{"results":[
        {"data":{"id":7,"name":{"en_US":"A"},"item_class":{"id":4294967295},
                 "item_subclass":{"id":4294967295},"level":4294967295,
                 "required_level":1099511627776,"media":{"id":4294967295}}},
        {"data":{"id":4294967295,"name":{"en_US":"Not an item id"}}},
        {"data":{"id":-5,"name":{"en_US":"Negative id"}}},
        {"data":{"id":0,"name":{"en_US":"Zero id"}}}]}"#;
    mount_search(&server, "[1,]", json(page)).await;
    let (client, _clock) = client(&server);

    let items = client.item_page(ItemId(0)).await.unwrap();

    assert_eq!(items.len(), 1, "item ids outside 1..=i32::MAX are skipped, not reinterpreted");
    let item = items.first().unwrap();
    assert_eq!(item.id, ItemId(7), "the valid record");
    assert_eq!((item.class_id, item.subclass_id), (-1, -1), "class fields keep the -1 reading");
    assert_eq!(item.level, 0, "an out-of-range level is missing, not -1");
    assert_eq!(item.required_level, 0, "beyond 32 bits is missing");
    assert_eq!(item.media_id, 0, "an out-of-range media id is missing, not -1");
}

#[tokio::test]
async fn classes_fail_when_a_class_cannot_be_fetched() {
    let server = server_with_token().await;
    mount_static(&server, "/data/wow/item-class/index", json(CLASSES)).await;
    mount_static(&server, "/data/wow/item-class/0", json(r#"{"item_subclasses":[]}"#)).await;
    mount_static(&server, "/data/wow/item-class/2", ResponseTemplate::new(500)).await;
    let (client, _clock) = client(&server);

    assert_eq!(client.classes().await.unwrap_err(), SourceError::Status(500), "status");
}

#[tokio::test]
async fn icon_url_reads_the_icon_asset() {
    let server = server_with_token().await;
    mount_static(&server, "/data/wow/media/item/15583", json(MEDIA)).await;
    let (client, _clock) = client(&server);

    assert_eq!(
        client.icon_url(ItemId(15_583)).await.unwrap().as_deref(),
        Some("https://render.worldofwarcraft.com/forever-eu/icons/56/135041.jpg"),
        "the url exactly as returned"
    );
}

#[tokio::test]
async fn icon_url_is_none_on_404() {
    let server = server_with_token().await;
    mount_static(&server, "/data/wow/media/item/1", ResponseTemplate::new(404)).await;
    let (client, _clock) = client(&server);

    assert_eq!(client.icon_url(ItemId(1)).await.unwrap(), None, "404 gives None");
}

#[tokio::test]
async fn icon_url_rejects_non_https_and_missing_icon_assets() {
    let server = server_with_token().await;
    let http = r#"{"assets":[{"key":"icon","value":"http://example.test/a.jpg"}],"id":2}"#;
    let script = r#"{"assets":[{"key":"icon","value":"javascript:alert(1)"}],"id":3}"#;
    let other = r#"{"assets":[{"key":"banner","value":"https://example.test/b.jpg"}],"id":4}"#;
    mount_static(&server, "/data/wow/media/item/2", json(http)).await;
    mount_static(&server, "/data/wow/media/item/3", json(script)).await;
    mount_static(&server, "/data/wow/media/item/4", json(other)).await;
    mount_static(&server, "/data/wow/media/item/5", json(r#"{"id":5}"#)).await;
    let (client, _clock) = client(&server);

    for id in 2..=5 {
        assert_eq!(
            client.icon_url(ItemId(id)).await.unwrap(),
            None,
            "item {id} has no usable icon"
        );
    }
}

#[tokio::test]
async fn icon_url_maps_server_errors() {
    let server = server_with_token().await;
    mount_static(&server, "/data/wow/media/item/6", ResponseTemplate::new(429)).await;
    let (client, _clock) = client(&server);

    assert_eq!(client.icon_url(ItemId(6)).await.unwrap_err(), SourceError::Status(429), "429");
}
