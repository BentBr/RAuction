//! `GET /markets`.

use actix_web::{get, web};
use rauction_persistence::read::markets_overview;

use crate::dto::MarketDto;
use crate::error::{ApiError, ErrorEnvelope};
use crate::query::{Checked, PageQuery};
use crate::response::{ApiResponse, envelope, paged};
use crate::state::AppState;

envelope!(
    /// Envelope of the market list.
    pub MarketListBody, list MarketDto
);

/// The auction houses of this installation's ruleset, with their scan state.
///
/// Per market: the listing counts of the newest stored scan of each kind (items and
/// commodities) and when each kind was last checked and last modified at the source.
/// `empty` is true for a market with no listings; clients usually hide those. Ordered by
/// house ID.
#[utoipa::path(
    get,
    path = "/api/v1/markets",
    tag = "markets",
    params(PageQuery),
    responses(
        (status = 200, description = "One page of markets", body = MarketListBody),
        (status = 400, description = "A paging value is out of range", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope),
        (status = 503, description = "The database cannot be reached or answered too slowly", body = ErrorEnvelope),
    )
)]
#[get("/markets")]
pub async fn list_markets(
    state: web::Data<AppState>,
    Checked(page): Checked<PageQuery>,
) -> Result<ApiResponse<Vec<MarketDto>>, ApiError> {
    let markets = markets_overview(&state.db).await?;
    let timing = state.scan_timing();
    Ok(paged(markets.into_iter().map(|m| MarketDto::new(m, timing)).collect(), page))
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(list_markets);
}
