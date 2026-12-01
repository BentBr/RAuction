use serde::Serialize;
use utoipa::ToSchema;

/// Liveness of the API, its database and the scanner.
#[derive(Debug, Serialize, ToSchema)]
pub struct HealthDto {
    /// `ok`, or `degraded` when the database probe failed or the scanner looks dead (see
    /// `scanner_ok`). The endpoint answers 200 either way while the process is up.
    pub status: &'static str,
    /// The API version.
    pub version: &'static str,
    /// `true` when the database answered the probe query.
    pub db_ok: bool,
    /// Round trip of the probe query in microseconds (also measured when it failed).
    pub db_latency_us: i64,
    /// Duration of the whole health handler in microseconds, including the probe. It excludes
    /// the network, proxies and everything before the handler.
    pub server_duration_us: i64,
    /// `true` when the newest check of any market (`last_check_age_seconds`) is younger than
    /// twice `SCAN_INTERVAL_SECONDS`. `false` when there is no data yet or the database failed.
    pub scanner_ok: bool,
    /// Seconds since the scanner last checked any market's endpoint, also when nothing had
    /// changed; `null` when there is no data yet or the database failed.
    #[schema(required = true)]
    pub last_check_age_seconds: Option<i64>,
    /// Seconds since the newest successful scan started; `null` when there is none yet or the
    /// database failed.
    #[schema(required = true)]
    pub last_scan_age_seconds: Option<i64>,
    /// The ID of this request, the same as the `X-Request-Id` response header (a valid UUID
    /// sent in that request header is kept, otherwise a new one is generated).
    pub request_id: String,
}
