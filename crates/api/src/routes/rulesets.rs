//! `GET /rulesets`, `GET /rulesets/{key}/items` and `GET /rulesets/{key}/items/{item_id}`.

use actix_web::{get, web};
use rauction_domain::views::{PerFaction, RulesetItemQuery};
use rauction_domain::{Faction, ItemId};
use rauction_persistence::read::{list_ruleset_items, ruleset_item, rulesets};

use crate::dto::{RulesetDto, RulesetItemDetailDto, RulesetItemDto};
use crate::error::{ApiError, ErrorEnvelope};
use crate::fee_rates::fee_rates;
use crate::query::{Checked, PageQuery, RulesetItemsQuery};
use crate::response::{ApiResponse, envelope, meta, paged};
use crate::state::AppState;

/// Description of the `key` path parameter.
pub(super) const RULESET_KEY: &str = "Key of the ruleset (see `/rulesets`), such as `pvp`.";

envelope!(
    /// Envelope of the ruleset list.
    pub RulesetListBody, list RulesetDto
);
envelope!(
    /// Envelope of the ruleset item list.
    pub RulesetItemListBody, list RulesetItemDto
);
envelope!(
    /// Envelope of one ruleset item.
    pub RulesetItemDetailBody, RulesetItemDetailDto
);

/// The game rulesets with their three auction houses each.
///
/// Blizzard's fifteen numbered auction houses are five game rulesets with one Alliance, one
/// Horde and one neutral (Blackwater) house each. Users pick a ruleset; the item and deal
/// routes of a ruleset compare its three factions. Every ruleset the scanner has stored is
/// listed: the configuration only names and orders them (configured rulesets first in configuration
/// order, then the others by key, shown by their key). Per market: the listing counts
/// of the newest stored scan of each kind and when each kind was last checked and last
/// modified at the source; `empty` is true for a market with no listings.
#[utoipa::path(
    get,
    path = "/api/v1/rulesets",
    tag = "rulesets",
    params(PageQuery),
    responses(
        (status = 200, description = "One page of rulesets", body = RulesetListBody),
        (status = 400, description = "A paging value is out of range", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope),
        (status = 503, description = "The database cannot be reached or answered too slowly", body = ErrorEnvelope),
    )
)]
#[get("/rulesets")]
pub async fn list_rulesets(
    state: web::Data<AppState>,
    Checked(page): Checked<PageQuery>,
) -> Result<ApiResponse<Vec<RulesetDto>>, ApiError> {
    let mut stored = rulesets(&state.db).await?;
    // The database says which rulesets exist; the configuration orders them (configured keys in
    // configuration order, then the others by key) and gives them their display names.
    stored.sort_by_key(|row| state.ruleset_position(&row.key));
    let timing = state.scan_timing();
    let rows = stored
        .into_iter()
        .map(|row| RulesetDto::new(state.ruleset_name(&row.key), row, timing))
        .collect();
    Ok(paged(rows, page))
}

/// The items of a ruleset, one row per item with the figures of all three factions.
///
/// Each row carries the catalogue fields and three objects, `alliance`, `horde` and
/// `neutral`, always present: the faction's house, the lowest price over all variants of the
/// item listed there (`null` when it is not listed), the units listed over all variants (0
/// when not listed) and the estimated sold per day of that house (the last 14 complete UTC
/// days, floored once, 0 without data; estimated, not observed). Each faction object is the
/// row the market's own item list would show for the item. `lowest_price` is the lowest of
/// the three prices and `spread` the highest minus the lowest over the factions that list the
/// item (`null` when fewer than two do): the price difference between factions in copper.
/// The price filters apply to `lowest_price`; `listed_only` (default) means listed by at least
/// one faction. The optional `factions` parameter (comma-separated `alliance`, `horde`,
/// `neutral`; default all three) selects the factions that count for everything derived
/// across factions: `lowest_price`, `spread` (`null` unless two selected factions list the
/// item), `listed_only`, the price filters and the `price`, `quantity`, `sold_per_day` and
/// `spread` sorts. The three faction objects stay present with their real figures so the
/// client decides which columns to show. A sort on the price of a faction that is not
/// selected is a 400. `sort=spread` and `sort=price_alliance|price_horde|price_neutral` sort by
/// those figures, missing values last in either direction; `sort=sold_per_day` uses the sum
/// of the selected factions' estimates (the slowest sort). Items without a catalogue name are
/// called `Item #<id>`. Listings and history stay per market: ask the faction's house.
#[utoipa::path(
    get,
    path = "/api/v1/rulesets/{key}/items",
    tag = "rulesets",
    params(("key" = String, Path, description = RULESET_KEY), RulesetItemsQuery),
    responses(
        (status = 200, description = "One page of items", body = RulesetItemListBody),
        (status = 400, description = "A parameter is malformed or out of range", body = ErrorEnvelope),
        (status = 404, description = "Unknown ruleset", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope),
        (status = 503, description = "The database cannot be reached or answered too slowly", body = ErrorEnvelope),
    )
)]
#[get("/rulesets/{key}/items")]
pub async fn list_items(
    state: web::Data<AppState>,
    path: web::Path<String>,
    Checked(request): Checked<RulesetItemsQuery>,
) -> Result<ApiResponse<Vec<RulesetItemDto>>, ApiError> {
    let key = path.into_inner();
    let houses = state.require_ruleset(&key).await?;
    let query = RulesetItemQuery {
        filter: request.filter,
        factions: request.factions,
        sort: request.sort,
        desc: request.desc,
    };
    let (rows, total) =
        list_ruleset_items(&state.db, &houses, &query, request.page, state.today()).await?;
    Ok(ApiResponse::page(
        rows.into_iter().map(RulesetItemDto::from).collect(),
        meta(request.page, total),
    ))
}

/// One item of a ruleset with its three factions and their variants.
///
/// The same fields as an item list row, and per faction also the variants listed in that
/// faction's house, cheapest first, each with its own lowest price, quantity and estimated
/// sold per day. An item that is in the catalogue but listed by nobody has no price and one
/// priceless variant per faction. An item is known when any of the ruleset's houses has a
/// catalogue row, a listing or a daily row for it.
///
/// Each faction also has `fees`: the auction house fees of selling one unit there at that
/// faction's `min_price`. `cut_bps` is the share of the sale price the house keeps
/// (`AH_CUT_BPS`, 5 % by default, for Alliance and Horde; `AH_CUT_NEUTRAL_BPS`, 15 %, for the
/// neutral house), `cut` that share of `min_price` rounded down to the copper and `net_price`
/// what the seller receives (`min_price` minus `cut`); both are `null` when the faction does
/// not list the item. `deposit_bps` is the share of the item's vendor price paid when posting
/// (`AH_DEPOSIT_BPS`, 20 % by default, or `AH_DEPOSIT_NEUTRAL_BPS`, 100 %: an 8 hour auction)
/// and `deposit` that share for one unit, rounded down, at least 1 copper (also for an item
/// vendors do not buy); it is returned when the auction sells and lost when it expires or is
/// cancelled, and `null` while the item's vendor price is not known (no tooltip stored yet).
/// The rates are measured from player data, not published by Blizzard.
#[utoipa::path(
    get,
    path = "/api/v1/rulesets/{key}/items/{item_id}",
    tag = "rulesets",
    params(
        ("key" = String, Path, description = RULESET_KEY),
        ("item_id" = i32, Path, description = "Blizzard item ID."),
    ),
    responses(
        (status = 200, description = "The item with its factions", body = RulesetItemDetailBody),
        (status = 400, description = "A path value is malformed", body = ErrorEnvelope),
        (status = 404, description = "Unknown ruleset or item", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope),
        (status = 503, description = "The database cannot be reached or answered too slowly", body = ErrorEnvelope),
    )
)]
#[get("/rulesets/{key}/items/{item_id}")]
pub async fn item_detail(
    state: web::Data<AppState>,
    path: web::Path<(String, i32)>,
) -> Result<ApiResponse<RulesetItemDetailDto>, ApiError> {
    let (key, item) = path.into_inner();
    state.require_ruleset(&key).await?;
    let rates = PerFaction {
        alliance: fee_rates(&state.deals, Some(Faction::Alliance))?,
        horde: fee_rates(&state.deals, Some(Faction::Horde))?,
        neutral: fee_rates(&state.deals, Some(Faction::Neutral))?,
    };
    ruleset_item(&state.db, &key, ItemId(item), state.today())
        .await?
        .map(|detail| ApiResponse::ok(RulesetItemDetailDto::new(detail, &rates)))
        .ok_or(ApiError::NotFound("item"))
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(list_rulesets).service(list_items).service(item_detail);
}
