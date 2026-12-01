//! `GET /health`.

use actix_web::{get, web};
use rauction_persistence::read::last_ok_scan_at;
use tracing::warn;

use crate::dto::HealthDto;
use crate::error::{ApiError, ErrorEnvelope};
use crate::response::{ApiResponse, envelope};
use crate::state::AppState;

envelope!(
    /// Envelope of the health body.
    pub HealthBody, HealthDto
);

/// API version, database reachability and the age of the newest successful scan.
///
/// Answers 503 when the database cannot be reached.
#[utoipa::path(
    get,
    path = "/api/v1/health",
    tag = "health",
    responses(
        (status = 200, description = "The API and its database are up", body = HealthBody),
        (status = 503, description = "The database cannot be reached", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope),
    )
)]
#[get("/health")]
pub async fn health(state: web::Data<AppState>) -> Result<ApiResponse<HealthDto>, ApiError> {
    let last = last_ok_scan_at(&state.db).await.map_err(|cause| {
        warn!(error = %cause, "health check could not reach the database");
        ApiError::Unavailable
    })?;
    let now = state.now().unix_timestamp();
    Ok(ApiResponse::ok(HealthDto {
        version: env!("CARGO_PKG_VERSION"),
        database: "ok",
        last_scan_age_seconds: last.map(|at| now.saturating_sub(at.unix_timestamp()).max(0)),
    }))
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(health);
}
