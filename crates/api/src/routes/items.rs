//! `GET /markets/{house_id}/items` and `GET /markets/{house_id}/items/{item_id}`.

use actix_web::{get, web};
use rauction_domain::{HouseId, ItemId};
use rauction_persistence::read::{item_row, item_variants, list_items};

use super::HOUSE_ID;
use crate::dto::{ItemDetailDto, ItemDto};
use crate::error::{ApiError, ErrorEnvelope};
use crate::query::{Checked, ItemsQuery};
use crate::response::{ApiResponse, envelope, meta};
use crate::state::AppState;

envelope!(
    /// Envelope of the item list.
    pub ItemListBody, list ItemDto
);
envelope!(
    /// Envelope of one item with its variants.
    pub ItemDetailBody, ItemDetailDto
);

/// The items of a market, one row per item.
///
/// A row shows the lowest price of the item's cheapest variant, but its quantity is the
/// units listed over ALL variants and its estimated sold per day is summed over all
/// variants and floored once; per-variant figures come from the item's own route. Prices
/// and quantities are those of the newest scan. Sold per day counts the last 14 complete
/// UTC days and is 0 when no complete day exists yet; every sold figure is an estimate.
/// An item without a catalogue name is called `Item #<id>`. By default only items with an
/// active listing are returned (`listed_only=false` adds unsold catalogue items).
#[utoipa::path(
    get,
    path = "/api/v1/markets/{house_id}/items",
    tag = "items",
    params(("house_id" = i32, Path, description = HOUSE_ID), ItemsQuery),
    responses(
        (status = 200, description = "One page of items", body = ItemListBody),
        (status = 400, description = "A parameter is malformed or out of range", body = ErrorEnvelope),
        (status = 404, description = "Unknown market", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope),
        (status = 503, description = "The database cannot be reached or answered too slowly", body = ErrorEnvelope),
    )
)]
#[get("/markets/{house_id}/items")]
pub async fn list(
    state: web::Data<AppState>,
    path: web::Path<i32>,
    Checked(request): Checked<ItemsQuery>,
) -> Result<ApiResponse<Vec<ItemDto>>, ApiError> {
    let house = HouseId(path.into_inner());
    state.require_market(house).await?;
    let (rows, total) = list_items(
        &state.db,
        house,
        &request.filter,
        request.sort,
        request.desc,
        request.page,
        state.today(),
    )
    .await?;
    Ok(ApiResponse::page(rows.into_iter().map(ItemDto::from).collect(), meta(request.page, total)))
}

/// One item with its variants.
///
/// The variants are the listed ones, cheapest first, each with its own lowest price,
/// quantity and estimated sold per day (the last 14 complete UTC days; 0 when the house has
/// no complete day yet). The top-level `min_price`, `quantity` and `estimated_sold_per_day`
/// span all variants, the last one defined as in the item list. An item
/// that is in the catalogue but not listed has one priceless variant. Sold figures are
/// estimates.
#[utoipa::path(
    get,
    path = "/api/v1/markets/{house_id}/items/{item_id}",
    tag = "items",
    params(
        ("house_id" = i32, Path, description = HOUSE_ID),
        ("item_id" = i32, Path, description = "Blizzard item ID."),
    ),
    responses(
        (status = 200, description = "The item and its variants", body = ItemDetailBody),
        (status = 400, description = "A path value is malformed", body = ErrorEnvelope),
        (status = 404, description = "Unknown market or item", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope),
        (status = 503, description = "The database cannot be reached or answered too slowly", body = ErrorEnvelope),
    )
)]
#[get("/markets/{house_id}/items/{item_id}")]
pub async fn detail(
    state: web::Data<AppState>,
    path: web::Path<(i32, i32)>,
) -> Result<ApiResponse<ItemDetailDto>, ApiError> {
    let (house, item) = path.into_inner();
    let house = HouseId(house);
    state.require_market(house).await?;
    let (item, today) = (ItemId(item), state.today());
    let rows = item_variants(&state.db, house, item, today).await?;
    let summary = item_row(&state.db, house, item, today).await?;
    ItemDetailDto::from_variants(&rows, summary.as_ref())
        .map(ApiResponse::ok)
        .ok_or(ApiError::NotFound("item"))
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(list).service(detail);
}
