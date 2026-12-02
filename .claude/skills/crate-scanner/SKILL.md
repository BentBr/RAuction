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
- `Scanner::run_due` orders the due endpoints by the house's place in `BNET_HOUSE_SETS` (first set first; also when the index fails and the stored markets stand in, `known_houses` keeps that order), items before commodities of the same house, and checks every endpoint due at the start of the round before looking again, so a house waits at most one round (no starvation). Each stored snapshot logs one info line (`store.rs`: distinct listings, inserted, updated, unchanged, closed, `elapsed_ms`) and the per-step times at debug. `StoreSetup` (statistics retention, timer) goes to every write; `Scanner::with_timer` takes the monotonic clock `app.rs` also gives the catalogue.
- Scanning is house by house and kind by kind, never in parallel against Blizzard. One failed
  endpoint is recorded as a `failed` scan and the others go on; a 304 only moves the checked time. A 404 for an
  endpoint without a stored snapshot (a house that never held a listing, such as Hardcore) moves only the checked
  time too: no scan row, and `Scanner::next_after` waits a whole interval for any endpoint with nothing stored. An empty
  first snapshot is stored as an ordinary `ok` scan. Tests: `tests/empty_houses.rs`.
- The catalogue sync and the prune each run in their own task, so neither delays a scan. `catalogue_loop` (`crates/scanner/src/catalogue_loop.rs`, `CatalogueTiming`) runs `sync_search` (classes and search pages, no listings needed) at once and `sync_listed` (names the search missed, fallback re-check, tooltips, icons) only after the first scan round has stored its listings (the `first_round` watch the prune also waits on), for at most `first_round_wait` (30 minutes) so a failing or slow round cannot hold it back; a sync whose `ListedSync.had_listings` is false (`catalogue::has_active_listings`) is repeated after `soon` (10 minutes) running only `sync_listed` again, one that had listings after `period` (24 h, search due again), a failed one after `retry` (1 h); a failed search does not keep `sync_listed` from running in that cycle, and listings that are stored when the loop starts (a restart) skip the wait for a fresh round; that is decided before the search, so listings the first round stores while the search runs do not open it. `sync_catalogue` is both parts in a row. Tests: `tests/catalogue_loop.rs`. The catalogue
  sync does the search pages, then single lookups for items without a row that were listed in the discovery window of 8 days (the retry period plus a day, derived from one constant) and the search missed (found items are
  stored; an ID no source knows becomes a placeholder with `lookup_failed_at` and is retried after 7
  days whether or not it is still listed; a transient failure leaves no trace), then a re-check of fallback names, then the tooltip pass, then icons (only for items without one that are listed or in the same window). Items whose name came from the fallback namespace
  (`items.name_source = 'fallback'`) are looked up again once their last check is older than
  `ITEM_FALLBACK_RECHECK_DAYS`, oldest first, main namespace first: a main hit switches the source to
  `catalogue`, a fallback hit updates name and check time, a miss in both keeps the name and only moves
  the check time. Switching the fallback off does not remove stored names. Lookups are paced at one
  second divided by `ITEM_LOOKUPS_PER_SECOND` (items, not requests: a fallback lookup is a second
  request). The prune waits for the first scan round,
  runs once per UTC day in bounded batches (`PruneLimits`), pauses between batches and ends at the next
  batch boundary on a stop request; a later run continues.
- `Scanner::with_stats_retention_days` (the app passes `RETENTION_ITEM_STATS_DAYS`) goes to every snapshot write as the statistics bound of `store_snapshot_with`; `check_endpoint` takes it in a `StoreSetup` (`stats_days: Option<u16>` and the timer), `scan_once` passes `StoreSetup::default()` (unbounded).
- Scan round logging (`round_log.rs`, `RoundLogger::decide`, pure and unit tested): a round that stored, failed or rejected something is an info line, quiet rounds are debug lines, the first round after start is always info, and at most every 10 minutes one info summary counts the quiet checks (never zero; it carries the age of the oldest stored publication, `Scanner::oldest_publication`, and `Scanner::next_expected_publication`). Catalogue passes log through `progress.rs` (`Progress`: a start line, then a line every 1,000 items or 60 seconds, timed by the injected `MonotonicClock`; `CatalogueClocks` carries the wall and the monotonic clock into the loop).
- SIGTERM and SIGINT finish the house in progress and exit 0. `run` installs the signal handlers before it connects to anything and hands the observer to `serve`; a request during start-up (database, installation check, client) ends the scanner with success before any scan (`tests/startup_shutdown.rs` drives `serve` against a database that never answers).
- Logs never contain the client secret, the token or the database URL.
- Which endpoint is due when is decided by the pure schedule in `rauction-domain`; the settings come
  from `rauction-config`.

## Tooltips

The tooltip pass (`crates/scanner/src/tooltip_sync.rs`) runs inside `sync_catalogue` after the name passes and before icons, at the same
lookup pace. It asks `CatalogueSource::tooltip` for the items `items_needing_tooltip` returns: named items
that are listed or seen in the discovery window and have no row, a miss older than the retry period (7 days),
a Classic tooltip older than `ITEM_FALLBACK_RECHECK_DAYS`, or a Forever tooltip older than
`ITEM_TOOLTIP_RECHECK_DAYS`. A found tooltip is stored, a lookup that finds none stores a miss (a row without a
body), a failed request stores nothing and the item is skipped for the rest of the pass and retried at the next
sync, an authentication failure ends the sync, and five failed requests in a row that say the service is unavailable or throttling (`MAX_CONSECUTIVE_FAILURES`, `SourceError::is_throttling`: connection and timeout errors, HTTP 408, 429, 5xx) end the pass for this sync; an error of one item (decode error, another 4xx) leaves that count unchanged and has its own limit (`MAX_CONSECUTIVE_ITEM_ERRORS`, 100: the pass stops for the sync with a log line); a 404 and any answer reset both counts. A name lookup that stores a tooltip clears the item's failed tooltip lookup (`store_tooltip`). The name, re-check, icon and tooltip passes follow the same rule (`Attempts` in `item_lookup.rs`) and record every failed lookup per item and pass (`lookup_failures`), so the next candidate list asks failed items last and never-tried ones first. Results go through
`upsert_tooltip`, so a re-check that finds nothing or only Classic keeps a stored better tooltip until the same result
repeats at least the retry period after it was first seen (whichever pass sees it). A placeholder (no namespace knows the item) gets a recorded miss from the name pass,
so the API can tell it from "not fetched yet". A stop request ends the pass at the next item. The name passes
store the tooltip of the document they fetch, so an item they resolved is not asked for again. One
`item tooltip pass finished` line gives `looked_up`, `stored`, `missed`, `failed` and `stopped_by_failures`. `sync_catalogue` takes the
tooltip period after the fallback one. Tests: `crates/scanner/tests/tooltip_sync.rs` with the scripted fake
(`tooltips`, `tooltip_failures`, `tooltip_calls`).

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
