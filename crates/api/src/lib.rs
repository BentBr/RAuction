//! The read-only HTTP API under `/api/v1`: JSON over the stored scans.
//!
//! `build_app` assembles the actix `App` for the binary and for the tests.

pub mod compression;
pub mod deal_cache;
pub mod dto;
pub mod error;
pub mod extractors;
pub mod fee_rates;
pub mod openapi_doc;
pub mod probe;
pub mod query;
pub mod request_id;
pub mod response;
pub mod routes;
pub mod state;
pub mod tracing_setup;

use actix_cors::Cors;
use actix_web::body::MessageBody;
use actix_web::dev::{ServiceFactory, ServiceRequest, ServiceResponse};
use actix_web::http::{Method, header};
use actix_web::middleware::{Compress, Condition, from_fn};
use actix_web::{App, web};
pub use error::{ApiError, ErrorBody, ErrorCode, ErrorEnvelope};
pub use openapi_doc::ApiDoc;
pub use response::{ApiResponse, PageMeta};
pub use state::AppState;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

/// The `OpenAPI` document of the API, for the `rauction-openapi` binary.
#[must_use]
pub fn openapi() -> utoipa::openapi::OpenApi {
    ApiDoc::openapi()
}

/// The `X-Request-Id` header name, for the CORS lists.
const fn request_id_header() -> header::HeaderName {
    header::HeaderName::from_static(request_id::HEADER)
}

/// CORS for the browser origins in `origins` (local development); with none, no
/// CORS handling is installed and browsers keep to the same origin.
fn cors(origins: &[String]) -> Condition<Cors> {
    let mut cors = Cors::default()
        .allowed_methods([Method::GET])
        .allowed_headers([header::ACCEPT, header::CONTENT_TYPE, request_id_header()])
        .expose_headers([request_id_header()])
        .max_age(3600);
    for origin in origins {
        cors = cors.allowed_origin(origin);
    }
    Condition::new(!origins.is_empty(), cors)
}

/// The actix `App`: the `/api/v1` routes, the `OpenAPI` JSON under `/api/openapi.json`
/// and the Swagger UI under `/api/docs`, with request tracing and CORS for `cors_origins`.
///
/// Every answer is compressed with zstd or gzip as the client's `Accept-Encoding` asks
/// (`compression`).
///
/// The concrete body type is a deeply nested middleware product, so it is exposed
/// through `impl ServiceFactory` bounded only by `MessageBody`.
pub fn build_app(
    state: AppState,
    cors_origins: &[String],
) -> App<
    impl ServiceFactory<
        ServiceRequest,
        Config = (),
        Response = ServiceResponse<impl MessageBody + use<>>,
        Error = actix_web::Error,
        InitError = (),
    > + use<>,
> {
    App::new()
        .app_data(web::Data::new(state))
        .app_data(extractors::path_config())
        .wrap(tracing_actix_web::TracingLogger::<request_id::RequestSpan>::new())
        .wrap(cors(cors_origins))
        .wrap(Compress::default())
        .wrap(from_fn(compression::vary_accept_encoding))
        .wrap(from_fn(request_id::request_id_middleware))
        .service(routes::api_scope())
        .service(routes::docs::docs_redirect)
        .service(SwaggerUi::new("/api/docs/{_:.*}").url("/api/openapi.json", ApiDoc::openapi()))
        .default_service(web::to(extractors::not_found))
}
