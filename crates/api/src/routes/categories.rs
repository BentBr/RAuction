//! `GET /categories`.

use actix_web::{get, web};
use rauction_persistence::read::categories;

use crate::dto::CategoryDto;
use crate::error::{ApiError, ErrorEnvelope};
use crate::query::{Checked, PageQuery};
use crate::response::{ApiResponse, envelope, paged};
use crate::state::AppState;

envelope!(
    /// Envelope of the category list.
    pub CategoryListBody, list CategoryDto
);

/// The item classes with their subclasses, by ID.
///
/// The `id` of a class and of a subclass are the values of the `class` and `subclass`
/// filters of the item list.
#[utoipa::path(
    get,
    path = "/api/v1/categories",
    tag = "categories",
    params(PageQuery),
    responses(
        (status = 200, description = "One page of item classes", body = CategoryListBody),
        (status = 400, description = "A paging value is out of range", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope),
        (status = 503, description = "The database cannot be reached or answered too slowly", body = ErrorEnvelope),
    )
)]
#[get("/categories")]
pub async fn list_categories(
    state: web::Data<AppState>,
    Checked(page): Checked<PageQuery>,
) -> Result<ApiResponse<Vec<CategoryDto>>, ApiError> {
    let classes = categories(&state.db).await?;
    Ok(paged(classes.into_iter().map(CategoryDto::from).collect(), page))
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(list_categories);
}
