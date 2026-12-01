---
name: crate-scanner
description: Use when working on the rauction-scanner binary crate - the scan loop over auction houses, the hot-window schedule, catalogue sync, daily prune, SIGTERM handling, the scanner Dockerfile and compose service, and its tests with a scripted source against Postgres. Triggers - scans stall or double-count, a change to what the scanner does at start or on shutdown.
paths:
  - "crates/scanner/**"
---

# crate-scanner (`rauction-scanner`)

The backend worker binary. It pulls snapshots and catalogue data from a source (the `blizzard` client
in production) and writes them through `persistence`. It may depend on `config`, `domain`,
`persistence` and `blizzard`; never on `sqlx`, actix or `utoipa` (`crates/arch-tests/src/rules.rs`).
Domain rules: `project-concepts`; lints and tests: `rust-foundations`.

## Rules

- All behaviour runs through the domain traits (`AuctionSource`, `CatalogueSource`) and an injected
  `Clock`, so tests use a scripted source and `FixedClock`. The wall clock and `std::env` are read only
  in `main` wiring and in `rauction-config`.
- Only the houses `BNET_HOUSE_SETS` names are scanned (`Scanner::new` and `scan_once` take the `HouseSet`s; `settings::house_sets` maps the configuration). At start and on every house-index refresh the configured houses the index lists are upserted and given their ruleset and faction (`markets::assign_sets`, which clears every other market). A house of the index that no set names is logged once at start (info) and never requested; a configured house the index lacks is logged (warn) and skipped. Without an index the stored markets the configuration names stand in.
- Scanning is house by house and kind by kind, never in parallel against Blizzard. One failed
  endpoint is recorded as a `failed` scan and the others go on; a 304 only moves the checked time.
- The catalogue sync and the prune each run in their own task, so neither delays a scan. The catalogue
  sync does the search pages, then single lookups for items without a row that were listed in the discovery window of 8 days (the retry period plus a day, derived from one constant) and the search missed (found items are
  stored; an ID no source knows becomes a placeholder with `lookup_failed_at` and is retried after 7
  days whether or not it is still listed; a transient failure leaves no trace), then a re-check of fallback names, then icons (only for items without one that are listed or in the same window). Items whose name came from the fallback namespace
  (`items.name_source = 'fallback'`) are looked up again once their last check is older than
  `ITEM_FALLBACK_RECHECK_DAYS`, oldest first, main namespace first: a main hit switches the source to
  `catalogue`, a fallback hit updates name and check time, a miss in both keeps the name and only moves
  the check time. Switching the fallback off does not remove stored names. Lookups are paced at one
  second divided by `ITEM_LOOKUPS_PER_SECOND` (items, not requests: a fallback lookup is a second
  request). The prune waits for the first scan round,
  runs once per UTC day in bounded batches (`PruneLimits`), pauses between batches and ends at the next
  batch boundary on a stop request; a later run continues.
- `Scanner::with_stats_retention_days` (the app passes `RETENTION_ITEM_STATS_DAYS`) goes to every snapshot write as the statistics bound of `store_snapshot_with`; `check_endpoint` takes it as `Option<u16>`, `scan_once` passes `None`.
- SIGTERM and SIGINT finish the house in progress and exit 0. `run` installs the signal handlers before it connects to anything and hands the observer to `serve`; a request during start-up (database, installation check, client) ends the scanner with success before any scan (`tests/startup_shutdown.rs` drives `serve` against a database that never answers).
- Logs never contain the client secret, the token or the database URL.
- Which endpoint is due when is decided by the pure schedule in `rauction-domain`; the settings come
  from `rauction-config`.

## Running

- Image: `.docker/scanner.Dockerfile` (multi-stage, final image runs as a non-root user, no port).
- Compose service `scanner` in `compose.yaml`: starts after the migrator completed, `restart:
  unless-stopped`, reads `.env` for the `BNET_*` credentials, long `stop_grace_period` so the current
  house can finish.
- `docker compose up -d --build scanner`; logs with `docker compose logs scanner`.

## How to test

Tests live in `crates/scanner/tests/` with a scripted fake source and `FixedClock` against a per-test
Postgres database. Run `./scripts/cargo-in-network.sh test -p rauction-scanner`. Cover the first
round storing everything, an unchanged round, a failing endpoint with the others still stored,
a vanished house, prune windows and batches, the background prune not delaying a round, catalogue
paging and the lookup of missing items. A live check is
`docker compose up -d --build scanner` and a query on the `scans` table.

## Common mistakes

| Symptom | Fix |
|---|---|
| Sales counted twice after a restart | A `Last-Modified` already stored must stay `Duplicate`; never bypass `store_snapshot`. |
| Scan stalls on the catalogue (or the reverse) | Keep the catalogue sync in its own task. |
| Wall clock or `std::env` in the crate | Use `Clock` and `rauction-config`. |
