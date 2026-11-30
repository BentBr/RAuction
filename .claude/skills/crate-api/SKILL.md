---
name: crate-api
description: Use when adding or changing an HTTP endpoint in the rauction API (planned, crates/api) - the read-only /api/v1 routes, AppState, the ApiResponse envelope and ApiError model, query parameter validation, deal endpoint defaults from DealSettings, utoipa OpenAPI aggregation, the openapi crate and scripts/openapi.sh, and handler tests. Triggers - add an endpoint, new route, 400 versus 404, OpenAPI drift.
paths:
  - "crates/api/**"
  - "crates/openapi/**"
---

# crate-api (`rauction-api`, planned)

Read-only actix-web 4 server under `/api/v1`, no authentication in v1 (the stack binds to localhost
and sits behind Bent's reverse proxy). Depends on `config`, `domain`, `persistence`; never on `sqlx`.
Domain: `project-concepts`; lints, tests: `rust-foundations`. Plan Task 11. The envelope and error
type are copied from `my-family` (`crates/api/src/{response,error}.rs`), minus auth.

## Routes (all GET)

| Route | Notes |
|---|---|
| `/health` | `{ version, database: "ok" }`. |
| `/markets` | `[{ house_id, name, listing_count, last_checked_at, last_modified_at, empty }]`. |
| `/categories` | classes with `subclasses`. |
| `/markets/{house_id}/items` | filters `search`, `class`, `subclass`, `quality`, `level_min`, `level_max`, `price_min`, `price_max`, `listed_only`; `sort` (name, price, quantity, sold per day), `desc`, `page`, `size`. |
| `/markets/{house_id}/items/{item_id}` | item plus `variants`. |
| `.../items/{item_id}/listings` | `variant`, `page`, `size`; cheapest first. |
| `.../items/{item_id}/history` | `variant`, `range=day\|week\|month\|quarter\|all`. |
| `/markets/{house_id}/deals` | optional `min_discount_bps`, `min_sold_per_day`, `max_share_bps`, `window_days`, `min_days`; defaults from `DealSettings`. |
| `/markets/{house_id}/scans` | recent scans with status. |

## Structure (planned paths)

`src/state.rs` (`AppState { pool, clock: Arc<dyn Clock>, deals: DealSettings }`), `src/response.rs`
(`ApiResponse<T>`; the only file that builds `HttpResponse`), `src/error.rs` (`ApiError`, RFC 7807 style),
`src/routes/` one file per resource, `src/dto/` wire types, `src/openapi_doc.rs`, `src/tracing_setup.rs`.
`main` runs `ensure_installation` before binding to `API_BIND`.

## Rules

- Handlers return `Result<ApiResponse<T>, ApiError>`, stay thin, and call persistence read queries and
  `domain::deals::{score, rank}`. No SQL, no business rules inline.
- Bad input is 400: `size` above 100, `page` 0, unknown `sort` or `range`, `*_bps` above 10 000. An
  unknown house is 404 with the envelope's error shape. Map each crate error to `ApiError` in one
  `impl From`, not inline match ladders.
- Time from `state.clock`, never the wall clock. Money stays copper in the wire types; ratios stay bps.
- The sold figures are estimates; name fields accordingly in DTOs and docs.
- Every route and schema carries `utoipa` annotations. After any route or type change run
  `rdt openapi` (writes `fe/openapi.json`); CI fails on drift (`rdt openapi-check`,
  `scripts/openapi.sh check`). Never hand-edit the generated files.
- Known actix traps: two `web::scope("/api/v1")` on one `App` shadow each other (nest empty-path
  sub-scopes); never hold an extra `HttpRequest` clone across `svc.call(req)`; `build_app` returns
  `ServiceResponse<impl MessageBody>` with `+ use<>` captures under edition 2024.

## How to test

Handler tests with a per-test database (same harness as persistence) and `FixedClock`: health is 200
with the crate version; unknown house 404; each bad parameter 400; `class` filter returns only that
class; deals for the plan's Task 4 data give quantity 10 and expected profit 3500; a house with zero
listings is `empty: true`. Run `./scripts/cargo-in-network.sh test -p rauction-api`.

## Common mistakes

| Symptom | Fix |
|---|---|
| FE types out of date | `rdt openapi`, commit both generated files. |
| `HttpResponse::` outside `response.rs` | Return `ApiResponse` or `ApiError`. |
| Deal defaults hard-coded | Read `DealSettings` from `AppState`. |
