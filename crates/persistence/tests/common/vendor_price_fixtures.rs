//! Stored tooltips with a vendor sell price, for the fee tests.
#![expect(
    clippy::unwrap_used,
    unreachable_pub,
    reason = "test helpers outside #[test] fns: unwrap is the assertion; pub items sit in a private test module"
)]

use rauction_domain::{Copper, ItemId, Tooltip, TooltipSource};
use rauction_persistence::tooltips::upsert_tooltip;
use time::macros::datetime;

use crate::common::TestDb;

/// Store a tooltip for the catalogue item `item` whose sell price is `sell_price` (`None`: the
/// tooltip has none, so vendors do not buy the item).
pub async fn tooltip_with_sell_price(db: &TestDb, item: i32, sell_price: Option<i64>) {
    let mut tip = Tooltip::empty(TooltipSource::Forever);
    tip.sell_price = sell_price.map(Copper);
    upsert_tooltip(&db.pool, ItemId(item), Some(&tip), datetime!(2026-11-30 10:00 UTC))
        .await
        .unwrap();
}
