---
name: crate-blizzard
description: Use when working on the rauction-blizzard crate - the Blizzard Game Data HTTP client behind the domain AuctionSource and CatalogueSource traits - OAuth token caching and the 401 retry, the Forever routes and namespaces, snapshot download with If-Modified-Since, wire parsing into Listing values, skipped auctions, the item search catalogue and icons, and the wiremock fixtures.
paths:
  - "crates/blizzard/**"
---

# crate-blizzard (`rauction-blizzard`)

The HTTP client behind the domain traits `AuctionSource` and `CatalogueSource`. It may depend only on
`rauction-domain` among internal crates, and never on `sqlx`, actix or `utoipa`
(`crates/arch-tests/src/rules.rs`). Routes and payloads: `project-concepts`; lints and tests:
`rust-foundations`.

## Structure

| File | Content |
|---|---|
| `crates/blizzard/src/client.rs` | `BlizzardConfig`, `BlizzardClient::new(cfg, clock)`, request helpers, HTTP-date formatting and parsing. Only these two types are public. |
| `crates/blizzard/src/token.rs` | `AccessToken` (redacted `Debug`, no `Display`) and `TokenCache`. |
| `crates/blizzard/src/auctions.rs` | `AuctionSource`: house index and the item and commodity snapshots. |
| `crates/blizzard/src/catalogue.rs` | `CatalogueSource`: item search pages, one item (with the fallback namespace), item classes, icon URL. |
| `crates/blizzard/src/tooltip.rs` | Reads the `preview_item` of an item document into a domain `Tooltip`. |
| `crates/blizzard/src/wire.rs` | The typed wire structs. |

## Behaviour

- `reqwest` with gzip and a 2 minute request timeout. The token is cached behind a
  `tokio::sync::Mutex` shared by concurrent callers, and replaced when under 5 minutes remain or after
  one 401. The request is then retried once; a second 401 is `SourceError::Auth`.
- Routes are built from `BlizzardConfig`: `/data/wow/ruleset/{id}/auctions` plus a suffix. The house
  index needs the trailing slash (`/data/wow/ruleset/{id}/auctions/`). Item auctions at
  `.../auctions/{house}`, commodities at `.../auctions/{house}/commodities`.
- `since` goes out as `If-Modified-Since` in HTTP-date format; 304 is `Snapshot::NotModified`.
  `modified_at` comes from `Last-Modified`; a 200 without it is `SourceError::Decode`.
- Item unit price is `buyout / quantity` rounded down; commodities read `unit_price`. Auctions
  without buyout or unit price, with quantity 0, or with a unit price of 0 (a buyout of 0, or a stack that floors to 0 per unit; it would become the item's minimum and median) are skipped and counted in `skipped`. An unknown
  `time_left` is `Decode`. 429 and 5xx are `Status(code)`; truncated JSON is `Decode`.
- Deserialize straight into typed structs (snapshots are tens of MB) on a blocking thread
  (`spawn_blocking`); never build a generic JSON tree.
- The secret and the token never appear in errors, logs or `Debug` output.
- Catalogue: item search is `GET /data/wow/search/item` with the static namespace, `orderby=id`,
  `_pageSize=1000` and an `id=[<after_id+1>,]` range (keyset by ID, page numbers are capped). Names come
  from `name.<locale>` with `en_US` as fallback. Icons come from `/data/wow/media/item/{id}`; a 404
  gives `None`.
- `item(id)` asks `/data/wow/item/{id}` (with `locale`, so the name is plain text) in the static
  namespace, then in `BNET_NAMESPACE_ITEM_FALLBACK` when that is set; the result is a `ResolvedItem`
  that says which namespace answered (`NameSource::Catalogue` or `Fallback`); 404 everywhere is `None`, any
  other failure is an error, an ID that is not a positive `i32` is `None` without a request.
- Tooltips: the same document carries `preview_item`. `item(id)` returns the `ResolvedItem` with the tooltip
  of the document it fetched (`None` when the document has no `preview_item` object), so one request serves
  the name and the tooltip; `tooltip(id)` is the same lookup returning only the tooltip. The first namespace
  that has a document wins, so a Forever document always beats a Classic one (`TooltipSource::Forever` or
  `Classic`). The parse is lenient: the document is read as a JSON value (one small document, not a
  snapshot) and each field is read on its own, so a value of an unexpected shape drops that field and
  never the tooltip or the name. Text is as Blizzard gives it, tabs and line breaks become spaces, other
  control characters go, strings are trimmed and capped at 500 characters, lists at 50 entries, a blank
  text is absent. Requirements are level, classes, skill in that order; a reagent with a quantity above one
  reads `Name (2)`; a sell price of 0 is absent. There is no stack size: Blizzard's `max_count` is a carry
  limit (0 for stackable items) and `purchase_quantity` is a vendor lot size, so neither is read. The type
  line is dropped for a subclass flagged `is_subclass_hidden`, the slot line for `NON_EQUIP`; format characters
  (bidi marks and overrides, zero-width characters, byte order mark) go with the control characters.
- Number reading: only item class and subclass IDs read an unsigned 32-bit value as negative
  (`4294967295` is `-1`). Item, media and level values outside the `i32` range are missing; an auction
  or catalogue record whose item ID is not a positive `i32` is skipped (auctions count it in `skipped`). An auction whose bonus list ID does not fit `i32` is skipped and counted too (the snapshot still decodes). The variant is built from the bonus lists alone (`Variant::from_bonus_lists`); the auction's `modifiers` (type 28, a scaling id the game ignores when it lists an item) are not read.
- A house without an `auctions` key is an empty snapshot; house names are plain text or one text per
  locale.

## How to test

wiremock with trimmed fixtures in `crates/blizzard/tests/fixtures/` (the `item_forever_*` and `item_classic_*` files are trimmed item documents: armor, weapon, shield, set piece, recipe, quest starter and an item present in both namespaces), a shared helper in
`crates/blizzard/tests/common/mod.rs` that points both URLs at the mock server, and a `FixedClock`.
No database. Run `cargo test -p rauction-blizzard`. Cover: token reuse and refresh, 401 then 200, 401
twice, 304, 429, 503, truncated body, no `Last-Modified`, skipped auctions, and that no secret appears
in `format!("{err:?}")`.

## Common mistakes

| Symptom | Fix |
|---|---|
| 404 on the house index | The trailing slash is required there. |
| Token fetched on every call | Go through `TokenCache::current`, never fetch directly. |
| Wall clock or `std::env` in the crate | Use the injected `Clock`; the config comes in as `BlizzardConfig`. |
| Memory spike on a snapshot | Typed structs only, no `serde_json::Value`. |
