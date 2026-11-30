---
name: crate-blizzard-scanner
description: Use when working on the rauction-blizzard HTTP client or the rauction-scanner binary (both planned) - OAuth token caching and 401 retry, the Forever routes and namespaces, snapshot download with If-Modified-Since, wire parsing into Listing values, skipped auctions, catalogue sync and icons, scan_once and ScanReport, prune, SIGTERM handling, wiremock fixtures, and the scanner Dockerfile and compose service.
paths:
  - "crates/blizzard/**"
  - "crates/scanner/**"
---

# crate-blizzard-scanner (`rauction-blizzard`, `rauction-scanner`, planned)

`blizzard` is the HTTP client behind the domain traits; `scanner` is the backend worker binary that
pulls from it and writes through `persistence`. Routes and payloads: `project-concepts`. Lints and
tests: `rust-foundations`. Plan Tasks 7, 8, 9. Matrix: `blizzard` -> `domain`; `scanner` -> `config`,
`domain`, `persistence`, `blizzard`. Neither may use `sqlx`, actix or utoipa.

## blizzard

- `BlizzardConfig { client_id, client_secret, oauth_url, api_url, namespace_dynamic, namespace_static,
  locale, ruleset_id }`; `BlizzardClient::new(cfg, clock)` implements `AuctionSource` and
  `CatalogueSource`.
- reqwest with gzip, 120 s timeout. Token cached behind a `tokio::sync::Mutex`, refreshed when under 5
  minutes remain or after one 401 (the request is retried once; a second 401 is `SourceError::Auth`).
- Routes exactly as in the spec, including the trailing slash on the house index
  `/data/wow/ruleset/{id}/auctions/`. Item auctions at `.../auctions/{house}`, commodities at
  `.../auctions/{house}/commodities`.
- `since` is sent as `If-Modified-Since` in HTTP-date format; 304 is `Snapshot::NotModified`.
  `modified_at` comes from `Last-Modified`; a 200 without it is `SourceError::Decode`.
- Item unit price is `buyout / quantity` rounded down; commodities read `unit_price`. Auctions without
  buyout or unit price, or with quantity 0, are skipped and counted in `skipped`. Unknown `time_left` is
  `Decode`. 429 and 5xx are `Status(code)`; truncated JSON is `Decode`.
- Deserialize straight into typed structs (snapshots are tens of MB); never build a generic JSON tree.
- The secret and the token never appear in errors, logs or `Debug` output.
- Catalogue: item search is `GET /data/wow/search/item?namespace=<static>&orderby=id&_pageSize=1000&id=[<after_id+1>,]`
  (keyset by ID, page numbers are capped); names from `name.<BNET_LOCALE>` with `en_US` fallback; media
  404 gives `None`.

## scanner

- `main`: load config, connect, `ensure_installation`, then `tokio::time::interval(interval_seconds)`;
  each tick calls `scan_once(pool, source, clock)` returning `ScanReport { stored, unchanged, failed,
  rejected }`.
- `scan_once` goes house by house, kind by kind (never in parallel against Blizzard). `Err` calls
  `record_failure` and continues; `NotModified` calls `markets::touch_checked`. A house that vanishes
  from `houses()` is no longer scanned but stays in `markets`.
- `sync_catalogue(pool, source, clock, lookups_per_second)` runs at start and every 24 h in its own
  task so it never delays a scan; it stops at the first empty page. `prune(pool, clock, settings)` runs
  after the first scan of each UTC day.
- SIGTERM finishes the current house and exits 0. No HTTP port: health is the age of `last_checked_at`
  as reported by the API.
- Dockerfile `.docker/scanner.Dockerfile`: multi-stage, final image non-root. Compose service
  `scanner`: `depends_on` migrator completed, `restart: unless-stopped`, `env_file: .env`.

## How to test

- `blizzard`: wiremock with trimmed fixtures in `crates/blizzard/tests/fixtures/` (about 20 auctions:
  one with `bonus_lists`, one with `modifiers`, one bid-only, one quantity 0). Cases: token reuse and
  refresh, 401 then 200, 401 twice, 304, 429, 503, truncated body, no `Last-Modified`, no secret in
  `format!("{err:?}")`.
- `scanner`: a scripted `FakeSource` and `FixedClock` against Postgres through
  `./scripts/cargo-in-network.sh test -p rauction-scanner`. Cases: two houses both kinds, all
  not-modified, one house failing with 503 (others still stored), prune windows, 2500 catalogue items in
  pages of 1000.
- Live check: `docker compose up -d --build scanner`, then query `scans`.

## Common mistakes

| Symptom | Fix |
|---|---|
| 404 on the house index | The trailing slash is required there. |
| Sales counted twice after a restart | Same `Last-Modified` must be `Duplicate`; do not bypass `store_snapshot`. |
| Scan stalls the catalogue (or the reverse) | Keep catalogue sync in its own task. |
| Wall clock or `std::env` in the crate | Use `Clock` and `rauction-config`. |
