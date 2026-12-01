//! `/api/docs` without the trailing slash goes to the Swagger UI.

use actix_web::http::header::LOCATION;
use actix_web::{HttpResponse, get};

#[get("/api/docs")]
pub async fn docs_redirect() -> HttpResponse {
    HttpResponse::PermanentRedirect().insert_header((LOCATION, "/api/docs/")).finish()
}
