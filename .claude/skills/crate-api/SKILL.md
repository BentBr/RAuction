---
name: crate-api
description: Use when working on the rauction-api crate - the read-only actix-web HTTP API under /api/v1 - its routes, query validation, response envelope and error shape, the deal cache, the OpenAPI annotations, the container and healthcheck, and how its handler tests run.
paths:
  - "crates/api/**"
---

# crate-api (`rauction-api`)

The read-only actix-web server under `/api/v1`, with no authentication: the stack binds to localhost
or sits behind a reverse proxy. It may depend on `config`, `domain` and `persistence`; never on
`sqlx` (`crates/arch-tests/src/rules.rs`). It holds a `rauction_persistence::Db`, not a pool type.
Domain terms: `project-concepts`; lints and tests: `rust-foundations`.

## Layout

| Path | Content |
|---|---|
| `src/main.rs` | Binary: settings, `Db::connect`, `ensure_installation`, `HttpServer`. `--healthcheck` and `--get <path>` ask the API of the same container (no curl in the image). |
| `src/lib.rs` | `build_app(state, cors_origins)` (shared by the binary and the tests), `openapi()`. One `/api/v1` scope, Swagger UI at `/api/docs/`, the document at `/api/openapi.json`, JSON 404 fallback, CORS only when origins are configured. |
| `src/state.rs` | `AppState { db, clock, deals, deal_cache }`; `today()` is the UTC date of the injected clock; `require_market` (404). |
| `src/error.rs`, `src/response.rs` | `ApiError` (`invalid_parameter` 400, `not_found` 404, `unavailable` 503, `internal` 500) and the envelope `{ data, meta? }`; every list has `meta { page, size, total }`. Internal causes are logged, never returned. |
| `src/query/` | One struct per query string with a `validate()` into domain values; the `Checked<Q>` extractor turns every parse or range failure into a 400 naming the parameter. Text values are capped at 200 characters. |
| `src/routes/` | One file per route group, each with a `configure` function; handlers stay thin. |
| `src/dto/` | Wire types with `ToSchema`; prices are copper `i64`, times RFC 3339 UTC, sold figures are named `estimated_*`. |
| `src/deal_cache.rs` | Scored suggested buys per market and parameters. |
| `src/probe.rs` | Tiny std HTTP client used by the healthcheck. |
| `src/openapi_doc.rs` | The `ApiDoc` listing every path and schema. |

## Rules

- A handler returns `Result<ApiResponse<T>, ApiError>`, stays thin, and calls persistence read queries
  and `domain::deals::{score, rank}`. No SQL and no business rules inline.
- Bad input is 400 (page below 1, size outside 1 to 100, unknown sort or range, a bps above 10 000,
  `window_days` above 30, text above 200 characters), an unknown house is 404; never a 500.
- Time only from the injected `Clock`. `list_items` and `item_variants` get `state.today()`.
- Deal defaults come from `DealSettings`, not constants. The candidate query is slow on a large
  market and grows with the window, so the ranked result is cached per (market, parameters) until the
  market's newest `ok` scan changes (`read::newest_ok_scan`) or 5 minutes pass (injected clock), at
  most 64 entries. Do not remove the cache.
- Every handler carries a `#[utoipa::path]` with a description that says what the figures mean; a
  change to a route, DTO or query struct needs `rdt openapi` and the `fe/openapi.json` diff in the
  same commit (CI runs `rdt openapi-check`).
- Actix traps: two `web::scope("/api/v1")` on one `App` shadow each other (the route groups register
  through `configure` on the one scope); `routes/mod.rs` has the one module-level
  `#![expect(unreachable_pub)]` the route macros need.

## How to test

Handler tests (`crates/api/tests`) run on a per-test Postgres database with a `FixedClock`, seeded
through the persistence test fixtures (`#[path]` includes of `crates/persistence/tests/common`; the
test file declares them at its root because the fixtures reach `crate::common`). `tests/support`
builds the app from an `AppState` and returns status and JSON. Run
`./scripts/cargo-in-network.sh test -p rauction-api`. Unit tests (queries, cache, probe, errors) run
without a database.

## Container

`.docker/api.Dockerfile` follows the scanner image (pinned toolchain stage, cache mounts, non-root);
the healthcheck is `rauction-api --healthcheck`. Compose service `api` has the alias and
`VIRTUAL_HOST` `api.rauction.docker`, no host port, and receives only non-secret variables.
