//! What the fee figures read: the discount threshold after the auction house cut and the
//! vendor price behind the deposit.
#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "test helpers outside #[test] fns: unwrap is the assertion, date arithmetic cannot overflow"
)]

#[expect(dead_code, reason = "this file uses part of the shared fixtures")]
#[path = "common/read_catalogue_fixtures.rs"]
mod catalogue_fixtures;
mod common;
#[path = "common/read_daily_fixtures.rs"]
mod daily_fixtures;
#[path = "common/read_fixtures.rs"]
mod fixtures;
#[path = "common/tooltip_fixtures.rs"]
mod tooltip_fixtures;
#[path = "common/vendor_price_fixtures.rs"]
mod vendor_price_fixtures;

use catalogue_fixtures::{catalogue_item, seed_catalogue};
use common::TestDb;
use daily_fixtures::{daily, today};
use fixtures::{HOUSE, Row, handle, items_snapshot, t0};
use rauction_domain::{
    Bps, Copper, DealFilter, DealInput, DealParams, DepositRate, ItemId, TOOLTIP_SHAPE, score,
};
use rauction_persistence::read::{deal_candidates, vendor_price};
use rauction_persistence::tooltips::upsert_tooltip;
use time::Duration;
use tooltip_fixtures::raw_tooltip_row;
use vendor_price_fixtures::tooltip_with_sell_price;

fn params(cut_bps: u32) -> DealParams {
    DealParams {
        window_days: 14,
        min_days: 5,
        min_sold_per_day: 20,
        min_discount: Bps::new(2500).unwrap(),
        max_share: Bps::new(2000).unwrap(),
        ah_cut: Bps::new(cut_bps).unwrap(),
        deposit_rate: DepositRate::new(2000).unwrap(),
        filter: DealFilter::default(),
    }
}

/// Five days on which `item` sold 50 units at 1000.
async fn sells_at_1000(db: &TestDb, item: i32) {
    for back in 1..=5 {
        daily(db, HOUSE, item, "", today() - Duration::days(back), 1000, 50).await;
    }
}

async fn candidates(db: &TestDb, cut_bps: u32) -> Vec<DealInput> {
    deal_candidates(&handle(db), HOUSE, &params(cut_bps), today()).await.unwrap()
}

/// `(item, cheap levels as (price, units), next price)`.
type Levels = (i32, Vec<(Copper, u32)>, Option<Copper>);

fn cheap(found: &[DealInput]) -> Vec<Levels> {
    found.iter().map(|c| (c.item_id.0, c.cheapest.clone(), c.next_price)).collect()
}

/// Items 1 to 4 usually sell at 1000 and are listed at 638, 639, 713 and 714.
async fn listed_around_the_thresholds(db: &TestDb) {
    let rows: Vec<Row> = [638, 639, 713, 714]
        .into_iter()
        .zip(1..)
        .map(|(price, i)| (i.into(), i, "", 3, price))
        .collect();
    for item in 1..=4 {
        sells_at_1000(db, item).await;
    }
    items_snapshot(db, t0(), &rows).await;
}

#[tokio::test]
async fn the_threshold_is_the_discount_below_the_usual_price_after_the_cut() {
    let db = TestDb::new().await;
    listed_around_the_thresholds(&db).await;

    let faction = candidates(&db, 500).await;
    let neutral = candidates(&db, 1500).await;
    let no_cut = candidates(&db, 0).await;

    assert_eq!(
        faction.iter().map(|c| c.item_id.0).collect::<Vec<_>>(),
        vec![1, 2, 3],
        "5 %: 1000 nets 950, 25 % below is floor(712.5); 713 is cheap, 714 is not"
    );
    assert_eq!(
        neutral.iter().map(|c| c.item_id.0).collect::<Vec<_>>(),
        vec![1],
        "15 %: 1000 nets 850, 25 % below is floor(637.5); 638 is cheap, 639 is not"
    );
    assert_eq!(no_cut.len(), 4, "without a cut the threshold is 750");
    assert!(faction.iter().all(|c| c.reference_price == Copper(1000)), "the usual price stays");
    db.teardown().await;
}

#[tokio::test]
async fn cheap_levels_and_the_next_price_split_at_the_threshold_of_the_cut() {
    let db = TestDb::new().await;
    sells_at_1000(&db, 1).await;
    items_snapshot(
        &db,
        t0(),
        &[(1, 1, "", 2, 600), (2, 1, "", 1, 638), (3, 1, "", 4, 700), (4, 1, "", 1, 900)],
    )
    .await;

    assert_eq!(
        cheap(&candidates(&db, 500).await),
        vec![(1, vec![(Copper(600), 2), (Copper(638), 1), (Copper(700), 4)], Some(Copper(900)))],
        "5 %: everything up to 713 is cheap"
    );
    assert_eq!(
        cheap(&candidates(&db, 1500).await),
        vec![(1, vec![(Copper(600), 2), (Copper(638), 1)], Some(Copper(700)))],
        "15 %: 700 is above 638 and is the next price"
    );
    db.teardown().await;
}

#[tokio::test]
async fn the_cut_rounds_down_in_the_threshold_as_in_the_scoring() {
    let db = TestDb::new().await;
    // A usual price of 10 keeps no cut at 5 % (half a copper): the net is 10 and the
    // threshold 10 - floor(2.5) = 8. Rounding the net down instead would give 9 - 2 = 7.
    for back in 1..=5 {
        daily(&db, HOUSE, 1, "", today() - Duration::days(back), 10, 50).await;
    }
    items_snapshot(&db, t0(), &[(1, 1, "", 5, 8), (2, 1, "", 5, 12)]).await;

    let found = candidates(&db, 500).await;

    assert_eq!(cheap(&found), vec![(1, vec![(Copper(8), 5)], Some(Copper(12)))], "8 is cheap");
    let deal = score(&found[0], &params(500)).unwrap();
    assert_eq!(
        (deal.buy_up_to, deal.suggested_price, deal.net_price),
        (Copper(8), Copper(10), Copper(10)),
        "the scoring takes the same level and keeps no cut of 10 copper"
    );
    db.teardown().await;
}

/// Items 1 to 5 are equally good candidates; what is stored about their tooltip differs.
async fn candidates_with_tooltips(db: &TestDb) {
    let items: Vec<_> = (1..=5).map(|id| catalogue_item(id, "Item", "COMMON", 0, 1, 1)).collect();
    seed_catalogue(db, &items).await;
    let rows: Vec<Row> = (1..=6).map(|i| (i.into(), i, "", 1, 100)).collect();
    for item in 1..=6 {
        sells_at_1000(db, item).await;
    }
    items_snapshot(db, t0(), &rows).await;
    tooltip_with_sell_price(db, 1, Some(2537)).await;
    tooltip_with_sell_price(db, 2, None).await;
    tooltip_with_sell_price(db, 3, Some(0)).await;
    // Item 4 was looked up and has no tooltip; item 5 has a body of an older shape.
    upsert_tooltip(&db.pool, ItemId(4), None, t0()).await.unwrap();
    let old = r#"{"source":"forever","sell_price":77}"#;
    raw_tooltip_row(db, 5, "forever", old, TOOLTIP_SHAPE - 1, t0()).await;
}

#[tokio::test]
async fn a_candidate_carries_the_vendor_price_of_its_stored_tooltip() {
    let db = TestDb::new().await;
    candidates_with_tooltips(&db).await;

    let found = candidates(&db, 500).await;

    let vendor: Vec<(i32, Option<Copper>)> =
        found.iter().map(|c| (c.item_id.0, c.vendor_price)).collect();
    assert_eq!(
        vendor,
        vec![
            (1, Some(Copper(2537))),
            (2, Some(Copper(0))),
            (3, Some(Copper(0))),
            (4, None),
            (5, None),
            (6, None),
        ],
        "a sell price; a tooltip without one and one of 0 are not bought by vendors; a miss, an \
         older shape and an item never looked up are unknown"
    );
    let deposits: Vec<Option<Copper>> =
        found.iter().map(|c| score(c, &params(500)).unwrap().deposit).collect();
    assert_eq!(
        deposits,
        vec![Some(Copper(507)), Some(Copper(1)), Some(Copper(1)), None, None, None],
        "20 % of 2537 for the one unit; the minimum; unknown"
    );
    db.teardown().await;
}

#[tokio::test]
async fn the_vendor_price_of_an_item_follows_the_same_rule() {
    let db = TestDb::new().await;
    candidates_with_tooltips(&db).await;

    let mut read = Vec::new();
    for item in 1..=7 {
        read.push(vendor_price(&handle(&db), ItemId(item)).await.unwrap());
    }

    assert_eq!(
        read,
        vec![Some(Copper(2537)), Some(Copper(0)), Some(Copper(0)), None, None, None, None],
        "items 1 to 6 as the candidates read them; item 7 is unknown everywhere"
    );
    db.teardown().await;
}

#[tokio::test]
async fn a_sell_price_that_is_no_usable_number_never_fails_the_read() {
    let db = TestDb::new().await;
    let items: Vec<_> = (1..=4).map(|id| catalogue_item(id, "Item", "COMMON", 0, 1, 1)).collect();
    seed_catalogue(&db, &items).await;
    for (item, body) in [
        (1, r#"{"source":"forever","sell_price":"12"}"#),
        (2, r#"{"source":"forever","sell_price":-5}"#),
        (3, r#"{"source":"forever","sell_price":1e30}"#),
        (4, r#"["forever"]"#),
    ] {
        raw_tooltip_row(&db, item, "forever", body, TOOLTIP_SHAPE, t0()).await;
    }

    let mut read = Vec::new();
    for item in 1..=4 {
        read.push(vendor_price(&handle(&db), ItemId(item)).await.unwrap());
    }

    assert_eq!(
        read,
        vec![Some(Copper(0)), Some(Copper(0)), Some(Copper(i64::MAX)), None],
        "text and a negative price read as not bought, a huge one is capped, no object is unknown"
    );
    db.teardown().await;
}
