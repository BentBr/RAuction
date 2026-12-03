//! Candidates for suggested buys.
#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "test helpers outside #[test] fns: unwrap is the assertion, date arithmetic cannot overflow"
)]

#[path = "common/read_catalogue_fixtures.rs"]
mod catalogue_fixtures;
mod common;
#[path = "common/read_daily_fixtures.rs"]
mod daily_fixtures;
#[path = "common/read_fixtures.rs"]
mod fixtures;
#[path = "common/read_sold_price_fixtures.rs"]
mod sold_price_fixtures;

use catalogue_fixtures::{catalogue_item, seed_catalogue, seed_classes};
use common::TestDb;
use daily_fixtures::{daily, today};
use fixtures::{HOUSE, Row, handle, items_snapshot, snapshot, t0};
use rauction_domain::{
    Bps, Copper, DealFilter, DealInput, DealParams, DepositRate, HouseId, ItemId, SnapshotKind,
    Variant, score,
};
use rauction_persistence::read::deal_candidates;
use sold_price_fixtures::daily_prices;
use time::Duration;

fn params() -> DealParams {
    DealParams {
        window_days: 14,
        min_days: 5,
        min_sold_per_day: 20,
        min_discount: Bps::new(2500).unwrap(),
        max_share: Bps::new(2000).unwrap(),
        ah_cut: Bps::new(500).unwrap(),
        deposit_rate: DepositRate::new(2000).unwrap(),
        filter: DealFilter::default(),
    }
}

/// Daily rows `days_back` days before today, each with the given median and sold quantity.
async fn history(db: &TestDb, item: i32, variant: &str, days_back: &[i64], median: i64, sold: i64) {
    for back in days_back {
        daily(db, HOUSE, item, variant, today() - Duration::days(*back), median, sold).await;
    }
}

async fn candidates(db: &TestDb) -> Vec<DealInput> {
    deal_candidates(&handle(db), HOUSE, &params(), today()).await.unwrap()
}

fn input(item: i32, reference: i64, days: u16, sold: u32, cheapest: &[(i64, u32)]) -> DealInput {
    DealInput {
        item_id: ItemId(item),
        variant: Variant::none(),
        reference_price: Copper(reference),
        days,
        sold_per_day: sold,
        cheapest: cheapest.iter().map(|&(price, units)| (Copper(price), units)).collect(),
        next_price: None,
        vendor_price: None,
    }
}

/// Daily rows of item 1, one per `(listed median, sold median)` from yesterday backwards, each
/// with 50 units sold.
async fn priced_days(db: &TestDb, house: HouseId, item: i32, prices: &[(i64, Option<i64>)]) {
    for (back, price) in (1..).zip(prices) {
        daily_prices(db, house, item, today() - Duration::days(back), *price, 50).await;
    }
}

#[tokio::test]
async fn returns_the_facts_of_an_item_with_its_cheap_listings_ascending() {
    let db = TestDb::new().await;
    for (back, median, sold) in
        [(1, 900, 20), (2, 1000, 30), (3, 1000, 25), (4, 1100, 25), (5, 1000, 25), (6, 1000, 25)]
    {
        daily(&db, HOUSE, 1, "", today() - Duration::days(back), median, sold).await;
    }
    items_snapshot(
        &db,
        t0(),
        &[
            (1, 1, "", 3, 700),
            (2, 1, "", 2, 700),
            (3, 1, "", 1, 750),
            (4, 1, "", 4, 800),
            (5, 1, "", 9, 1200),
            (6, 1, "", 1, 600),
        ],
    )
    .await;

    let found = candidates(&db).await;

    assert_eq!(
        found,
        vec![DealInput {
            next_price: Some(Copper(750)),
            ..input(1, 1000, 6, 25, &[(600, 1), (700, 5)])
        }],
        "median 1000 (disc), 6 days, 150 / 6 sold; 1000 nets 950 after the 5 % cut and the \
         threshold is 25 % below that, 713; equal prices are merged; 750 is the lowest listing \
         above the threshold"
    );
    let deal = score(&found[0], &params()).unwrap();
    assert_eq!(
        (deal.quantity, deal.buy_up_to),
        (5, Copper(700)),
        "the cap of 5 units is reached at 700"
    );
    db.teardown().await;
}

#[tokio::test]
async fn too_little_data_or_volume_is_left_out() {
    let db = TestDb::new().await;
    let rows: Vec<Row> = (2..=5).map(|i| (i64::from(i), i, "", 1, 100)).collect();
    history(&db, 2, "", &[1, 2, 3, 4], 1000, 50).await; // 4 days
    history(&db, 3, "", &[1, 2, 3, 4, 5, 6], 1000, 19).await; // 19 sold per day
    history(&db, 4, "", &[1, 2, 3, 4, 5, 6], 1000, 20).await; // exactly 20: kept
    history(&db, 5, "", &[1, 2, 3, 4, 5, 6], 0, 50).await; // reference price 0
    items_snapshot(&db, t0(), &rows).await;

    let found = candidates(&db).await;

    assert_eq!(
        found.iter().map(|c| c.item_id.0).collect::<Vec<_>>(),
        vec![4],
        "only the 20 a day item"
    );
    db.teardown().await;
}

#[tokio::test]
async fn the_window_ends_before_today_and_reaches_back_window_days() {
    let db = TestDb::new().await;
    history(&db, 1, "", &[0, 1, 2, 3, 4], 1000, 50).await; // today does not count: 4 days
    history(&db, 2, "", &[1, 2, 3, 4, 15], 1000, 50).await; // 15 days back is outside
    history(&db, 3, "", &[1, 2, 3, 4, 14], 1000, 50).await; // 14 days back is inside
    items_snapshot(&db, t0(), &[(1, 1, "", 1, 100), (2, 2, "", 1, 100), (3, 3, "", 1, 100)]).await;

    let found = candidates(&db).await;

    assert_eq!(found.iter().map(|c| (c.item_id.0, c.days)).collect::<Vec<_>>(), vec![(3, 5)]);
    db.teardown().await;
}

#[tokio::test]
async fn an_item_without_a_listing_at_the_threshold_is_left_out() {
    let db = TestDb::new().await;
    history(&db, 1, "", &[1, 2, 3, 4, 5], 1000, 50).await;
    history(&db, 2, "", &[1, 2, 3, 4, 5], 1000, 50).await;
    items_snapshot(&db, t0(), &[(1, 1, "", 5, 714), (2, 2, "", 5, 1000)]).await;

    assert!(candidates(&db).await.is_empty(), "714 is above the threshold of 713");
    db.teardown().await;
}

#[tokio::test]
async fn ended_listings_other_variants_and_other_houses_do_not_count() {
    let db = TestDb::new().await;
    history(&db, 1, "", &[1, 2, 3, 4, 5], 1000, 50).await;
    history(&db, 2, "", &[1, 2, 3, 4, 5], 1000, 50).await;
    history(&db, 3, "", &[1, 2, 3, 4, 5], 1000, 50).await;
    // Item 1: cheap listing that is gone in the next snapshot. Item 2: cheap only as another
    // variant. Item 3: cheap only in house 2. Item 4 keeps a plain listing alive.
    let kept: [Row; 3] = [(10, 2, "b:1", 1, 100), (11, 3, "", 1, 900), (12, 4, "", 1, 5)];
    let mut first = vec![(1, 1, "", 1, 100)];
    first.extend(kept);
    items_snapshot(&db, t0(), &first).await;
    items_snapshot(&db, t0() + Duration::hours(3), &kept).await;
    snapshot(&db, HouseId(2), SnapshotKind::Items, t0(), &[(1, 3, "", 1, 100)]).await;

    assert!(candidates(&db).await.is_empty(), "no active, plain, house 1 listing is cheap");
    let other_house = deal_candidates(&handle(&db), HouseId(2), &params(), today()).await.unwrap();
    assert!(other_house.is_empty(), "house 2 has no daily history");
    db.teardown().await;
}

#[tokio::test]
async fn variants_are_candidates_on_their_own_history() {
    let db = TestDb::new().await;
    history(&db, 1, "", &[1, 2, 3, 4, 5], 1000, 50).await;
    history(&db, 1, "b:1", &[1, 2, 3, 4, 5], 5000, 50).await;
    items_snapshot(&db, t0(), &[(1, 1, "", 1, 900), (2, 1, "b:1", 2, 3000)]).await;

    let found = candidates(&db).await;

    assert_eq!(found.len(), 1, "the plain variant has nothing cheap");
    assert_eq!(found[0].variant, Variant::from_stored("b:1"), "variant");
    assert_eq!(found[0].reference_price, Copper(5000), "its own reference");
    assert_eq!(found[0].cheapest, vec![(Copper(3000), 2)], "its own listings");
    db.teardown().await;
}

#[tokio::test]
async fn sold_per_day_is_rounded_down_for_the_gate_and_the_output() {
    let db = TestDb::new().await;
    // item 1: 7 sold over 2 days
    daily(&db, HOUSE, 1, "", today() - Duration::days(1), 1000, 3).await;
    daily(&db, HOUSE, 1, "", today() - Duration::days(2), 1000, 4).await;
    for (back, sold) in [(1, 25), (2, 24), (3, 25), (4, 24), (5, 25), (6, 24)] {
        daily(&db, HOUSE, 2, "", today() - Duration::days(back), 1000, sold).await; // 24.5 a day
    }
    for (back, sold) in [(1, 20), (2, 19), (3, 20), (4, 19), (5, 20), (6, 19)] {
        daily(&db, HOUSE, 3, "", today() - Duration::days(back), 1000, sold).await; // 19.5 a day
    }
    items_snapshot(&db, t0(), &[(1, 1, "", 1, 100), (2, 2, "", 10, 100), (3, 3, "", 1, 100)]).await;
    let loose = DealParams { min_days: 2, min_sold_per_day: 1, ..params() };

    let found = deal_candidates(&handle(&db), HOUSE, &loose, today()).await.unwrap();

    let sold: Vec<(i32, u32)> = found.iter().map(|c| (c.item_id.0, c.sold_per_day)).collect();
    assert_eq!(sold, vec![(1, 3), (2, 24), (3, 19)], "7 over 2 days is 3; 24.5 is 24; 19.5 is 19");
    let strict = candidates(&db).await;
    assert_eq!(
        strict.iter().map(|c| c.item_id.0).collect::<Vec<_>>(),
        vec![2],
        "19.5 a day does not pass a minimum of 20"
    );
    assert_eq!(score(&strict[0], &params()).unwrap().quantity, 4, "the cap uses 24, not 25");
    db.teardown().await;
}

/// Three equally good items: 1 a sword (class 2, subclass 7), 2 an axe (2, 8), 3 a potion (0, 1).
/// Item 4 is cheap too but has no catalogue entry.
async fn categorised(db: &TestDb) {
    seed_classes(db).await;
    seed_catalogue(
        db,
        &[
            catalogue_item(1, "Sword", "COMMON", 2, 7, 1),
            catalogue_item(2, "Axe", "COMMON", 2, 8, 1),
            catalogue_item(3, "Potion", "COMMON", 0, 1, 1),
        ],
    )
    .await;
    for item in 1..=4 {
        history(db, item, "", &[1, 2, 3, 4, 5], 1000, 50).await;
    }
    items_snapshot(
        db,
        t0(),
        &[(1, 1, "", 1, 100), (2, 2, "", 1, 100), (3, 3, "", 1, 100), (4, 4, "", 1, 100)],
    )
    .await;
}

async fn in_category(db: &TestDb, class: Option<i32>, subclass: Option<i32>) -> Vec<i32> {
    let filtered = DealParams {
        filter: DealFilter { class_id: class, subclass_id: subclass, ..DealFilter::default() },
        ..params()
    };
    let found = deal_candidates(&handle(db), HOUSE, &filtered, today()).await.unwrap();
    found.iter().map(|c| c.item_id.0).collect()
}

#[tokio::test]
async fn without_a_category_every_candidate_counts_catalogued_or_not() {
    let db = TestDb::new().await;
    categorised(&db).await;

    assert_eq!(in_category(&db, None, None).await, vec![1, 2, 3, 4]);
    db.teardown().await;
}

#[tokio::test]
async fn a_class_keeps_only_its_items() {
    let db = TestDb::new().await;
    categorised(&db).await;

    assert_eq!(in_category(&db, Some(2), None).await, vec![1, 2], "weapons");
    assert_eq!(in_category(&db, Some(0), None).await, vec![3], "consumables");
    assert!(in_category(&db, Some(9), None).await.is_empty(), "a class with no candidates");
    db.teardown().await;
}

#[tokio::test]
async fn a_subclass_narrows_the_class() {
    let db = TestDb::new().await;
    categorised(&db).await;

    assert_eq!(in_category(&db, Some(2), Some(8)).await, vec![2], "axes");
    assert!(in_category(&db, Some(0), Some(8)).await.is_empty(), "subclass 8 is not a potion's");
    db.teardown().await;
}

#[tokio::test]
async fn the_reference_is_the_median_of_the_sold_medians_not_of_the_listed_ones() {
    let db = TestDb::new().await;
    // Listed far above what sells: a listed median of 9000 every day, sold at about 1000.
    let sold = [900, 1000, 1000, 1100, 1000, 1000];
    priced_days(&db, HOUSE, 1, &sold.map(|price| (9000, Some(price)))).await;
    items_snapshot(&db, t0(), &[(1, 1, "", 2, 700), (2, 1, "", 3, 5000)]).await;

    let found = candidates(&db).await;

    assert_eq!(
        found,
        vec![DealInput { next_price: Some(Copper(5000)), ..input(1, 1000, 6, 50, &[(700, 2)]) }],
        "the sold median 1000 is the reference; against the listed 9000 the 5000 listing would \
         count as cheap"
    );
    db.teardown().await;
}

#[tokio::test]
async fn days_without_a_sold_price_are_skipped_in_the_median_but_count_as_days() {
    let db = TestDb::new().await;
    // Three days sold (800, 1000, 1200), four days listed at 100 without a sold price.
    let days = [
        (100, None),
        (5000, Some(1200)),
        (100, None),
        (5000, Some(800)),
        (100, None),
        (5000, Some(1000)),
        (100, None),
    ];
    priced_days(&db, HOUSE, 1, &days).await;
    items_snapshot(&db, t0(), &[(1, 1, "", 1, 713)]).await;

    let found = candidates(&db).await;

    assert_eq!(
        found,
        vec![input(1, 1000, 7, 50, &[(713, 1)])],
        "the median of 800, 1000 and 1200; with the unsold days read as 100 it would be 100. All \
         7 days count as days and divide the 350 sold units"
    );
    db.teardown().await;
}

#[tokio::test]
async fn an_item_without_a_sold_price_in_the_window_is_no_candidate() {
    let db = TestDb::new().await;
    priced_days(&db, HOUSE, 1, &[(1000, None); 6]).await;
    priced_days(&db, HOUSE, 2, &[(1000, Some(1000)); 6]).await;
    // A sold price outside the window does not help item 1.
    daily_prices(&db, HOUSE, 1, today() - Duration::days(15), (1000, Some(1000)), 50).await;
    daily_prices(&db, HOUSE, 1, today(), (1000, Some(1000)), 50).await;
    items_snapshot(&db, t0(), &[(1, 1, "", 1, 100), (2, 2, "", 1, 100)]).await;

    let found = candidates(&db).await;

    assert_eq!(
        found.iter().map(|c| c.item_id.0).collect::<Vec<_>>(),
        vec![2],
        "item 1 has days, volume and a cheap listing but nothing was measured as sold"
    );
    db.teardown().await;
}

#[tokio::test]
async fn the_next_price_is_the_cheapest_active_listing_above_the_threshold() {
    let db = TestDb::new().await;
    for item in 1..=3 {
        history(&db, item, "", &[1, 2, 3, 4, 5], 1000, 50).await;
    }
    // Item 1: 714 is the first price above the threshold of 713. Item 2: nothing above it.
    // Item 3: the only listing above it ends with the second snapshot.
    let kept: [Row; 5] = [
        (1, 1, "", 1, 700),
        (2, 1, "", 4, 900),
        (3, 1, "", 2, 714),
        (4, 2, "", 1, 713),
        (5, 3, "", 1, 700),
    ];
    let mut first = vec![(6, 3, "", 1, 800)];
    first.extend(kept);
    items_snapshot(&db, t0(), &first).await;
    items_snapshot(&db, t0() + Duration::hours(3), &kept).await;

    let found = candidates(&db).await;

    let next: Vec<(i32, Option<Copper>)> =
        found.iter().map(|c| (c.item_id.0, c.next_price)).collect();
    assert_eq!(
        next,
        vec![(1, Some(Copper(714))), (2, None), (3, None)],
        "714 not 900; a listing at the threshold is cheap, not next; an ended listing is gone"
    );
    db.teardown().await;
}

#[tokio::test]
async fn the_next_price_is_of_the_same_house_and_variant() {
    let db = TestDb::new().await;
    history(&db, 1, "", &[1, 2, 3, 4, 5], 1000, 50).await;
    items_snapshot(&db, t0(), &[(1, 1, "", 1, 700), (2, 1, "b:1", 1, 800), (3, 1, "", 1, 950)])
        .await;
    snapshot(&db, HouseId(2), SnapshotKind::Items, t0(), &[(1, 1, "", 1, 760)]).await;

    let found = candidates(&db).await;

    assert_eq!(found.len(), 1, "the plain variant in house 1");
    assert_eq!(
        found[0].next_price,
        Some(Copper(950)),
        "not the 760 of house 2 and not the 800 of another variant"
    );
    db.teardown().await;
}
