//! `GET /markets/{house_id}/items/{item_id}/history`.

use actix_web::{get, web};
use rauction_domain::{HouseId, ItemId};
use rauction_persistence::read::history as read_history;

use super::HOUSE_ID;
use crate::dto::HistoryPointDto;
use crate::error::{ApiError, ErrorEnvelope};
use crate::query::{Checked, HistoryQuery};
use crate::response::{ApiResponse, envelope};
use crate::state::AppState;

envelope!(
    /// Envelope of the price history.
    pub HistoryBody, Vec<HistoryPointDto>
);

/// The price history of one item and variant, oldest point first.
///
/// `day` (24 hours) and `week` give one point per scan; `month` (30 days), `quarter`
/// (90 days) and `all` give one point per UTC day at midnight; `all` is every stored day, so it
/// reaches back no further than the daily retention (`RETENTION_ITEM_DAILY_DAYS`, 400 days by default). Only daily points carry
/// `estimated_sold` (the estimated units sold that day); it is an estimate. The series is
/// bounded by its range and is not paged; a known item with no points gives an empty list,
/// an unknown item is 404.
#[utoipa::path(
    get,
    path = "/api/v1/markets/{house_id}/items/{item_id}/history",
    tag = "items",
    params(
        ("house_id" = i32, Path, description = HOUSE_ID),
        ("item_id" = i32, Path, description = "Blizzard item ID."),
        HistoryQuery,
    ),
    responses(
        (status = 200, description = "The points of the range", body = HistoryBody),
        (status = 400, description = "A parameter is malformed", body = ErrorEnvelope),
        (status = 404, description = "Unknown market or item", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope),
        (status = 503, description = "The database cannot be reached or answered too slowly", body = ErrorEnvelope),
    )
)]
#[get("/markets/{house_id}/items/{item_id}/history")]
pub async fn item_history(
    state: web::Data<AppState>,
    path: web::Path<(i32, i32)>,
    Checked(request): Checked<HistoryQuery>,
) -> Result<ApiResponse<Vec<HistoryPointDto>>, ApiError> {
    let (house, item) = path.into_inner();
    let house = HouseId(house);
    state.require_market(house).await?;
    state.require_item(house, ItemId(item)).await?;
    let points =
        read_history(&state.db, house, ItemId(item), &request.variant, request.range, state.now())
            .await?;
    Ok(ApiResponse::ok(points.into_iter().map(HistoryPointDto::from).collect()))
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(item_history);
}
