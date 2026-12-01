//! The success envelope: `{ "data": ..., "meta"?: { "page", "size", "total" } }`.

use actix_web::body::BoxBody;
use actix_web::{HttpRequest, HttpResponse, Responder};
use rauction_domain::views::Page;
use serde::Serialize;
use utoipa::ToSchema;

/// Paging block of every list response.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
pub struct PageMeta {
    /// The page, counting from 1.
    pub page: u32,
    /// Rows per page requested (1 to 100).
    pub size: u32,
    /// Rows matching over all pages.
    pub total: i64,
}

/// Runtime envelope of every handler. The `OpenAPI` document names a wrapper
/// type per body (`envelope!`), because the derive cannot describe a generic.
#[derive(Debug, Serialize)]
pub struct ApiResponse<T> {
    pub data: T,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<PageMeta>,
}

impl<T: Serialize> ApiResponse<T> {
    #[must_use]
    pub const fn ok(data: T) -> Self {
        Self { data, meta: None }
    }
}

impl<T: Serialize> ApiResponse<Vec<T>> {
    #[must_use]
    pub const fn page(rows: Vec<T>, meta: PageMeta) -> Self {
        Self { data: rows, meta: Some(meta) }
    }
}

impl<T: Serialize> Responder for ApiResponse<T> {
    type Body = BoxBody;

    fn respond_to(self, _req: &HttpRequest) -> HttpResponse<Self::Body> {
        HttpResponse::Ok().json(self)
    }
}

/// The rows of `page` out of all `rows`, with the paging block.
#[must_use]
pub fn paged<T: Serialize>(rows: Vec<T>, page: Page) -> ApiResponse<Vec<T>> {
    let total = i64::try_from(rows.len()).unwrap_or(i64::MAX);
    let offset = usize::try_from(page.offset()).unwrap_or(usize::MAX);
    let limit = usize::try_from(page.limit()).unwrap_or(usize::MAX);
    let rows = rows.into_iter().skip(offset).take(limit).collect();
    ApiResponse::page(rows, meta(page, total))
}

/// The paging block of `page` over `total` rows.
#[must_use]
pub const fn meta(page: Page, total: i64) -> PageMeta {
    PageMeta { page: page.page, size: page.size, total }
}

/// Declares the named schema of an envelope around `$inner` for the `OpenAPI` document.
macro_rules! envelope {
    ($(#[$doc:meta])* $vis:vis $name:ident, $inner:ty) => {
        $(#[$doc])*
        #[derive(Debug, ::serde::Serialize, ::utoipa::ToSchema)]
        $vis struct $name {
            pub data: $inner,
        }
    };
    ($(#[$doc:meta])* $vis:vis $name:ident, list $inner:ty) => {
        $(#[$doc])*
        #[derive(Debug, ::serde::Serialize, ::utoipa::ToSchema)]
        $vis struct $name {
            pub data: Vec<$inner>,
            pub meta: $crate::response::PageMeta,
        }
    };
}
pub(crate) use envelope;

#[cfg(test)]
mod tests {
    use actix_web::body::to_bytes;
    use actix_web::test::TestRequest;

    use super::*;

    #[actix_web::test]
    async fn a_single_body_has_only_data() {
        let http =
            ApiResponse::ok(vec![1, 2]).respond_to(&TestRequest::default().to_http_request());
        let body = to_bytes(http.into_body()).await.unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&body).unwrap(),
            serde_json::json!({"data": [1, 2]})
        );
    }

    #[actix_web::test]
    async fn a_page_carries_its_meta() {
        let page = ApiResponse::page(vec!["a"], PageMeta { page: 2, size: 1, total: 7 });
        let http = page.respond_to(&TestRequest::default().to_http_request());
        let body = to_bytes(http.into_body()).await.unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&body).unwrap(),
            serde_json::json!({"data": ["a"], "meta": {"page": 2, "size": 1, "total": 7}})
        );
    }
}
