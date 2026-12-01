//! The request ID: every response carries an `X-Request-Id` header, the log lines of the
//! request carry the same value, and handlers can read it.
//!
//! The ID is the incoming `X-Request-Id` header when that is a valid UUID (kept in its
//! canonical lowercase form), otherwise a new UUID per request. Anything else a client sends
//! is dropped, never echoed or logged.

use std::future::{Ready, ready};

use actix_web::body::MessageBody;
use actix_web::dev::{Payload, ServiceRequest, ServiceResponse};
use actix_web::http::header::{HeaderName, HeaderValue};
use actix_web::middleware::Next;
use actix_web::{Error, FromRequest, HttpMessage, HttpRequest};
use tracing_actix_web::{DefaultRootSpanBuilder, RootSpanBuilder};
use uuid::Uuid;

use crate::error::ApiError;

/// The request and response header carrying the ID.
pub const HEADER: &str = "x-request-id";

/// The ID of the current request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RequestId(pub Uuid);

impl std::fmt::Display for RequestId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.hyphenated().fmt(f)
    }
}

impl RequestId {
    /// The ID a request with the header value `incoming` gets: the value when it is a valid
    /// UUID, a new one otherwise.
    #[must_use]
    pub fn from_header(incoming: Option<&str>) -> Self {
        Self(
            incoming
                .and_then(|text| Uuid::parse_str(text.trim()).ok())
                .unwrap_or_else(Uuid::new_v4),
        )
    }
}

impl FromRequest for RequestId {
    type Error = ApiError;
    type Future = Ready<Result<Self, ApiError>>;

    fn from_request(req: &HttpRequest, _payload: &mut Payload) -> Self::Future {
        ready(req.extensions().get::<Self>().copied().ok_or(ApiError::Misconfigured))
    }
}

/// Middleware (`middleware::from_fn`): give the request its ID and repeat it in the response.
///
/// # Errors
/// What the wrapped service fails with.
#[expect(
    clippy::future_not_send,
    reason = "actix requests and responses are not Send; each worker runs on one thread"
)]
pub async fn request_id_middleware(
    req: ServiceRequest,
    next: Next<impl MessageBody>,
) -> Result<ServiceResponse<impl MessageBody>, Error> {
    let incoming = req.headers().get(HEADER).and_then(|value| value.to_str().ok());
    let id = RequestId::from_header(incoming);
    req.extensions_mut().insert(id);
    let mut response = next.call(req).await?;
    if let Ok(value) = HeaderValue::from_str(&id.to_string()) {
        response.headers_mut().insert(HeaderName::from_static(HEADER), value);
    }
    Ok(response)
}

/// The access-log span of a request: tracing-actix-web's default fields with the request's
/// own ID as `request_id`.
#[derive(Debug)]
pub struct RequestSpan;

impl RootSpanBuilder for RequestSpan {
    fn on_request_start(request: &ServiceRequest) -> tracing::Span {
        let id = request.extensions().get::<RequestId>().map(ToString::to_string);
        tracing::info_span!(
            "HTTP request",
            http.method = %request.method(),
            http.route = request.match_pattern().as_deref().unwrap_or_else(|| request.path()),
            request_id = %id.as_deref().unwrap_or_default(),
            http.status_code = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    }

    fn on_request_end<B: MessageBody>(
        span: tracing::Span,
        outcome: &Result<ServiceResponse<B>, Error>,
    ) {
        // One line per request that went wrong, inside the span so it carries the request ID;
        // successful requests (the healthcheck among them) log at debug level only.
        let status = match outcome {
            Ok(response) => response.status().as_u16(),
            Err(error) => error.as_response_error().status_code().as_u16(),
        };
        span.in_scope(|| match status {
            500.. => tracing::warn!(status, "request failed"),
            400..=499 => tracing::info!(status, "request rejected"),
            _ => tracing::debug!(status, "request served"),
        });
        DefaultRootSpanBuilder::on_request_end(span, outcome);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_valid_uuid_in_any_spelling_is_kept_in_canonical_form() {
        let want = Uuid::parse_str("3f2504e0-4f89-41d3-9a0c-0305e82c3301").unwrap();
        for sent in [
            "3f2504e0-4f89-41d3-9a0c-0305e82c3301",
            "3F2504E0-4F89-41D3-9A0C-0305E82C3301",
            " 3f2504e0-4f89-41d3-9a0c-0305e82c3301 ",
            "3f2504e04f8941d39a0c0305e82c3301",
        ] {
            assert_eq!(RequestId::from_header(Some(sent)).0, want, "{sent}");
        }
        assert_eq!(
            RequestId::from_header(Some("3F2504E0-4F89-41D3-9A0C-0305E82C3301")).to_string(),
            "3f2504e0-4f89-41d3-9a0c-0305e82c3301",
            "displayed hyphenated and lowercase"
        );
    }

    #[test]
    fn anything_else_gets_a_fresh_id() {
        let wanted = "3f2504e0-4f89-41d3-9a0c-0305e82c3301";
        for sent in [None, Some(""), Some("rid-1"), Some("3f2504e0"), Some("x\\ny")] {
            let id = RequestId::from_header(sent);
            assert_ne!(id.to_string(), wanted, "{sent:?}");
            assert_ne!(id, RequestId::from_header(sent), "every call is new: {sent:?}");
        }
    }
}
