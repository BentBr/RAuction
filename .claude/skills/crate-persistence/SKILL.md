---
name: crate-persistence
description: Use when editing the rauction-persistence crate or its SQL - migrations/0001_init.sql and the tables, pool connect and the Db handle, ensure_installation and InstallationMismatch, markets upsert and touch_checked, the transactional scan writer (store_snapshot, record_failure, ScanResult), catalogue upserts, prune, the SQLx offline cache, and the per-test database harness.
paths:
  - "crates/persistence/**"
  - "migrations/**"
  - ".sqlx/**"
---

# crate-persistence (`rauction-persistence`)

The only crate with SQL (`query!` / `query_as!`). It implements storage for the domain types and holds
no business rules. It depends on `domain` only, never on actix or `utoipa`
(`crates/arch-tests/src/rules.rs`). Domain: `project-concepts`; lints, `.sqlx` workflow and test
harness: `rust-foundations`. The migrator that applies the schema: `crate-migrator`.

## Schema

`migrations/0001_init.sql` and the later numbered files. All timestamps are `timestamptz`, prices
`bigint` copper. Tables: `installation` (one row), `markets` (house ID, name, checked and modified
times per kind), `scans` (status `ok`, `failed`, `rejected`; unique per house, kind and
source-modified time where `ok`), `listings` (keyed by house and auction ID), `sales_est`,
`item_stats`, `item_daily`, `item_classes`, `item_subclasses`, `items`.

## API (`crates/persistence/src/lib.rs` re-exports the main items)

- `connect(url)` returns the raw pool; `Db::connect(url)` wraps it in `Db`, which derefs to the pool.
  Binaries that may not depend on sqlx hold a `Db`. A bad URL is `InvalidUrl` and never echoes the URL.
- `ensure_installation(pool, region, ruleset_id)`: inserts when empty, returns
  `PersistenceError::InstallationMismatch { stored, configured }` when a different pair is stored.
- `markets::upsert(houses)`, `markets::list` (`MarketRow`), `markets::touch_checked`.
- `store_snapshot(...)` returns `ScanResult` (`Stored`, `Duplicate`, `Stale`, `Rejected`);
  `record_failure` writes a `failed` scan row.
- `catalogue::{upsert_items, upsert_classes, items_missing_icon, set_icon}`: `upsert_items` never
  overwrites a stored `icon_url` and never blanks a stored name or quality, and clears
  `lookup_failed_at`; `set_icon` with `None` stores an empty string.
- `catalogue::upsert_resolved_item(pool, &ResolvedItem, now)` stores an item from a single lookup with
  its source; `upsert_items` (the search pass) always stores `catalogue`, so a fallback item that
  Forever lists switches to Forever's name. Both set `name_checked_at = now`.
  `catalogue::items_due_for_name_check(pool, checked_before, limit)` returns `fallback` items whose
  `name_checked_at` is strictly before `checked_before`, oldest first;
  `catalogue::record_name_checked(pool, item, now)` moves only the check time (a miss in every
  namespace never blanks the name). Rows stored before `name_source` existed are `catalogue`.
- `catalogue::items_to_resolve(pool, retry_before, limit)`: listed item IDs (an active listing or any
  `item_daily` row) with no `items` row, or only a placeholder (empty name; a named row is never returned) whose `lookup_failed_at` is before
  `retry_before`. `catalogue::record_lookup_failed(pool, item, now)` stores an empty placeholder row
  with class and subclass -1 (class 0 is Consumable), or moves the failure time of the placeholder
  that is there; a row that has a name is not touched. Placeholders still appear in
  `items_missing_icon`, so their icon lookup runs.
- `prune::prune_batch(pool, now, &Retention, limit)` deletes at most `limit` expired rows per table,
  oldest first, each statement committing on its own, and returns `Pruned` counts with `more` set when
  a table delivered a full batch. A row exactly on the boundary stays; active listings and `item_daily`
  are never pruned. A scan past the scans window first loses its statistics and sales (whatever their own age) within the same per table limit and is deleted only when it has none, so its `ON DELETE CASCADE` never does bulk work.

## Scan writer rules (one transaction, `crates/persistence/src/scan_writer.rs`)

1. Under a per house and kind advisory lock: an `ok` scan with the same house, kind and `modified_at`
   exists: `Duplicate`. A `modified_at` older than the newest `ok` scan: `Stale`, nothing written.
2. Previous `ok` scan had at least 1000 listings and the new one has under half, or the new one is
   empty and the previous `ok` scan was not (a missing `auctions` key parses as zero listings, so this
   applies to houses of any size): insert one `rejected`
   row (none if the same snapshot was already rejected), change nothing else, `Rejected`. If a
   `rejected` scan is newer than the newest `ok` one and older than this snapshot, the shrink is
   confirmed: store normally.
3. Insert the scan row; stage listings in a temp table with `UNNEST` in chunks of 10 000 (last
   duplicate auction ID wins). Statements on the temp table are `sqlx::query` (macros cannot see it).
4. Lower quantity on a known active listing: the difference goes to `sales_est` (cause `decrease`,
   with the auction ID) at its unit price.
5. Listings that come back after being ended: delete that auction's `vanished` sales (phantom), keep
   `decrease` rows, remember their days for step 8. Then upsert listings.
6. Active listings of this house and kind missing now are ended: sold when
   `modified_at - last_seen_at` is non-negative and under the bucket minimum (bound from
   `TimeLeft::min_remaining_secs`, never hard-coded in SQL), else unknown. Sold ones get a `sales_est`
   row (cause `vanished`) with the full quantity. An items scan never ends commodity listings and vice
   versa.
7. `item_stats` per item and variant: min, `percentile_disc(0.5)` median, quantity sum, count.
8. Recompute `item_daily` for the UTC day of `modified_at` for the affected keys, plus the days of
   retracted sales.
9. Set the market's modified and checked (scan start) times.

## SQLx

Offline by default (`.cargo/config.toml`). After changing a `query!`, run `rdt sqlx-prepare` and commit
`.sqlx/` with the change. Migrations are additive.

## How to test

Each test creates `rauction_test_<unique>` next to the database in `DATABASE_URL` through
`crates/persistence/tests/common/mod.rs`, migrates it and drops it at the end. Run
`./scripts/cargo-in-network.sh test -p rauction-persistence --test <file>`. Use fixed timestamps. The
200 000 listing size check is `#[ignore]` and runs on demand with `-- --ignored`.

## Common mistakes

| Symptom | Fix |
|---|---|
| CI sqlx drift | `rdt sqlx-prepare`, commit `.sqlx/` with the change. |
| SQL or `sqlx` appears in another crate | Move it here; arch-tests fails otherwise. |
| `now()` in SQL | Pass `now` from the `Clock`. |
| Sold threshold typed into SQL | Bind it from `TimeLeft::min_remaining_secs`. |
