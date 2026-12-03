---
name: crate-domain
description: Use when touching the rauction-domain crate - core types (Copper, Bps, newtype IDs, TimeLeft, Variant, Listing), the Clock, the sold rule outcome_for_missing, the scan schedule next_check, deal scoring (DealParams, DealInput, Deal, score, rank), and the AuctionSource and CatalogueSource traits. Symptoms - where does a trait or pure function belong, why domain has no I/O, how rounding and overflow behave.
paths:
  - "crates/domain/**"
---

# crate-domain (`rauction-domain`)

Dependency root next to `config`: pure types, traits and logic. No I/O: no `tokio`, `sqlx`, `reqwest`,
actix, no HTTP (`utoipa` only as an optional feature). It depends on no internal crate; the matrix in
`crates/arch-tests/src/rules.rs` enforces this. Domain model: `project-concepts`. Lint and test
regime: `rust-foundations`.

## What lives here

| Area | Content |
|---|---|
| Money (`crates/domain/src/money.rs`) | `Copper(i64)`, `Bps` (`Bps::new(v)` is `None` above 10 000), `Copper::apply_bps` = floor(self * bps / 10 000), checked. |
| IDs (`crates/domain/src/ids.rs`) | `HouseId(i32)`, `ItemId(i32)`, `AuctionId(i64)`, `ScanId(i64)`. |
| Listing (`crates/domain/src/listing.rs`) | `TimeLeft` (`SHORT`, `MEDIUM`, `LONG`, `VERY_LONG`, Blizzard's spelling; `FromStr` / `Display`; `min_remaining_secs` 0, 1800, 7200, 43200), `Listing`. |
| Value sets (`crates/domain/src/text_set.rs`) | The rule for every enum that is stored or served: one text per member (`as_str`), every member in `ALL`, `FromStr` looks the text up in `ALL` (`member`, error `UnknownText { set, text }`, never a default). Wire enums derive serde with `rename_all = "snake_case"` and, behind the optional `openapi` feature, `utoipa::ToSchema` (`Faction`, `TooltipSource`, `Stat`, `HistoryRange`, `ScanStatus`, `SnapshotKind`, `TimeLeft`, `ScanFailure`), so the API serves them without a mirror type. A test asserts that serde and `as_str` agree for every member. |
| Scan status (`crates/domain/src/scan_status.rs`) | `ScanStatus` (`ok`, `failed`, `rejected`): how a stored scan ended. |
| Variant key (`crates/domain/src/variant.rs`) | The suffix identity: what the game lists as one entry. `Variant::from_bonus_lists(ids)`: sorted, de-duplicated bonus list ids `b:5,12742`, empty without any (`Variant::none()`). Modifiers (type 28, a content tuning or scaling id; no other type was ever stored) are not part of the key: the game shows auctions that differ only in it as one item. `from_stored` restores a stored key; `normalized(text)` reads a key in any form ever stored (the older `b:5;m:28=5238`, `m:28=5238`) as its current form and keeps text that is no key verbatim (the API's `variant` parameter). The SQL function `variant_suffix_key` (migration 0021) is the same rewrite; `crates/persistence/tests/variant_keys.rs` checks that both agree on every real old key. |
| Variant names (`crates/domain/src/variant_label.rs`) | `describe(key) -> Option<VariantLabel { name, stats }>` over the table `crates/domain/data/variant_names.tsv` (compiled in with `include_str!`, parsed once; written by `scripts/variant-names.sh` from the game data tables as published by wago.tools). A bonus list id gives the suffix name and its verified `Stat`s (ids without a verified meaning are left out); `m:` parts of an older key are ignored. The table holds only `bonus` lines; any other line is a parse error. The plain item, unknown ids and unparseable parts give nothing; a key with nothing known is `None`. A test fails when a line of the committed table does not parse or an id repeats; at run time a table that does not parse names nothing. |
| Sold rule (`crates/domain/src/sold.rs`) | `ListingOutcome` (`SoldEst`, `Unknown`; stored as `sold_est`, `unknown`) and `outcome_for_missing(elapsed_secs, last_seen)`. |
| Clock (`crates/domain/src/clock.rs`) | `Clock` trait, `SystemClock` (the one reader of the wall clock), `FixedClock::set` for tests. |
| Monotonic timer (`crates/domain/src/monotonic.rs`) | `MonotonicClock` (time since an origin, never backwards), `SystemMonotonic` (the one `Instant::now` reader), `StepMonotonic` (advances a fixed step per reading, for tests). |
| Schedule (`crates/domain/src/schedule.rs`) | `Schedule` and `next_check`: when an endpoint is checked next; `next_expected(last_modified, now, period)`: when the next publication is expected (last plus period, moved forward by whole periods while in the past; the same forward rule as `next_check`). |
| Rulesets (`crates/domain/src/rulesets.rs`) | `Faction` (`alliance`, `horde`, `neutral`), `HouseSet` (ruleset key and its three houses, `display_name`) and `assignments` (every configured house with its ruleset and faction). |
| Failures (`crates/domain/src/failure.rs`) | `ScanFailure` (the category of a failed scan, served by the API) and the named texts the scanner stores (`STORAGE_FAILURE_PREFIX`, `NOT_MODIFIED_WITHOUT_SNAPSHOT`); every stored text has a category and a test fails when one has none. |
| Sources (`crates/domain/src/source.rs`) | `SnapshotKind` (`items`, `commodities`; `ALL` is the order the endpoints are checked in), `House`, `Snapshot` (`NotModified` or `Fresh { modified_at, listings, skipped }`), `SourceError` (`Http`, `Status`, `Decode`, `Auth`), `#[async_trait] AuctionSource` (`houses`, `snapshot`). |
| Catalogue (`crates/domain/src/catalogue.rs`) | `CatalogueItem`, `ResolvedItem` (the item, the `NameSource` that answered and the tooltip of the same document), `ItemClass`, `CatalogueSource` (`item_page`, `item`, `tooltip`, `classes`, `icon_url`). |
| Tooltip (`crates/domain/src/tooltip.rs`) | `Tooltip`: display-ready parts of an item's in-game tooltip (binding, slot, type, armor, block, damage, speed, dps, `TooltipStat` lines, effects, durability, requirements, sell price as `Copper`, description, `TooltipSet`, container, crafting reagent, quest, name note, reagents) and its `TooltipSource` (`Forever` or `Classic`). Nothing Blizzard-specific in the shape; serde-serializable because persistence stores it as its own JSON (a stored body missing a list reads it as empty). `Tooltip::empty(source)` starts one. `TOOLTIP_SHAPE` is the shape version stored with each row: raise it whenever `Tooltip` changes so older rows are refetched. `Found` (`Nothing` or `Tooltip(TooltipSource)`, ordered nothing, Classic, Forever; stored as `nothing`, `classic`, `forever`; `HELD_BACK` lists the results that can be held back) and `judge(stored, held, result)` decide whether a re-check result replaces the stored tooltip (`Verdict::Replace`) or is only noted (`Hold`): a result at least as good replaces it, a worse one only when the same worse result was first seen at least `LOOKUP_RETRY_DAYS` ago (`Held { found, ripe }`); `SourceError::is_throttling` is true for connection and timeout errors, HTTP 408, 429 and 5xx only. `views::ItemTooltipView` is the item with its stored tooltip. |
| Fees (`crates/domain/src/fees.rs`) | The auction house fees (rates measured from player data). `cut(price, Bps)` = floor(price * rate / 10 000); `net_price` = price minus that cut (the seller's side rounds up: 5 % of 10 copper keeps 0); `deposit(vendor_price, quantity, DepositRate)` = max(1 copper, floor(vendor price * quantity * rate / 10 000)), a vendor price of 0 or below paying the minimum. `DepositRate` is its own type because a deposit rate reaches 300 % (`DepositRate::new` is `None` above 30 000; `Bps` stays capped at 10 000). `deposit_rate_for(faction, standard, neutral)` mirrors `ah_cut_for`; `FeeRates { cut, deposit }` are the two rates of one house; `unit_sale_fees(price, vendor_price, rates)` gives the `SaleFees` of selling one unit (cut and net price `None` without a price, deposit `None` without a known vendor price). A negative price and a result that does not fit `i64` are `None`. |
| Deals (`crates/domain/src/deals.rs`) | `DealParams` (with the house's `ah_cut` and `deposit_rate`), `DealInput` (with `vendor_price`: `None` unknown, 0 not bought by vendors), `Deal`, `score`, `rank`. |
| Views (`crates/domain/src/views.rs`) | Plain data of the read queries: `ItemFilter`, `ItemSort`, `Page` (1 based, size at most `MAX_PAGE_SIZE` 100, `limit` / `offset` clamp), `ItemRow`, `ListingRow` (`time_left` is a `TimeLeft`), `HistoryRange` (`day`, `week`, `all`: shared by the price and the sales history), `HistoryPoint` (prices and quantity, no sold figure), `SalesPoint` (`at`, `sold_qty`), `ScanRow` (`kind` a `SnapshotKind`, `status` a `ScanStatus`). No sqlx; persistence maps rows into them. |

## Rules

- Everything is pure and deterministic: no `now()`, no env, no randomness. Time arrives as a parameter
  or through `Clock`.
- Integer math only, with checked operations; overflow returns `None`, never wraps or panics.
  Rounding floors (see `apply_bps`).
- Sold rule: sold only when `0 <= elapsed < bucket minimum`; equal is unknown, and a negative elapsed
  time (clock skew) is unknown, so it can never create a sale.
- Schedule: with `expected = last_modified + period`, inside `expected +- window` the next check is
  `now + retry`; before the window it is the earlier of `now + interval` and the window start; a window
  already past moves `expected` forward by whole periods; without a `last_modified` the next check is
  `now`.
- Deal scoring (`score`): the discount is measured against what a seller receives: threshold = (reference minus its cut, `fees::net_price`) minus `min_discount` of that; walk `cheapest` (price ascending)
  while price is at or below the threshold (boundary inclusive), taking units until the cap
  `floor(sold_per_day * max_share)`; `buy_up_to` is the price of the last unit taken. `DealInput.reference_price` is the usual
  price (sold-based, see `crate-persistence`) and `DealInput.next_price` the lowest listed price above the threshold
  (`None` without one). The competitor is the lowest price above `buy_up_to` among the entries of `cheapest` and
  `next_price`; `Deal.suggested_price` is the reference, or the competitor minus 1 copper when that is lower; profit =
  quantity times `Deal.net_price` (`fees::net_price(suggested_price, ah_cut)`, the cut floored per unit) minus cost (`ah_cut_for(faction, standard, neutral)` picks the cut of a market: neutral takes the neutral one, Alliance, Horde and no faction the standard one). A deal also carries `cut` (quantity times the cut of one unit), `discount` (a `Bps`: how far `buy_up_to` is below the reference after the cut, floored) and `deposit` (`fees::deposit` of the whole quantity as one posting, `None` when `DealInput.vendor_price` is; reported, never subtracted from the profit, because it comes back on a sale). `None` for too few days, too low
  sold per day, no cheap listing, cap 0, a suggested price not above `buy_up_to`, no positive profit or overflow. `DealParams.filter` (`DealFilter`,
  all optional, default none) narrows further: `item_id` (only that item, every variant), `max_sold_per_day` (inclusive), `price_min`/`price_max` on the
  final `buy_up_to` (after the cost cap), and `max_cost`: `take_cheapest` also limits each listing level to what the
  remaining budget buys (integer division), stops at the first level it cuts and sets `Deal.capped_by_cost`; a budget
  that buys no unit is no deal. `class_id`/`subclass_id` are read by persistence, not by `score`. `rank` sorts by expected
  profit descending, then item ID ascending.
- Repository-style I/O stays behind a trait here and is implemented elsewhere; add the trait method
  first. Traits that cross threads are `async` via `async-trait` and `Send + Sync`.
- Typed `thiserror` errors per boundary; newtypes over bare integers; exhaustive matches. An unknown
  `time_left` text is an error, never a default.

## How to test

Unit tests inline, no Docker: `cargo test -p rauction-domain`. Cover boundaries (the sold rule at
7200 s for LONG, fee rounding and the 1 copper minimum, deal cap and threshold edges, the suggested price with and without a competitor, schedule at the window edges, overflow). Pin time with
`FixedClock`.

## Common mistakes

| Symptom | Fix |
|---|---|
| Want a query or HTTP call in domain | Only the trait signature belongs here. |
| Float creeps in for a ratio | Use `Bps` and `apply_bps`. |
| Sold boundary off by one | Strictly less than the minimum counts as sold; equal is unknown. |
| Cheap variant looks like a bargain on the expensive one | Key by item ID plus `Variant`. |
