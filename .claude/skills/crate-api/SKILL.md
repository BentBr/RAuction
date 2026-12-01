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
| `src/error.rs`, `src/response.rs` | `ApiError` (`invalid_parameter` 400, `not_found` 404, `unavailable` 503 with `Unavailable` "not reachable" and `Timeout` "did not answer in time", `internal` 500; `Clone`, the storage cause is an `Arc`) and the envelope `{ data, meta? }`; every list has `meta { page, size, total }`. A `PersistenceError` that `is_unavailable()` (pool timeout or closed, lost connection, statement timeout) becomes 503, any other 500. Internal causes are logged, never returned. |
| `src/query/` | One struct per query string with a `validate()` into domain values; the `Checked<Q>` extractor turns every parse or range failure into a 400 naming the parameter (a value that does not parse is found pair by pair). Text values (`search`, `quality`, `variant`) are at most 200 characters without control characters. Bounds are enforced and also declared with `#[param(minimum, maximum)]` so they are in the OpenAPI document. |
| `src/routes/` | `rulesets.rs` (`/rulesets`, `/rulesets/{key}/items`, `.../items/{item_id}`) and `ruleset_deals.rs` (`/rulesets/{key}/deals`: the three markets' cached deals merged by `deal_order`, each with `faction` and `house_id`, optional `faction` filter) next to the market routes. One file per route group, each with a `configure` function; handlers stay thin. |
| `src/dto/` | Wire types with `ToSchema`; prices are copper `i64`, times RFC 3339 UTC, sold figures are named `estimated_*`. A field that is always sent but may be `null` carries `#[schema(required = true)]` so generated clients read `T \| null`. A scan's `error` is a category (`FailureKind` of the domain), never the stored text. |
| `src/deal_cache.rs` | Scored suggested buys per market and parameters. One computation per key; requests that wait for it get its failure too; a gate entry is removed by a drop guard when its last request ends, also when cancelled. |
| `src/probe.rs` | Tiny std HTTP client used by the healthcheck. |
| `src/openapi_doc.rs` | The `ApiDoc` listing every path and schema. |

## Rules

- Rulesets: `AppState.house_sets` (configuration order, set with `with_house_sets`) gives the keys and display names; `require_ruleset(key)` is 404 for a key that is not configured or whose houses are not stored. Users pick a ruleset; the market routes (listings, history, scans, and the per-market items and deals) stay for the faction's house. A ruleset item row always carries the three faction objects (`min_price` null when not listed there) plus `lowest_price` and `spread`; their query validation shares `query/items.rs::item_filter` with the market list.
- A handler returns `Result<ApiResponse<T>, ApiError>`, stays thin, and calls persistence read queries
  and `domain::deals::{score, rank}`. No SQL and no business rules inline.
- Bad input is 400 (page below 1, size outside 1 to 100, unknown sort or range, a bps above 10 000,
  `window_days` above 30, text above 200 characters), an unknown house is 404; never a 500.
- Time only from the injected `Clock`. `list_items` and `item_variants` get `state.today()`.
- Deal defaults come from `DealSettings`, not constants. The candidate query is slow on a large
  market and grows with the window, so the ranked result is cached per (market, parameters) until the
  market's newest `ok` scan changes (`read::newest_ok_scan`) or 5 minutes pass (injected clock), at
  most 64 entries. Do not remove the cache.
- The item detail carries the item-level sold per day (`read::item_row`); listings, history and detail 404
  for an item `read::item_exists` does not know, and answer an empty list (the detail one priceless
  variant) for a known one without rows.
- `API_DB_STATEMENT_TIMEOUT_MS` (default 5000) is set where `main` builds the `Db`
  (`Db::connect_with` with `ConnectOptions`); a cancelled statement is 503, not 500.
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
builds the `AppState` (`support/http.rs` sends requests and returns status and JSON, `support/seed.rs`
registers markets; a test file includes only the parts it uses, because unused helpers fail the
clippy gate). No SQL under `crates/api`: statements a test needs live in the persistence fixtures.
`tests/unavailable.rs` holds a table lock and a short statement timeout to prove the 503; `tests/cors.rs`
checks that CORS is absent without configured origins. Run
`./scripts/cargo-in-network.sh test -p rauction-api`. Unit tests (queries, cache, probe, errors) run
without a database.

## Container

`.docker/api.Dockerfile` follows the scanner image (pinned toolchain stage, cache mounts, non-root);
the healthcheck is `rauction-api --healthcheck`. Compose service `api` has the alias and
`VIRTUAL_HOST` `api.rauction.docker`, no host port, and receives only non-secret variables.
