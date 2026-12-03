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
`bigint` copper. Tables: `installation` (one row, the region; `ruleset_id` is nullable and no longer written), `markets` (house ID, name, `ruleset` and `faction` set by the scanner from `BNET_HOUSE_SETS`, null for a house no set names, checked and modified
times per kind), `scans` (status `ok`, `failed`, `rejected`; unique per house, kind and
source-modified time where `ok`), `listings` (keyed by house and auction ID), `sales_est`,
`item_stats`, `item_daily`, `item_classes`, `item_subclasses`, `items`, `item_tooltips`.

The `variant` column of `listings`, `sales_est`, `item_stats` and `item_daily` (the only tables
with one) holds the suffix key of `rauction_domain::Variant` (bonus lists only). Migration 0021
(`variant_suffix_key.sql`) defines `variant_suffix_key(text)`, which strips the `m:` part of an
older key and leaves a new key unchanged, rewrote every stored key once and merged the rows that
then shared a key, each step one set-based statement:

| Table | Rule |
|---|---|
| `listings`, `sales_est` | Rows per auction (keyed by house and auction, or by `id`): only the key changes. |
| `item_stats` (per scan) | Least minimum; quantity and listing count summed; median = the merged medians weighted by `listing_count` (lower weighted median, like `percentile_disc(0.5)`): an approximation. |
| `item_daily`, day with complete statistics and sales | Rebuilt from the merged `item_stats` and `sales_est` with the writer's own aggregation (`recompute_daily`): minimum, average quantity and sold columns exact, the median from the merged per-scan medians. A day counts only when (a) every `ok` scan of the house that day still has its `item_stats` (or listed nothing), (b) it is later than the house's first day with statistics of a scan that is not the kept newest `ok` scan of its house and kind (a house with only kept statistics: no daily row before the day), and (c) it is later than the day of the house's oldest remaining `sales_est` row, or the day's daily rows record no sale. The prune keeps the newest scan's statistics forever but not its sales, and prunes sales and statistics in separate statements, so these guards keep a day whose sales are gone from being rebuilt without them. |
| `item_daily`, every other day | Least listed minimum (`avg_quantity > 0`; the least of all when nothing was listed); median weighted by `avg_quantity` (the lowest when nothing was listed); `avg_quantity`, `sold_qty`, `sold_count` summed; sold median weighted by `sold_count` (null when none). Approximations. |

Afterwards a named check constraint per table (`<table>_variant_without_modifier`, `variant NOT
LIKE '%m:%'`) refuses a key in the older form, so a scanner of an older version that still runs
fails its writes instead of storing keys nothing merges again, and the four tables are analysed.
`rebuild_daily(pool, house, &[DailyKey])` (`src/daily_rebuild.rs`) runs the writer's daily
statement for chosen keys; the migration test compares against it. Tests: `tests/variant_merge.rs`
(merged values by rule), `tests/variant_merge_daily.rs` (the current day equals the writer, a day
with statistics for only some scans by rule, the constraints, an older writer refused),
`tests/variant_merge_guards.rs` (an old day with only the kept newest scan, a day whose sales an
interrupted prune deleted, the first remaining day: all by rule), `tests/variant_keys.rs` (SQL and Rust
agree on every real old key plus constructed keys of several bonus ids, fixture
`tests/data/old_variant_keys.txt`), `tests/scan_writer_variant.rs` (a listing stored under the old
key is unchanged by the next snapshot after the migration). Duration and disk: README, "Upgrading
to the suffix variant key".

## API (`crates/persistence/src/lib.rs` re-exports the main items)

- `connect(url)` returns the raw pool; `Db::connect(url)` wraps it in `Db`, which derefs to the pool.
  Every pooled connection starts with `jit = off` (short statements; compiling costs more than it saves).
  `connect_with(url, &ConnectOptions)` / `Db::connect_with` add a Postgres `statement_timeout` (the API
  sets one). `connect_read_only` / `Db::connect_read_only` do the same and start every connection with `default_transaction_read_only = on` (the API's handle; Postgres refuses writes, SQLSTATE 25006). `PersistenceError::is_unavailable()` is true for a pool timeout or closed pool, a lost
  connection and Postgres classes 57 (statement timeout), 08 and 53300: callers answer 503, not 500.
  Binaries that may not depend on sqlx hold a `Db`. A bad URL is `InvalidUrl` and never echoes the URL.
- `verify_installation(pool, region)`: the read-only check (no insert; an empty table passes).
- `ensure_installation(pool, region)`: inserts the region when empty, returns
  `PersistenceError::InstallationMismatch { stored, configured }` (both region texts) when a different region is stored; every ruleset of a region goes into the one database.
- `markets::upsert(houses)`, `markets::assign_sets(&[HouseAssignment])` (sets ruleset and faction of the configured houses and clears every other market, one transaction), `markets::list` (`MarketRow`, with `ruleset` and `faction`), `markets::touch_checked`.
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
- `catalogue::items_to_resolve(pool, retry_before, limit)`: placeholder rows (empty name, listed or not; a
  named row is never returned) whose `lookup_failed_at` is before `retry_before`, plus item IDs with an active
  listing or an `item_daily` row since the day before `retry_before` (the retry period plus a day, derived from
  the argument; older history is not read) that have no `items` row at all.
  `catalogue::record_lookup_failed(pool, item, now)` stores an empty placeholder row
  with class and subclass -1 (class 0 is Consumable), or moves the failure time of the placeholder
  that is there; a row that has a name is not touched. `items_missing_icon(pool, retry_before, limit)` returns
  `items` rows without an icon (an empty icon counts as looked up) that have an active listing or an `item_daily`
  row in the same discovery window (placeholders included, so their icon lookup runs).
- `tooltips::{upsert_tooltip, items_needing_tooltip, tooltip}` over `item_tooltips` (migrations 0014 to 0016: `item_id` primary
  key with a foreign key to `items` and `ON DELETE CASCADE`, `source` `forever` or `classic`, `body` jsonb, `fetched_at`,
  `shape` the shape version `TOOLTIP_SHAPE` the body was written in (0 for rows from before the column), and
  `downgrade_to` / `downgrade_seen_at`, a worse result held back, with the time it was first seen; a row without a body, and then without a source,
  records "looked up, nothing there"). The body is our own `rauction_domain::Tooltip` as JSON, never Blizzard's
  document; a stored body that does not decode is `PersistenceError::Json`. `upsert_tooltip(pool, item,
  Some(&tooltip) or None, now)` writes the row in one transaction through `rauction_domain::judge`: a result at least as
  good as the stored one replaces it, a worse one (Classic over Forever, nothing over either) leaves the stored body and
  only sets `downgrade_to` / `downgrade_seen_at` (the first sighting; the same result again leaves it), and the same worse result replaces it once `LOOKUP_RETRY_DAYS` have passed since that time, whichever pass sees it; a different worse result starts the wait over, so alternating results never replace it; a body of an
  older shape or one that does not decode counts as nothing and is always replaced. `tooltip(pool, item)` returns `None` for
  an outdated or undecodable body (with a warning), so a read never fails on a stored shape. `items_needing_tooltip(pool, &TooltipBounds { retry_before,
  classic_before, forever_before }, limit)` returns named items (placeholders excluded) with an active listing or an
  `item_daily` row in the discovery window (derived from `retry_before` like `items_to_resolve`) that have no row, a
  miss fetched before `retry_before`, a Classic body fetched before `classic_before` or a Forever body fetched
  before `forever_before`, one whose body is of an older shape or is not an object of its own source, or one holding a worse
  result seen before `retry_before` (a held row is not selected by its age); a row fetched exactly on a bound is not due. The table is bounded by `items`, so the
  prune has nothing to do. `read::item_tooltip(db, item)` joins the catalogue identity (placeholder class -1 reads as
  none) with the stored tooltip into `ItemTooltipView`; the item is known with a catalogue row, any listing of any
  house or any daily row, else `None`.
- `lookup_failures::{record_failed, clear_failed, LookupPass}` (table `lookup_failures`, migration 0017, one row per item and
  pass `name`, `recheck`, `icon`, `tooltip`, no foreign key): `items_to_resolve`, `items_due_for_name_check`,
  `items_missing_icon` and `items_needing_tooltip` list items without a failure first (in their usual order, which keeps the plan that stops at the limit) and only fill up with
  failed ones, never tried first, then the oldest failure, the most recently failed last (two steps, `crates/persistence/src/candidates.rs`); the listing window is probed per item with `EXISTS`; a success deletes the row, `prune_batch` removes rows older than the discovery window (`Pruned::lookup_failures`). No foreign key: the name pass fails on items without a catalogue row. The tooltip due rule is the SQL function `item_tooltip_needs_fetch` (migration 0018); the items without a row that are listed come from `listed_item_ids(since)` (migration 0019), which skips from one distinct ID to the next on an index for both halves (`listings_active_item` for the active listings, `item_daily_item_day` on `(item_id, day)` from migration 0020 for the daily rows, which replaced `item_daily_item`) instead of reading every active listing and every daily row of the window; on a copy with 21 million daily rows the daily half took 17 ms instead of 131 ms and the unresolved-item candidates 249 ms instead of 656 ms on the dev data.
- `prune::prune_batch(pool, now, &Retention, limit)` deletes at most `limit` expired rows per table,
  oldest first, each statement committing on its own, and returns `Pruned` counts with `more` set when
  a table delivered a full batch. A row exactly on the boundary stays; active listings are never pruned.
  `item_daily` rows older than `item_daily_days` (by UTC day, index `item_daily_day`) go oldest day first. The newest `ok` scan of each house and kind (the one the item lists read current prices from) never loses its `item_stats`, however old, so it is not deleted either. A scan past the scans window first loses its statistics and sales (whatever their own age) within the same per table limit and is deleted only when it has none, so its `ON DELETE CASCADE` never does bulk work.

## Read queries (`crates/persistence/src/read/`, `rauction_persistence::read`)

Every function takes `&Db` and a house, takes the time it needs as a parameter and maps rows into the
plain view types in `rauction_domain::views`. SQL is one `query!` per function; user text is only ever a
bound parameter and the sort column and direction are chosen from fixed codes bound as integers.

- `list_items(db, house, &ItemFilter, ItemSort, desc, Page, today)` returns one row per item and the
  number of matching items. Prices and quantities come from the newest stored `ok` scan of each kind
  (`item_stats` of those scan IDs), never from a scan over all statistics. The row's variant is the one
  with the lowest price; price, quantity and sold per day are over all variants. Listed items missing
  from the catalogue, or with a placeholder (`name = ''`), are `Item #<id>` without category or quality;
  `listed_only = false` adds named catalogue items nobody sells (no price, quantity 0), not
  placeholders. Class and subclass are `None` without a row in `item_classes` / `item_subclasses`.
  The level filter is the required level. Search drops NUL bytes, keeps at most 100 characters, escapes `%`, `_` and `\` (`read/search.rs`),
  matches names case-insensitively (non-ASCII letters too: that depends on the database's character classification, `LC_CTYPE`, which the compose Postgres image's default provides; a database created with the `C` locale would not fold non-ASCII letters), and a bare number or `Item #n` also matches that item ID. Prices sort with
  missing ones last in both directions; ties by item ID. A page past the end still reports the total.
- `item_variants(db, house, item, today)`: the listed variants, cheapest first, each with its own
  numbers; one priceless row for a catalogue item nobody sells; none for an unknown item.
- Sold per day (`read/sold.rs`, window in `read/window.rs`): sold units over the 14 complete UTC days
  before `today` (a UTC date; today's partial row never counts) divided by the number of those days on which the
  house has any `item_daily` row (not the days the item itself has a row), rounded down. A variant row and an
  item row use the same divisor; an item row sums the units of all its variants and floors once, so it can be
  higher than the sum of the floored variant rows. A house without a complete day gives 0. The deal candidates
  keep their own rule: `days` counts the item's days with data. The same window (`day >= today - n AND day < today`) serves the deal
  candidates. The estimate is loaded for the rows of the page only, except when sorting by it (then for
  every item, the slowest list query).
- `current_listings(db, house, item, &Variant, Page)`: active listings by unit price then auction ID,
  with the total.
- `history(db, house, item, &Variant, HistoryRange, now)` (days are UTC days of `now`): `Day` (24 h) and `Week` (7 days) read `item_stats`
  per scan; `All` (every stored day, so at most the `item_daily` retention, 400 days by default) reads `item_daily`, points at
  midnight UTC. A day's row also reflects scans of that day after `now`. Price points carry no sold figure.
- `sales(db, house, item, &Variant, HistoryRange, now)` (`read/sales.rs`) is the sold series over the same time (`history::source` gives both their bounds): `Day` and `Week` give one `SalesPoint` per scan in which the key has an `item_stats` row or `sales_est` rows, with the summed units (0 for a scan that only listed it; a scan it sold out in has sales and no statistics). Statistics and sales are joined by `scan_id`, never by time; the point's `at` is the statistics row's (so it equals the price point's) and the sales rows' only without one. The writer stamps both with the scan's `Last-Modified`. Each side is one range read on `item_stats_key` / `sales_est_key`. `All` reads `sold_qty` of `item_daily` (primary key).
- `deal_candidates(db, house, &DealParams, today)`: data only, scoring is `rauction_domain::score`. The
  window is the `window_days` complete UTC days before `today`; the reference price is `percentile_disc(0.5)` over the
  window's `median_sold_price` (the day's median estimated sold unit price, weighted by units: `recompute_daily` takes the lowest sold price whose running unit total reaches half of the day's sold units; a day without a sale has NULL and the
  aggregate skips it), never the listed `median_price`;
  `days` the days with data (sold or not), `sold_per_day` rounded down (the gate and the output use the same value); items under `min_days`, `min_sold_per_day`, without a sold price in the window, with a
  reference of 0 or without an active listing at or below the threshold are left out. The threshold is `net - min_discount` with `net` the reference minus the cut `params.ah_cut` (`net = reference - floor(reference * cut / 10000)`, then `net - floor(net * min_discount / 10000)`: the same arithmetic as `rauction_domain::score`, so the API's cache key carries the cut).
  `cheapest` is `(unit price, units)` per price ascending; `next_price` is the lowest active unit price above that threshold for the same house, item and variant (`None` without one), one `LIMIT 1` probe of `listings_active` per returned row. `vendor_price` is what a vendor pays for one unit, from the stored tooltip through the SQL function `item_vendor_price(t item_tooltips, wanted_shape)` (migration 0023, inlined by the planner): NULL without a row, without a body, for a body of an older shape than `TOOLTIP_SHAPE` or one that is no object; 0 when the body has no numeric `sell_price` (vendors do not buy the item); else the sell price (negative read as 0, capped at the largest `bigint`). It is a scalar subquery, one probe of `item_tooltips_pkey` per returned row (seen in `EXPLAIN ANALYZE` on the dev data: `Index Scan using item_tooltips_pkey`, 0.015 ms per row). `params.filter.class_id` (and `subclass_id`) keep only items the catalogue puts in that category (an uncatalogued item has none). Sorted by item ID and variant.
- Ruleset reads (`read/rulesets.rs`, `ruleset_items.rs`, `ruleset_item.rs`): `rulesets(db)` the stored markets of every configured ruleset (ordered by key, markets by faction; the API restores configuration order), `ruleset_houses(db, key)` the three houses by faction (`None` for an unknown key; the caller resolves it once and passes the houses on), `list_ruleset_items(db, &RulesetHouses, &RulesetItemQuery { filter, factions, sort, desc }, Page, today)` one row per item with `alliance`/`horde`/`neutral` figures (lowest price over variants and kinds, units, item-level sold per day; no price and 0 units where not listed), `lowest_price` and `spread` (highest minus lowest faction price, `None` unless two factions list it). `factions` (a `FactionSelection`) narrows the lowest price, the spread, `listed_only`, the price filter and the cross-faction sorts to the selected factions while each faction's own figures stay real. The price filter and the price sort use the lowest price; `listed_only` means listed by at least one faction; sorts are name, lowest price, one faction's price, quantity, sold per day (sum of the selected factions) and spread, missing values last, ties by item ID. `ruleset_item(db, key, item, today)` composes `item_row` and `item_variants` of each house (known when any house knows the item) and adds `vendor_price` (`read::vendor_price(db, item)`: the same `item_vendor_price` rule, one primary key read; tests `tests/read_fees.rs`). Faction figures are loaded for the page only, except when sorting by sold per day.
- `recent_scans(db, house, limit)` newest first, any status; `scan_log(db, house, Page)` the same paged with the total (both in `read/scans.rs`, one row mapping); `categories(db)` classes with subclasses.
- `markets_overview(db)`: every market with the listing counts of its newest stored `ok` scan per kind (0 without one) and the recorded check and modified times. `newest_ok_scan(db, house)`: the newest `ok` scan ID of the house (changes only when data is stored; the API cache key). `ping(db)`: one trivial statement, the API's database probe. `scanner_activity(db)`: the newest checked time over all markets and both kinds and the newest `ok` scan start (both `None` before any), for the health endpoint. `item_row(db, house, item, today)`: the row the list shows for one item (also unsold catalogue items, `None` for an item neither listed nor in the catalogue), so a detail page has the item-level figures. `item_exists(db, house, item)`: a catalogue row (placeholders count), any listing in the house or a daily row. `item_labels(db, &[ItemId])`: catalogue name, quality and icon by item ID, unknown items left out, placeholders with an empty name.
- Indexes the reads rely on: `item_stats` primary key (scan), `item_stats_key`, `sales_est_key`, `item_daily` primary key
  and `item_daily_house_day`, `listings_active`, `scans_house_started`, `scans_ok_unique`.

## Stored value sets

A text column with a fixed value set has a CHECK constraint and one Rust enum: `scans.kind` and
`listings.kind` (`SnapshotKind`), `scans.status` (`ScanStatus`), `listings.time_left` (`TimeLeft`),
`listings.outcome` (`ListingOutcome`), `sales_est.cause` (`SalesCause`, this crate), `items.name_source`
(`NameSource`), `item_tooltips.source` (`TooltipSource`), `item_tooltips.downgrade_to`
(`Found::HELD_BACK`), `lookup_failures.kind` (`LookupPass`, this crate) and `markets.faction` (`Faction`).

- Writes bind `as_str()`. A statement built at run time (`sqlx::query(CONST)`, the temp table
  statements of the scan writer) binds every enum text; a `query!` statement may spell a literal.
- Reads parse the text once into the enum (`error::stored`, `stored_opt`) and fail with
  `PersistenceError::UnknownStored { column, text }` for text outside the set: no `.parse().ok()`,
  no comparison of a column with `as_str()` in Rust.
- `tests/enum_constraints.rs` reads every value list with `pg_get_constraintdef` and compares it
  with the enum's `ALL`; adding a member without a migration (or the reverse) fails it. It also
  proves that a read refuses unknown text.
- The sort columns of the item lists are bound as integer codes named in `sort_code` modules
  (`read/items.rs`, `read/ruleset_items.rs`); a test asserts every sort has its own code.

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
   `decrease` rows, remember their days for step 8. Then write only what changed: update known rows
   whose kind, item, variant, quantity, unit price, bid or time left differ (or that are ended), insert
   staged listings the house has no row for. A listing staged with its stored values is not written
   (same row version), so an active row's `last_seen_at` is the snapshot that last changed it.
   `ScanResult::Stored` carries `Written { inserted, updated, unchanged }` and `StoreTimings` per step
   (measured with `StoreOptions::timer`, the system clock by default; the scanner passes its own); the
   writer's transaction runs with `SET LOCAL work_mem = '64MB'` (`stage::tune_session`) and commits
   synchronously (a lost commit would be a publication the scanner never fetches again; the test
   `scan_writer_session.rs` checks both from inside the transaction).
6. Active listings of this house and kind missing now are ended: last seen is the later of the row's
   `last_seen_at` and the previous `ok` scan of the house and kind (every snapshot ends what it does not
   list, so an active listing was in that scan; the ended row stores this time as `last_seen_at`, exactly
   as when every row was rewritten). Sold when `modified_at - last seen` is non-negative and under the
   bucket minimum (bound from
   `TimeLeft::min_remaining_secs`, never hard-coded in SQL), else unknown. Sold ones get a `sales_est`
   row (cause `vanished`) with the full quantity. An items scan never ends commodity listings and vice
   versa.
7. `item_stats` per item and variant: min, `percentile_disc(0.5)` median, quantity sum, count.
8. Recompute `item_daily` for the UTC day of `modified_at` for the affected keys, plus the days of
   retracted sales; a key left with neither statistics nor sales that day loses its row (a phantom price
   never stays as the day's minimum and median). Retracted days are only touched when they are after the UTC day of `StoreOptions::stats_since` (`store_snapshot_with`; the scanner passes now minus the statistics retention); older days keep their row. `store_snapshot` is the same without a bound. A listing priced at 0 or below (stored before such auctions were skipped at parse time) is ended as unknown and never produces a sale, vanished or decrease.
9. Set the market's modified and checked (scan start) times.

## SQLx

Offline by default (`.cargo/config.toml`). After changing a `query!`, run `rdt sqlx-prepare` and commit
`.sqlx/` with the change. Migrations are additive.

## How to test

Each test creates `rauction_test_<unique>` next to the database in `DATABASE_URL` through
`crates/persistence/tests/common/mod.rs`, migrates it and drops it at the end
(`TestDb::migrated_to(Some(version))` stops at an older migration, so a migration test seeds rows
in the old schema and then applies the rest with `sqlx::migrate!(...).run`). Run
`./scripts/cargo-in-network.sh test -p rauction-persistence --test <file>`. Use fixed timestamps. The
200 000 listing size check is `#[ignore]` and runs on demand with `-- --ignored`.

## Common mistakes

| Symptom | Fix |
|---|---|
| CI sqlx drift | `rdt sqlx-prepare`, commit `.sqlx/` with the change. |
| SQL or `sqlx` appears in another crate | Move it here; arch-tests fails otherwise. |
| `now()` in SQL | Pass `now` from the `Clock`. |
| Sold threshold typed into SQL | Bind it from `TimeLeft::min_remaining_secs`. |
