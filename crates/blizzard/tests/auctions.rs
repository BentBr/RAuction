//! Houses and snapshots against a wiremock server with trimmed real payloads.

mod common;

use common::{client, mount_token};
use rauction_domain::{
    AuctionId, AuctionSource, Copper, HouseId, ItemId, Listing, Snapshot, SnapshotKind,
    SourceError, TimeLeft, Variant,
};
use time::OffsetDateTime;
use time::macros::datetime;
use wiremock::matchers::{bearer_token, header_exists, header_regex, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const INDEX: &str = include_str!("fixtures/index.json");
const ITEMS: &str = include_str!("fixtures/house_items.json");
const COMMODITIES: &str = include_str!("fixtures/house_commodities.json");
const LAST_MODIFIED: &str = "Mon, 30 Nov 2026 19:23:05 GMT";

async fn server_with_token() -> MockServer {
    let server = MockServer::start().await;
    mount_token(&server, "tok-1", 86_399, 1).await;
    server
}

async fn mount_get(server: &MockServer, route: &str, template: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path(route))
        .and(query_param("namespace", "dynamic-forever-eu"))
        .and(bearer_token("tok-1"))
        .respond_with(template)
        .mount(server)
        .await;
}

fn ok(body: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).insert_header("last-modified", LAST_MODIFIED).set_body_string(body)
}

/// The parts of a fresh snapshot; `None` for `NotModified`.
fn fresh(snapshot: Snapshot) -> Option<(OffsetDateTime, Vec<Listing>, u32)> {
    match snapshot {
        Snapshot::Fresh { modified_at, listings, skipped } => {
            Some((modified_at, listings, skipped))
        }
        Snapshot::NotModified => None,
    }
}

#[tokio::test]
async fn houses_accepts_names_per_locale() {
    let server = server_with_token().await;
    let body = r#"{"auctions":[
        {"id":110,"name":{"en_US":"Alliance Auction House","de_DE":"Allianz Auktionshaus"}},
        {"id":125,"name":{"fr_FR":"Seul","de_DE":"Allein"}},
        {"id":126,"name":{}}]}"#;
    mount_get(
        &server,
        "/data/wow/ruleset/1/auctions/",
        ResponseTemplate::new(200).set_body_string(body),
    )
    .await;
    let (client, _clock) = client(&server);

    let houses = client.houses().await.unwrap();

    let names: Vec<(i32, &str)> = houses.iter().map(|h| (h.id.0, h.name.as_str())).collect();
    assert_eq!(
        names,
        vec![(110, "Alliance Auction House"), (125, "Allein"), (126, "House 126")],
        "configured locale, else en_US, else the first by locale code, else a placeholder"
    );
}

#[tokio::test]
async fn houses_lists_all_fifteen_with_trailing_slash_route() {
    let server = server_with_token().await;
    let index = ResponseTemplate::new(200).set_body_string(INDEX);
    mount_get(&server, "/data/wow/ruleset/1/auctions/", index).await;
    let (client, _clock) = client(&server);

    let houses = client.houses().await.unwrap();
    assert_eq!(houses.len(), 15, "fifteen houses");
    let first = houses.first().unwrap();
    assert_eq!(first.id, HouseId(110), "first id");
    assert_eq!(first.name, "Alliance Auction House", "first name");
}

#[tokio::test]
async fn item_snapshot_parses_variants_prices_and_skips() {
    let server = server_with_token().await;
    mount_get(&server, "/data/wow/ruleset/1/auctions/110", ok(ITEMS)).await;
    let (client, _clock) = client(&server);

    let (modified_at, listings, skipped) =
        fresh(client.snapshot(HouseId(110), SnapshotKind::Items, None).await.unwrap()).unwrap();

    assert_eq!(modified_at, datetime!(2026-11-30 19:23:05 UTC), "Last-Modified parsed");
    assert_eq!(skipped, 2, "bid-only and quantity 0");
    assert_eq!(listings.len(), 16, "18 auctions minus 2 skipped");

    let bonus = listings.iter().find(|l| l.auction_id == AuctionId(349_847_925)).unwrap();
    assert_eq!(bonus.variant, Variant::from_stored("b:12742"), "bonus list variant");
    assert_eq!(bonus.item_id, ItemId(15583), "item id");
    assert_eq!(bonus.unit_price, Copper(6900), "quantity 1 keeps the buyout");
    assert_eq!(bonus.time_left, TimeLeft::Short, "time left");

    let modifier = listings.iter().find(|l| l.auction_id == AuctionId(349_847_682)).unwrap();
    assert_eq!(modifier.variant, Variant::none(), "a scaling modifier is not a variant");

    let stack = listings.iter().find(|l| l.auction_id == AuctionId(900_000_001)).unwrap();
    assert_eq!((stack.quantity, stack.unit_price), (3, Copper(333)), "1000 / 3 floors to 333");

    let both = listings.iter().find(|l| l.auction_id == AuctionId(350_293_586)).unwrap();
    assert_eq!(both.bid, Some(Copper(20_000)), "stack bid as given");
    assert_eq!(both.variant.as_str(), "b:12743", "the suffix without the scaling modifier");

    assert!(listings.iter().all(|l| l.auction_id != AuctionId(354_489_433)), "bid-only skipped");
    assert!(listings.iter().all(|l| l.auction_id != AuctionId(900_000_002)), "quantity 0 skipped");
    assert!(listings.iter().any(|l| l.time_left == TimeLeft::VeryLong), "VERY_LONG parsed");
}

#[tokio::test]
async fn commodity_snapshot_reads_unit_price_directly() {
    let server = server_with_token().await;
    mount_get(&server, "/data/wow/ruleset/1/auctions/110/commodities", ok(COMMODITIES)).await;
    let (client, _clock) = client(&server);

    let (_, listings, skipped) =
        fresh(client.snapshot(HouseId(110), SnapshotKind::Commodities, None).await.unwrap())
            .unwrap();

    assert_eq!(skipped, 0, "nothing skipped");
    assert_eq!(listings.len(), 20, "all twenty");
    let first = listings.first().unwrap();
    assert_eq!(first.auction_id, AuctionId(349_848_544), "id");
    assert_eq!((first.quantity, first.unit_price), (15, Copper(554)), "unit price as given");
    assert_eq!(first.variant, Variant::none(), "commodities have no variant");
    assert_eq!(first.bid, None, "no bid");
}

#[tokio::test]
async fn since_is_sent_as_http_date_and_304_is_not_modified() {
    let server = server_with_token().await;
    Mock::given(method("GET"))
        .and(path("/data/wow/ruleset/1/auctions/110"))
        // `header` would split the value at its comma, so match the whole string by regex.
        .and(header_regex("if-modified-since", "^Mon, 30 Nov 2026 19:23:05 GMT$"))
        .respond_with(ResponseTemplate::new(304))
        .expect(1)
        .mount(&server)
        .await;
    let (client, _clock) = client(&server);

    // The exact Last-Modified string round-trips through the instant back into the header.
    let since = datetime!(2026-11-30 19:23:05 UTC);
    let snapshot = client.snapshot(HouseId(110), SnapshotKind::Items, Some(since)).await.unwrap();
    assert_eq!(snapshot, Snapshot::NotModified, "304");
}

#[tokio::test]
async fn no_if_modified_since_without_since() {
    let server = server_with_token().await;
    Mock::given(method("GET"))
        .and(path("/data/wow/ruleset/1/auctions/110"))
        .and(header_exists("if-modified-since"))
        .respond_with(ResponseTemplate::new(500))
        .expect(0)
        .mount(&server)
        .await;
    mount_get(&server, "/data/wow/ruleset/1/auctions/110", ok(r#"{"auctions":[]}"#)).await;
    let (client, _clock) = client(&server);

    let (_, listings, skipped) =
        fresh(client.snapshot(HouseId(110), SnapshotKind::Items, None).await.unwrap()).unwrap();
    assert!(listings.is_empty() && skipped == 0, "empty snapshot is fine");
}

#[tokio::test]
async fn an_empty_house_without_an_auctions_key_is_an_empty_snapshot() {
    let server = server_with_token().await;
    let empty = r#"{"_links":{"self":{"href":"https://eu.api.blizzard.com/data/wow/ruleset/1/auctions/115"}}}"#;
    mount_get(&server, "/data/wow/ruleset/1/auctions/115", ok(empty)).await;
    mount_get(&server, "/data/wow/ruleset/1/auctions/115/commodities", ok(empty)).await;
    let (client, _clock) = client(&server);

    for kind in [SnapshotKind::Items, SnapshotKind::Commodities] {
        let snapshot = client.snapshot(HouseId(115), kind, None).await.unwrap();
        let (_, listings, skipped) = fresh(snapshot).unwrap();
        assert!(listings.is_empty(), "{kind:?}: no listings");
        assert_eq!(skipped, 0, "{kind:?}: nothing skipped");
    }
}

#[tokio::test]
async fn auctions_with_an_item_id_outside_the_positive_i32_range_are_skipped_and_counted() {
    let server = server_with_token().await;
    let items = r#"{"auctions":[
        {"id":1,"item":{"id":19019},"buyout":100,"quantity":1,"time_left":"LONG"},
        {"id":2,"item":{"id":4294967295},"buyout":100,"quantity":1,"time_left":"LONG"},
        {"id":3,"item":{"id":-1},"buyout":100,"quantity":1,"time_left":"LONG"}]}"#;
    let commodities = r#"{"auctions":[
        {"id":4,"item":{"id":2589},"unit_price":5,"quantity":20,"time_left":"LONG"},
        {"id":5,"item":{"id":4294967295},"unit_price":5,"quantity":20,"time_left":"LONG"}]}"#;
    mount_get(&server, "/data/wow/ruleset/1/auctions/110", ok(items)).await;
    mount_get(&server, "/data/wow/ruleset/1/auctions/110/commodities", ok(commodities)).await;
    let (client, _clock) = client(&server);

    for (kind, valid, skipped_expected) in
        [(SnapshotKind::Items, 1, 2), (SnapshotKind::Commodities, 1, 1)]
    {
        let snapshot = client.snapshot(HouseId(110), kind, None).await.unwrap();
        let (_, listings, skipped) = fresh(snapshot).unwrap();
        assert_eq!(listings.len(), valid, "{kind:?}: one valid listing");
        assert_eq!(skipped, skipped_expected, "{kind:?}: the others are counted as skipped");
    }
}

#[tokio::test]
async fn a_bonus_value_beyond_i32_skips_the_auction_and_modifiers_never_matter() {
    let server = server_with_token().await;
    let items = r#"{"auctions":[
        {"id":1,"item":{"id":19019,"modifiers":[{"type":28,"value":5238}]},"buyout":100,"quantity":1,"time_left":"LONG"},
        {"id":2,"item":{"id":19019,"modifiers":[{"type":28,"value":9999999999}]},"buyout":100,"quantity":1,"time_left":"LONG"},
        {"id":3,"item":{"id":19019,"modifiers":[{"type":9999999999,"value":1}]},"buyout":100,"quantity":1,"time_left":"LONG"},
        {"id":4,"item":{"id":19019,"bonus_lists":[9999999999]},"buyout":100,"quantity":1,"time_left":"LONG"},
        {"id":5,"item":{"id":19019,"modifiers":[{"type":28,"value":-1}]},"buyout":100,"quantity":1,"time_left":"LONG"}]}"#;
    mount_get(&server, "/data/wow/ruleset/1/auctions/110", ok(items)).await;
    let (client, _clock) = client(&server);

    let snapshot = client.snapshot(HouseId(110), SnapshotKind::Items, None).await.unwrap();
    let (_, listings, skipped) = fresh(snapshot).unwrap();

    let kept: Vec<(i64, &str)> =
        listings.iter().map(|l| (l.auction_id.0, l.variant.as_str())).collect();
    assert_eq!(
        kept,
        vec![(1, ""), (2, ""), (3, ""), (5, "")],
        "modifiers are not read: every auction without bonus lists is the plain item"
    );
    assert_eq!(skipped, 1, "only the out-of-range bonus list is counted as skipped");
}

#[tokio::test]
async fn auctions_differing_only_in_the_scaling_modifier_are_one_variant() {
    let server = server_with_token().await;
    let items = r#"{"auctions":[
        {"id":1,"item":{"id":1443,"bonus_lists":[12719],"modifiers":[{"type":28,"value":5249}]},"buyout":100,"quantity":1,"time_left":"LONG"},
        {"id":2,"item":{"id":1443,"bonus_lists":[12719],"modifiers":[{"type":28,"value":7566}]},"buyout":200,"quantity":1,"time_left":"LONG"},
        {"id":3,"item":{"id":1443,"bonus_lists":[12719]},"buyout":300,"quantity":1,"time_left":"LONG"},
        {"id":4,"item":{"id":1443,"modifiers":[{"type":28,"value":5248}]},"buyout":400,"quantity":1,"time_left":"LONG"},
        {"id":5,"item":{"id":1443},"buyout":500,"quantity":1,"time_left":"LONG"}]}"#;
    mount_get(&server, "/data/wow/ruleset/1/auctions/110", ok(items)).await;
    let (client, _clock) = client(&server);

    let snapshot = client.snapshot(HouseId(110), SnapshotKind::Items, None).await.unwrap();
    let (_, listings, _) = fresh(snapshot).unwrap();

    let keys: Vec<&str> = listings.iter().map(|l| l.variant.as_str()).collect();
    assert_eq!(keys, vec!["b:12719", "b:12719", "b:12719", "", ""], "one key per suffix");
}

#[tokio::test]
async fn throttling_and_server_errors_are_status_errors() {
    let server = server_with_token().await;
    mount_get(&server, "/data/wow/ruleset/1/auctions/110", ResponseTemplate::new(429)).await;
    mount_get(&server, "/data/wow/ruleset/1/auctions/111", ResponseTemplate::new(503)).await;
    let (client, _clock) = client(&server);

    let throttled = client.snapshot(HouseId(110), SnapshotKind::Items, None).await;
    assert_eq!(throttled.unwrap_err(), SourceError::Status(429), "429");
    let down = client.snapshot(HouseId(111), SnapshotKind::Items, None).await;
    assert_eq!(down.unwrap_err(), SourceError::Status(503), "503");
}

#[tokio::test]
async fn a_body_cut_in_half_is_a_decode_error() {
    let server = server_with_token().await;
    let half = ITEMS.get(..ITEMS.len() / 2).unwrap();
    mount_get(&server, "/data/wow/ruleset/1/auctions/110", ok(half)).await;
    let (client, _clock) = client(&server);

    let err = client.snapshot(HouseId(110), SnapshotKind::Items, None).await.unwrap_err();
    assert!(matches!(err, SourceError::Decode(_)), "decode error, got {err:?}");
}

#[tokio::test]
async fn a_200_without_last_modified_is_a_decode_error() {
    let server = server_with_token().await;
    let no_header = ResponseTemplate::new(200).set_body_string(ITEMS);
    mount_get(&server, "/data/wow/ruleset/1/auctions/110", no_header).await;
    let (client, _clock) = client(&server);

    let err = client.snapshot(HouseId(110), SnapshotKind::Items, None).await.unwrap_err();
    assert!(matches!(err, SourceError::Decode(_)), "decode error, got {err:?}");
}

#[tokio::test]
async fn an_unknown_time_left_is_a_decode_error() {
    let server = server_with_token().await;
    let body =
        r#"{"auctions":[{"id":1,"item":{"id":2},"buyout":5,"quantity":1,"time_left":"FOREVER"}]}"#;
    mount_get(&server, "/data/wow/ruleset/1/auctions/110", ok(body)).await;
    let (client, _clock) = client(&server);

    let err = client.snapshot(HouseId(110), SnapshotKind::Items, None).await.unwrap_err();
    assert!(matches!(err, SourceError::Decode(ref m) if m.contains("FOREVER")), "got {err:?}");
}

#[tokio::test]
async fn commodities_without_unit_price_or_quantity_are_skipped() {
    let server = server_with_token().await;
    let body = r#"{"auctions":[
        {"id":1,"item":{"id":2},"quantity":5,"unit_price":7,"time_left":"LONG"},
        {"id":2,"item":{"id":2},"quantity":5,"time_left":"LONG"},
        {"id":3,"item":{"id":2},"quantity":0,"unit_price":7,"time_left":"LONG"}]}"#;
    mount_get(&server, "/data/wow/ruleset/1/auctions/110/commodities", ok(body)).await;
    let (client, _clock) = client(&server);

    let (_, listings, skipped) =
        fresh(client.snapshot(HouseId(110), SnapshotKind::Commodities, None).await.unwrap())
            .unwrap();
    assert_eq!((listings.len(), skipped), (1, 2), "one kept, two skipped");
}

#[tokio::test]
async fn auctions_priced_at_zero_per_unit_are_skipped_and_counted() {
    let server = server_with_token().await;
    let items = r#"{"auctions":[
        {"id":1,"item":{"id":2},"buyout":0,"quantity":1,"time_left":"LONG"},
        {"id":2,"item":{"id":2},"buyout":9,"quantity":10,"time_left":"LONG"},
        {"id":3,"item":{"id":2},"buyout":10,"quantity":10,"time_left":"LONG"},
        {"id":4,"item":{"id":2},"buyout":1,"quantity":1,"time_left":"LONG"}]}"#;
    let commodities = r#"{"auctions":[
        {"id":5,"item":{"id":3},"quantity":5,"unit_price":0,"time_left":"LONG"},
        {"id":6,"item":{"id":3},"quantity":5,"unit_price":1,"time_left":"LONG"}]}"#;
    mount_get(&server, "/data/wow/ruleset/1/auctions/110", ok(items)).await;
    mount_get(&server, "/data/wow/ruleset/1/auctions/110/commodities", ok(commodities)).await;
    let (client, _clock) = client(&server);

    let snapshot = client.snapshot(HouseId(110), SnapshotKind::Items, None).await.unwrap();
    let (_, listings, skipped) = fresh(snapshot).unwrap();
    let kept: Vec<(i64, Copper)> =
        listings.iter().map(|l| (l.auction_id.0, l.unit_price)).collect();
    assert_eq!(
        kept,
        vec![(3, Copper(1)), (4, Copper(1))],
        "a stack of 10 for 10 copper is 1 each and stays"
    );
    assert_eq!(skipped, 2, "a buyout of 0 and a stack that floors to 0 per unit are skipped");

    let bulk_snapshot =
        client.snapshot(HouseId(110), SnapshotKind::Commodities, None).await.unwrap();
    let (_, bulk, bulk_skipped) = fresh(bulk_snapshot).unwrap();
    assert_eq!((bulk.len(), bulk_skipped), (1, 1), "a unit price of 0 is skipped");
    assert_eq!(bulk[0].auction_id, AuctionId(6), "the priced one stays");
}
