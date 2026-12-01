//! Phase 3: stage the snapshot's listings in the `scan_listing` temp table.

use std::collections::HashMap;

use rauction_domain::{AuctionId, Listing};
use sqlx::PgConnection;

use crate::error::PersistenceError;

/// Rows per `UNNEST` insert.
const CHUNK: usize = 10_000;

const CREATE: &str = "\
CREATE TEMP TABLE scan_listing (
    auction_id bigint  PRIMARY KEY,
    item_id    integer NOT NULL,
    variant    text    NOT NULL,
    quantity   integer NOT NULL,
    unit_price bigint  NOT NULL,
    bid        bigint,
    time_left  text    NOT NULL
) ON COMMIT DROP";

const INSERT: &str = "\
INSERT INTO scan_listing (auction_id, item_id, variant, quantity, unit_price, bid, time_left)
SELECT * FROM UNNEST($1::int8[], $2::int4[], $3::text[], $4::int4[], $5::int8[], $6::int8[], $7::text[])";

/// One auction ID can only be staged once. When a snapshot repeats an ID the
/// last occurrence wins; the result is ordered by auction ID.
#[must_use]
pub(crate) fn dedupe(listings: &[Listing]) -> Vec<&Listing> {
    let mut by_id: HashMap<AuctionId, &Listing> = HashMap::with_capacity(listings.len());
    for listing in listings {
        by_id.insert(listing.auction_id, listing);
    }
    let mut unique: Vec<&Listing> = by_id.into_values().collect();
    unique.sort_unstable_by_key(|l| l.auction_id);
    unique
}

/// Column-wise copy of a chunk, in the shape `UNNEST` wants.
#[derive(Default)]
struct Columns<'a> {
    ids: Vec<i64>,
    items: Vec<i32>,
    variants: Vec<&'a str>,
    quantities: Vec<i32>,
    prices: Vec<i64>,
    bids: Vec<Option<i64>>,
    time_lefts: Vec<&'static str>,
}

impl<'a> Columns<'a> {
    fn of(chunk: &[&'a Listing]) -> Result<Self, PersistenceError> {
        let mut cols = Self::default();
        for l in chunk {
            cols.ids.push(l.auction_id.0);
            cols.items.push(l.item_id.0);
            cols.variants.push(l.variant.as_str());
            cols.quantities.push(
                i32::try_from(l.quantity).map_err(|_| PersistenceError::OutOfRange("quantity"))?,
            );
            cols.prices.push(l.unit_price.0);
            cols.bids.push(l.bid.map(|b| b.0));
            cols.time_lefts.push(l.time_left.as_str());
        }
        Ok(cols)
    }
}

/// A larger `work_mem` for the rest of the snapshot's transaction only (`SET LOCAL`), so the
/// per-item sorts of the statistics (medians) and the joins against the staged listings stay in
/// memory instead of spilling to temporary files, and no later user of the connection inherits it.
///
/// The commit stays synchronous on purpose: the scanner keeps each endpoint's newest stored
/// publication in memory and asks Blizzard with `If-Modified-Since` for it. A commit lost in a
/// crash of Postgres alone (the scanner keeps running) would be answered 304 at the next check
/// and that publication never stored.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub(crate) async fn tune_session(conn: &mut PgConnection) -> Result<(), PersistenceError> {
    sqlx::query!("SET LOCAL work_mem = '64MB'").execute(&mut *conn).await?;
    Ok(())
}

/// Create the temp table and fill it with `unique` (see [`dedupe`]).
///
/// # Errors
/// [`PersistenceError::OutOfRange`] for a quantity that does not fit the
/// column, [`PersistenceError::Sqlx`] on database failure.
pub(crate) async fn load(
    conn: &mut PgConnection,
    unique: &[&Listing],
) -> Result<(), PersistenceError> {
    sqlx::query(CREATE).execute(&mut *conn).await?;
    for chunk in unique.chunks(CHUNK) {
        let cols = Columns::of(chunk)?;
        sqlx::query(INSERT)
            .bind(&cols.ids)
            .bind(&cols.items)
            .bind(&cols.variants)
            .bind(&cols.quantities)
            .bind(&cols.prices)
            .bind(&cols.bids)
            .bind(&cols.time_lefts)
            .execute(&mut *conn)
            .await?;
    }
    // Temp tables are never auto-analyzed; the joins below need real statistics.
    sqlx::query("ANALYZE scan_listing").execute(&mut *conn).await?;
    Ok(())
}
