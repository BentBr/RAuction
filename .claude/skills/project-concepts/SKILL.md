---
name: project-concepts
description: Use when working anywhere in the rauction repo and you need the lay of the land - one installation per region and ruleset, markets (auction houses), the Blizzard Forever API routes and namespaces, the scanner loop and its guards, the sold estimate and its limits, item variants, the suggested-buys formula, storage and retention, the API routes, and the compose services. Load this first when orienting.
---

# rauction: project concepts

This skill states the domain decisions. For build and test mechanics load `rust-foundations` or `frontend-workflow`, then the
`crate-*` skill of the crate you touch.

## What it is

Scans the WoW Forever auction house (official Blizzard game, EU PvP ruleset first) on a schedule,
keeps price and volume history per item, estimates sold quantity, suggests buys. Read-only: no
buying, posting or cancelling. No accounts, no login, no Redis, no email, no object storage, no
worker crate, no alerts. Other WoW versions are out of scope.

## Installation, markets, rulesets

- One installation and one database serve exactly one region and one ruleset
  (`BNET_REGION`, `BNET_RULESET_ID`: EU 1 PvP, 2 Normal, 3 Roleplay, 15 Roleplay PvP). A second
  ruleset or region is a second compose project with its own `.env` and database.
- The one-row `installation` table stores that pair; scanner and API refuse to start on mismatch.
- A market is one auction house of the ruleset. Every auction row is keyed by house ID. Item auctions
  and commodity auctions of a house are fetched separately but belong to the same market. Several
  houses share a name ("Alliance", "Horde", "Blackwater"); what tells them apart is still unknown.
  Empty houses are kept but hidden in the UI.

## Blizzard Forever API (undocumented, found by the community)

- Token: `POST https://oauth.battle.net/token`, client credentials, valid 24 h.
- Namespaces: `dynamic-forever-eu` (auctions) and `static-forever-eu` (items). Rulesets replace realms.
- `GET /data/wow/ruleset/` lists rulesets. `GET /data/wow/ruleset/{id}/auctions/` lists houses (the
  trailing slash is required).
- `GET /data/wow/ruleset/{id}/auctions/{house}`: item auctions `{id, item:{id, bonus_lists?, modifiers?,
  context?}, buyout, bid?, quantity, time_left}`. `.../{house}/commodities`: `{id, item:{id}, quantity,
  unit_price, time_left}`. `time_left` is SHORT, MEDIUM, LONG or VERY_LONG.
- A big house is about 200 000 item auctions (21 MB) plus 140 000 commodity auctions (12 MB); the PvP
  ruleset is roughly 1.5 million listings per snapshot. `Last-Modified` is sent and `If-Modified-Since`
  answers 304. `HEAD` is not supported. Gzip works. Refresh is about hourly.
- Items: `GET /data/wow/search/item` (1000 per page, keyset by ID), item classes under
  `/data/wow/item-class/`, icons from `/data/wow/media/item/{id}` (render.worldofwarcraft.com URL).
  `/data/wow/item/{id}` 404s for some items, so search is the catalogue source. Search misses about
  40 % of the item IDs that auctions list (scattered through the ID range); the Forever namespace has
  no record of them (item route 404, exact `id` search empty) but the media route has their icon, and
  the Classic Era namespace (`static-classic1x-eu`) knows nearly all of them, so single lookups fall
  back to it. IDs no source knows get an empty placeholder row, retried after 7 days.

## Scanner decisions

- Per market and kind, every `SCAN_INTERVAL_SECONDS` (600) outside the hot window and every
  `SCAN_RETRY_SECONDS` (60) inside the `SCAN_WINDOW_SECONDS` (600) around the expected publication
  (`SCAN_EXPECTED_PERIOD_SECONDS`, 3600 after the last `Last-Modified`): get token, request with
  `If-Modified-Since`; on 304 only touch `last_checked_at`. Parse straight into typed listings, never a generic JSON tree,
  and write in batches inside one transaction. A failure is a `failed` scan row; other houses go on.
- Guards: bid-only auctions and quantity 0 are skipped and counted; a snapshot with under half the
  previous listings (previous at least 1000), or an empty one after a non-empty one, is rejected and
  writes nothing until a second newer snapshot confirms it; a `Last-Modified` already
  stored is never stored twice. Item unit price is the stack buyout divided by quantity, floored.
- Catalogue sync at start and daily, in its own task: search pages, single lookups for listed items the
  search missed, a re-check of names that came from the fallback namespace every
  `ITEM_FALLBACK_RECHECK_DAYS`, icons; lookups at most `ITEM_LOOKUPS_PER_SECOND` items per second. Prune runs once per UTC day in its
  own task in bounded batches, after the first scan round, never inside the scan loop.

## Item variants

The same item ID can differ hugely in value (suffixes, bonus lists, cages). Each listing has a
`variant` text key: sorted `bonus_lists` as `b:5,12742`, `modifiers` pairs as `m:28=5238`, joined
with `;`, empty when none. Statistics, daily rows, history and deals key on item ID plus variant.
Commodities have no variant.

## Sold estimate (always labelled "estimated")

Minimum remaining time per bucket: SHORT 0, MEDIUM 30 min, LONG 2 h, VERY_LONG 12 h. A listing missing
from a new snapshot counts as sold (estimated) when the time between snapshots is less than its last
bucket's minimum, otherwise as unknown (neither sold nor expired). A lower quantity counts the
difference as sold. Limits: cancelled auctions count as sold; with hourly data SHORT and MEDIUM
listings never count, so the estimate is low by design; a scanner outage cannot create fake sales.

## Suggested buys

Per item (and variant) in a market, defaults from `DEALS_*` and `AH_CUT_BPS`, overridable per request:
reference price = median of daily median prices over 14 days (needs 5 days of data); sold per day =
average estimated sold quantity in the window (needs 20); cheap listings are at or below reference
minus 25 %; quantity = cheap quantity capped at 20 % of sold per day; profit = quantity times
(reference minus the 5 % cut minus buy price), skipped when not positive. Sorted by expected profit.

## Storage and retention

Tables: `installation`, `markets`, `scans` (90 days), `listings` (active always, ended 30 days),
`item_stats` (30 days), `item_daily` (always), `sales_est` (30 days), `items`, `item_classes`.
Windows are configurable; the scanner prunes daily, in batches.

## API and frontend

Read-only JSON under `/api/v1` (`rauction-api`): `/health` (version, database, age of the newest
successful scan), `/markets` (listing counts and times per kind, `empty`), `/categories`,
`/markets/{id}/items`, `.../items/{item_id}` (with variants), `.../listings`, `.../history`,
`/markets/{id}/deals` and `/markets/{id}/scans`. Success is `{ data, meta? }` with
`meta { page, size, total }` on every list (`size` 1 to 100, default 50); errors are
`{ error: { code, message, param? } }`. The item list has one row per item: the cheapest variant's
price but quantity and sold per day over all variants. Suggested buys are scored in the API from
`deal_candidates` and cached in memory per market and parameters (newest scan or 5 minutes).
Swagger UI is under `/api/docs`, the document under `/api/openapi.json` and committed as
`fe/openapi.json`. Frontend pages: Deals, Items, Item, Scans (Scans is built; the others show a placeholder
until built). A market picker in the header selects the house (empty houses hidden). Prices render as
gold, silver, copper. The frontend is served by nginx, which also proxies `/api/` to the API.

## Compose services

`postgres` (18-alpine, volume `pgdata`, published on loopback), the `rust` tooling service (profile
`tools`), `migrator` (runs once), `scanner` and `api` (port 8080, no host port, no Blizzard secret), `fe` (nginx with the built
frontend, port 80, published on `127.0.0.1:${HTTP_PORT:-8080}`) and the tooling service `node` (profile `tools`, runs pnpm). Config: `.env` from `.env.example`; only
`rauction-config` reads it.

Local routing: every service joins the `rauction` network as `<service>.rauction.docker`
(`DATABASE_URL` uses `postgres.rauction.docker`). A service with an HTTP port sets `VIRTUAL_HOST` and
`VIRTUAL_PORT` for the dinghy-http-proxy. Reserved names: `rauction.docker` (frontend, `http://rauction.docker`) and
`api.rauction.docker` (API, Swagger under `/api/docs`). Setup and troubleshooting: README, "Local
routing".

## Engineering principles

Never copy code, abstract it. Money is copper (`i64`), ratios basis points, no floats. Time only through
`Clock`. Typed errors and newtypes over strings and primitives. SQL only in `persistence`.
