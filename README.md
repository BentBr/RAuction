# rauction

[![CI](https://github.com/BentBr/RAuction/actions/workflows/ci.yml/badge.svg)](https://github.com/BentBr/RAuction/actions/workflows/ci.yml)
[![Release Please](https://github.com/BentBr/RAuction/actions/workflows/release-please.yml/badge.svg)](https://github.com/BentBr/RAuction/actions/workflows/release-please.yml)
[![Latest release](https://img.shields.io/github/v/release/BentBr/RAuction?display_name=tag&sort=semver&label=release)](https://github.com/BentBr/RAuction/releases/latest)
[![Rust nightly](https://img.shields.io/badge/rust-nightly-orange.svg)](rust-toolchain.toml)
[![BE coverage](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/BentBr/RAuction/gh-pages/coverage.json)](https://github.com/BentBr/RAuction/actions/workflows/ci.yml)
[![FE coverage](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/BentBr/RAuction/gh-pages/coverage-fe.json)](https://github.com/BentBr/RAuction/actions/workflows/ci.yml)

Auction house scanner for WoW Forever: a Rust backend (scanner, API) with a Vue frontend. It scans
the auction houses of one region and ruleset through Blizzard's Game Data API, keeps price and
volume history, and suggests buys.

## Quick start

1. Copy `.env.example` to `.env` and fill in the placeholders (see Configuration). `.env` is
   git-ignored; never commit it.
2. `docker compose up -d postgres` starts the database; `docker compose up -d --build scanner`
   starts the scanner (after the migrator).
3. `./scripts/install-hooks.sh` enables the git hooks (commit message check, pre-push gate).

Everything runs in Docker. Do not install Rust, Node or a database to run project code.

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
| `BNET_LOCALE` | `en_GB` | Locale for item names |
| `BNET_RULESET_ID` | `1` | Realm ruleset: 1 PvP, 2 Normal, 3 Roleplay, 15 Roleplay PvP |
| `SCAN_INTERVAL_SECONDS` | `600` | Seconds between checks of an endpoint outside the hot window (above 0) |
| `SCAN_EXPECTED_PERIOD_SECONDS` | `3600` | Expected seconds between two publications of one endpoint (above 0) |
| `SCAN_WINDOW_SECONDS` | `600` | Half-width of the hot window around the expected publication (above 0, below the period) |
| `SCAN_RETRY_SECONDS` | `60` | Seconds between checks inside the hot window (above 0, at most `SCAN_INTERVAL_SECONDS`) |
| `ITEM_LOOKUPS_PER_SECOND` | `10` | Item metadata lookups per second (above 0) |
| `RETENTION_ITEM_STATS_DAYS` | `30` | Days to keep per-item statistics |
| `RETENTION_ENDED_LISTINGS_DAYS` | `30` | Days to keep ended listings |
| `RETENTION_SCANS_DAYS` | `90` | Days to keep scan records |
| `DEALS_WINDOW_DAYS` | `14` | Days of history used to score deals (above 0) |
| `DEALS_MIN_DAYS` | `5` | Minimum days with data before an item is scored (above 0) |
| `DEALS_MIN_SOLD_PER_DAY` | `20` | Minimum estimated sales per day |
| `DEALS_MIN_DISCOUNT_BPS` | `2500` | Minimum discount in basis points (max 10000) |
| `DEALS_MAX_SHARE_BPS` | `2000` | Maximum share of daily volume a buy may take, basis points (max 10000) |
| `AH_CUT_BPS` | `500` | Auction house cut in basis points (max 10000) |
| `API_BIND` | `0.0.0.0:8080` | API listen address |
| `HTTP_PORT` | `8080` | Published HTTP port |

## Scanner

`docker compose up -d --build scanner` runs the migrator, then the scanner service (restarts unless
stopped). It needs the `BNET_*` credentials in `.env`; it publishes no port. What it does:

- Scans every auction house, item and commodity auctions separately. Blizzard publishes each about
  once an hour, so the scanner checks every `SCAN_INTERVAL_SECONDS` until shortly before the
  expected publication, then every `SCAN_RETRY_SECONDS` inside the window of `SCAN_WINDOW_SECONDS`
  around it. A check that finds nothing new is a cheap
  `If-Modified-Since` request.
- Syncs the item catalogue and icons at start and then daily, in its own task.
- Prunes old rows once per UTC day (`RETENTION_*`).
- `docker compose stop scanner` (SIGTERM) finishes the house in progress and exits 0.
- Logs go to `docker compose logs scanner`; a `scan round` line shows the counts and the next
  check time. They never contain the client secret, the token or the database URL.

## Tests

Tests run in Docker: `./scripts/cargo-in-network.sh test <args>`, for example
`./scripts/cargo-in-network.sh test -p rauction-config`. The wrapper runs cargo in the compose
`rust` service, which sits in the same network as Postgres (`postgres:5432` inside the network;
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
| `rdt openapi` | Write `fe/openapi.json` |
| `rdt openapi-check` | Fail when the OpenAPI spec drifted from the committed `fe/openapi.json` |

## Scripts

| Script | What it does |
| --- | --- |
| `./scripts/cargo-in-network.sh` | Run a cargo command in the compose `rust` service next to Postgres |
| `./scripts/coverage.sh` | `cargo-llvm-cov` over the workspace inside the compose `rust` service; `all`, `summary`, `check` (fails below 90 % lines), `lcov`, `json`; reports land in `coverage/` |
| `./scripts/check-file-size.sh` | Fail when a source file exceeds 500 lines (warn above 300) |
| `./scripts/sqlx-prepare.sh` | Migrate the dev database and regenerate `.sqlx/` inside the compose network |
| `./scripts/install-hooks.sh` | Point git at `.githooks/` (commit-msg and pre-push) |

## Gates

- `.githooks/commit-msg`: Conventional Commits.
- `.githooks/pre-push`: rustfmt, clippy (pedantic and nursery denied), arch tests, workspace
  tests in Docker, cargo-machete, file size. Never skip it with `--no-verify`.
- CI (`.github/workflows/ci.yml`): the same gates plus cargo-deny, commit and branch name checks
  and infrastructure validation (yamllint, actionlint, hadolint, `docker compose config`).
