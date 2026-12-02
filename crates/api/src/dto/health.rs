use serde::Serialize;
use utoipa::ToSchema;

/// Overall state of the API and what it depends on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum HealthStatus {
    /// The database answered and the scanner checks its markets.
    Ok,
    /// The database probe failed or the scanner looks dead.
    Degraded,
}

impl HealthStatus {
    /// Both states.
    pub const ALL: [Self; 2] = [Self::Ok, Self::Degraded];
}

/// Liveness of the API, its database and the scanner.
#[derive(Debug, Serialize, ToSchema)]
pub struct HealthDto {
    /// `ok`, or `degraded` when the database probe failed or the scanner looks dead (see
    /// `scanner_ok`). The endpoint answers 200 either way while the process is up.
    pub status: HealthStatus,
    /// The API version.
    pub version: &'static str,
    /// `true` when the database answered the probe query.
    pub db_ok: bool,
    /// Round trip of the probe query in microseconds (also measured when it failed).
    pub db_latency_us: i64,
    /// Duration of the whole health handler in microseconds, including the probe. It excludes
    /// the network, proxies and everything before the handler.
    pub server_duration_us: i64,
    /// `true` when the newest successful check of any market (`last_check_age_seconds`) is younger than
    /// twice `SCAN_INTERVAL_SECONDS`. `false` when there is no data yet or the database failed.
    pub scanner_ok: bool,
    /// Seconds since any market's endpoint was last successfully checked (found unchanged or
    /// stored; a failed check does not count, so during a Blizzard outage this keeps growing
    /// although the scanner runs); `null` when there is no data yet or the database failed.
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
