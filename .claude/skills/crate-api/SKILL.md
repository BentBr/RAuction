---
name: crate-api
description: Use when adding or changing an HTTP endpoint in the rauction-api crate - the read-only /api/v1 routes, AppState, the ApiResponse envelope and ApiError model, query parameter validation, deal defaults from DealSettings, utoipa annotations, and handler tests. Triggers - add an endpoint, new route, 400 versus 404, OpenAPI drift.
paths:
  - "crates/api/**"
---

# crate-api (`rauction-api`)

The read-only actix-web server under `/api/v1`. No authentication: the stack binds to localhost and
sits behind a reverse proxy. It may depend on `config`, `domain` and `persistence`; never on `sqlx`
(`crates/arch-tests/src/rules.rs`). Domain terms: `project-concepts`; lints and tests:
`rust-foundations`. The OpenAPI document is produced by `crate-openapi`.

## Routes (all GET)

| Route | Notes |
|---|---|
| `/health` | Version and database status. |
| `/markets` | Auction houses with listing count, last checked and modified times, and an `empty` flag. |
| `/categories` | Item classes with their subclasses. |
| `/markets/{house_id}/items` | Filters, sort, `page` and `size`; never-listed items appear with no price unless filtered. |
| `/markets/{house_id}/items/{item_id}` | The item with its variants; `.../listings` and `.../history` hang below it. |
| `/markets/{house_id}/deals` | Suggested buys; optional overrides of the `DealSettings` defaults. |
| `/markets/{house_id}/scans` | Recent scans with status. |

## Rules

- A handler returns `Result<ApiResponse<T>, ApiError>`, stays thin, and calls persistence read queries
  and `domain::deals::{score, rank}`. No SQL and no business rules inline.
- Success goes through one `ApiResponse` envelope, errors through one `ApiError` (RFC 7807 style),
  each crate error mapped in a single `impl From`. Only the response module builds `HttpResponse`.
- Bad input is 400 (`size` above 100, `page` 0, unknown `sort` or `range`, a `*_bps` above 10 000). An
  unknown house is 404 with the error shape.
- Time comes from the `Clock` in `AppState`, never the wall clock. Money stays copper and ratios stay
  basis points in the wire types. Sold figures are estimates and named so in DTOs and docs.
- Every route and schema carries `utoipa` annotations; after a route or type change run
  `rdt openapi`. CI fails on drift (`rdt openapi-check`).
- `main` runs `ensure_installation` before binding to `API_BIND`.
- Actix traps: two `web::scope("/api/v1")` on one `App` shadow each other (nest empty-path
  sub-scopes); do not hold an extra `HttpRequest` clone across `svc.call(req)`.

## How to test

Handler tests with a per-test Postgres database (same harness as persistence) and a `FixedClock`:
health returns 200 with the crate version, an unknown house is 404, each bad parameter is 400, filters
return only matching rows, an empty house reports `empty: true`. Run
`./scripts/cargo-in-network.sh test -p rauction-api`.

## Common mistakes

| Symptom | Fix |
|---|---|
| Frontend types out of date | `rdt openapi`, commit both generated files. |
| `HttpResponse::` outside the response module | Return `ApiResponse` or `ApiError`. |
| Deal defaults hard-coded | Read `DealSettings` from `AppState`. |
