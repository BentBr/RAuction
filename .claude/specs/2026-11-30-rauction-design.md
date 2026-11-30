# rauction: design

Date: 2026-11-30. Status: approved by Bent on 2026-11-30, with the additions marked below.

"Bent decided" marks what Bent said. "Call" marks a choice Claude made that Bent has not
confirmed in detail.

## Intent

Bent plays World of Warcraft: Forever (official Blizzard game) on the EU PvP ruleset and wants to
earn gold by flipping auction house items. rauction scans the whole auction house on a schedule,
keeps price and volume history, and suggests buys: items that are currently cheap compared with
their usual price and that trade often enough per day to resell.

Success: `docker compose up` on Bent's server, then the web UI shows fresh scans arriving, price
history per item and a list of suggested buys.

## Goals

- Unattended scanning of the full auction house through Blizzard's Game Data API.
- Price history and listed quantity per item, plus an estimate of sold quantity per day.
- A "suggested buys" list with the numbers behind each suggestion.
- One installation and one database serve exactly one region and ruleset (Bent decided). A second
  ruleset or region is a second compose project with its own database.
- Price history for every item that was ever listed, and a catalogue of all items (Bent decided).
- Listing pages with categories, search and filters, with item icons (Bent decided).
- Lean, strict code in the style of `~/projects/rust/my-family`.

## Non-goals (v1)

- Other WoW versions (retail, Classic variants). Forever only (Bent decided).
- User accounts, login, per-user settings. (Call)
- Buying, posting or cancelling auctions. The tool only reads.
- An in-game addon. The data source sits behind an interface so one can be added later.
- Redis, email, object storage, a background worker crate.
- Alerts or notifications.

## Anti-goals

- Presenting the sold estimate as a fact. The UI labels it "estimated".
- Hammering Blizzard's API. The scanner stays far below the rate limit and never downloads an
  unchanged snapshot twice.
- A database that grows without bound.

## Constraints

- Org policy: everything runs in Docker through `compose.yaml`. Host `cargo` is allowed on this
  machine (the dev-machine marker exists); node and pnpm run only in a container.
- Secrets only in `.env`, which is git-ignored and never read by Claude. `.env.example` carries
  placeholders. Bent's existing `.env` uses his own variable names for the client ID and secret;
  he aligns them with `.env.example` once that file is written.
- Every application change ships with tests. Infrastructure files pass yamllint, actionlint,
  hadolint and `docker compose config` in CI.
- Conventional Commits, no AI attribution.
- Blizzard refreshes auction data about once per hour. Scanning every 10 minutes (Bent decided,
  configurable) therefore means "check every 10 minutes, store when the data changed".

## What the API check showed (2026-11-30, EU, with Bent's credentials)

The API serves Forever. Blizzard does not document it; the routes below were found by the
community and confirmed by our own requests.

- Token: `POST https://oauth.battle.net/token`, client credentials, valid 24 hours.
- Namespaces: `dynamic-forever-eu` and `static-forever-eu`.
- Rulesets replace realms: `GET /data/wow/ruleset/` lists them. EU: 1 PvP, 2 Normal, 3 Roleplay,
  15 Roleplay PvP.
- `GET /data/wow/ruleset/{id}/auctions/` (the trailing slash is required) lists the auction houses.
  PvP has 15: IDs 110 to 121 and 123 to 125, named "Alliance", "Horde" or "Blackwater Auction
  House". Several houses share a name; what tells them apart is not known yet. Three were empty.
- `GET /data/wow/ruleset/{id}/auctions/{house}` returns the item auctions:
  `{id, item:{id, bonus_lists?, modifiers?, context?}, buyout, bid?, quantity, time_left}`.
- `GET /data/wow/ruleset/{id}/auctions/{house}/commodities` returns the commodity auctions:
  `{id, item:{id}, quantity, unit_price, time_left}`.
- `time_left` is `SHORT`, `MEDIUM`, `LONG` or `VERY_LONG`.
- Size: the big houses carry about 200 000 item auctions (21 MB) plus about 140 000 commodity
  auctions (12 MB) each. The whole PvP ruleset is roughly 1.5 million listings and 150 MB of JSON
  per snapshot. About 40 % of item auctions carry `bonus_lists` or `modifiers`.
- `Last-Modified` is sent and `If-Modified-Since` answers 304 with no body. `HEAD` is not
  supported. Gzip works.
- Items: `GET /data/wow/search/item` pages through the catalogue 1000 at a time with name (all
  locales), quality, item class and subclass, level and media ID. `GET /data/wow/item/{id}` answers
  404 for some items, so the search route is the source for the catalogue.
- Categories: `GET /data/wow/item-class/index` and `/item-class/{id}` give classes and subclasses
  (Consumable, Weapon, Armor, Trade Goods with Cloth, Herb and so on).
- Icons: `GET /data/wow/media/item/{id}` gives an official icon URL on
  `render.worldofwarcraft.com`. No scraping is needed.
- Refresh interval: once per hour per house (see "Scan frequency").

## Approaches

1. **Blizzard Game Data API (Bent picked).** Runs unattended on a server, official, raw data.
   Trade-off: freshness is whatever Blizzard publishes.
2. **In-game addon plus uploader.** Works without an API, but only while Bent is logged in at the
   auction house. Kept possible through the `AuctionSource` interface.
3. **Scraping a third-party site.** Fragile, depends on their terms, no raw snapshots. Rejected.

For storage, two shapes were considered:

1. **One database per region and ruleset (Bent picked).** Each installation is tied to one
   ruleset; inside it, rows are keyed by auction house.
2. **One database for everything, keyed by ruleset.** Rejected by Bent.

## Architecture

```
            Blizzard API
                 |
          +-------------+        +----------+        +------+        +---------+
          |   scanner   | -----> | postgres | <----- | api  | <----- | fe/nginx|
          +-------------+        +----------+        +------+        +---------+
                                      ^
                                  migrator (runs once, then exits)
```

Rust workspace, edition 2024, same toolchain, rustfmt, clippy and workspace lints as `my-family`.
Crates are prefixed `rauction-`:

| Crate | Job | May depend on |
|---|---|---|
| `config` | Reads environment into typed settings. The only place that touches env vars. | none |
| `domain` | Types, newtype IDs, `Clock`, repository traits, `AuctionSource` trait, pure logic (sold inference, per-item statistics, deal scoring). No I/O. | none |
| `persistence` | SQLx implementations of the repository traits. The only crate with SQL. | domain |
| `blizzard` | HTTP client: token handling, snapshot download, item lookup. Implements `AuctionSource`. | domain |
| `scanner` | Binary. The backend worker that pulls from the Blizzard API: the scan loop and the catalogue sync. | config, domain, persistence, blizzard |
| `api` | Binary. Read-only HTTP API (actix-web, utoipa). | config, domain, persistence |
| `migrator` | Binary. Applies `migrations/`. | config, persistence |
| `openapi` | Binary. Writes `fe/openapi.json`. | api |
| `arch-tests` | Enforces the dependency table above, "SQL only in persistence", file size, workflow timeouts. | none |

Money is integer copper (`i64`). Ratios are basis points. No floats (the lint regime forbids float
arithmetic). Time comes from the injected `Clock`.

### Region, ruleset and markets

The installation is configured with one region and one ruleset ID. The database stores that pair
in a one-row `installation` table; scanner and API refuse to start when the configuration does not
match it. A market is one auction house of that ruleset. Its item auctions and its commodity
auctions are fetched separately but belong to the same market. The scanner reads the house index
at start and on every scan and upserts the markets. Empty houses are kept but hidden in the UI.

### Item variants

The same item ID can stand for things of very different value (random suffixes such as "of the
Bear", bonus lists, battle pets in a cage). Each listing therefore carries a `variant` text key
built from those fields, empty when there are none. Statistics, daily rows, history and deals are
keyed by item ID plus variant, so a cheap variant never looks like a bargain on the expensive one.
The key is built from the sorted `bonus_lists` and the `modifiers` pairs. Commodities have no
variant. (Call)

### Scanner loop

Every `SCAN_INTERVAL_SECONDS` (default 600), for each market:

1. Get a token (cached until shortly before it expires).
2. Request the snapshot with `If-Modified-Since` set to the last stored snapshot time. On "not
   modified", only set the market's `last_checked_at` and move on. `scans` rows exist only for
   stored snapshots and failures.
3. Parse into `Listing` values: auction ID, item ID, quantity, unit price (buyout divided by
   quantity where the API gives a stack buyout), bid, time-left bucket.
4. In one transaction:
   - insert a `scans` row;
   - upsert listings (new ones get `first_seen`, known ones get `last_seen`, quantity and time-left
     updated);
   - close listings that were active before and are missing now (rules below);
   - write one `item_stats` row per item in this snapshot;
   - update today's `item_daily` rows for the affected items.
5. Item IDs seen in auctions but missing from the catalogue are queued for the catalogue sync.

Snapshots are large (see the check above), so they are deserialised straight into typed listings
(never into a generic JSON tree) and written in batches. Houses are scanned one after another, and
a house's item auctions and commodity auctions are two separate scans with their own
`Last-Modified`. (Call)

Guards (Call):

- Auctions without a buyout (bid only) or with quantity 0 are skipped and counted on the scan row.
- A snapshot with fewer than half the listings of the previous one (when that had at least 1000)
  is rejected as a glitch: only a `rejected` scan row is written, nothing is closed. The same
  rejected snapshot offered again adds no second row. If the most recent scan is `rejected` and a
  newer snapshot is also small, the shrink is confirmed by a second independent snapshot and the
  newer one is stored normally.
- A snapshot whose `Last-Modified` was already stored is never stored twice.
- A snapshot older than the newest stored one of the same house and kind is `Stale`: nothing is
  written, so listings and market times never move backwards.
- A listing that was closed as sold and reappears is reactivated and its `vanished` sale is
  retracted (the daily rows of the affected days are recomputed); sales from quantity decreases stay.

### Catalogue sync

At first start and then once per day, the scanner pages through the item search route and upserts
all items (name, quality, class, subclass, level, media ID), and loads item classes and
subclasses. Icon URLs are fetched from the media route for items that have none, at most
`ITEM_LOOKUPS_PER_SECOND` per second. The browser loads the icons directly from Blizzard's render
host. (Call)

### Scan frequency

Bent wants updates as early as possible. The scanner cannot get fresher data than Blizzard
publishes, so the goal is to fetch each new snapshot within a couple of minutes of publication.

Measured on 2026-11-30 (one-minute poll, one full cycle): Blizzard publishes each house once per
hour, at a fixed minute that differs slightly per house (house 125: 19:21:43 then 20:21:44; house
110, item auctions and commodities: 19:23:05 then 20:23:35). `Last-Modified` is the generation
time; the new file became visible about one to two minutes after it.

Schedule (Bent decided on 2026-11-30: check often in a window around the expected publication, so
an early or late update is caught quickly). Per house and kind, with `last` = the stored
`Last-Modified`:

- Expected next publication: `expected = last + SCAN_EXPECTED_PERIOD_SECONDS` (default 3600).
- Hot window: from `expected - SCAN_WINDOW_SECONDS` to `expected + SCAN_WINDOW_SECONDS` (default
  600, so ten minutes before to ten minutes after). Inside it the scanner checks every
  `SCAN_RETRY_SECONDS` (default 60) until new data arrives.
- Outside the window it checks every `SCAN_INTERVAL_SECONDS` (default 600), but never sleeps past
  the start of the next hot window. This fallback keeps the scanner correct if Blizzard changes
  its rhythm, and it applies again when a publication is more than the window late.
- A stored new snapshot moves `last`, and with it the next window.
- With no stored snapshot yet, it checks immediately.

Cost: about 30 endpoints times 20 in-window checks per hour is roughly 600 small "not modified"
requests per hour, far below Blizzard's limit.

"Unchanged" is decided by `If-Modified-Since` (the server answers 304 with no body), not by
downloading and hashing the file: that gives the same answer without transferring 150 MB. The
writer additionally refuses a snapshot whose `Last-Modified` is already stored.

A failed scan is logged, stored as a `scans` row with status `failed`, and retried on the next
tick. One market failing does not stop the others. The scanner exposes no HTTP port; its health is
the age of `last_checked_at`, which the API reports next to the time of the last new snapshot.

### Sold estimate

Each time-left bucket guarantees a minimum remaining time: `SHORT` none, `MEDIUM` 30 minutes,
`LONG` 2 hours, `VERY_LONG` 12 hours. When a listing is missing from a new snapshot, compare the
time between the two snapshots with the minimum of its last seen bucket:

- Less time passed than the minimum: it cannot have expired, so it counts as **sold (estimated)**
  at its unit price. This still includes cancelled auctions; that is the known error.
- Otherwise it may have expired and is closed as **unknown**. It counts as neither sold nor
  expired.
- A listing still present with a lower quantity (commodities) counts the difference as sold
  (estimated).

If snapshots turn out to be hourly, this means `LONG` and `VERY_LONG` listings can be counted as sold, `SHORT`
and `MEDIUM` ones never. The estimate is on the low side by design, and a scanner outage cannot
produce fake sales. (Call)

### Storage

| Table | Content | Kept |
|---|---|---|
| `markets` | house ID, name, last checked at | always |
| `scans` | market, started at, source modified at, listing count, status | 90 days |
| `listings` | one row per auction: item, quantity, unit price, bid, time-left, first and last seen, ended at, outcome | active ones always, ended ones 30 days |
| `item_stats` | per scan and item: lowest price, median price, total quantity, listing count | 30 days |
| `item_daily` | per day and item: lowest, median, average listed quantity, estimated sold quantity and count, median sold price | always |
| `sales_est` | one row per estimated sale: house, item, variant, quantity, unit price, time, the auction it came from and the cause (`decrease` of a listed quantity, or `vanished` listing); a `vanished` sale is retracted if the same auction reappears | 30 days |
| `items` | name (in `BNET_LOCALE`), quality, class, subclass, level, icon URL | always |
| `item_classes` | classes and subclasses for the category tree | always |
| `installation` | region and ruleset this database belongs to | always |

Retention windows are configurable. The scanner prunes once per day. (Call)

### Suggested buys

Computed by the API on request from `item_daily` and the active listings, in a pure `domain`
function. Defaults come from configuration; the UI can override them per request.

For each item in a market:

- **Reference price**: median of the daily median prices over the last 14 days. Items with fewer
  than 5 days of data are skipped.
- **Sold per day**: average estimated sold quantity over the same window. Items below 20 per day
  are skipped.
- **Cheap listings**: active listings with unit price at or below reference price minus 25 %.
- **Suggested quantity**: the cheap quantity available, capped at 20 % of sold per day, so the
  purchase can be resold within about a day without moving the price.
- **Expected profit**: quantity times (reference price minus the 5 % auction house cut minus buy
  price). Items with no positive profit are skipped.

The list is sorted by expected profit. Each row shows item, buy up to price, quantity, cost,
expected profit, reference price, sold per day and the days of data behind it. All five numbers
(window, minimum days, minimum sold per day, discount, share cap) and the cut are settings. (Call:
the formula and its defaults are Claude's proposal.)

### API

Read-only JSON under `/api/v1`, same response envelope and error type as `my-family`, OpenAPI
generated by utoipa, TypeScript types generated from it and checked for drift in CI.

- `GET /health`: version, database reachable.
- `GET /markets`: markets with last successful scan time and listing count.
- `GET /categories`: item classes with their subclasses.
- `GET /markets/{id}/items`: paged item list with current lowest price, listed quantity and sold
  per day. Filters: `search`, `class`, `subclass`, `quality`, level range, price range, "listed
  now only"; sortable by name, price, quantity, sold per day. Items never listed still appear when
  "listed now only" is off.
- `GET /markets/{id}/items/{item_id}`: item details and its variants.
- `GET /markets/{id}/items/{item_id}/listings?variant=`: the actual current listings (unit price,
  quantity, bid, time left), cheapest first, paged.
- `GET /markets/{id}/items/{item_id}/history?range=`: points for the chart. Per scan for short
  ranges, per day for long ones.
- `GET /markets/{id}/deals?...`: suggested buys, thresholds as optional query parameters.
- `GET /markets/{id}/scans`: recent scans with status.

No login in v1. The stack binds to localhost by default and is meant to sit behind Bent's own
reverse proxy. (Call)

### Frontend

`fe/`: Vue 3, Vuetify, TypeScript, Vite, pnpm, Pinia, vue-router, vue-i18n (English only for now),
vitest, eslint and prettier set up like `my-family`. Folder layers: `api/` (typed client), `stores/`,
`components/`, `pages/`. Small files, one job each.

Pages:

```
[ market picker ]   Deals | Items | Scans                      last scan: 4 min ago

Deals      table: item | buy up to | qty | cost | est. profit | sold/day (est.) | days of data
           sliders: discount, min sold/day
Items      left: category tree (class > subclass)   top: search, quality, level, price, listed now
           table: icon | item | lowest price | listed qty | sold/day (est.)   sortable, paged
Item       icon, name, category; variant picker
           current listings table: unit price | qty | bid | time left
           price chart (lowest + median), quantity chart, sold per day bars (est.), range switch
Scans      last check, last new data; table: time | status | listings
```

Prices render as gold, silver, copper. Charts use Chart.js through vue-chartjs. (Call)

### Configuration (`.env.example`)

Bent decided: everything from the flow he found goes into `.env`.

```
POSTGRES_USER=rauction
POSTGRES_PASSWORD=<set-me>
POSTGRES_DB=rauction
DATABASE_URL=postgres://rauction:<set-me>@postgres:5432/rauction

BNET_CLIENT_ID=<your-client-id>
BNET_CLIENT_SECRET=<your-client-secret>
BNET_OAUTH_URL=https://oauth.battle.net/token
BNET_API_URL=https://eu.api.blizzard.com
BNET_REGION=eu
BNET_NAMESPACE_DYNAMIC=dynamic-forever-eu
BNET_NAMESPACE_STATIC=static-forever-eu
BNET_LOCALE=en_GB
BNET_RULESET_ID=1                        # 1 PvP, 2 Normal, 3 Roleplay, 15 Roleplay PvP

SCAN_INTERVAL_SECONDS=600                # check pace outside the hot window
SCAN_EXPECTED_PERIOD_SECONDS=3600        # how often Blizzard publishes
SCAN_WINDOW_SECONDS=600                  # hot window: this long before and after the expected time
SCAN_RETRY_SECONDS=60                    # check pace inside the hot window
ITEM_LOOKUPS_PER_SECOND=10
RETENTION_ITEM_STATS_DAYS=30
RETENTION_ENDED_LISTINGS_DAYS=30
RETENTION_SCANS_DAYS=90

DEALS_WINDOW_DAYS=14
DEALS_MIN_DAYS=5
DEALS_MIN_SOLD_PER_DAY=20
DEALS_MIN_DISCOUNT_BPS=2500
DEALS_MAX_SHARE_BPS=2000
AH_CUT_BPS=500

API_BIND=0.0.0.0:8080
HTTP_PORT=8080
```

### Docker and compose

- `.docker/api.Dockerfile`, `scanner.Dockerfile`, `migrator.Dockerfile`, `fe/Dockerfile` (nginx
  serving the built frontend and proxying `/api` to the api container).
- `compose.yaml` services: `postgres` (18-alpine, named volume), `migrator` (runs once), `scanner`,
  `api`, `fe`, plus tooling services for node and tests as in `my-family`.
- On the server: clone, fill `.env`, `docker compose up -d --build`. No image registry in v1.
  (Call)

### Tests

- `domain`: unit tests for sold inference (sold, unknown, partial quantity, long gap), per-item
  statistics, deal scoring including the skip rules and integer rounding.
- `blizzard`: tests against a local mock HTTP server with recorded, trimmed fixtures for the
  route shape Forever uses: token refresh, not-modified, malformed payload, rate-limit response.
- `persistence`: integration tests against Postgres inside the compose network.
- `scanner`: one end-to-end test with a fake `AuctionSource` and a pinned clock running two scans
  and checking listings, statistics and daily rows.
- `api`: handler tests per endpoint, including bad parameters and unknown market.
- `fe`: vitest for stores, the price formatter and the pages with a mocked client.
- `arch-tests`: crate boundaries, SQL location, file size, workflow timeouts.

### CI (`.github/workflows/ci.yml`)

Same gate structure as `my-family`, trimmed: conventional commits and branch name, file size,
arch-tests, clippy (pedantic and nursery denied), fmt, cargo-deny, cargo-machete, migrations plus
workspace tests against a Postgres service, OpenAPI drift, frontend format, lint, typecheck, test
and build, infrastructure validation (yamllint, actionlint, hadolint, `docker compose config`).
Every job has `timeout-minutes`. No coverage gate, release-please or image publishing in v1.
(Call)

### Repo files

`CLAUDE.md` at the root (what the project is, how to run things, gates, code rules) plus skills
under `.claude/skills/`: `project-concepts`, `rust-foundations`, one per crate group, and
`frontend-workflow`. Also `README.md`, `.gitignore`, `.dockerignore`, `.editorconfig`,
`rust-toolchain.toml`, `rustfmt.toml`, `clippy.toml`, `deny.toml`, `.githooks/` (commit-msg,
pre-push), `.rusty_dev_tool/` with the `rdt` commands, and `scripts/` documented in the README.

## Left to the builder

- Exact SQL schema, indexes and whether `item_stats` needs partitioning.
- How the median is computed (in SQL or in Rust) as long as it is tested.
- What distinguishes auction houses that share a name, and a readable label for each.
- Whether `listings` and `item_stats` need partitioning at about 1.5 million active listings.
- Visual design of the pages within Vuetify defaults.
