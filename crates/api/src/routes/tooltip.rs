//! `GET /items/{item_id}/tooltip`.

use actix_web::http::header::{CACHE_CONTROL, HeaderValue};
use actix_web::{HttpResponse, get, web};
use rauction_domain::ItemId;
use rauction_persistence::read::item_tooltip;

use crate::dto::ItemTooltipDto;
use crate::error::{ApiError, ErrorEnvelope};
use crate::response::{ApiResponse, envelope};
use crate::state::AppState;

/// How long a client or proxy may reuse a tooltip: the data changes at most when a
/// scan's catalogue sync fetches it again, which is days apart.
const CACHE_CONTROL_VALUE: &str = "public, max-age=3600";

envelope!(
    /// Envelope of one item with its tooltip.
    pub ItemTooltipBody, ItemTooltipDto
);

/// The in-game style tooltip of an item.
///
/// The item (name, quality, levels, icon, category) is always described; `tooltip`, `source`
/// and `fetched_at` are `null` for an item whose tooltip has not been fetched yet. An item
/// the sources have no tooltip for has `tooltip` and `source` `null` and the time of the
/// lookup in `fetched_at`. Numbers come from the live game's data (`forever`) where it has
/// the item and otherwise from the Classic fallback (`classic`), where they may differ.
/// Random enchantment and suffix amounts are not available. The text is as the source gives
/// it. A 200 may be cached for an hour.
#[utoipa::path(
    get,
    path = "/api/v1/items/{item_id}/tooltip",
    tag = "items",
    params(("item_id" = i32, Path, description = "Blizzard item ID.")),
    responses(
        (status = 200, description = "The item with its tooltip, or without one", body = ItemTooltipBody,
            headers(("cache-control" = String, description = "`public, max-age=3600`"))),
        (status = 400, description = "The item ID is malformed", body = ErrorEnvelope),
        (status = 404, description = "Unknown item", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope),
        (status = 503, description = "The database cannot be reached or answered too slowly", body = ErrorEnvelope),
    )
)]
#[get("/items/{item_id}/tooltip")]
pub async fn item_tooltip_route(
    state: web::Data<AppState>,
    path: web::Path<i32>,
) -> Result<HttpResponse, ApiError> {
    let item = ItemId(path.into_inner());
    let view = item_tooltip(&state.db, item).await?.ok_or(ApiError::NotFound("item"))?;
    let mut response = HttpResponse::Ok();
    response.insert_header((CACHE_CONTROL, HeaderValue::from_static(CACHE_CONTROL_VALUE)));
    Ok(response.json(ApiResponse::ok(ItemTooltipDto::from(view))))
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(item_tooltip_route);
}
