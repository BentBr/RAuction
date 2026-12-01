use serde::Serialize;
use utoipa::ToSchema;

/// Liveness of the API and its database.
#[derive(Debug, Serialize, ToSchema)]
pub struct HealthDto {
    /// The API version.
    pub version: &'static str,
    /// `ok` when the database answered.
    pub database: &'static str,
    /// Seconds since the newest successful scan of any market started; `null` when there
    /// is none yet.
    #[schema(required = true)]
    pub last_scan_age_seconds: Option<i64>,
}
