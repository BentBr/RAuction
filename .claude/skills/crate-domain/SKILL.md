---
name: crate-domain
description: Use when touching the rauction-domain crate (planned, crates/domain) - core types (Copper, Bps, newtype IDs, TimeLeft, Variant, Listing), the Clock, the sold rule outcome_for_missing, deal scoring (DealParams, DealInput, Deal, score, rank), the AuctionSource and CatalogueSource traits, repository traits and view types. Symptoms - where does a trait or pure function belong, why domain has no I/O, how rounding and overflow behave.
paths:
  - "crates/domain/**"
---

# crate-domain (`rauction-domain`, planned)

Dependency root next to `config`: pure types, traits and logic. No I/O: no `tokio`, `sqlx`, `actix`, no
HTTP (`utoipa` only as an optional feature). It depends on no internal crate; the matrix in
`crates/arch-tests/src/rules.rs` enforces this. Domain model: `project-concepts`. Lint and test
regime: `rust-foundations`. Task text: plan Tasks 3, 4, 8, 10.

## What lives here (names from the plan's Interfaces blocks)

| Area | Content |
|---|---|
| Money | `Copper(i64)`, `Bps` (`Bps::new(v)` is `None` above 10 000), `Copper::apply_bps` = floor(self * bps / 10 000), checked. |
| IDs | `HouseId(i32)`, `ItemId(i32)`, `AuctionId(i64)`, `ScanId(i64)`. |
| Listing | `TimeLeft` (`SHORT`, `MEDIUM`, `LONG`, `VERY_LONG`; `FromStr` / `Display`; `min_remaining_secs` 0, 1800, 7200, 43200), `Variant`, `Listing`, `SnapshotKind` (`items`, `commodities`). |
| Variant key | `Variant::from_parts(bonus_lists, modifiers)`: sorted bonus lists `b:5,12742`, sorted modifier pairs `m:28=5238`, joined with `;`; `Variant::none()` is empty. |
| Sold rule | `Outcome` (`SoldEst`, `Unknown`) and `outcome_for_missing(elapsed_secs, last_seen)`: sold when elapsed is strictly less than the bucket minimum. |
| Clock | `Clock` trait, `SystemClock`, `FixedClock::set` (modelled on `my-family`'s `clock.rs`). |
| Sources | `House`, `Snapshot` (`NotModified` or `Fresh { modified_at, listings, skipped }`), `SourceError` (`Http`, `Status`, `Decode`, `Auth`), `#[async_trait] AuctionSource` (`houses`, `snapshot`). |
| Catalogue | `CatalogueItem`, `ItemClass`, `CatalogueSource` (`item_page`, `classes`, `icon_url`). |
| Deals | `DealParams`, `DealInput`, `Deal`, `score`, `rank`. |
| Views | read-side types (`ItemFilter`, `ItemSort`, `Page`, `ItemRow`, `ListingRow`, `HistoryPoint`, `HistoryRange`) for the persistence read queries. |

## Rules

- Everything pure and deterministic: no `now()`, no env, no randomness. Time arrives as a parameter or
  through `Clock`.
- Integer math only with checked operations; overflow returns `None`, never wraps or panics.
  Rounding floors (see `apply_bps`).
- Deal scoring (`score`): threshold = reference minus `min_discount`; walk `cheapest` (price ascending)
  while price is at or below the threshold (boundary inclusive), taking units until the cap
  `floor(sold_per_day * max_share)`; `buy_up_to` is the price of the last unit taken; profit =
  quantity times `reference.apply_bps(10 000 - ah_cut)` minus cost. `None` for too few days, too low
  sold per day, no cheap listing, cap 0, no positive profit or overflow. `rank` sorts by expected
  profit descending, then item ID ascending.
- Repository traits are `async` via `async-trait`; their Postgres implementations are in
  `crate-persistence`. Add the trait method here first, then the implementation.
- Typed `thiserror` errors per boundary; newtypes over bare integers; exhaustive matches.
- Unknown `time_left` text is an error, never a default.

## How to test

Unit tests inline, no Docker: `cargo test -p rauction-domain`. Use the plan's example values (variant
keys, `outcome_for_missing` boundary at 7200 s for LONG, deal examples with reference 1000). Pin time
with `FixedClock`.

## Common mistakes

| Symptom | Fix |
|---|---|
| Want a query or HTTP call in domain | Only the trait signature belongs here. |
| Float creeps in for a ratio | Use `Bps` and `apply_bps`. |
| Sold boundary off by one | Strictly less than the minimum counts as sold; equal is unknown. |
| Cheap variant looks like a bargain on the expensive one | Key by item ID plus `Variant`. |
