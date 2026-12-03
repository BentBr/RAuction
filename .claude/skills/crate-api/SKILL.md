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
| `src/lib.rs` | `build_app(state, cors_origins)` (shared by the binary and the tests), `openapi()`. One `/api/v1` scope, Swagger UI at `/api/docs/`, the document at `/api/openapi.json`, JSON 404 fallback, CORS only when origins are configured, response compression. |
| `src/compression.rs` | `vary_accept_encoding`, the `middleware::from_fn` wrapped around actix-web's `Compress`: it names `Accept-Encoding` in `Vary` on the answers `Compress` left unencoded (`Compress` adds it only when it encodes). |
| `src/state.rs` | `AppState { db, clock, deals, deal_cache }`; `today()` is the UTC date of the injected clock; `require_market` (404). |
| `src/error.rs`, `src/response.rs` | `ApiError` (`invalid_parameter` 400, `not_found` 404, `unavailable` 503 with `Unavailable` "not reachable" and `Timeout` "did not answer in time", `internal` 500; `Clone`, the storage cause is an `Arc`) and the envelope `{ data, meta? }`; every list has `meta { page, size, total }`. A `PersistenceError` that `is_unavailable()` (pool timeout or closed, lost connection, statement timeout) becomes 503, any other 500. Internal causes are logged, never returned. |
| `src/query/` | One struct per query string with a `validate()` into domain values; the `Checked<Q>` extractor turns every parse or range failure into a 400 naming the parameter (a value that does not parse is found pair by pair). Text values (`search`, `quality`, `variant`) are at most 200 characters without control characters. Bounds are enforced and also declared with `#[param(minimum, maximum)]` so they are in the OpenAPI document. |
| `src/routes/` | `rulesets.rs` (`/rulesets`, `/rulesets/{key}/items`, `.../items/{item_id}`) and `ruleset_deals.rs` (`/rulesets/{key}/deals`: the three markets' cached deals merged by `deal_order`, each with `faction` and `house_id`, optional `faction` filter) next to the market routes. One file per route group, each with a `configure` function; handlers stay thin. |
| `src/dto/` | Wire types with `ToSchema`; prices are copper `i64`, times RFC 3339 UTC, sold figures are named `estimated_*`. A field that is always sent but may be `null` carries `#[schema(required = true)]` so generated clients read `T \| null`. A scan's `error` is a category (`ScanFailure` of the domain), never the stored text. Fixed value sets the domain owns are served as the domain enum itself (`Faction`, `TooltipSource`, `Stat`, `HistoryRange`, `ScanStatus`, `SnapshotKind`, `TimeLeft`, `ScanFailure`: `rauction-domain` with its `openapi` feature derives their schema); only API concepts are enums of this crate (`SortColumn`, `RulesetSortColumn`, `HealthStatus`, `ErrorCode`). Every enum has an `ALL` list; `tests/openapi_enums.rs` fails when an enum schema of the document and its Rust enum differ, or a value list appears that is no named enum schema. |
| `src/fee_rates.rs` | `fee_rates(&DealSettings, faction)`: the `FeeRates` (cut and deposit rate) of a market, neutral or standard; a configured value outside its range is `ApiError::Misconfigured` (500). Used by the deal parameters and the item page. |
| `src/deal_cache.rs` | Scored suggested buys per market and parameters. One computation per key; gates are keyed by parameters and scan, so a newer scan never joins an older computation, and `store` never replaces an entry of a newer scan with a result for an older one; requests already waiting get its failure too, later ones compute again (the gate is detached when the computation ends); a gate entry is also removed by a drop guard when its last request ends, also when cancelled. |
| `src/request_id.rs` | `RequestId` (extractor), the `request_id_middleware` (`middleware::from_fn`, wrapped outermost) that keeps a valid UUID from the incoming `X-Request-Id` or generates one and sets the response header on every response, and `RequestSpan`, the `TracingLogger` root span whose `request_id` field is that ID (a rejected request logs one info line, a failed one a warn line, inside the span). |
| `src/probe.rs` | Tiny std HTTP client used by the healthcheck. |
| `src/openapi_doc.rs` | The `ApiDoc` listing every path and schema. |

## Rules

- Rulesets: the database (`markets.ruleset` / `faction`, written by the scanner) decides which rulesets exist
  and which houses belong to them; `require_ruleset(key)` is 404 for a key no stored market names.
  `AppState.house_sets` (set with `with_house_sets`) only names and orders: `ruleset_name`, `ruleset_position`
  (unknown keys sort last and show the key). The ruleset routes are empty or 404 until the scanner has run once
  after an upgrade. Users pick a ruleset; the market routes (listings, history, scans, and the per-market items
  and deals) stay for the faction's house. A ruleset item row always carries the three faction objects
  (`min_price` null when not listed there) plus `lowest_price` and `spread`; their query validation shares
  `query/items.rs::item_filter` with the market list. The item list takes `factions` (comma-separated subset of
  `alliance`, `horde`, `neutral`, default all; empty, unknown or repeated names are a 400 naming `factions`, a
  `price_<faction>` sort of an unselected faction a 400 naming `sort`): only the selected factions count for
  `lowest_price`, `spread`, `listed_only`, the price filter and the price, quantity, sold per day and spread
  sorts, while the three faction objects keep their real figures (`RulesetItemQuery.factions` in persistence).
- Expected publication: every per-kind status (`KindStatusDto`, in `/markets` and `/rulesets`) carries `next_expected_at` = `rauction_domain::next_expected(last_modified, now, period)`: the last publication plus `SCAN_EXPECTED_PERIOD_SECONDS` (`AppState::with_expected_period_seconds`, `ScanTiming`), moved forward by whole periods while in the past (the schedule's own rule, not a second implementation), null when nothing was published. A `RulesetDto` adds `last_scan_at` (newest `last_checked_at` over its houses and kinds: a successful check, stored or unchanged) and `next_expected_at` (the earliest of the houses' ones). Tests: `tests/next_expected.rs`.
- Health: `GET /health` is always 200 while the process runs and reports `status` (`ok` or `degraded`), `db_ok`, `db_latency_us` (probe `read::ping`), `server_duration_us`, `scanner_ok`, `last_check_age_seconds`, `last_scan_age_seconds` (`read::scanner_activity`) and `request_id`. Durations come from the injected `MonotonicClock` (`AppState.monotonic`, `StepMonotonic` in tests: the handler reads it four times, so a step of 250 us gives 250 us for the probe and 750 us in total), ages from the injected `Clock`. The scanner is alive when the newest check is younger than twice `SCAN_INTERVAL_SECONDS` (`ApiSettings.scan_interval_seconds`, `AppState::with_scan_interval_seconds`).
- Item tooltip: `GET /items/{item_id}/tooltip` (`routes/tooltip.rs`, `dto/tooltip.rs`) returns `ItemTooltipDto`
  (`item_id`, `name` as `Item #<id>` when unnamed, `quality`, `level`, `required_level`, `icon_url`, `class_id`,
  `subclass_id`, `tooltip`, `source`, `fetched_at`). `TooltipDto` mirrors `rauction_domain::Tooltip` field by field:
  every text and the price are required-nullable, every list is always present, `source` is the domain's `TooltipSource`
  enum (`forever`, `classic`). 200 with `tooltip`, `source` and `fetched_at` null for a known item never fetched; a miss has
  `tooltip` and `source` null and the lookup time (also a placeholder). A stored body of an outdated shape or one that does not decode reads as not fetched (200, `fetched_at` null, never 500). There is no `max_stack`. The route is not under a market: an item is known with a
  catalogue row, any listing or any daily row (`read::item_tooltip`), else 404; a malformed ID is 400. A 200 carries
  `Cache-Control: public, max-age=3600`, an error carries none. Tests: `tests/tooltip.rs`.
- Variant labels: every variant key the API returns has a `variant_label` next to it (`VariantDto`, `DealDto`; `null`
  or `{ name, stats }`, always sent, `dto/variant_label.rs` over `rauction_domain::describe`). `stats` is the domain's `Stat` enum (snake_case, an enum in OpenAPI). The raw key stays
  the identifier, also in query parameters. The item list's `cheapest_variant` has `cheapest_variant_label`.
  A variant is one suffix (bonus lists only, no scaling modifier), so an item without suffixes has exactly the plain
  variant. The `variant` parameter of listings, history and sales goes through `Variant::normalized`: a key in the older form
  with a scaling modifier (`m:28=7566`, `b:12719;m:28=5249`, from a bookmark) selects its current key instead of
  nothing (`query/series.rs`; tests `tests/variant_merge.rs`, `tests/variant_labels.rs`).
- Compression: every answer (JSON, the error envelope, health, the OpenAPI document, the Swagger assets) is encoded by actix-web's `Compress` as the request's `Accept-Encoding` asks. The workspace enables only `compress-zstd` and `compress-gzip` (gzip brings deflate; no brotli). The client's highest q-value wins, zstd before gzip before deflate on a tie; no header, `identity` or only unsupported encodings give the plain body; `identity;q=0` with nothing supported is a 406 in plain text from the middleware. There is no minimum size, so the small health answer is encoded too; images other than SVG and video are never encoded. An encoded answer is chunked (no `Content-Length`), so a proxy must speak HTTP/1.1 to the API. Every answer has exactly one `Accept-Encoding` in `Vary`. No setting controls any of it. That is the answer to a direct client. The frontend's nginx (`.docker/fe/nginx.conf`) splits the work: a `map` on the client's `Accept-Encoding` sends the API `Accept-Encoding: zstd` when zstd is listed with a q above 0 and no header otherwise, so zstd answers pass through untouched and everything else arrives plain and is gzipped by nginx at level 6 (only 200, 403 and 404 of at least 256 bytes, so an error or the health answer stays plain for a gzip-only client). `gzip_vary` is off in that location because the API's `Vary` lines, also the CORS ones, pass through and already name `Accept-Encoding`. Nothing checks the nginx behaviour automatically beyond `nginx -t` in the CI `fe-image` job. Tests: `tests/compression.rs` (decodes with the `zstd` and `flate2` dev-dependencies, the versions actix-http uses).
- A handler returns `Result<ApiResponse<T>, ApiError>`, stays thin, and calls persistence read queries
  and `domain::deals::{score, rank}`. No SQL and no business rules inline.
- Bad input is 400 (page below 1, size outside 1 to 100, unknown sort or range, a bps above 10 000,
  `window_days` above 30, text above 200 characters), an unknown house is 404; never a 500.
- Time only from the injected `Clock`. `list_items` and `item_variants` get `state.today()`.
- Both deals routes return `settings { applied, defaults }` next to `data` and `meta` (`SettingsResponse`, `DealSettingsDto`): the five request thresholds as used and as configured, plus the optional filters (`class`, `subclass`, `max_sold_per_day`, `price_min`, `price_max`, `max_cost`; `null` when not given and in `defaults`); the cut is not part of it. The filters are validated in `query/deals.rs` (`subclass` needs `class`; `price_min` at most `price_max`; `max_cost` at least 1; `max_sold_per_day` not below the applied minimum, checked in `params`), travel in `DealParams.filter` (only the category is part of the cache key); rows carry `capped_by_cost`. Both routes also take `item_id` (at least 1, else a 400 naming it): only the deals of that item, every variant, in every requested house; it is a `DealFilter` field applied by `score` to the cached candidates (not part of the cache key, not echoed in `settings`), and an item without a deal is an empty list, not a 404. A deal row has `reference_price` (the usual price: the median of the daily median estimated sold prices) and `suggested_price` (the usual price, capped one copper below the cheapest listing that stays); `expected_profit` is computed from the suggested price. It also has `net_price` (the suggested price minus the cut of one unit), `cut` (the house's share of the whole quantity), `discount_bps` (how far `buy_up_to` is below the usual price after the cut) and `deposit` (posting the whole quantity as one auction at the house's deposit rate; required-nullable: `null` while the item's vendor price is not known; not subtracted from the profit). Tests: `tests/deal_lookup.rs`, `tests/fees.rs`.
- Fees on the item page: every faction object of `/rulesets/{key}/items/{item_id}` has `fees` (`SaleFeesDto`: `cut_bps`, `cut`, `net_price`, `deposit_bps`, `deposit`) for selling one unit at that faction's `min_price`. The rates are always present; `cut` and `net_price` are `null` when the faction does not list the item; `deposit` does not depend on the listed price and is `null` only while the vendor price is unknown (1 for an item vendors do not buy). The DTO is built from `rauction_domain::unit_sale_fees`; this crate does no money arithmetic of its own. Tests: `tests/fees.rs`.
- Deal defaults come from `DealSettings`, not constants. The auction house cut and deposit rate are chosen by the market's stored faction (`state.require_market` returns it; `DealsRequest::params(&settings, faction)` applies `fee_rates`): neutral takes `ah_cut_neutral_bps` and `ah_deposit_neutral_bps`, anything else `ah_cut_bps` and `ah_deposit_bps`; the ruleset route scores each of its three houses with its own faction. The discount threshold is measured against the usual price after the cut, in the candidate query and in `score` alike, so the cut is part of the cache key. The candidate query is slow on a large
  market and grows with the window, so the candidates (`Vec<DealInput>`) are cached per (market, UTC day, window, minimum days, minimum sold, minimum discount, cut, class, subclass) - scoring, the share cap, the deposit rate, the item, sold, price and cost filters and the ranking run per request on them - until the
  market's newest `ok` scan changes (`read::newest_ok_scan`) or 5 minutes pass (injected clock), at
  most 64 entries. Do not remove the cache.
- The item detail carries the item-level sold per day (`read::item_row`); listings, history, sales and detail 404
  for an item `read::item_exists` does not know, and answer an empty list (the detail one priceless
  variant) for a known one without rows.
- History and sales (`routes/history.rs`, `routes/sales.rs`) share `HistoryQuery` (`variant`, `range`: `day`, `week`, `all`, default `week`; anything else, `month` and `quarter` included, is a 400 naming `range`). History points are `{ at, min_price, median_price, quantity }` without a sold figure; `/markets/{house_id}/items/{item_id}/sales` returns `{ at, estimated_sold }` (`SalesPointDto`): per scan for `day` and `week` (0 when listed and nothing sold, a point also for a scan the item sold out in), per UTC day for `all`. A scan has the identical `at` in both, so a client can put both series on one time axis. Tests: `tests/sales.rs`, `tests/items.rs`.
- `main` builds the `Db` with `Db::connect_read_only` (every connection starts with `default_transaction_read_only = on`; a write is refused by Postgres, SQLSTATE 25006) and checks the region with `verify_installation` (read only; a database without a region passes). `API_DB_STATEMENT_TIMEOUT_MS` (default 5000) is set there too (`ConnectOptions`); a cancelled statement is 503, not 500.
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
builds the `AppState` over the harness's read-only handle (`TestDb::read_only`; fixtures seed through the writable `TestDb::pool`), so the suite proves the routes work read-only (`support/http.rs` sends requests and returns status and JSON, `support/seed.rs`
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
