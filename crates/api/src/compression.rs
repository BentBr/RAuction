//! Response compression: answers are encoded with zstd or gzip as the client's
//! `Accept-Encoding` asks, and every answer says that it depends on that header.
//!
//! The encoding itself is actix-web's `Compress` middleware. It picks the client's highest
//! q-value among zstd, gzip and deflate (zstd before gzip before deflate on a tie), sends the
//! body as it is without the header or when only `identity` or unsupported encodings are
//! accepted, and encodes every body that is not empty: there is no minimum size.

use actix_web::body::MessageBody;
use actix_web::dev::{ServiceRequest, ServiceResponse};
use actix_web::http::header::{self, HeaderMap, HeaderValue};
use actix_web::middleware::Next;

/// True when a `Vary` header of `headers` already names `Accept-Encoding`.
fn varies_on_accept_encoding(headers: &HeaderMap) -> bool {
    headers
        .get_all(header::VARY)
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .any(|name| name.trim().eq_ignore_ascii_case(header::ACCEPT_ENCODING.as_str()))
}

/// Middleware (`middleware::from_fn`, wrapped around `Compress`): name `Accept-Encoding` in
/// `Vary` on the answers `Compress` left unencoded.
///
/// A cache then never hands an encoded answer to a client that did not ask for it, or the
/// other way round.
///
/// # Errors
/// What the wrapped service fails with.
#[expect(
    clippy::future_not_send,
    reason = "actix requests and responses are not Send; each worker runs on one thread"
)]
pub async fn vary_accept_encoding(
    req: ServiceRequest,
    next: Next<impl MessageBody>,
) -> Result<ServiceResponse<impl MessageBody>, actix_web::Error> {
    let mut response = next.call(req).await?;
    if !varies_on_accept_encoding(response.headers()) {
        response.headers_mut().append(header::VARY, HeaderValue::from_static("Accept-Encoding"));
    }
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(vary: &[&'static str]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for value in vary {
            headers.append(header::VARY, HeaderValue::from_static(value));
        }
        headers
    }

    #[test]
    fn the_header_is_found_in_any_spelling_and_position() {
        for vary in [
            &["accept-encoding"][..],
            &["Accept-Encoding"],
            &["Origin, Accept-Encoding"],
            &["Origin", "accept-encoding"],
            &["Origin,ACCEPT-ENCODING , Accept"],
        ] {
            assert!(varies_on_accept_encoding(&headers(vary)), "{vary:?} names the header");
        }
    }

    #[test]
    fn other_names_do_not_count() {
        for vary in [&[][..], &["Origin"], &["Accept"], &["X-Accept-Encoding"], &["*"]] {
            assert!(!varies_on_accept_encoding(&headers(vary)), "{vary:?} does not name it");
        }
    }
}
