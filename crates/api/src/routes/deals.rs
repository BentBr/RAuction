//! `GET /markets/{house_id}/deals`.

use std::sync::Arc;

use actix_web::{get, web};
use rauction_domain::views::ItemLabel;
use rauction_domain::{Deal, DealParams, HouseId, ItemId, rank, score};
use rauction_persistence::read::{deal_candidates, item_labels, newest_ok_scan};

use super::HOUSE_ID;
use crate::deal_cache::DealKey;
use crate::dto::{DealDto, DealSettingsDto};
use crate::error::{ApiError, ErrorEnvelope};
use crate::query::{Checked, DealsQuery};
use crate::response::{SettingsResponse, envelope, meta};
use crate::state::AppState;

envelope!(
    /// Envelope of the suggested buys: the rows, the paging block and the thresholds used.
    pub DealListBody, list DealDto, settings DealSettingsDto
);

/// Suggested buys of a market, most profitable first.
///
/// An item (and variant) is suggested when it has at least `min_days` complete UTC days of
/// history within the last `window_days` and an estimated `min_sold_per_day` or more, and an
/// active listing at or below its reference price after the auction house cut minus
/// `min_discount_bps` (the discount is measured against what a seller receives). The reference
/// price is the usual price of what actually sold: the median, over the days of the window,
/// of the day's median estimated sold unit price; listed prices never enter it and an item
/// without an estimated sale in the window is not suggested. The quantity is the cheap units,
/// capped at `max_share_bps` of the estimated sold per day. The suggested price is what to
/// list the bought units for: the reference price, capped one copper below the cheapest
/// listing priced above `buy_up_to` (units a cap left at `buy_up_to` itself do not count). The expected profit is the quantity times the suggested price
/// minus the auction house cut (`net_price`) minus the buy price; only positive profits and suggested
/// prices above `buy_up_to` are listed. The
/// cut is the server's `AH_CUT_NEUTRAL_BPS` (15 % by default) for a neutral (Blackwater)
/// house and `AH_CUT_BPS` (5 %) for every other market; it is taken per unit and rounded down
/// to the copper. `cut` is what the house keeps of the whole quantity and `discount_bps` how
/// far `buy_up_to` is below the usual price after the cut. `deposit` is what posting the
/// whole quantity as one auction costs up front: the server's `AH_DEPOSIT_BPS` (20 % by
/// default, an 8 hour auction) or `AH_DEPOSIT_NEUTRAL_BPS` (100 %) of what a vendor pays for
/// the units, at least 1 copper, `null` while the item's vendor price is not known. It comes
/// back when the auction sells and is lost when it expires or is cancelled, so it is not
/// subtracted from the profit. The fee rates are measured from player data, not published by
/// Blizzard.
/// Sold figures are estimates, so the profit is too. Thresholds not given default to the
/// server's `DEALS_*` settings; the `settings` object next to `data` and `meta` has the five
/// thresholds actually used (`applied`) and the server `defaults` (the auction house cut is
/// not a request setting and not part of it, nor is the deposit rate). The candidates are cached per market and the parameters of their query until the
/// market's newest scan changes or 5 minutes pass. Early on the list is empty: it needs
/// days of history.
///
/// Optional filters narrow the list before ranking and paging, so `meta.total` counts the
/// filtered deals, and `settings.applied` echoes them (`null` when not given): `class` and
/// `subclass` (only with `class`) keep the items of that category, `max_sold_per_day` (not below
/// the minimum in effect) the items selling at most that, `price_min` and `price_max` the
/// deals whose `buy_up_to` is within the bounds (the price actually paid, after the cost cap). `max_cost` is the most one deal may cost: a
/// deal that costs more keeps the cheapest units that fit (cost and profit are those of the
/// reduced quantity and `capped_by_cost` is `true`); a deal of which not even one unit fits the budget is left out.
/// `item_id` keeps only the deals of that item (every variant of it; an empty list when it has
/// none) and is not part of `settings`.
#[utoipa::path(
    get,
    path = "/api/v1/markets/{house_id}/deals",
    tag = "deals",
    params(("house_id" = i32, Path, description = HOUSE_ID), DealsQuery),
    responses(
        (status = 200, description = "One page of suggested buys", body = DealListBody),
        (status = 400, description = "A parameter is malformed or out of range", body = ErrorEnvelope),
        (status = 404, description = "Unknown market", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope),
        (status = 503, description = "The database cannot be reached or answered too slowly", body = ErrorEnvelope),
    )
)]
#[get("/markets/{house_id}/deals")]
pub async fn list_deals(
    state: web::Data<AppState>,
    path: web::Path<i32>,
    Checked(request): Checked<DealsQuery>,
) -> Result<SettingsResponse<DealDto, DealSettingsDto>, ApiError> {
    let house = HouseId(path.into_inner());
    let faction = state.require_market(house).await?;
    let params = request.params(&state.deals, faction)?;
    let ranked = ranked(&state, house, &params).await?;
    let page = request.page;
    let shown = window(&ranked, page.offset(), page.limit());
    let labels = labels_of(&state, shown.iter().map(|d| d.item_id)).await?;
    let rows = shown.iter().map(|deal| DealDto::new(deal, label_of(&labels, deal))).collect();
    Ok(SettingsResponse {
        data: rows,
        meta: meta(page, total_of(&ranked)),
        settings: DealSettingsDto::new(&params, &state.deals),
    })
}

/// The scored and ranked suggested buys of `house` for `params`. The candidates come from the
/// per-market cache until the market's newest scan changes or the entry expires; they are
/// scored, filtered and ranked per request.
///
/// # Errors
/// [`ApiError::Storage`] or unavailable on a database failure.
pub(super) async fn ranked(
    state: &AppState,
    house: HouseId,
    params: &DealParams,
) -> Result<Arc<Vec<Deal>>, ApiError> {
    let now = state.now();
    let scan = newest_ok_scan(&state.db, house).await?;
    let today = state.today();
    let key = DealKey::new(house, today, params);
    let candidates = state
        .deal_cache
        .get_or_compute(key, scan, now, || async {
            Ok::<_, ApiError>(deal_candidates(&state.db, house, params, today).await?)
        })
        .await?;
    Ok(Arc::new(rank(candidates.iter().filter_map(|input| score(input, params)).collect())))
}

/// The number of rows as the paging block's total.
pub(super) fn total_of<T>(rows: &[T]) -> i64 {
    i64::try_from(rows.len()).unwrap_or(i64::MAX)
}

/// The catalogue labels of `items`.
pub(super) async fn labels_of(
    state: &AppState,
    items: impl Iterator<Item = ItemId>,
) -> Result<Vec<ItemLabel>, ApiError> {
    let ids: Vec<ItemId> = items.collect();
    Ok(item_labels(&state.db, &ids).await?)
}

/// The rows from `offset` on, at most `limit`.
pub(super) fn window<T>(rows: &[T], offset: i64, limit: i64) -> &[T] {
    let start = usize::try_from(offset).unwrap_or(usize::MAX).min(rows.len());
    let end = start.saturating_add(usize::try_from(limit).unwrap_or(usize::MAX)).min(rows.len());
    rows.get(start..end).unwrap_or_default()
}

pub(super) fn label_of<'a>(labels: &'a [ItemLabel], deal: &Deal) -> Option<&'a ItemLabel> {
    labels.iter().find(|l| l.item_id == deal.item_id)
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(list_deals);
}
