//! `GET /markets/{house_id}/scans`.

use actix_web::{get, web};
use rauction_domain::HouseId;
use rauction_persistence::read::scan_log;

use super::HOUSE_ID;
use crate::dto::ScanDto;
use crate::error::{ApiError, ErrorEnvelope};
use crate::query::{Checked, PageQuery};
use crate::response::{ApiResponse, envelope, meta};
use crate::state::AppState;

envelope!(
    /// Envelope of the scan log.
    pub ScanListBody, list ScanDto
);

/// The scan log of a market: every stored scan of either kind and any status, newest first.
#[utoipa::path(
    get,
    path = "/api/v1/markets/{house_id}/scans",
    tag = "markets",
    params(("house_id" = i32, Path, description = HOUSE_ID), PageQuery),
    responses(
        (status = 200, description = "One page of scans", body = ScanListBody),
        (status = 400, description = "A parameter is out of range", body = ErrorEnvelope),
        (status = 404, description = "Unknown market", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope),
        (status = 503, description = "The database cannot be reached or answered too slowly", body = ErrorEnvelope),
    )
)]
#[get("/markets/{house_id}/scans")]
pub async fn list_scans(
    state: web::Data<AppState>,
    path: web::Path<i32>,
    Checked(page): Checked<PageQuery>,
) -> Result<ApiResponse<Vec<ScanDto>>, ApiError> {
    let house = HouseId(path.into_inner());
    state.require_market(house).await?;
    let (rows, total) = scan_log(&state.db, house, page).await?;
    Ok(ApiResponse::page(rows.into_iter().map(ScanDto::from).collect(), meta(page, total)))
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(list_scans);
}
