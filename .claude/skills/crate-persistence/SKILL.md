---
name: crate-persistence
description: Use when editing the rauction-persistence or rauction-migrator crates (planned) - migrations/0001_init.sql and its tables, pool connect, ensure_installation and InstallationMismatch, markets upsert, the transactional scan writer (store_snapshot, record_failure, ScanResult), catalogue and prune queries, read queries for items, listings, history, deals and scans, SQLx offline cache, and the per-test database harness.
paths:
  - "crates/persistence/**"
  - "crates/migrator/**"
  - "migrations/**"
---

# crate-persistence (`rauction-persistence`, planned) and the migrator

The only crate with SQL (`query!` / `query_as!`). It implements domain traits and read queries; no
business rules. Depends on `domain` only. Domain: `project-concepts`; lints, `.sqlx` workflow, test
harness: `rust-foundations`. Plan Tasks 5, 6, 8, 9 (prune), 10.

## Schema (`migrations/0001_init.sql`)

All timestamps `timestamptz`, prices `bigint` copper. Tables: `installation` (one row, `only_row` check),
`markets` (house ID, name, checked and modified times per kind), `scans` (status `ok`, `failed`,
`rejected`; unique per house, kind and source-modified time where `ok`), `listings` (pk house and
auction ID; partial index on active rows), `sales_est`, `item_stats`, `item_daily`, `item_classes`,
`item_subclasses`, `items`. Exact columns are in the plan's Task 5 Interfaces block.

## Planned API (names from the plan)

- `connect(url)`, `ensure_installation(pool, region, ruleset_id)`: inserts when empty, returns
  `PersistenceError::InstallationMismatch { stored, configured }` when different.
- `markets::upsert`, `markets::list` (`MarketRow`), `markets::touch_checked`.
- `store_snapshot(...)` returns `ScanResult` (`Stored`, `Duplicate`, `Rejected`); `record_failure`.
- Catalogue: `upsert_items` (never overwrites `icon_url`), `upsert_classes`, `items_missing_icon`,
  `set_icon` (`None` stores `''`). `prune` deletes by the three retention windows.
- Read side: `list_items`, `item_variants`, `current_listings`, `history`, `deal_candidates`,
  `recent_scans`, `categories`.

## Scan writer rules (one transaction)

1. Under a per house and kind advisory lock: an `ok` scan with the same house, kind and `modified_at`
   exists: `Duplicate`. A `modified_at` older than the newest `ok` scan: `Stale`, nothing written.
2. Previous `ok` scan had at least 1000 listings and the new one has under half: insert one `rejected`
   row (none if the same snapshot was already rejected), change nothing else, `Rejected`. If the newest
   scan is `rejected` and this snapshot is newer, the shrink is confirmed: store normally.
3. Insert the scan row; load listings into a temp table with `UNNEST` in chunks of 10 000 (last
   duplicate auction ID wins). Statements on the temp table are `sqlx::query` (macros cannot see it).
4. Lower quantity on a known active listing: the difference goes to `sales_est` (cause `decrease`,
   with the auction ID) at its unit price.
5. Listings that come back after being ended: delete that auction's `vanished` sales (phantom), keep
   `decrease` rows, remember their days for step 8. Then upsert listings (new: first and last seen =
   `modified_at`; returning ones are active again).
6. Active listings of this house and kind missing now are ended: sold when
   `modified_at - last_seen_at` is non-negative and under the bucket minimum (bound from
   `TimeLeft::min_remaining_secs`, never hard-coded in SQL), else unknown. Sold ones get a
   `sales_est` row (cause `vanished`) with the full quantity. An items scan never ends commodity
   listings and vice versa.
7. `item_stats` per item and variant: min, `percentile_disc(0.5)` median, quantity sum, count.
8. Recompute `item_daily` for the UTC day of `modified_at` for the affected keys, plus the days of
   retracted sales.
9. Set the market's modified and checked (scan start) times.

## Read-query rules

- `list_items` joins the catalogue with the latest `item_stats` per key. With `listed_only = false` it
  starts from `items`, so never-listed items appear with a null price. Listed items missing from the
  catalogue appear as `Item #<id>` with no category.
- `search` is a case-insensitive substring and treats `%` literally. Null prices sort last.
- `sold_per_day` is the average `item_daily.sold_qty` over 14 days. `history`: Day and Week from
  `item_stats`, others from `item_daily`.
- `deal_candidates`: reference = `percentile_disc(0.5)` of `median_price` over `window_days` before
  today; `min_days` and `min_sold_per_day` filter in SQL; returns only listings at or below the discount
  threshold, price ascending.

## Migrator

Binary that applies `migrations/` through `sqlx::migrate!` (the one documented sqlx exception in the
dependency matrix). `docker compose run --rm migrator` (`rdt migrate`) runs it once and exits 0.

## How to test

Each test creates `rauction_test_<random>` from `DATABASE_URL`, migrates, drops it at the end. Run with
`./scripts/cargo-in-network.sh test -p rauction-persistence --test <file>`. Use fixed timestamps and
the plan's seeded examples. A 200 000 listing timing test is `#[ignore]` and must finish under 60 s.

## Common mistakes

| Symptom | Fix |
|---|---|
| CI sqlx drift | `rdt sqlx-prepare`, commit `.sqlx/` with the change. |
| SQL or `sqlx` appears in another crate | Move it here; arch-tests fails otherwise. |
| `now()` in SQL | Pass `now` from the `Clock`. |
| Sold threshold typed into SQL | Bind it from `TimeLeft::min_remaining_secs`. |
