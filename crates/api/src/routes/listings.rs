//! `GET /markets/{house_id}/items/{item_id}/listings`.

use actix_web::{get, web};
use rauction_domain::{HouseId, ItemId};
use rauction_persistence::read::current_listings;

use super::HOUSE_ID;
use crate::dto::ListingDto;
use crate::error::{ApiError, ErrorEnvelope};
use crate::query::{Checked, ListingsQuery};
use crate::response::{ApiResponse, envelope, meta};
use crate::state::AppState;

envelope!(
    /// Envelope of the active listings.
    pub ListingListBody, list ListingDto
);

/// The active listings of one item and variant, cheapest unit price first.
///
/// Without `variant` the plain item is meant; use the keys of the item's `variants` for the
/// others. An item that is known in the market (catalogue entry, listing or daily statistics) but has
/// no active listing of the variant gives an empty page with total 0; an unknown item is 404.
#[utoipa::path(
    get,
    path = "/api/v1/markets/{house_id}/items/{item_id}/listings",
    tag = "items",
    params(
        ("house_id" = i32, Path, description = HOUSE_ID),
        ("item_id" = i32, Path, description = "Blizzard item ID."),
        ListingsQuery,
    ),
    responses(
        (status = 200, description = "One page of listings", body = ListingListBody),
        (status = 400, description = "A parameter is malformed or out of range", body = ErrorEnvelope),
        (status = 404, description = "Unknown market or item", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope),
        (status = 503, description = "The database cannot be reached or answered too slowly", body = ErrorEnvelope),
    )
)]
#[get("/markets/{house_id}/items/{item_id}/listings")]
pub async fn list_listings(
    state: web::Data<AppState>,
    path: web::Path<(i32, i32)>,
    Checked(request): Checked<ListingsQuery>,
) -> Result<ApiResponse<Vec<ListingDto>>, ApiError> {
    let (house, item) = path.into_inner();
    let house = HouseId(house);
    state.require_market(house).await?;
    state.require_item(house, ItemId(item)).await?;
    let (rows, total) =
        current_listings(&state.db, house, ItemId(item), &request.variant, request.page).await?;
    Ok(ApiResponse::page(
        rows.into_iter().map(ListingDto::from).collect(),
        meta(request.page, total),
    ))
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(list_listings);
}
