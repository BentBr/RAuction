//! `GET /markets/{house_id}/items/{item_id}/sales`.

use actix_web::{get, web};
use rauction_domain::{HouseId, ItemId};
use rauction_persistence::read::sales as read_sales;

use super::HOUSE_ID;
use crate::dto::SalesPointDto;
use crate::error::{ApiError, ErrorEnvelope};
use crate::query::{Checked, HistoryQuery};
use crate::response::{ApiResponse, envelope};
use crate::state::AppState;

envelope!(
    /// Envelope of the sales history.
    pub SalesBody, Vec<SalesPointDto>
);

/// The estimated sales of one item and variant, oldest point first.
///
/// The ranges are those of the price history and cover the same time. `day` (24 hours) and
/// `week` (7 days) give one point per scan in which the item and variant was listed or had an
/// estimated sale: `estimated_sold` is the units sold in that scan, 0 when it was listed and
/// nothing sold. A scan in which it sold out and is no longer listed has a point here and none
/// in the price history; a scan that has both carries the same `at` in both. `all` gives one
/// point per UTC day at midnight for every stored day, so it reaches back no further than the
/// daily retention (`RETENTION_ITEM_DAILY_DAYS`, 400 days by default); the current day is
/// still growing. Sales are estimated, not observed. The series is bounded by its range and is
/// not paged; a known item with no points gives an empty list, an unknown item is 404.
#[utoipa::path(
    get,
    path = "/api/v1/markets/{house_id}/items/{item_id}/sales",
    tag = "items",
    params(
        ("house_id" = i32, Path, description = HOUSE_ID),
        ("item_id" = i32, Path, description = "Blizzard item ID."),
        HistoryQuery,
    ),
    responses(
        (status = 200, description = "The points of the range", body = SalesBody),
        (status = 400, description = "A parameter is malformed", body = ErrorEnvelope),
        (status = 404, description = "Unknown market or item", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope),
        (status = 503, description = "The database cannot be reached or answered too slowly", body = ErrorEnvelope),
    )
)]
#[get("/markets/{house_id}/items/{item_id}/sales")]
pub async fn item_sales(
    state: web::Data<AppState>,
    path: web::Path<(i32, i32)>,
    Checked(request): Checked<HistoryQuery>,
) -> Result<ApiResponse<Vec<SalesPointDto>>, ApiError> {
    let (house, item) = path.into_inner();
    let house = HouseId(house);
    state.require_market(house).await?;
    state.require_item(house, ItemId(item)).await?;
    let points =
        read_sales(&state.db, house, ItemId(item), &request.variant, request.range, state.now())
            .await?;
    Ok(ApiResponse::ok(points.into_iter().map(SalesPointDto::from).collect()))
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(item_sales);
}
