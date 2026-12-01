//! `GET /markets/{house_id}/deals`.

use std::sync::Arc;

use actix_web::{get, web};
use rauction_domain::views::ItemLabel;
use rauction_domain::{Deal, HouseId, ItemId, rank, score};
use rauction_persistence::read::{deal_candidates, item_labels, newest_ok_scan};

use super::HOUSE_ID;
use crate::deal_cache::DealKey;
use crate::dto::DealDto;
use crate::error::{ApiError, ErrorEnvelope};
use crate::query::{Checked, DealsQuery};
use crate::response::{ApiResponse, envelope, meta};
use crate::state::AppState;

envelope!(
    /// Envelope of the suggested buys.
    pub DealListBody, list DealDto
);

/// Suggested buys of a market, most profitable first.
///
/// An item (and variant) is suggested when it has at least `min_days` complete UTC days of
/// history within the last `window_days` and an estimated `min_sold_per_day` or more, and an
/// active listing at or below its reference price (the median of the daily medians) minus
/// `min_discount_bps`. The quantity is the cheap units, capped at `max_share_bps` of the
/// estimated sold per day; the expected profit is the quantity times the reference price
/// minus the auction house cut minus the buy price, and only positive profits are listed.
/// Sold figures are estimates, so the profit is too. Thresholds not given default to the
/// server's `DEALS_*` settings. The result is cached per market and parameters until the
/// market's newest scan changes or 5 minutes pass. Early on the list is empty: it needs
/// days of history.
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
) -> Result<ApiResponse<Vec<DealDto>>, ApiError> {
    let house = HouseId(path.into_inner());
    let params = request.params(&state.deals)?;
    state.require_market(house).await?;
    let now = state.now();
    let scan = newest_ok_scan(&state.db, house).await?;
    let key = DealKey::new(house, &params);
    let ranked = if let Some(hit) = state.deal_cache.lookup(&key, scan, now) {
        hit
    } else {
        let inputs = deal_candidates(&state.db, house, &params, state.today()).await?;
        let scored = rank(inputs.iter().filter_map(|input| score(input, &params)).collect());
        let ranked = Arc::new(scored);
        state.deal_cache.store(key, scan, now, Arc::clone(&ranked));
        ranked
    };
    let total = i64::try_from(ranked.len()).unwrap_or(i64::MAX);
    let page = request.page;
    let shown = window(&ranked, page.offset(), page.limit());
    let ids: Vec<ItemId> = shown.iter().map(|d| d.item_id).collect();
    let labels = item_labels(&state.db, &ids).await?;
    let rows = shown.iter().map(|deal| DealDto::new(deal, label_of(&labels, deal))).collect();
    Ok(ApiResponse::page(rows, meta(page, total)))
}

/// The rows from `offset` on, at most `limit`.
fn window(rows: &[Deal], offset: i64, limit: i64) -> &[Deal] {
    let start = usize::try_from(offset).unwrap_or(usize::MAX).min(rows.len());
    let end = start.saturating_add(usize::try_from(limit).unwrap_or(usize::MAX)).min(rows.len());
    rows.get(start..end).unwrap_or_default()
}

fn label_of<'a>(labels: &'a [ItemLabel], deal: &Deal) -> Option<&'a ItemLabel> {
    labels.iter().find(|l| l.item_id == deal.item_id)
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(list_deals);
}
