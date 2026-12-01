//! `GET /health`.

use std::time::Duration;

use actix_web::{get, web};
use rauction_persistence::read::{ping, scanner_activity};
use time::OffsetDateTime;
use tracing::warn;

use crate::dto::{HealthDto, HealthStatus};
use crate::error::{ApiError, ErrorEnvelope};
use crate::request_id::RequestId;
use crate::response::{ApiResponse, envelope};
use crate::state::AppState;

/// The longest the probe and the scanner-state read may each take. The pool would wait up to
/// 5 seconds for a free connection, as long as the container healthcheck, so health bounds the
/// database itself.
const DB_TIMEOUT: Duration = Duration::from_secs(1);

envelope!(
    /// Envelope of the health body.
    pub HealthBody, HealthDto
);

/// API version, timings, database reachability and scanner state.
///
/// Always answers 200 while the API process is up, so a container healthcheck means "the API
/// runs" and a status page can render; the state is in the body. `status` is `degraded` when
/// the database probe failed or the scanner looks dead. The probe and the scanner-state read are
/// each cut off after one second: a slow or unreachable database gives `db_ok` false, still 200. The scanner counts as alive when some
/// market's endpoint was successfully checked (found unchanged or stored; a failed check does
/// not count, so during a Blizzard outage the age grows) less than twice `SCAN_INTERVAL_SECONDS` ago; before the
/// first check there is no data, both ages are `null` and `scanner_ok` is false. Timings are
/// integer microseconds measured inside the API.
#[utoipa::path(
    get,
    path = "/api/v1/health",
    tag = "health",
    responses(
        (status = 200, description = "The API is up; the body says how its parts are doing", body = HealthBody,
            headers(("x-request-id" = String, description = "The ID of this request, the same as `request_id` in the body: a valid UUID sent in the request header is kept, otherwise a new one is generated. Every response of the API carries this header."))),
        (status = 500, description = "Internal error", body = ErrorEnvelope),
    )
)]
#[get("/health")]
pub async fn health(
    state: web::Data<AppState>,
    request_id: RequestId,
) -> Result<ApiResponse<HealthDto>, ApiError> {
    let started = state.monotonic.elapsed();
    let probe_started = state.monotonic.elapsed();
    let db_ok = match tokio::time::timeout(DB_TIMEOUT, ping(&state.db)).await {
        Ok(Ok(())) => true,
        Ok(Err(cause)) => {
            warn!(error = %cause, "the health probe could not reach the database");
            false
        }
        Err(_) => {
            warn!("the health probe did not get an answer from the database in time");
            false
        }
    };
    let probe_ended = state.monotonic.elapsed();
    // The scanner state is read only after a good probe. When that read fails or is too slow the
    // database still answered the probe: the ages are unknown and the scanner counts as down.
    let activity = if db_ok {
        match tokio::time::timeout(DB_TIMEOUT, scanner_activity(&state.db)).await {
            Ok(Ok(activity)) => Some(activity),
            Ok(Err(cause)) => {
                warn!(error = %cause, "the health check could not read the scanner state");
                None
            }
            Err(_) => {
                warn!("the health check could not read the scanner state in time");
                None
            }
        }
    } else {
        None
    };
    let ended = state.monotonic.elapsed();

    let now = state.now();
    let last_check_age_seconds =
        activity.and_then(|a| a.last_checked_at).map(|at| age_seconds(at, now));
    let last_scan_age_seconds =
        activity.and_then(|a| a.last_scan_at).map(|at| age_seconds(at, now));
    let scanner_ok = scanner_is_alive(last_check_age_seconds, state.scan_interval_seconds);
    Ok(ApiResponse::ok(HealthDto {
        status: if db_ok && scanner_ok { HealthStatus::Ok } else { HealthStatus::Degraded },
        version: env!("CARGO_PKG_VERSION"),
        db_ok,
        db_latency_us: micros(probe_ended.saturating_sub(probe_started)),
        server_duration_us: micros(ended.saturating_sub(started)),
        scanner_ok,
        last_check_age_seconds,
        last_scan_age_seconds,
        request_id: request_id.to_string(),
    }))
}

/// Whole seconds from `at` to `now`, never negative.
fn age_seconds(at: OffsetDateTime, now: OffsetDateTime) -> i64 {
    now.unix_timestamp().saturating_sub(at.unix_timestamp()).max(0)
}

/// The scanner is alive when the newest check is younger than twice its interval.
fn scanner_is_alive(last_check_age_seconds: Option<i64>, interval_seconds: i64) -> bool {
    last_check_age_seconds.is_some_and(|age| age < interval_seconds.saturating_mul(2))
}

/// Whole microseconds, saturating at the `i64` range.
fn micros(duration: Duration) -> i64 {
    i64::try_from(duration.as_micros()).unwrap_or(i64::MAX)
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(health);
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;

    #[test]
    fn the_scanner_is_alive_only_below_twice_the_interval() {
        assert!(scanner_is_alive(Some(0), 600), "just checked");
        assert!(scanner_is_alive(Some(1199), 600), "one second under");
        assert!(!scanner_is_alive(Some(1200), 600), "exactly twice is stale");
        assert!(!scanner_is_alive(None, 600), "no data is not alive");
        assert!(!scanner_is_alive(Some(0), 0), "a zero interval is never alive");
        assert!(scanner_is_alive(Some(i64::MAX - 1), i64::MAX), "no overflow");
    }

    #[test]
    fn ages_are_whole_seconds_and_never_negative() {
        let now = datetime!(2026-11-30 10:00 UTC);
        assert_eq!(age_seconds(datetime!(2026-11-30 09:55 UTC), now), 300);
        assert_eq!(age_seconds(datetime!(2026-11-30 10:05 UTC), now), 0, "a time in the future");
    }

    #[test]
    fn microseconds_saturate_instead_of_wrapping() {
        assert_eq!(micros(Duration::from_micros(250)), 250, "exact");
        assert_eq!(micros(Duration::from_nanos(1999)), 1, "whole microseconds");
        assert_eq!(micros(Duration::MAX), i64::MAX, "saturated");
    }
}
