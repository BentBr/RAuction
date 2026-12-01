//! The sold estimate per day of items and variants: units sold over the
//! complete days of the window, divided by the days on which the house has any
//! data (not the days the item itself was listed), rounded down.

use std::collections::HashMap;

use rauction_domain::HouseId;
use time::Date;

use super::window::complete_days;
use crate::error::PersistenceError;
use crate::pool::Db;

/// Days the estimate looks back.
const WINDOW_DAYS: u16 = 14;

/// The estimate per key: an `(item, variant)` pair when loaded per variant,
/// an `(item, "")` pair per item otherwise.
#[derive(Debug, Default)]
pub(super) struct SoldPerDay {
    per_key: HashMap<(i32, String), i64>,
}

impl SoldPerDay {
    /// One variant of one item (loaded per variant); 0 without data.
    pub(super) fn of_variant(&self, item: i32, variant: &str) -> i64 {
        self.per_key.get(&(item, variant.to_owned())).copied().unwrap_or(0)
    }

    /// One item (loaded per item); 0 without data.
    pub(super) fn of_item(&self, item: i32) -> i64 {
        self.of_variant(item, "")
    }

    /// Every `(item, per day)` of an estimate loaded per item, for ranking.
    pub(super) fn per_item(&self) -> Vec<(i32, i64)> {
        self.per_key.iter().map(|((item, _), per_day)| (*item, *per_day)).collect()
    }
}

/// Load the estimate for `items`, or for every item of `house` when `None`,
/// over the 14 complete days before `today` (a UTC date).
///
/// Per variant when `by_variant`, else per item: the sold units (an item's over
/// all its variants) divided by the number of those days on which the house has
/// any `item_daily` row, rounded down once, so an item listed on 2 of 14 days
/// that sold 10 units is 0 a day, not 5. A house without a complete day has no
/// entries.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub(super) async fn load(
    db: &Db,
    house: HouseId,
    today: Date,
    items: Option<&[i32]>,
    by_variant: bool,
) -> Result<SoldPerDay, PersistenceError> {
    let (from, to) = complete_days(today, WINDOW_DAYS);
    let rows = sqlx::query!(
        "SELECT item_id, CASE WHEN $5::bool THEN variant ELSE '' END AS \"variant!\", \
                floor(sum(sold_qty)::numeric / (SELECT count(*) FROM generate_series($2::date, $3::date - 1, \
                                                     interval '1 day') AS d(day) \
                                          WHERE EXISTS (SELECT 1 FROM item_daily h \
                                                        WHERE h.house_id = $1 \
                                                          AND h.day = d.day::date)))::int8 \
                    AS \"per_day!\" \
         FROM item_daily \
         WHERE house_id = $1 AND day >= $2 AND day < $3 \
           AND ($4::int4[] IS NULL OR item_id = ANY($4)) \
         GROUP BY item_id, 2",
        house.0,
        from,
        to,
        items,
        by_variant,
    )
    .fetch_all(&**db)
    .await?;
    let per_key = rows.into_iter().map(|r| ((r.item_id, r.variant), r.per_day)).collect();
    Ok(SoldPerDay { per_key })
}
