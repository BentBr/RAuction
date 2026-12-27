# RAuction

[![CI](https://github.com/BentBr/RAuction/actions/workflows/ci.yml/badge.svg)](https://github.com/BentBr/RAuction/actions/workflows/ci.yml)
[![Release Please](https://github.com/BentBr/RAuction/actions/workflows/release-please.yml/badge.svg)](https://github.com/BentBr/RAuction/actions/workflows/release-please.yml)
[![Latest release](https://img.shields.io/github/v/release/BentBr/RAuction?display_name=tag&sort=semver&label=release)](https://github.com/BentBr/RAuction/releases/latest)
[![License: BUSL-1.1](https://img.shields.io/badge/license-BUSL--1.1-blue.svg)](LICENSE)
[![Rust nightly](https://img.shields.io/badge/rust-nightly-orange.svg)](rust-toolchain.toml)
[![BE coverage](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/BentBr/RAuction/gh-pages/coverage.json)](https://github.com/BentBr/RAuction/actions/workflows/ci.yml)
[![FE coverage](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/BentBr/RAuction/gh-pages/coverage-fe.json)](https://github.com/BentBr/RAuction/actions/workflows/ci.yml)

Live: https://rauction.slothlike.eu

Auction house scanner for WoW Forever: a Rust backend (scanner, API) with a Vue frontend. It scans
the auction houses of one region through Blizzard's Game Data API, keeps price and volume history, and
suggests buys. Blizzard lists fifteen numbered houses that are really five game rulesets with an Alliance,
a Horde and a neutral (Blackwater) house each; users pick a ruleset and compare the three factions side by
side.

**License:** [BUSL-1.1](./LICENSE) · **Plain-English:** [LICENSING.md](./LICENSING.md)

## Quick start

1. Copy `.env.example` to `.env` and fill in the placeholders (see Configuration). `.env` is
   git-ignored; never commit it.
2. `docker compose up -d postgres` starts the database; `docker compose up -d --build scanner api`
   starts the scanner and the API (after the migrator).
3. `docker compose up -d --build fe` builds the frontend and serves it at `http://rauction.docker`
   (needs the local routing below) and at `http://127.0.0.1:${HTTP_PORT:-8080}`.
4. `./scripts/install-hooks.sh` enables the git hooks (commit message check, pre-push gate).

Everything runs in Docker. Do not install Rust, Node or a database to run project code.

## Local routing

Every compose service joins the `rauction` network under the alias `<service>.rauction.docker`
(`rauction.docker` for the frontend, `postgres.rauction.docker`, `migrator.rauction.docker`,
`scanner.rauction.docker`, `api.rauction.docker`, `rust.rauction.docker`, `node.rauction.docker`). Containers reach each other by these names, and the derived `DATABASE_URL`
uses `postgres.rauction.docker`. A service with an HTTP port also sets `VIRTUAL_HOST` and
`VIRTUAL_PORT`, so the browser reaches it as `http://<name>.docker` without a published port.

How it works: the [dinghy-http-proxy](https://github.com/codekitchen/dinghy-http-proxy) container
watches the Docker socket, joins the networks of containers that set `VIRTUAL_HOST` and proxies port 80
to them by hostname. It also runs a small DNS server on UDP port 19322 that answers every `*.docker`
name with `127.0.0.1`. macOS sends `.docker` lookups there because of the `/etc/resolver/docker` file.

One-time setup on the host (macOS), once per machine:

```bash
# The proxy and DNS container (restarts with Docker)
docker run -d --restart=always \
   -v /var/run/docker.sock:/tmp/docker.sock:ro \
   -v ~/.dinghy/certs:/etc/nginx/certs \
   -p 80:80 -p 443:443 -p 19322:19322/udp \
   -e CONTAINER_NAME=http-proxy \
   --name http-proxy \
   codekitchen/dinghy-http-proxy

# Send *.docker lookups to it
sudo mkdir -pv /etc/resolver
sudo bash -c 'echo "nameserver 127.0.0.1" > /etc/resolver/docker'
sudo bash -c 'echo "port 19322" >> /etc/resolver/docker'
```

Reserved hostnames:

| Hostname | Service |
| --- | --- |
| `rauction.docker` | Frontend (`http://rauction.docker`): nginx serves the app and proxies `/api/` to the API |
| `api.rauction.docker` | API (`/api/v1`), Swagger UI under `/api/docs`, OpenAPI JSON under `/api/openapi.json` |
| `postgres.rauction.docker` | Postgres (network alias only, no HTTP) |
| `migrator.rauction.docker`, `scanner.rauction.docker`, `rust.rauction.docker`, `node.rauction.docker` | Network aliases only, no HTTP |

The frontend and the API names are reserved for those services. Services without an HTTP port are
reachable by their network alias only, inside the compose network.

When a name does not resolve, check in this order:

1. `docker ps --filter name=http-proxy`: the proxy container is running (`docker start http-proxy`).
2. `cat /etc/resolver/docker` shows `nameserver 127.0.0.1` and `port 19322`.
3. `dscacheutil -q host -a name rauction.docker` answers `127.0.0.1` (macOS caches DNS; `sudo killall -HUP mDNSResponder` clears it).
4. The service is up (`docker compose ps`) and sets `VIRTUAL_HOST` and `VIRTUAL_PORT`.
5. Port 80 on the host is free: another web server on it hides the proxy.

Inside the compose network the aliases need none of this. CI uses a Postgres service container and does
not depend on the proxy.

## Production

The running installation at https://rauction.slothlike.eu is deployed from `compose.prod.yaml`.

`compose.prod.yaml` runs the published images (`ghcr.io/bentbr/rauction-migrator` and
`ghcr.io/bentbr/rauction-scanner`, `ghcr.io/bentbr/rauction-api` and `ghcr.io/bentbr/rauction-fe`)
next to Postgres. It is independent of `compose.yaml`: no builds, no tooling services. The only
published port is the frontend, on `${HTTP_BIND:-127.0.0.1}:${HTTP_PORT:-8080}` (put a TLS-terminating
reverse proxy in front of it, or set `HTTP_BIND=0.0.0.0`; the proxy must forward the client's `Accept-Encoding`,
because zstd or gzip is picked by it). The `api` service is not published: the
`fe` service (nginx) proxies `/api/` to it as `api:8080` on the compose network, and it
gets only the non-secret settings (never the Blizzard credentials). Put a `.env` next to it (see Configuration; at least
`POSTGRES_PASSWORD`, `BNET_CLIENT_ID`, `BNET_CLIENT_SECRET`) and keep it out of git.

GHCR packages are private by default, so the first pull on a server needs `docker login ghcr.io` with
a token the operator provides (a personal access token with `read:packages`; never store it in the
repository). The `latest` tag exists only after the first release has published the images; before
that, pin a version that exists.

```bash
# Pull the images and start the stack (the migrator runs first, then the scanner and the API)
docker compose -f compose.prod.yaml pull
docker compose -f compose.prod.yaml up -d

# Pin a version (default: latest)
RAUCTION_VERSION=0.1.0 docker compose -f compose.prod.yaml up -d
# or set RAUCTION_VERSION=0.1.0 in .env

# Logs and status
docker compose -f compose.prod.yaml ps
docker compose -f compose.prod.yaml logs -f scanner

# Update: pull the new images and recreate the changed services
docker compose -f compose.prod.yaml pull
docker compose -f compose.prod.yaml up -d
```

Every service logs through Docker's `json-file` driver rotated at 10 MB and 3 files, and Postgres gets 256 MB of `/dev/shm` (`shm_size`, `POSTGRES_SHM_SIZE`: only the dynamic shared memory of parallel queries lives there, shared buffers do not) and settings sized for a small host (the `POSTGRES_*` rows under "Configuration"). Postgres data lives in the `pgdata` volume and survives updates. `docker compose -f compose.prod.yaml
stop scanner` lets the current house finish before it exits. Check the file with
`POSTGRES_PASSWORD=x BNET_CLIENT_ID=x BNET_CLIENT_SECRET=x docker compose -f compose.prod.yaml config -q`
(dummy values; CI runs the same check).

Memory of Postgres with the production defaults, worst case: 384 MB shared buffers, 3 autovacuum
workers × 64 MB = 192 MB, 128 MB for one manual `VACUUM`, index build or migration, the scanner's
snapshot write with 64 MB `work_mem` per sort or hash step (a few steps per statement, a hash up to
twice that: about 256 MB), the API's 10 connections at 4 MB per sort or hash step (about 160 MB) and
roughly 10 MB per connection of overhead (about 200 MB for 20 connections): about 1.3 GB if all of
it happened at once, usually well under 1 GB. `effective_cache_size` (1 GB) is a planner hint, not an
allocation. Lower `POSTGRES_SHARED_BUFFERS` and `POSTGRES_AUTOVACUUM_WORK_MEM` first on a host with
less to spare.

### Upgrading to the suffix variant key

The release that makes a variant one item and suffix (migration 0021, see "Variants" under API)
rewrites the stored variant keys once and adds check constraints that refuse the old key form. Stop
the scanner and the API before the new version comes up:

```bash
docker compose -f compose.prod.yaml stop scanner api
docker compose -f compose.prod.yaml pull
docker compose -f compose.prod.yaml up -d
```

Why the scanner: the migration runs in one transaction and rewrites rows of `listings`,
`sales_est`, `item_stats` and `item_daily`. A scanner of the older version that keeps running would
wait on those rows' locks, and the listings and statistics it commits in the meantime carry keys
in the old form that the rewrite has already passed. The check constraints added at the end then
find those keys and the whole migration fails and rolls back; once the migration has committed, the
constraints refuse its snapshots instead. Why the API: the old API image takes a variant key as
plain text, so after the commit a key in the old form (an open page, a bookmark) would select
nothing instead of being read as the new key, and its reads wait on the constraints' locks at the
end (its statement timeout answers 503 meanwhile). `up -d` replaces it with the new image, which
starts only after the migrator succeeded (`depends_on`).

Locks: the updates and deletes take row locks only, so reads go on and see the data as it was
before the migration until it commits. The four `ADD CONSTRAINT` statements at the end take an
exclusive lock on their table that lasts until the commit, a few seconds (6 s with the analyse in
the measurement below), during which reads of those tables wait. With the scanner and the API
stopped the site shows no data for the whole run, so the downtime is the duration.

Duration: it grows with the rows of `item_stats`, `listings` and `item_daily`. Read the three
before the upgrade (planner estimates, instant):

```bash
docker compose -f compose.prod.yaml exec postgres sh -c 'psql -U "$POSTGRES_USER" -d "$POSTGRES_DB" -c "SELECT relname, reltuples::bigint FROM pg_class WHERE relname IN ('"'"'item_stats'"'"', '"'"'listings'"'"', '"'"'item_daily'"'"')"'
```

Measured with Postgres limited to one CPU and 512 MB, on a copy of real old-form scanner data
expanded to 7.5 million listings, 6.6 million statistics rows (24 hourly scans), 1.1 million daily
rows and 0.7 million sales: 321 s in total. Listings took 68 s (about 9 s per million listings),
statistics 167 s (about 25 s per million statistics rows). The statements that read `item_daily`
took 76 s (finding the keys to merge 4 s, choosing the days to rebuild 3 s, the merge 58 s, the
rebuild 11 s): about 70 s per million daily rows, since every one of them reads the whole table,
which keeps up to `RETENTION_ITEM_DAILY_DAYS` (400) days. Sales, the constraints and the analyse took
the remaining 10 s. Estimate: 25 s × million statistics rows + 9 s × million listings + 70 s ×
million daily rows + 10 s. Production keeps up to `RETENTION_ITEM_STATS_DAYS` (8) days of hourly
scans, which can be several times the measured statistics rows: 20 million statistics rows, 7
million listings and 3 million daily rows come to about 500 + 63 + 210 + 10 s, roughly 13 minutes.

Disk: the rewritten rows are new row versions, so the tables grow by about a third until
autovacuum reuses the space (3.1 GB grew by 0.95 GB in the measurement); the sorts spill temporary
files (0.6 GB there, growing with the statistics rows); and the migration writes WAL (5 GB there),
which checkpoints recycle, so `pg_wal` stays near `max_wal_size` (2 GB by default in
`compose.prod.yaml`). Rule: have free space of at least the database size plus `max_wal_size`
before you start; check it with
`docker compose -f compose.prod.yaml exec postgres df -h /var/lib/postgresql`.

Interrupted: the migration runs in one transaction, so a stop, a crash or an error rolls it back as
a whole and the database stays in the old form (the space of the rolled-back row versions is reused
by autovacuum). The scanner and the API start only after the migrator succeeded, so they stay down.
The migrator does not restart by itself (`restart: "no"`); run
`docker compose -f compose.prod.yaml up -d` again, which repeats the whole migration safely.

### Disk usage

The database is the only thing that grows. `item_daily` keeps growing up to `RETENTION_ITEM_DAILY_DAYS`
(400 days by default): one row per item, variant, house and day, so in the long run it is likely the
largest table. `item_stats` and the sales estimates (`sales_est`) are bounded by
`RETENTION_ITEM_STATS_DAYS` (8 days), except that the newest successful scan of each house and kind keeps its
statistics however old it is, because the item lists read the current prices from it. `listings` holds every
active auction plus the ended ones kept for `RETENTION_ENDED_LISTINGS_DAYS`, and `scans` is kept for
`RETENTION_SCANS_DAYS`. The scanner prunes once per UTC day in bounded batches, so a freshly lowered window frees
rows over the next days, and Postgres reuses that space without handing it back to the disk. Check the
table sizes after the first days and again after the first prune:

```bash
docker compose -f compose.prod.yaml exec postgres sh -c 'psql -U "$POSTGRES_USER" -d "$POSTGRES_DB" -c "\dt+"'
```

`RETENTION_ENDED_LISTINGS_DAYS` is the lever that costs no history: nothing shown reads an ended listing.
A window lowered on a running installation frees rows inside the table; `VACUUM FULL listings` hands the
space back to the disk and locks the table while it runs.

## Configuration

Secrets live in a local, git-ignored `.env`, which compose hands to containers via
`env_file: .env`. Never commit it. Variables without a default are required.

| Variable | Default | Meaning |
| --- | --- | --- |
| `POSTGRES_USER` | `rauction` | Postgres user |
| `POSTGRES_PASSWORD` | none (required) | Postgres password (secret). Must be URL-safe (letters, digits, `-`, `_`) because compose embeds it in `DATABASE_URL` |
| `POSTGRES_DB` | `rauction` | Postgres database name |
| `POSTGRES_HOST_PORT` | `5433` | Host loopback port for Postgres |
| `DATABASE_URL` | derived by compose | Built from the `POSTGRES_*` variables for every container (it overrides any value in `.env`), so it need not be set |
| `BNET_CLIENT_ID` | none (required) | Battle.net API client id |
| `BNET_CLIENT_SECRET` | none (required) | Battle.net API client secret (secret) |
| `BNET_OAUTH_URL` | `https://oauth.battle.net/token` | OAuth token endpoint |
| `BNET_API_URL` | `https://eu.api.blizzard.com` | Game data API base URL |
| `BNET_REGION` | `eu` | Region |
| `BNET_NAMESPACE_DYNAMIC` | `dynamic-forever-eu` | Dynamic namespace (auctions) |
| `BNET_NAMESPACE_STATIC` | `static-forever-eu` | Static namespace (items) |
| `BNET_NAMESPACE_ITEM_FALLBACK` | `static-classic1x-eu` | Static namespace asked for an item the main one has no record of (empty disables) |
| `BNET_LOCALE` | `en_GB` | Locale for item names |
| `BNET_RULESET_ID` | `1` | The ruleset ID in Blizzard's route path (`/data/wow/ruleset/{id}/auctions/`) and nothing else. Blizzard ignores it: every ruleset lists the same fifteen houses and returns identical auctions through each. Which ruleset a house belongs to is `BNET_HOUSE_SETS` |
| `BNET_HOUSE_SETS` | `pvp:110,113,116;normal:111,114,117;roleplay:119,120,121;roleplay-pvp:123,124,125;hardcore:112,115,118` | The auction houses to scan, as `key:alliance,horde,neutral` entries separated by `;`. Blizzard lists fifteen numbered houses that are really five game rulesets with one Alliance, one Horde and one neutral (Blackwater) house each, and does not say which set is which ruleset. Keys are lowercase `[a-z0-9-]+` and unique, each set has exactly three positive house IDs, and no ID appears twice. Shown as `PvP`, `Normal`, `Roleplay`, `Roleplay PvP`, `Hardcore`; any other key as given. A house Blizzard lists that no set names is not scanned. `110,113,116` is PvP and `111,114,117` is Normal (both confirmed in game); `112,115,118` is Hardcore as provided by the owner (Blizzard has published no data for these houses yet; they are scanned cheaply and appear by themselves once they hold listings); `119,120,121` and `123,124,125` are the two roleplay rulesets and which is which is assumed, not confirmed. To check a mapping, compare a price in game with the per-faction numbers the API shows for that ruleset |
| `SCAN_INTERVAL_SECONDS` | `600` | Seconds between checks of an endpoint outside the hot window (above 0). The API reads it too: its health endpoint calls the scanner dead when no market was checked for twice this long |
| `SCAN_EXPECTED_PERIOD_SECONDS` | `3600` | Expected seconds between two publications of one endpoint (above 0); the API adds it to the last publication for `next_expected_at` |
| `SCAN_WINDOW_SECONDS` | `600` | Half-width of the hot window around the expected publication (above 0, below the period) |
| `SCAN_RETRY_SECONDS` | `60` | Seconds between checks inside the hot window (above 0, at most `SCAN_INTERVAL_SECONDS`) |
| `ITEM_LOOKUPS_PER_SECOND` | `10` | Items looked up per second (1 to 1000). Counts items, not requests: an item the main namespace does not know costs a second request in the fallback namespace |
| `ITEM_FALLBACK_RECHECK_DAYS` | `30` | Days after which an item named through the fallback namespace is looked up again (above 0) |
| `ITEM_TOOLTIP_RECHECK_DAYS` | `90` | Days after which a tooltip that came from the main (Forever) namespace is fetched again (above 0). A tooltip from the Classic fallback is fetched again after `ITEM_FALLBACK_RECHECK_DAYS`, an item without one after the 7 day retry period |
| `RETENTION_ITEM_STATS_DAYS` | `8` | Days to keep per-item statistics and estimated sales (at least 8, because the week history reads the 7 days before today plus today; at most `RETENTION_SCANS_DAYS`) |
| `RETENTION_ENDED_LISTINGS_DAYS` | `3` | Days to keep ended listings (above 0). Prices, sold figures and deals never read them; they are kept so that an auction that shows up again takes back its estimated sale, which can only happen while the auction still runs. Ended listings are most of the `listings` table (about 5 million rows a day on a region with 15 houses), so a long window costs gigabytes |
| `RETENTION_SCANS_DAYS` | `90` | Days to keep scan records (above 0, at least `RETENTION_ITEM_STATS_DAYS`; a scan past this window loses its remaining statistics and sales in bounded batches before the scan row is deleted) |
| `RETENTION_ITEM_DAILY_DAYS` | `400` | Days to keep the daily per-item summaries behind the all-time charts and the deal windows (at least 31, because deal windows reach 30 days). The `all` history range reaches back no further than this |
| `DEALS_WINDOW_DAYS` | `14` | Days of history used to score deals (1 to 30) |
| `DEALS_MIN_DAYS` | `5` | Minimum days with data before an item is scored (1 to 30, at most `DEALS_WINDOW_DAYS`) |
| `DEALS_MIN_SOLD_PER_DAY` | `20` | Minimum estimated sales per day |
| `DEALS_MIN_DISCOUNT_BPS` | `2500` | Minimum discount in basis points (max 10000), measured against the usual price after the auction house cut |
| `DEALS_MAX_SHARE_BPS` | `2000` | Maximum share of daily volume a buy may take, basis points (max 10000) |
| `AH_CUT_BPS` | `500` | Auction house cut in basis points (max 10000) for Alliance and Horde houses, and for a market without a faction: the share of the sale price the house keeps on a sale, rounded down to the copper. 5 % is measured from player data, not published by Blizzard |
| `AH_CUT_NEUTRAL_BPS` | `1500` | Auction house cut in basis points (max 10000) for the neutral (Blackwater) houses (measured: 15 %) |
| `AH_DEPOSIT_BPS` | `2000` | Auction house deposit rate in basis points (0 to 30000) for Alliance and Horde houses, and for a market without a faction: the share of the vendor value of a posting (vendor sell price times quantity) paid when posting, rounded down, at least 1 copper; returned when the auction sells, lost when it expires or is cancelled. Measured from player data: 5 % for a 2 hour, 20 % for an 8 hour and 60 % for a 24 hour auction; the default is the 8 hour auction |
| `AH_DEPOSIT_NEUTRAL_BPS` | `10000` | Auction house deposit rate in basis points (0 to 30000) for the neutral (Blackwater) houses. Measured: 25 %, 100 % and 300 % for 2, 8 and 24 hours; the default is the 8 hour auction |
| `API_BIND` | `0.0.0.0:8080` | API listen address |
| `API_CORS_ORIGINS` | empty | Comma separated browser origins allowed to call the API from another origin; empty allows none, which is right locally and in production because the frontend is served from the same origin and nginx proxies `/api`. Entries must look like `http://host[:port]` |
| `API_DB_STATEMENT_TIMEOUT_MS` | `5000` | Milliseconds after which the database cancels a statement of the API (1 to 600000), so a slow query cannot hold a connection indefinitely; the request answers 503 |
| `RUST_LOG` | `info,sqlx::query=error` | Log filter of the API and of the scanner (compose passes it to the API; the scanner reads it from `.env`) |
| `HTTP_PORT` | `8080` | Published HTTP port |
| `FE_PNPM_STORE` | named volume `fe-pnpm` | Absolute host directory the compose `node` tooling service mounts as its pnpm store and corepack home instead of the named volume; CI sets it to a directory it caches. Leave it unset locally |
| `HTTP_BIND` | `127.0.0.1` | Address the production frontend port is bound to (`compose.prod.yaml` only); `0.0.0.0` opens it to the network, the default suits a reverse proxy on the same host |
| `RAUCTION_VERSION` | `latest` | Image tag of the published images (`compose.prod.yaml` only), for example `0.1.0` |
| `POSTGRES_SHARED_BUFFERS` | `384MB` | Postgres `shared_buffers` (`compose.prod.yaml` only). The production defaults below suit a host with about 1.5 GB of memory to spare |
| `POSTGRES_SHM_SIZE` | `256mb` | Size of `/dev/shm` in the Postgres container (`compose.prod.yaml` only). It bounds only the dynamic shared memory of parallel queries (a parallel sort or hash that does not fit fails); on Linux `shared_buffers` is not kept there |
| `POSTGRES_EFFECTIVE_CACHE_SIZE` | `1GB` | Postgres `effective_cache_size` (`compose.prod.yaml` only): the memory the planner may assume for caching |
| `POSTGRES_MAINTENANCE_WORK_MEM` | `128MB` | Postgres `maintenance_work_mem` (`compose.prod.yaml` only): vacuum and index builds |
| `POSTGRES_AUTOVACUUM_WORK_MEM` | `64MB` | Postgres `autovacuum_work_mem` (`compose.prod.yaml` only): memory of each autovacuum worker (3 by default) |
| `POSTGRES_WAL_COMPRESSION` | `on` | Postgres `wal_compression` (`compose.prod.yaml` only) |
| `POSTGRES_MAX_WAL_SIZE` | `2GB` | Postgres `max_wal_size` (`compose.prod.yaml` only): a full scan round fits between two checkpoints |
| `POSTGRES_CHECKPOINT_TIMEOUT` | `15min` | Postgres `checkpoint_timeout` (`compose.prod.yaml` only) |
| `POSTGRES_CHECKPOINT_COMPLETION_TARGET` | `0.9` | Postgres `checkpoint_completion_target` (`compose.prod.yaml` only) |

## Scanner

`docker compose up -d --build scanner` runs the migrator, then the scanner service (restarts unless
stopped). It needs the `BNET_*` credentials in `.env`; it publishes no port. What it does:

- Scans every auction house named in `BNET_HOUSE_SETS` (all rulesets of the region), item and commodity
  auctions separately. A house of Blizzard's index that no set names is not scanned and is logged once at
  start; a configured house the index lacks is logged as a warning and skipped. At start and on every
  refresh of the house index each configured market gets its ruleset and faction (a house removed from
  the configuration loses them). Blizzard publishes each about
  once an hour, so the scanner checks every `SCAN_INTERVAL_SECONDS` until shortly before the
  expected publication, then every `SCAN_RETRY_SECONDS` inside the window of `SCAN_WINDOW_SECONDS`
  around it. A check that finds nothing new is a cheap
  `If-Modified-Since` request. A house that has never held a listing (Hardcore, until Blizzard publishes it)
  answers 404 or an empty snapshot: a 404 before any snapshot is stored is not a failure (only the checked
  time moves, no scan row, next check after `SCAN_INTERVAL_SECONDS`), and an empty first snapshot is stored
  as an ordinary scan, so nothing failed or rejected piles up and the first populated snapshot is stored
  normally. The ruleset stays out of the frontend's picker while all its houses are empty.
- Checks the due houses one after another in the order of `BNET_HOUSE_SETS` (first set first, and within a
  set alliance, horde, neutral), so the ruleset that matters most goes first; the items and then the
  commodities of a house are checked together. A round takes the endpoints that are due when it starts and
  checks all of them before the next round looks again, so a house that publishes during a long round waits
  at most until that round ends, wherever it stands in the order.
- Stores a snapshot in one transaction and writes only what changed: a listing with the same quantity, unit
  price, bid, time left and variant as stored is not written at all, a changed or returning one is updated,
  a new one inserted, a missing one ended. Each stored snapshot logs one info line `stored snapshot` with the
  house, the kind, the number of distinct `listings` (a repeated auction ID counts once; `received_listings`
  appears only when the source sent repeats), how many were `inserted`, `updated`, `unchanged` and `closed`
  (`sold_est` plus `unknown`) and `elapsed_ms`; `RUST_LOG=rauction_scanner=debug` adds the time of each step
  (`stored snapshot, time per step`). The write runs with a larger `work_mem` (64 MB, for that transaction
  only) and commits synchronously: the scanner remembers the newest stored publication of each endpoint in
  memory and asks for newer ones only, so a commit lost in a crash of Postgres would never be fetched again.
- Syncs the item catalogue at start and then daily, in its own task. The item classes and the search pages
  need no listings and run at once; the passes on listed items (the lookups below, tooltips and icons) wait
  for the first scan round to store its listings, at most 30 minutes (a failing or very slow first round does
  not hold them back), then run; when listings are already stored (a restart) they run at once. A sync that
  finds no listing at all repeats only these passes after 10 minutes instead of waiting a day, and a failed
  search does not keep them from running (it is retried after an hour). On a fresh database, names of items the search missed, tooltips and icons therefore appear
  roughly one scan round plus the lookup time after the start (the lookups run at
  `ITEM_LOOKUPS_PER_SECOND`; the first fill of a large catalogue takes tens of minutes) and are not delayed
  to the next day. The sync: item search pages, a lookup of
  every item without a row that was listed in the last 8 days and the search misses (the main static
  namespace first, then `BNET_NAMESPACE_ITEM_FALLBACK`; an item no source knows becomes an empty placeholder,
  outside every real category, that is asked for again after 7 days whether it is still listed or not), a
  re-check of fallback names, and icons for items without one that are listed or were seen in those 8 days
  (not for the rest of the catalogue).
  Each stored item records where its name came from (`items.name_source`, `catalogue` or `fallback`)
  and when it was last checked. Items named by the fallback are looked up again after
  `ITEM_FALLBACK_RECHECK_DAYS`, oldest first, the main namespace first: a main hit switches the item to
  Forever's name, a fallback hit updates the name, and a miss in both keeps the stored name and only
  moves the check time. The search pass always stores `catalogue`, so an item Forever starts listing
  takes Forever's name. Switching the fallback off (empty `BNET_NAMESPACE_ITEM_FALLBACK`) does not
  remove names already stored. The source was not recorded before this existed, so items stored
  earlier count as `catalogue` and are never re-checked; to give them a correct source, clear
  `items` and let the next catalogue sync refill it.
- Fetches item tooltips in the catalogue sync, after the name passes and before icons, at the same
  lookup rate: for named items that are listed (or were seen in the last 8 days) and have none, whose last
  lookup found nothing 7 days ago, whose Classic tooltip is older than `ITEM_FALLBACK_RECHECK_DAYS`, whose
  Forever tooltip is older than `ITEM_TOOLTIP_RECHECK_DAYS`, or whose stored shape is outdated (see "Item
  tooltips"). A name lookup stores the tooltip of the document it fetched, so that item costs no second
  request; an item no namespace knows (a placeholder) gets a recorded miss from the same lookup. A re-check
  never downgrades on one bad answer: when it finds nothing, or only a Classic tooltip for an item with a
  Forever one, the stored tooltip stays. The worse result is remembered with the time it was first seen and
  replaces the stored tooltip only when the same result is seen again at least the 7 day retry period after
  that first sighting, whichever pass sees it (the re-check of the name or the tooltip pass); a different worse
  result starts the wait over, so results that alternate never replace the stored tooltip. A failed request
  stores nothing; the item is recorded as failed (table `lookup_failures`, per pass) and the next candidate
  list asks never-tried items first, then the oldest failure, the most recently failed last, so a few items
  that always fail cannot keep the ones behind them from being served (the daily prune removes failures older
  than the 8 day discovery window; no foreign key, because the name pass also fails on items without a
  catalogue row). The tooltip, name and icon passes end for the sync after 5 failed requests in a row that say
  the service is unavailable or throttling (connection or timeout errors, HTTP 408, 429 and 5xx). An error of
  one item (a body that does not decode, another 4xx) leaves that count unchanged and has its own limit: after
  100 such errors in a row the pass ends for the sync with a log line (a changed response format or a
  blanket refusal must not walk through every candidate); "not found" and any answer reset both counts. One `item tooltip pass finished` log line gives `looked_up`,
  `stored`, `missed`, `failed` and `stopped_by_failures`.
- Prunes old rows (`RETENTION_*`) once per UTC day in its own task, in bounded batches with pauses, after the first scan round; it never delays a scan.
- `docker compose stop scanner` (SIGTERM) finishes the house in progress and exits 0.
- Logs go to `docker compose logs scanner`. Inside the hot window every endpoint has its own retry time, so
  scan rounds fire every few seconds: a round that stored, failed or rejected something is an info
  `scan round` line with the counts and the next check time; quiet rounds are debug lines (set `RUST_LOG=debug`
  to see them) and one info line at most every 10 minutes sums them up ("N checks since the last summary, all
  unchanged", the age of the oldest stored publication among the houses so a house that stays stale for hours stands out, and the next expected publication; it is never sent for zero checks). The first round after a start is always an info line, also when nothing changed. The catalogue passes (search, names, re-checks, tooltips,
  icons) log a start line, a progress line every 1,000 items or 60 seconds, and a summary line when the sync
  ends. They never contain the client secret, the token or the database URL.

## API

`docker compose up -d --build api` runs the read-only HTTP API (after the migrator). Locally it is
`http://api.rauction.docker` (Swagger UI under `/api/docs`, the OpenAPI JSON under
`/api/openapi.json`); inside the compose network `http://api:8080`. It checks the installation
(`BNET_REGION`) against the database at start and refuses to run on a mismatch.
Only `GET` is served. The image carries no curl: `docker compose exec api rauction-api --get
/api/v1/markets` asks the running API and prints the body.

All routes are under `/api/v1`. Prices are integer copper, timestamps RFC 3339 in UTC, and every sold
figure is an estimate. A success body is `{ "data": ..., "meta"?: { "page", "size", "total" } }`; every
list is paged (`page` from 1, `size` 1 to 100, default 50). An error body is
`{ "error": { "code", "message", "param"? } }` with `code` one of `invalid_parameter` (400, `param` names
the value), `not_found` (404), `unavailable` (503: the database cannot be reached, or did not answer in time because a statement ran past
`API_DB_STATEMENT_TIMEOUT_MS`) or `internal` (500, no internal text).

| Route | Returns |
| --- | --- |
| `/health` | Always 200 while the API process is up (so the container healthcheck means "the API runs"): `{ status: "ok" \| "degraded", version, db_ok, db_latency_us, server_duration_us, scanner_ok, last_check_age_seconds, last_scan_age_seconds, request_id }`. Durations are integer microseconds measured in the API (`db_latency_us` is the round trip of a probe query, `server_duration_us` the whole handler). The scanner counts as alive (`scanner_ok`) when some market was successfully checked (found unchanged or stored; a failed check does not count, so during a Blizzard outage the age grows although the scanner runs) less than twice `SCAN_INTERVAL_SECONDS` ago; the ages are the seconds since the newest successful check of any market and since the newest successful scan, both `null` before there is data or when the database failed (then `scanner_ok` is false). `status` is `degraded` when `db_ok` or `scanner_ok` is false. The probe and the scanner-state read are each cut off after one second (a slow or unreachable database gives `db_ok` false, still 200); `db_ok` reflects the probe alone, so when only the scanner-state read fails `db_ok` stays true, the ages are `null` and the status is `degraded` |
| `/rulesets` | The configured game rulesets in configuration order, each `{ key, name, markets }` with its houses by faction (`alliance`, `horde`, `neutral`): `house_id`, `faction`, `name`, per kind (items, commodities) the listing count, `last_checked_at`, `last_modified_at` and `next_expected_at` (the last publication plus `SCAN_EXPECTED_PERIOD_SECONDS`, moved forward by whole periods while that lies in the past, the rule the scanner's schedule applies after an outage; null when nothing was published yet), and `empty`; and per ruleset `last_scan_at` (the newest successful check over its houses and kinds, a snapshot stored or found unchanged; null before the first) and `next_expected_at` (the earliest of its houses' next expected times; null when nothing was published yet) |
| `/rulesets/{key}/items` | One row per item with the three factions side by side: `alliance`, `horde` and `neutral` objects `{ house_id, min_price, quantity, estimated_sold_per_day }` (always present, `min_price` null when not listed there; the figures of that market's own item list), plus `lowest_price` and `spread` (highest minus lowest faction price in copper, null with fewer than two listing factions). Query as the market list, plus `sort` `price` (lowest), `price_alliance`, `price_horde`, `price_neutral`, `spread`, and `factions`, a comma-separated subset of `alliance`, `horde`, `neutral` (default all three; empty, unknown or repeated names are a 400). Only the selected factions count for `lowest_price`, `spread` (null unless two selected factions list the item), `listed_only`, the price filters and the `price`, `quantity`, `sold_per_day` and `spread` sorts; the three faction objects keep their real figures, and a sort on the price of a faction that is not selected is a 400. Each faction's figures come from that house's newest successful scan, however old it is; a house that was never scanned reads like "not listed" (null price, quantity 0), and `/rulesets` carries each house's `last_checked_at` and `last_modified_at` to tell the two apart |
| `/rulesets/{key}/items/{item_id}` | The item row and, per faction, its `variants` (each with its own price, quantity, estimated sold per day and `variant_label`) and `fees`, the auction house fees of selling one unit there at the faction's `min_price`: `{ cut_bps, cut, net_price, deposit_bps, deposit }`. `cut` is the house's share of the price rounded down and `net_price` what the seller receives (both `null` when the faction does not list the item); `deposit` is the deposit for posting one unit (the rate times the item's vendor price, at least 1 copper, also for an item vendors do not buy; `null` while no tooltip with the vendor price is stored). The rates are always present and come from `AH_CUT_*` and `AH_DEPOSIT_*` |
| `/rulesets/{key}/deals` | The suggested buys of the three markets merged and ranked, each with its `faction` and `house_id`; optional `faction` filter, thresholds and filters (also `item_id`) as the market deals, each house scored with its own cut; reuses the per-market cache. The response has a `settings` object next to `data` and `meta`: `{ applied, defaults }`, each with `min_discount_bps`, `min_sold_per_day`, `max_share_bps`, `window_days`, `min_days` (integers; the cut is not a request setting) and the filters `class`, `subclass`, `max_sold_per_day`, `price_min`, `price_max`, `max_cost` (`null` when not given and in `defaults`) |
| `/markets` | Per market: name, `ruleset` and `faction` (null for a house no configured set names), and for each kind (items, commodities) the listing count, `last_checked_at`, `last_modified_at` and `next_expected_at` (as in `/rulesets`), plus `empty` (no listings) |
| `/categories` | Item classes with their subclasses |
| `/items/{item_id}/tooltip` | The item (`name`, `quality`, `level`, `required_level`, `icon_url`, `class_id`, `subclass_id`) with its in-game style `tooltip` (see "Item tooltips"), its `source` (`forever` or `classic`) and `fetched_at`. 200 with `tooltip`, `source` and `fetched_at` null for a known item that has not been fetched yet (also one whose stored tooltip is of an outdated shape, which the next catalogue sync fetches again, or whose body does not decode, which is fetched again at its normal re-check); an item the sources have no tooltip for, a placeholder included, has `tooltip` and `source` null and the lookup time in `fetched_at`; 404 for an unknown item (a catalogue entry, a listing in any market or a daily row), 400 for a malformed ID. A 200 carries `Cache-Control: public, max-age=3600` |
| `/markets/{house_id}/items` | One row per item of one market (the ruleset item list compares the three factions); a row names its cheapest variant (`cheapest_variant`) and carries that variant's `cheapest_variant_label`. Query: `search`, `class`, `subclass`, `quality`, `level_min`, `level_max`, `price_min`, `price_max`, `listed_only` (default true), `sort` (`name`, `price`, `quantity`, `sold_per_day`), `desc`, `page`, `size` |
| `/markets/{house_id}/items/{item_id}` | The item (lowest price, quantity and estimated sold per day over all variants) and its `variants`; 404 for an unknown item |
| `/markets/{house_id}/items/{item_id}/listings` | Active listings, cheapest first. Query: `variant`, `page`, `size` |
| `/markets/{house_id}/items/{item_id}/history` | Price points, oldest first (not paged). Query: `variant`, `range` (`day` and `week`: one point per scan of the last 24 hours or 7 days; `all`: one point per UTC day for every stored day, so it reaches back `RETENTION_ITEM_DAILY_DAYS` at most; default `week`; any other value is 400) |
| `/markets/{house_id}/items/{item_id}/sales` | Estimated units sold as points `{ at, estimated_sold }`, oldest first (not paged). Query: `variant` and `range` as for the history, covering the same time. `day` and `week`: one point per scan in which the item and variant was listed or had an estimated sale (0 when listed and nothing sold; a scan in which it sold out has a point here and none in the history), with the same `at` as that scan's price point; `all`: one point per UTC day at midnight |
| `/markets/{house_id}/deals` | Suggested buys, most profitable first. `reference_price` is the usual price: the median, over the days of the window, of the day's median estimated sold unit price (weighted by the units sold; only what was estimated as sold counts, listed prices do not, and an item without an estimated sale in the window is not suggested). `suggested_price` is what to list the bought units for: the usual price, capped one copper below the cheapest listing of the item that stays. A listing counts as cheap when it is at or below the usual price after the market's auction house cut (`AH_CUT_NEUTRAL_BPS` for a neutral house, `AH_CUT_BPS` otherwise) minus `min_discount_bps`: the discount is measured against what a seller receives. `net_price` is the suggested price minus the cut of one unit (the cut is rounded down to the copper), `cut` what the house keeps of the whole quantity, `discount_bps` how far `buy_up_to` is below the usual price after the cut, and the expected profit is `quantity` times `net_price` minus the cost; a suggested price not above `buy_up_to` is no deal. `deposit` is what posting the whole quantity as one auction costs up front (`AH_DEPOSIT_NEUTRAL_BPS` or `AH_DEPOSIT_BPS` of the units' vendor value, at least 1 copper; `null` while the item's vendor price is not known); it comes back when the auction sells, so it is not subtracted from the profit. Query: `min_discount_bps`, `min_sold_per_day`, `max_share_bps`, `window_days` (1 to 30), `min_days`, `page`, `size`; thresholds not given come from `DEALS_*`. Optional filters, applied before ranking and paging (`meta.total` counts the filtered deals): `class` and `subclass` (only with `class`), `max_sold_per_day` (0 to 1000000, not below the minimum in effect), `price_min` and `price_max` (copper, bounds on `buy_up_to`), `max_cost` (copper, at least 1: the most one deal may cost; a larger deal keeps the cheapest units that fit and has `capped_by_cost`, a deal of which no unit fits is left out), `item_id` (at least 1: only the deals of that item, every variant; an empty list when it has none; not part of `settings`); `settings` as for the ruleset deals |
| `/markets/{house_id}/scans` | The scan log, newest first; `error` is a category (`source_unavailable`, `source_status`, `source_decode`, `source_auth`, `no_snapshot`, `storage`, `unknown`) or `null`, never the stored text |

An unknown `house_id` is 404, and so is a ruleset `key` no stored market names. The database decides which rulesets exist and which houses belong to them (`markets.ruleset` and `markets.faction`, written by the scanner from its `BNET_HOUSE_SETS`); the API's own `BNET_HOUSE_SETS` only gives the rulesets their display names and their order in `/rulesets` (configured keys first in configuration order, then the others by key, shown by their key). After an upgrade the ruleset routes are empty or 404 until the scanner has started and run once, because only then do the markets carry their ruleset and faction. An item is known in a market when it has a catalogue entry (placeholders
count) or any listing or daily row there; the detail, listings and history routes all answer 404 for an
item that is not known, and a known item without rows gives an empty result (the detail then has one
priceless variant). Every response carries an `X-Request-Id` header: the incoming header value when it is a valid UUID (kept in lowercase hyphenated form), otherwise a new UUID per request; the health body repeats it and every log line of the request carries it as `request_id`. A malformed or out of range value is 400 and names the parameter, never 500; `search`,
`quality` and `variant` take at most 200 characters without control characters (the first 100 characters
of a `search` are matched). An item row shows the lowest price of its cheapest variant,
but its quantity and its estimated sold per day span all variants; per-variant figures are in the
item's `variants`. Estimated sold per day is the units sold over the last 14 complete UTC days divided by the number of
those days on which the house has any data (so an item listed on 2 of 14 days is averaged over 14, not 2),
rounded down; it is 0 when the house has no complete day yet. An item without a catalogue name is called `Item #<id>`. Suggested buys take
a few hundred milliseconds to find on a large market, so the candidates are cached in memory per
market and the parameters of their query (window, minimum days, minimum sold, minimum discount, category) until the market's newest scan changes, the UTC date changes or 5 minutes pass; identical concurrent
requests share one computation. Scoring, the item, sold, price and cost filters and the ranking run per request.

Compression: the API encodes every answer itself, also errors, the health answer and the OpenAPI document, as the
request's `Accept-Encoding` asks: zstd or gzip (deflate too), the client's highest q-value first and zstd before gzip
on a tie; without the header, or with only `identity` or encodings it does not offer (brotli), the body is sent
as it is. There is no minimum size. Every answer carries `Vary: Accept-Encoding`. That is what a client talking
to the API host gets. Behind the frontend's nginx the work is split: for a client that accepts zstd nginx asks
the API for zstd and passes the answer on untouched; for any other client it asks for no encoding and gzips the
plain answer itself, at its own higher level and under its own rules (200, 403 and 404 answers of at least 256
bytes), or sends it plain to a client that accepts neither. A proxy in front of that must forward the client's
`Accept-Encoding` and must not compress an answer again.

Security notes: the API has no authentication, so it binds to the compose network and is reached
through the frontend's proxy or a reverse proxy, never published to the internet as it is. It connects
with the role of the other services, which may write, but every one of its database connections is
opened with `default_transaction_read_only = on`, so Postgres refuses any write made through it. It
therefore only checks the installation region and never writes it. A database that stores no region
yet passes the check, so an API started against an empty database accepts any `BNET_REGION` until
the scanner has stored one; from then on a different region is refused at the API's next start. The
scanner and the migrator connect normally.

`fe/openapi.json` is the committed OpenAPI document, generated from the annotations in `rauction-api`:
`rdt openapi` rewrites it and `rdt openapi-check` (also a CI job) fails when it is out of date.

### Variants

A variant is what the game's auction house lists as one entry: one item ID with one random suffix
("of the Whale", "of the Monkey"). Its key is the auction's sorted bonus list ids (`b:12719`, empty
for the plain item). The auctions also carry modifier type 28, a content tuning (scaling) id; the
game shows auctions that differ only in it as one item, so it is not part of the key, and an item
without suffixes has exactly one variant. Statistics, daily rows, sales, history and suggested buys
are keyed by item ID plus variant.

Keys stored by version 0.1.5 and earlier also held the modifier (`b:12719;m:28=5249`, `m:28=7566`).
Migration 0021 rewrites every stored key to the new form once, when the migrator runs before the
scanner starts, and merges the rows that then share a key:

| Table | Merged row |
|---|---|
| `listings`, `sales_est` | Rows per auction: only the key changes. |
| `item_stats` (per scan) | Least minimum, summed quantity and listing count, median = the merged medians weighted by their listing count. |
| `item_daily`, a day whose statistics and sales are both still complete | Rebuilt from the merged statistics and the sales with the scanner's own daily aggregation: minimum, average quantity and the sold columns are exact, the median is the median of the merged per-scan medians. |
| `item_daily`, every other day | Least listed minimum, median weighted by the listed units, summed average quantity, sold units and sales, sold median weighted by the number of sales. |

A day counts as complete when every successful scan of the house that day still has its
statistics, it is later than the house's first day with statistics of a scan other than the kept
newest one, and it is later than the day of the house's oldest remaining sale (or its daily rows
record no sale). Everything else is merged by rule, which keeps whatever the daily rows hold. The
true medians of the merged listings and sales were never stored, so all merged medians and the
rule-merged rows are approximations; every row written after the migration is exact. Afterwards a
check constraint on each
table refuses a key in the older form. A `variant` query parameter in the older form (from a
bookmark) is read in the new form. How to upgrade: "Upgrading to the suffix variant key" under
Production.

### Variant names

Every variant row of the item detail routes, every deal row and, as `cheapest_variant_label`, every
row of the per-market item list carries `variant_label`: `null`, or `{ name, stats }` with the
suffix name (`of the Monkey`) and the stats it gives (an enum: `agility`, `stamina`, ...). The raw
key (`b:12721`) stays the identifier everywhere, also in the `variant` query parameter, and is what
to show when `variant_label` is `null` (the plain item, or ids the bundled table does not know).

Blizzard's API has no route that names bonus lists, so the names come from the
game client's own data tables (`ItemBonus`, `ItemNameDescription`) as published by
wago.tools for one game build. They are compiled into the API from
`crates/domain/data/variant_names.tsv`, are English only, and are not part of Blizzard's API. After a
game patch run `rdt variant-names [build]` (`./scripts/variant-names.sh`), review the diff of the
table and commit it; the same build always produces the same file. The table is game data owned by
Blizzard Entertainment (see `LICENSING.md`).

### Item tooltips

`/items/{item_id}/tooltip` shows what the in-game tooltip shows: binding, slot and type, armor, block,
damage, speed and damage per second, stats (equip bonuses marked), use and equip effects, durability,
requirements (level, classes, skill), sell price, description, set pieces and set bonuses, bag slots,
recipe reagents and the line "This Item Begins a Quest". Lines the game hides are not shown: the type
line of an item whose subclass is hidden and the slot line of an item that is not equippable. There is no
stack size (Blizzard's API has none). The text is the display text Blizzard sends for the
item, with control and invisible format characters (bidi marks, zero-width characters) removed and each line
capped at 500 characters. The scanner stores it (table `item_tooltips`, our own JSON, one row per item,
deleted with its item) when it syncs the catalogue. Each row carries the shape version of the stored JSON
(`TOOLTIP_SHAPE` in `rauction-domain`, raised whenever the type changes): a row of an older shape, or a
body that does not decode, is not served (the route answers as for an item not fetched yet and logs a
warning). A row of an older shape, and a body that is not an object of its own source, is fetched again by the
next catalogue sync; a body of the current shape that does not decode is fetched again only when its normal
re-check is due (`ITEM_FALLBACK_RECHECK_DAYS` or `ITEM_TOOLTIP_RECHECK_DAYS`). Numbers come from the
Forever data where it has the item; otherwise from the Classic fallback namespace (`source` says
which), and the two can disagree, so a Classic tooltip may differ from the live game. A Forever
document always wins over a Classic one when both exist. Random enchantment and suffix amounts
(variants) are not part of the data, so the tooltip shows the base item.

## Frontend

The frontend (`fe/`) is a Vue 3, Vuetify and TypeScript single-page app: pages Deals (suggested buys with a faction and item category filter and optional settings that show the server defaults: thresholds, a maximum sold per day, a price per item range and a maximum investment), Items (with a choice of which of the three houses count and show), Item, Scans (one auction house of the selected ruleset at a time, chosen by faction) and Health (API,
database and scanner state), a header with the title RAuction, the ruleset picker and a status line with the last scan and the next expected update, a footer, prices as gold, silver and copper, sold figures
labelled as estimated, an in-game style item tooltip on hover and keyboard focus of an item name (not on touch
devices) and inline in an "Item details" panel on the item page. Node, pnpm and every other tool run in the compose `node` service (profile
`tools`) through `./scripts/fe-in-container.sh <pnpm script>`, never on the host:

```bash
./scripts/fe-in-container.sh install           # install dependencies (node_modules lives in a volume)
./scripts/fe-in-container.sh openapi-codegen   # generate src/api/schema.d.ts from fe/openapi.json (git-ignored)
./scripts/fe-in-container.sh test              # vitest
./scripts/fe-in-container.sh lint              # also: format:check, knip, typecheck, build, coverage
```

Run `openapi-codegen` after `install` and after every change of `fe/openapi.json`. The frontend image
(`.docker/fe/Dockerfile`) builds the app and serves it with nginx (`.docker/fe/nginx.conf`: single-page
fallback, long cache for hashed assets, `index.html` never cached, `/api/` proxied to `api:8080`, gzip for
every text response including the API's JSON, with the build's text files compressed once at build time; for a
client that accepts zstd the API is asked for zstd and its answer is passed on as it comes).
Coverage must stay at 90 % for lines, statements, functions and branches (`./scripts/fe-coverage.sh run`).

## Tests

Tests run in Docker: `./scripts/cargo-in-network.sh test <args>`, for example
`./scripts/cargo-in-network.sh test -p rauction-config`. The wrapper runs cargo in the compose
`rust` service, which sits in the same network as Postgres (`postgres.rauction.docker:5432` inside the network;
published on `127.0.0.1:${POSTGRES_HOST_PORT:-5433}` for the host). The repository rules in
`crates/arch-tests` (crate boundaries, SQL only in persistence, workflow timeouts, this README)
run with `cargo test -p rauction-arch-tests`.

## Commands

`rdt` is the task runner (config in `.rusty_dev_tool/config.toml`).

| Command | What it does |
| --- | --- |
| `rdt start` | Build and start the whole stack (`docker compose up -d --build`) |
| `rdt stop` | Stop the stack, volumes are kept |
| `rdt migrate` | Apply pending database migrations (`docker compose run --rm migrator`) |
| `rdt sqlx-prepare` | Regenerate `.sqlx/` offline query metadata |
| `rdt lint` | rustfmt check, clippy gate, cargo-machete, file size |
| `rdt test` | `cargo test --workspace` inside the compose network |
| `rdt coverage` | Backend line coverage with a 90 % threshold (`./scripts/coverage.sh all`) |
| `rdt openapi` | Regenerate `fe/openapi.json` from the API annotations (`./scripts/openapi.sh write`) |
| `rdt openapi-check` | Fail when `fe/openapi.json` differs from the generated document (`./scripts/openapi.sh check`) |
| `rdt variant-names` | Regenerate the bundled variant name table from the game data tables (`./scripts/variant-names.sh`, optional build argument) |
| `rdt fe-lint` | Frontend format check, eslint, knip and typecheck in the node container |
| `rdt fe-test` | Frontend tests (vitest) in the node container |
| `rdt fe-coverage` | Frontend coverage with the 90 % threshold (`./scripts/fe-coverage.sh run`) |

## Scripts

| Script | What it does |
| --- | --- |
| `./scripts/cargo-in-network.sh` | Run a cargo command in the compose `rust` service next to Postgres |
| `./scripts/coverage.sh` | `cargo-llvm-cov` over the workspace inside the compose `rust` service; `all`, `summary`, `check` (fails below 90 % lines), `lcov`, `json`; reports land in `coverage/` |
| `./scripts/check-file-size.sh` | Fail when a source file exceeds 500 lines (warn above 300) |
| `./scripts/openapi.sh` | Generate the OpenAPI document with `rauction-openapi` inside the compose `rust` service: `write` (to `fe/openapi.json`, creating `fe/`), `check` (fails on drift), `print` |
| `./scripts/variant-names.sh` | Regenerate `crates/domain/data/variant_names.tsv` for a game build (default `1.60.1.71139`, or the first argument) from the wago.tools exports ItemBonus and ItemNameDescription through the compose tooling services `variant-names-download` (curl) and `variant-names` (Python, no network); developer rows named `Test` are dropped; stable output, an unchanged table keeps its file and generation date |
| `./scripts/sqlx-prepare.sh` | Migrate the dev database and regenerate `.sqlx/` inside the compose network |
| `./scripts/fe-in-container.sh` | Run a pnpm script of `fe/` in the compose `node` service (`install`, `openapi-codegen`, `test`, `lint`, `build`, ...) |
| `./scripts/fe-coverage.sh` | Frontend coverage: `run` (vitest with coverage, fails below 90 %) and `export` (copy the reports and the badge JSON to `coverage/fe/`, a directory the host user owns) |
| `./scripts/install-hooks.sh` | Point git at `.githooks/` (commit-msg and pre-push) |

## Gates

- `.githooks/commit-msg`: Conventional Commits.
- `.githooks/pre-push`: the quick gates: rustfmt, clippy (pedantic and nursery denied), arch tests,
  file size, and the frontend format, lint and type checks in the node container. The test suites,
  cargo-machete, knip, coverage and the image builds run in CI, where `ci-gate` is required for a
  merge. Never skip it with `--no-verify`.
  Host `cargo` is used only on machines carrying the IT dev-machine marker file
  (`/Library/Application Support/ClaudeCode/dev-machine` on macOS, `/etc/claude-code/dev-machine` on
  Linux); the hook only tests that the file exists. Without it, rustfmt, clippy, the arch tests and
  cargo-machete (pinned, installed into the `rust` service's target volume on first use) run in the
  compose `rust` service with the same flags. `RAUCTION_HOOK_DOCKER=1` forces the container path on a
  marked machine.
- CI (`.github/workflows/ci.yml`): the same gates plus cargo-deny, commit and branch name checks
  the OpenAPI drift check, `backend-images` (builds the migrator, scanner and api Dockerfiles without pushing, so a broken `--locked` build fails on the pull request; `fe-image` does the same for the frontend), the frontend jobs (format, lint, knip, typecheck, tests, build, coverage with a
  90 % gate; the types are generated from `fe/openapi.json` first) and infrastructure validation (yamllint, actionlint, hadolint,
  `docker compose config`).
  The final `ci-gate` job needs every job above (except `coverage-publish`, which runs on `main` only)
  and is the single check the `main` branch rule requires. Release pull requests are opened by
  release-please with the default token and trigger no `pull_request` run, and nothing starts CI for
  them automatically: run `gh workflow run ci.yml --ref <release branch>` before merging one. A
  dispatched run posts `ci-gate` as a commit status (pending first, then success or failure) on that
  commit.
