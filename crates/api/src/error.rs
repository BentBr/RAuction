//! The one error type of the API and its wire shape.
//!
//! Every failure is `{ "error": { "code", "message", "param"? } }`. Internal
//! causes (storage, configuration) are logged and never reach the response.

use std::sync::Arc;

use actix_web::body::BoxBody;
use actix_web::http::StatusCode;
use actix_web::{HttpResponse, ResponseError};
use rauction_persistence::PersistenceError;
use serde::Serialize;
use thiserror::Error;
use tracing::{error, warn};
use utoipa::ToSchema;

#[derive(Debug, Clone, Error)]
pub enum ApiError {
    /// A query or path value is missing, malformed or out of range.
    #[error("invalid parameter `{param}`: {message}")]
    Invalid { param: String, message: String },
    /// The market or item in the path does not exist.
    #[error("{0} not found")]
    NotFound(&'static str),
    /// The database cannot be reached.
    #[error("the database is not reachable")]
    Unavailable,
    /// The database did not answer in time.
    #[error("the database did not answer in time")]
    Timeout,
    /// A storage query failed.
    #[error("storage failure")]
    Storage(#[source] Arc<PersistenceError>),
    /// A configured value does not fit what it is used for.
    #[error("the API is misconfigured")]
    Misconfigured,
}

impl ApiError {
    #[must_use]
    pub fn invalid(param: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Invalid { param: param.into(), message: message.into() }
    }
}

impl From<PersistenceError> for ApiError {
    /// A database that cannot be reached or answered in time is 503; any other storage
    /// failure is an internal error.
    fn from(error: PersistenceError) -> Self {
        if error.is_timeout() {
            warn!(error = %error, "the database did not answer in time");
            Self::Timeout
        } else if error.is_unavailable() {
            warn!(error = %error, "the database is unavailable");
            Self::Unavailable
        } else {
            Self::Storage(Arc::new(error))
        }
    }
}

/// Stable machine-readable error kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// HTTP 400: a parameter is malformed or out of range; `param` names it.
    InvalidParameter,
    /// HTTP 404: unknown market, item or route.
    NotFound,
    /// HTTP 503: the database cannot be reached or did not answer in time.
    Unavailable,
    /// HTTP 500: an internal failure; the cause is only in the server log.
    Internal,
}

impl ErrorCode {
    /// Every code.
    pub const ALL: [Self; 4] =
        [Self::InvalidParameter, Self::NotFound, Self::Unavailable, Self::Internal];
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ErrorBody {
    pub code: ErrorCode,
    /// A readable English message, safe to show.
    pub message: String,
    /// The offending parameter of an `invalid_parameter` error.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub param: Option<String>,
}

/// The wire shape of every error response.
#[derive(Debug, Serialize, ToSchema)]
pub struct ErrorEnvelope {
    pub error: ErrorBody,
}

impl ApiError {
    const fn code(&self) -> ErrorCode {
        match self {
            Self::Invalid { .. } => ErrorCode::InvalidParameter,
            Self::NotFound(_) => ErrorCode::NotFound,
            Self::Unavailable | Self::Timeout => ErrorCode::Unavailable,
            Self::Storage(_) | Self::Misconfigured => ErrorCode::Internal,
        }
    }

    fn envelope(&self) -> ErrorEnvelope {
        let (message, param) = match self {
            Self::Invalid { param, message } => (message.clone(), Some(param.clone())),
            Self::NotFound(what) => (format!("{what} not found"), None),
            Self::Unavailable => ("the database is not reachable".to_owned(), None),
            Self::Timeout => ("the database did not answer in time".to_owned(), None),
            Self::Storage(_) | Self::Misconfigured => ("internal error".to_owned(), None),
        };
        ErrorEnvelope { error: ErrorBody { code: self.code(), message, param } }
    }
}

impl ResponseError for ApiError {
    fn status_code(&self) -> StatusCode {
        match self.code() {
            ErrorCode::InvalidParameter => StatusCode::BAD_REQUEST,
            ErrorCode::NotFound => StatusCode::NOT_FOUND,
            ErrorCode::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
            ErrorCode::Internal => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    fn error_response(&self) -> HttpResponse<BoxBody> {
        match self {
            Self::Storage(cause) => error!(error = %cause, "storage query failed"),
            Self::Misconfigured => error!("a configured value does not fit its use"),
            Self::Invalid { .. } | Self::NotFound(_) | Self::Unavailable | Self::Timeout => {}
        }
        HttpResponse::build(self.status_code()).json(self.envelope())
    }
}

#[cfg(test)]
#[expect(
    clippy::future_not_send,
    reason = "actix response bodies are not Send; the tests run on the current thread"
)]
mod tests {
    use actix_web::body::to_bytes;

    use super::*;

    async fn render(error: &ApiError) -> (u16, serde_json::Value) {
        let response = error.error_response();
        let status = response.status().as_u16();
        let bytes = to_bytes(response.into_body()).await.unwrap();
        (status, serde_json::from_slice(&bytes).unwrap())
    }

    #[actix_web::test]
    async fn a_bad_parameter_is_400_and_names_the_parameter() {
        let (status, body) = render(&ApiError::invalid("size", "must be between 1 and 100")).await;
        assert_eq!(status, 400, "status");
        assert_eq!(
            body,
            serde_json::json!({"error": {
                "code": "invalid_parameter", "message": "must be between 1 and 100", "param": "size"
            }}),
            "shape"
        );
    }

    #[actix_web::test]
    async fn not_found_and_unavailable_have_their_status() {
        let (status, body) = render(&ApiError::NotFound("market")).await;
        assert_eq!((status, &body["error"]["code"]), (404, &serde_json::json!("not_found")));
        assert!(body["error"].get("param").is_none(), "no param without one");
        assert_eq!(render(&ApiError::Unavailable).await.0, 503, "unavailable");
        let timeout = render(&ApiError::Timeout).await;
        assert_eq!(timeout.0, 503, "timeout");
        assert_eq!(timeout.1["error"]["message"], "the database did not answer in time", "message");
    }

    #[actix_web::test]
    async fn internal_causes_never_reach_the_response() {
        let secret = PersistenceError::InvalidUrl("postgres://user:hunter2@host/db".to_owned());
        let (status, body) = render(&ApiError::Storage(Arc::new(secret))).await;
        assert_eq!(status, 500, "status");
        assert!(!body.to_string().contains("hunter2"), "no cause text: {body}");
        assert_eq!(body["error"]["message"], "internal error", "generic message");
        assert_eq!(render(&ApiError::Misconfigured).await.0, 500, "misconfigured");
    }
}
