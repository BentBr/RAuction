//! The sold estimate per day of items and variants: units sold over the last
//! days that have data, divided by those days.

use std::collections::HashMap;

use rauction_domain::HouseId;
use time::Date;

use crate::error::PersistenceError;
use crate::pool::Db;

/// Days the estimate looks back, `today` included.
const WINDOW_DAYS: i32 = 14;

/// Estimated units sold per day for each variant of the given items (every
/// item of the house when `items` is `None`), rounded down per variant.
/// Variants without sales in the window report 0 or are absent.
#[derive(Debug, Default)]
pub(super) struct SoldPerDay {
    per_variant: HashMap<(i32, String), i64>,
}

impl SoldPerDay {
    /// One variant of one item.
    pub(super) fn of_variant(&self, item: i32, variant: &str) -> i64 {
        self.per_variant.get(&(item, variant.to_owned())).copied().unwrap_or(0)
    }

    /// An item: the sum over its variants.
    pub(super) fn of_item(&self, item: i32) -> i64 {
        self.per_variant
            .iter()
            .filter(|((id, _), _)| *id == item)
            .fold(0_i64, |sum, (_, per_day)| sum.saturating_add(*per_day))
    }

    /// Every item that sold, with its per day total, for ranking.
    pub(super) fn per_item(&self) -> Vec<(i32, i64)> {
        let mut totals: HashMap<i32, i64> = HashMap::new();
        for ((item, _), per_day) in &self.per_variant {
            let total = totals.entry(*item).or_insert(0);
            *total = total.saturating_add(*per_day);
        }
        totals.into_iter().collect()
    }
}

/// Load the estimate for `items`, or for every item of `house` when `None`.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub(super) async fn load(
    db: &Db,
    house: HouseId,
    today: Date,
    items: Option<&[i32]>,
) -> Result<SoldPerDay, PersistenceError> {
    let rows = sqlx::query!(
        "SELECT item_id, variant, (sum(sold_qty) / count(*))::int8 AS \"per_day!\" \
         FROM item_daily \
         WHERE house_id = $1 AND day > $2::date - $3::int4 AND day <= $2::date \
           AND ($4::int4[] IS NULL OR item_id = ANY($4)) \
         GROUP BY item_id, variant",
        house.0,
        today,
        WINDOW_DAYS,
        items,
    )
    .fetch_all(&**db)
    .await?;
    let per_variant = rows.into_iter().map(|r| ((r.item_id, r.variant), r.per_day)).collect();
    Ok(SoldPerDay { per_variant })
}
