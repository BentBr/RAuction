//! Path extraction errors and the fallback for unknown routes, in the error shape.

use actix_web::{HttpResponse, ResponseError, web};

use crate::error::ApiError;

/// `web::Path` config: a path value that does not parse is a 400.
#[must_use]
pub fn path_config() -> web::PathConfig {
    web::PathConfig::default().error_handler(|error, _req| {
        ApiError::invalid("path", format!("a path value is malformed: {error}")).into()
    })
}

/// The answer for a path that no route serves.
pub async fn not_found() -> HttpResponse {
    ApiError::NotFound("route").error_response()
}
