---
name: project-concepts
description: Use when working anywhere in the RAuction repo and you need the lay of the land - one installation per region scanning every ruleset, markets (auction houses), the Blizzard Forever API routes and namespaces, the scanner loop and its guards, the sold estimate and its limits, item variants, the suggested-buys formula, storage and retention, the API routes, and the compose services. Load this first when orienting.
---

# RAuction: project concepts

This skill states the domain decisions. For build and test mechanics load `rust-foundations` or `frontend-workflow`, then the
`crate-*` skill of the crate you touch.

## What it is

Scans the WoW Forever auction house (official Blizzard game; every configured ruleset of the region) on a schedule,
keeps price and volume history per item, estimates sold quantity, suggests buys. Read-only: no
buying, posting or cancelling. No accounts, no login, no Redis, no email, no object storage, no
worker crate, no alerts. Other WoW versions are out of scope.

## Installation, markets, rulesets

- One installation and one database serve one region (`BNET_REGION`) and scan ALL configured rulesets
  of it. Blizzard lists fifteen numbered auction houses that are really five game rulesets with one
  Alliance, one Horde and one neutral (Blackwater) house each, and ignores the ruleset in its route
  path (`BNET_RULESET_ID` is only that path value; every ruleset lists the same houses and returns
  identical auctions). `BNET_HOUSE_SETS` says which three houses (alliance, horde, neutral) belong to
  which ruleset key; default `pvp:110,113,116;normal:111,114,117;roleplay:119,120,121;roleplay-pvp:123,124,125;hardcore:112,115,118`
  (`110,113,116` PvP and `111,114,117` Normal are confirmed in game, `112,115,118` is Hardcore as provided by the
  owner and holds no listings yet, the two roleplay sets are assumed, not confirmed which is which). A second region is a second compose project with its own
  `.env` and database.
- The one-row `installation` table stores the region; scanner and API refuse to start on a different
  region. The ruleset is not stored.
- A market is one auction house. The scanner gives every configured market its `ruleset` key and `faction`
  (`alliance`, `horde`, `neutral`) at start and on every house-index refresh; a house no set names has neither
  and is not scanned. Users pick a ruleset, never a numbered house, and compare its three factions side by
  side. Every auction row is keyed by house ID. Item auctions
  and commodity auctions of a house are fetched separately but belong to the same market. Several
  houses share a name ("Alliance", "Horde", "Blackwater"); the ruleset and faction tell them apart.
  Empty houses are kept but hidden in the UI; a house that never held a listing answers 404 or an empty
  snapshot, which the scanner treats as no data, not as a fault (see the scanner decisions).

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
  and write in batches inside one transaction. A failure is a `failed` scan row; other houses go on. A 404 for an endpoint with no stored snapshot (a house that
  never held a listing) is no failure: only `last_checked_at` moves, no scan row is written and the next check is one
  interval away.
- Guards: bid-only auctions, quantity 0 and a unit price of 0 are skipped and counted; a snapshot with under half the
  previous listings (previous at least 1000), or an empty one after a non-empty one, is rejected and
  writes nothing until a second newer snapshot confirms it; a `Last-Modified` already
  stored is never stored twice. Item unit price is the stack buyout divided by quantity, floored.
- Catalogue sync at start and daily, in its own task: search pages, single lookups for listed items the
  search missed, a re-check of names that came from the fallback namespace every
  `ITEM_FALLBACK_RECHECK_DAYS`, item tooltips, icons; lookups at most `ITEM_LOOKUPS_PER_SECOND` items per second. Prune runs once per UTC day in its
  own task in bounded batches, after the first scan round, never inside the scan loop.

## Item tooltips

The in-game style tooltip of an item (slot, type, armor, damage, stats, effects, requirements, sell price, set,
recipe reagents) comes from the `preview_item` of the single item document `/data/wow/item/{id}`; the item
search has none. The static namespace (Forever, the live game) is asked first and the Classic fallback second; a
Forever document always wins, and the two can disagree on numbers, so a tooltip carries its `source`. About 55 %
of the listed items have a Forever document, 37 % only a Classic one, 8 % neither. The scanner fetches them in
the catalogue sync for listed items and stores our own `Tooltip` JSON in `item_tooltips` (a row without a body
means "looked up, nothing there", asked again after the 7 day retry period; Classic tooltips are re-checked after
`ITEM_FALLBACK_RECHECK_DAYS`, Forever ones after `ITEM_TOOLTIP_RECHECK_DAYS`, default 90). Stored rows carry a shape version, so a change of the `Tooltip` type refetches them; one bad answer never downgrades a stored better tooltip. The first fill costs
about one request per item plus a second one for items Forever lacks, at `ITEM_LOOKUPS_PER_SECOND`. Random
enchantment and suffix amounts are not available. The API serves it at `/items/{item_id}/tooltip`.

## Item variants

The same item ID can differ hugely in value (random suffixes such as "of the Whale"). A variant is
what the game's auction house lists as one entry: one item with one suffix. Each listing has a
`variant` text key: its sorted, de-duplicated `bonus_lists` as `b:5,12742`, empty when none. The
auctions' `modifiers` (only type 28, a content tuning or scaling id, was ever seen) are not part of
it: the game shows auctions that differ only in their scaling as one item (verified in game), so an
item without suffixes has exactly one variant. Statistics, daily rows, history and deals key on item
ID plus variant. Commodities have no variant. Keys of 0.1.5 and earlier carried the modifier too
(`b:12719;m:28=5249`); migration 0021 rewrote them once and merged the statistics and daily rows
that then shared a key: daily rows of days whose statistics and sales are both still complete are
rebuilt with the scanner's own daily aggregation, per-scan statistics and every other daily row
are merged by rule (least
minimum, summed quantities and sales, medians weighted by listing or sale counts: approximations
for those past rows only). Check constraints refuse an old key afterwards, so the scanner and the
API must be stopped before the upgrade (README, "Upgrading to the suffix variant key"). An old key
in the API's `variant` parameter is read in the new form.

Readable names: a small table of game client data (bonus list id to suffix name and stats), as published by wago.tools for one game build, is committed as
`crates/domain/data/variant_names.tsv` and compiled into `rauction-domain` (`describe(key)`). The API returns it as
`variant_label` next to the raw key; unknown ids give `null` and the raw key is shown. English only, not Blizzard API
data; regenerate after a game patch with `rdt variant-names`.

## Sold estimate (always labelled "estimated")

Minimum remaining time per bucket: SHORT 0, MEDIUM 30 min, LONG 2 h, VERY_LONG 12 h. A listing missing
from a new snapshot counts as sold (estimated) when the time between snapshots is less than its last
bucket's minimum, otherwise as unknown (neither sold nor expired). A lower quantity counts the
difference as sold. Limits: cancelled auctions count as sold; with hourly data SHORT and MEDIUM
listings never count, so the estimate is low by design; a scanner outage cannot create fake sales.

## Suggested buys

Per item (and variant) in a market, thresholds default from `DEALS_*` and can be overridden per request; the cut comes from `AH_CUT_BPS` (5 %) or, for a neutral house, `AH_CUT_NEUTRAL_BPS` (15 %):
reference price (the "usual price") = median, over the days of the 14 day window, of the day's median
estimated sold unit price (`item_daily.median_sold_price`, weighted by units: the lowest price at or below
which half of the day's sold units went, so a stack of 200 counts 200 times): only what was measured as sold counts, a day
without a sale is skipped, listed prices never enter it (expensive listings nobody buys cannot raise it and a
falling market is no bargain), and an item without a sold price in the window is no candidate. It needs 5
days of data (days with a row, sold or not); sold per day = average estimated sold quantity over those days
(needs 20); the discount is measured against what a seller receives: cheap listings are at or below
(reference minus the market's cut) minus 25 %; quantity = cheap quantity capped at 20 % of
sold per day; `buy_up_to` = price of the last unit taken. Suggested price (what to list the bought units for)
= the reference price, or one copper below the competitor when that is lower; the competitor is the cheapest
active listing of the item and variant in that house above `buy_up_to` (a cheap level the cap left untouched, or the
first listing above the threshold; units the cap left at the price `buy_up_to` itself do not count). Profit = quantity times (suggested price minus the market's cut of one unit) minus the
cost, skipped when not positive or when the suggested price is not above `buy_up_to`. Sorted by expected
profit. Each deal also reports `net_price` (the suggested price after the cut), `cut` (the house's share of
the whole quantity), `discount_bps` (how far `buy_up_to` is below the reference after the cut) and `deposit`
(see below; never subtracted from the profit). Both deals routes take `item_id` to look up the deals of one
item (all its variants).

## Auction house fees

Measured from player data; Blizzard has not published them, so docs say "measured", never "official".

- Cut: on a sale the house keeps 5 % of the sale price (Alliance, Horde) or 15 % (neutral), rounded down to
  the copper, so the seller's side rounds up (5 % of 10 copper keeps nothing). `AH_CUT_BPS`,
  `AH_CUT_NEUTRAL_BPS`.
- Deposit: paid when posting = a share of the vendor value of the whole posting (vendor sell price times
  quantity), rounded down, at least 1 copper. By auction length 2 h / 8 h / 24 h: 5 % / 20 % / 60 % at
  Alliance and Horde, 25 % / 100 % / 300 % at the neutral house. Returned when the auction sells, lost when
  it expires or is cancelled. `AH_DEPOSIT_BPS` (2000) and `AH_DEPOSIT_NEUTRAL_BPS` (10000) default to an
  8 hour auction.
- The vendor price is the `sell_price` of the item's stored tooltip. A tooltip without one (or 0) means
  vendors do not buy the item: it pays the 1 copper minimum. Without a usable tooltip the deposit is unknown
  (`null`).
- The item page shows per faction the fees of selling one unit at that faction's lowest price (`fees`).

## Storage and retention

Tables: `installation`, `markets`, `scans` (90 days), `listings` (active always, ended 30 days),
`item_stats` (8 days), `item_daily` (400 days), `sales_est` (8 days, with `item_stats`), `items`, `item_classes`, `item_tooltips` (one row per item, not pruned: bounded by `items`).
Windows are configurable; the scanner prunes daily, in batches.

## API and frontend

Read-only JSON under `/api/v1` (`rauction-api`): `/health` (always 200: `status` ok or degraded, timings in
integer microseconds, scanner state, request ID), `/rulesets` (the configured rulesets with their three
markets), `/rulesets/{key}/items` (one row per item with `alliance`, `horde` and `neutral` figures, `lowest_price`
and `spread`), `/rulesets/{key}/items/{item_id}` (adds the variants and the `fees` per faction), `/rulesets/{key}/deals` (the
three markets' suggested buys merged, each with `faction` and `house_id`; `item_id` narrows it to one item), `/markets` (listing counts and times
per kind, `empty`, `ruleset`, `faction`), `/categories`, `/items/{item_id}/tooltip`, `/markets/{id}/items`, `.../items/{item_id}` (with
variants), `.../listings`, `.../history`, `.../sales`, `/markets/{id}/deals` (also with `item_id`) and `/markets/{id}/scans` (listings, history, sales and
scans stay per market). History (price points) and sales (estimated units sold) take the same `range`: `day` and `week` are per scan, `all` is per UTC day over everything stored; a scan has the same time in both. Success is `{ data, meta? }` with
`meta { page, size, total }` on every list (`size` 1 to 100, default 50); errors are
`{ error: { code, message, param? } }`. The item list has one row per item: the cheapest variant's
price but quantity and sold per day over all variants. Sold per day in lists divides the units of the last 14 complete UTC days by the days among them on which the house has any data (deals use the item's own days). Suggested buys are scored in the API from
`deal_candidates` and cached in memory per market and parameters (newest scan or 5 minutes).
Swagger UI is under `/api/docs`, the document under `/api/openapi.json` and committed as
`fe/openapi.json`. Frontend pages: Deals (the suggested buys of a ruleset), Items (the item list with its filters), Item
(one item with its variants, listings and history), Scans (the scan log of a market) and Health (the
`/health` figures). A ruleset picker in the header lets the user choose a game ruleset and shows its three houses. Prices render as
gold, silver, copper. The frontend is served by nginx, which also proxies `/api/` to the API.

## Compose services

`postgres` (18-alpine, volume `pgdata`, published on loopback), the `rust` tooling service (profile
`tools`), `migrator` (runs once), `scanner` and `api` (port 8080, no host port, no Blizzard secret), `fe` (nginx with the built
frontend, port 80, published on `127.0.0.1:${HTTP_PORT:-8080}`), the tooling service `node` (profile `tools`, runs pnpm) and the tooling services `variant-names-download` and `variant-names` (profile `tools`, regenerate the variant name table). Config: `.env` from `.env.example`; only
`rauction-config` reads it.

Local routing: every service joins the `rauction` network as `<service>.rauction.docker`
(`DATABASE_URL` uses `postgres.rauction.docker`). A service with an HTTP port sets `VIRTUAL_HOST` and
`VIRTUAL_PORT` for the dinghy-http-proxy. Reserved names: `rauction.docker` (frontend, `http://rauction.docker`) and
`api.rauction.docker` (API, Swagger under `/api/docs`). Setup and troubleshooting: README, "Local
routing".

## Engineering principles

Never copy code, abstract it. Money is copper (`i64`), ratios basis points, no floats. Time only through
`Clock`. Typed errors and newtypes over strings and primitives. SQL only in `persistence`.
